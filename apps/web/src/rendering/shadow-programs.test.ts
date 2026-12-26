// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/rendering/shadow-programs.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../arrival-marks.ts';
import { ShadowPrograms } from './shadow-programs.ts';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas(parallel = true) {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, askedGone: 0 }, ready = new WeakSet<object>(), gone = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? parallel ? PARALLEL : null : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    deleteProgram: (p: object) => { gone.add(p); },
    getProgramParameter: (p: object, what: number) => { if (gone.has(p)) { seen.askedGone++; return null; } if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p) && !seen.ready) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };

const at = (o: THREE.Object3D, x: number) => { o.position.x = x; o.castShadow = o.receiveShadow = true; return o; };
/** Near the first view a plain box in a sun; 200 m on a line of both sides without normals, a masked leaf, instances, coloured ones. */
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  const grey = new THREE.MeshStandardMaterial(), bare = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0], 3)), leaf = new THREE.Texture();
  const many = new THREE.InstancedMesh(new THREE.BoxGeometry(), grey, 2), coloured = new THREE.InstancedMesh(new THREE.BoxGeometry(), grey, 2); for (const m of [many, coloured]) for (const i of [0, 1]) m.setMatrixAt(i, new THREE.Matrix4()); coloured.setColorAt(0, new THREE.Color(1, 0, 0));
  scene.add(at(new THREE.Mesh(new THREE.BoxGeometry(), grey), 0));
  const far = [at(new THREE.Mesh(bare, new THREE.MeshStandardMaterial({ side: THREE.DoubleSide })), 200), at(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ map: leaf, alphaTest: 0.5 })), 201), at(many, 200), at(coloured, 200)]; scene.add(...far);
  return { scene, camera, sun, far };
}
/** Cuts there: the camera and the sun's own camera, which follows it. */
const cut = ({ camera, sun }: ReturnType<typeof world>) => { camera.position.x = 200; sun.position.x += 200; sun.target.position.x = 200; };

for (const asks of [true, false]) void test(asks ? 'after a cut no shadow waits for its program: it was asked for beside the page' : 'without it the first cut holds the page at the shadows', async () => {
  const { seen, renderer } = canvas(), w = world(), { scene, camera } = w; renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap; seen.ready = true; renderer.render(scene, camera);
  renderer.compile(scene, camera); for (const q of renderer.info.programs as unknown as { isReady(): boolean }[]) assert.ok(q.isReady()); assert.equal(seen.held, 0); const before = seen.linked;   // the page's own linking knows the things' materials, not their shadows
  const p = new ShadowPrograms(renderer, scene, camera), to = new THREE.WebGLRenderTarget(4, 4); renderer.setRenderTarget(to); if (asks) await p.ask(async () => {}); assert.equal(renderer.getRenderTarget(), to, 'the target is as it was'); renderer.setRenderTarget(null);
  assert.equal(seen.linked > before, asks); const linked = seen.linked; if (asks) { await p.ask(async () => {}); assert.equal(seen.linked, linked, 'once each'); }
  seen.ready = false; cut(w); renderer.render(scene, camera);
  if (asks) assert.deepEqual([seen.linked - linked, seen.held], [0, 0], 'the very programs the shadows are drawn with'); else assert.ok(seen.held >= 1, `${seen.held}`); p.dispose();
});

void test('one after another, the page goes on meanwhile; the end stops it, and nothing is asked before a shadow was drawn', async () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap;
  const early = new ShadowPrograms(renderer, scene, camera); await early.ask(async () => {}); assert.equal(seen.linked, 0);
  seen.ready = true; renderer.render(scene, camera); seen.ready = false; const { linked } = seen, p = new ShadowPrograms(renderer, scene, camera); let waits = 0;
  await p.ask(async () => { waits++; assert.equal(seen.linked, linked + 1, 'the next one waits for this'); if (waits === 3) p.dispose(); }); assert.equal(waits, 3); assert.equal(seen.held, 0);
});

void test('it waits for the card and for the first figures, and not for ever where nobody is', async () => {
  arrivalMark('card-done');
  for (const comes of [5, Infinity, 0]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(); renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap; seen.ready = true; renderer.render(scene, camera);
    const body = () => { const o = new THREE.SkinnedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); o.bind(new THREE.Skeleton([])); scene.add(o); }; if (!comes) body();
    const { linked } = seen, p = new ShadowPrograms(renderer, scene, camera); let waited = 0, looks = 0, from = -1;
    await p.start(async (ms) => { if (seen.linked > linked && from < 0) from = waited; if (ms === 500 && ++looks === comes) body(); waited += ms; });
    assert.ok(comes === 0 ? from >= 0 && from < 100 : comes === 5 ? from >= 4500 && from < 5000 : from >= 22_000 && from < 23_000, `${comes}: first asked after ${from} ms`); p.dispose();
  }
});

void test('a browser that cannot tell whether a program is ready is left as it is', async () => {
  const { seen, renderer } = canvas(false), { scene, camera } = world(); await new ShadowPrograms(renderer, scene, camera).start(async () => {}); assert.equal(seen.linked, 0);
});
