// TRIAL, #10212, not for main.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { askAhead } from './ask-ahead.ts';
import { onePixel } from './one-pixel.ts';

const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };
/** three's own renderer on a canvas that counts. A program is ready once `make` has made it. */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, most: 0 }, line: object[] = [], ready = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const make = (n = Infinity) => { while (n-- > 0 && line.length) ready.add(line.shift()!); };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderSource: () => 'x'.repeat(60_000), finish: () => {}, getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: (p: object) => { seen.linked++; line.push(p); seen.most = Math.max(seen.most, line.length); }, getAttribLocation: () => 0,
    getProgramParameter: (p: object, what: number) => { if (what === 0x91b1) return ready.has(p); if (what === 0x8b82) { if (!ready.has(p)) seen.held++; return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, make, line, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const box = new THREE.BoxGeometry(), kind = (i: number) => { const m = new THREE.MeshStandardMaterial(); m.defines = { ...m.defines, KIND: i }; return m; };
const thing = (m: THREE.Material, x = 0, y = 0, z = 0) => { const o = new THREE.Mesh(box, m); o.position.set(x, y, z); return o; };
const pause = (ms: number) => new Promise((r) => { setTimeout(r, ms); });
const until = async (done: () => boolean) => { for (let i = 0; i < 60 && !done(); i++) await pause(20); };

void test('the pixel is drawn with the very program the page then draws with, every other one, and nothing of the scene is left changed', async () => {
  (globalThis as { location?: unknown }).location = { search: '?onepixel=1' };
  const { renderer, make, seen } = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), sun = new THREE.DirectionalLight(), group = new THREE.Group(); camera.position.z = 20; camera.updateMatrixWorld(); sun.castShadow = true; group.add(sun); scene.add(group);
  const many = new THREE.InstancedMesh(box, kind(90), 3), all = [...Array.from({ length: 7 }, (_, i) => thing(kind(i), i - 3)), many]; for (let i = 0; i < 3; i++) many.setMatrixAt(i, new THREE.Matrix4()); scene.add(...all);
  const trial = onePixel(renderer, scene)!; let going = true; const run = askAhead({ renderer, scene, view: () => camera, dress: () => {}, going: () => going, trial: trial.turn });
  await until(() => { make(); return seen.linked >= 8; }); await until(() => { make(); return seen.drawn >= 8; }); going = false; await run;
  const linked = seen.linked, programs = renderer.info.programs!.length; assert.ok(seen.drawn >= 8, `${seen.drawn} pixels`); assert.equal(linked, 10, 'eight of the things, and the small one with and without copies');
  assert.equal(box.drawRange.count, Infinity); assert.equal(many.count, 3); assert.equal(sun.parent, group); assert.equal(renderer.getRenderTarget(), null);
  const lines: string[] = [], warn = console.warn; console.warn = (t: string) => { lines.push(t); };
  try {
    const page = new THREE.WebGLRenderTarget(400, 300, { samples: 4 }); (page as unknown as { isXRRenderTarget: boolean }).isXRRenderTarget = true; page.texture.colorSpace = THREE.SRGBColorSpace;
    renderer.setRenderTarget(page); renderer.render(scene, camera); trial.tell();
  } finally { console.warn = warn; }
  assert.equal(seen.linked, linked, 'the picture made no program of its own'); assert.equal(renderer.info.programs!.length, programs - 2, 'the small one is given back');
  assert.match(lines[0], /^look: one pixel, early 4: first real draw ms \S+ \(\S+, 4\)/); assert.match(lines[1], /other 4/); assert.match(lines[2], /late 0/); console.log(lines.join('\n'));
});
