// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/rendering/look/programs-ahead.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { ProgramsAhead } from './programs-ahead.ts';
import { PhonePrograms } from './phone-programs.ts';

/** three's own renderer over a canvas that only keeps count (as in phone-programs.test.ts). */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, busy: false }, ready = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0, fenceSync: () => ({}), getSyncParameter: () => seen.busy ? 0x9118 : 0x9119,
    getProgramParameter: (p: object, what: number) => { if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p) && !seen.ready) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4, SYNC_STATUS: 0x9114, UNSIGNALED: 0x9118, SYNC_GPU_COMMANDS_COMPLETE: 0x9117 };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  return { scene, camera, sun };
}
const thing = (m: THREE.Material) => { const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.receiveShadow = true; return o; };

void test('what comes to stand has its program asked for once, is drawn with once and unseen, and the page\'s own picture then finds all of it', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), a = new ProgramsAhead(renderer, scene, camera);
  a.turn(); assert.equal(seen.linked, 0);
  const own = [thing(new THREE.MeshStandardMaterial()), thing(new THREE.MeshStandardMaterial()), thing(new THREE.MeshLambertMaterial())]; scene.add(...own); const children = scene.children.slice();
  a.turn(); a.turn(); assert.equal(seen.linked, 2, 'two of one make need one'); assert.deepEqual([seen.drawn, seen.held], [0, 0], 'not before it is ready');
  seen.ready = true; seen.busy = true; a.turn(); assert.equal(seen.drawn, 1); a.turn(); assert.equal(seen.drawn, 1, 'the next waits until the graphics process is through'); seen.busy = false; a.turn(); a.turn(); a.turn(); assert.equal(seen.drawn, 2);
  assert.deepEqual([a.asked, a.drawn, seen.held], [2, 2, 0]); assert.deepEqual(scene.children, children); a.stop();
  const { linked } = seen; renderer.shadowMap.enabled = false; renderer.render(scene, camera); assert.equal(seen.linked, linked, 'nothing new is asked for'); assert.equal(seen.drawn, 5);
});

void test('what draws nothing asks for nothing: a stand-in for the shadows, an empty hook, a pool still to be filled, a hidden thing', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), a = new ProgramsAhead(renderer, scene, camera); seen.ready = true;
  const empty = new THREE.BufferGeometry(); empty.setAttribute('position', new THREE.Float32BufferAttribute(new Array(9).fill(0), 3)); empty.setDrawRange(0, 0);
  const pool = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial(), 4); pool.count = 0; const hidden = thing(new THREE.MeshToonMaterial()); hidden.visible = false;
  scene.add(thing(new THREE.MeshNormalMaterial({ colorWrite: false, depthWrite: false })), new THREE.Mesh(empty, new THREE.MeshBasicMaterial()), pool, hidden);
  for (let i = 0; i < 4; i++) a.turn(); assert.deepEqual([seen.linked, seen.drawn], [0, 0]); pool.count = 2; for (let i = 0; i < 4; i++) a.turn(); assert.deepEqual([seen.linked, seen.drawn], [1, 1], 'the pool once it is filled'); a.stop();
});

void test('behind the card of a phone, what was made ahead is drawn in its first frame', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); renderer.shadowMap.enabled = false;
  const p = new PhonePrograms(renderer, scene, camera), a = new ProgramsAhead(renderer, scene, camera); seen.ready = true; for (let i = 0; i < 9; i++) scene.add(thing(Object.assign(new THREE.MeshStandardMaterial(), { defines: { STANDARD: '', KIND: i } })));
  for (let i = 0; i < 12; i++) a.turn(); assert.equal(a.drawn, 9); a.stop(); assert.equal(p.start(), true); seen.drawn = 0; let n = 0; while (p.waiting && n < 9) { if (!p.before()) { renderer.render(scene, camera); p.after(); } n++; }
  assert.ok(n <= 2, `${n} frames`); assert.equal(seen.held, 0); p.dispose();
});
