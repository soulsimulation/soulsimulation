// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/rendering/first-draws.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { FirstDraws, LOOK_MS, REST_MS, STILL_MS } from './first-draws.ts';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas(parallel = true) {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, askedGone: 0, fences: 0, open: 0 }, ready = new WeakSet<object>(), gone = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? parallel ? PARALLEL : null : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    deleteProgram: (p: object) => { gone.add(p); },
    getProgramParameter: (p: object, what: number) => { if (gone.has(p)) { seen.askedGone++; return null; } if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p) && !seen.ready) seen.held++; ready.add(p); return true; } return 0; },
    fenceSync: () => { seen.fences++; return {}; }, getSyncParameter: () => seen.open ? 0x9118 : 0x9119,
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4, UNSIGNALED: 0x9118 };


/** One box in view, and 200 m away what the first cut will meet: a mapped one, a pane drawn from both sides, instances, one with bones, one hidden. */
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); scene.add(sun, sun.target);
  const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide, roughnessMap: new THREE.Texture() }); pane.forceSinglePass = false;
  const many = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 2); for (const i of [0, 1]) many.setMatrixAt(i, new THREE.Matrix4());
  const body = new THREE.BoxGeometry(), n = body.attributes.position.count * 4; body.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(new Array(n).fill(0), 4)).setAttribute('skinWeight', new THREE.Float32BufferAttribute(Array.from({ length: n }, (_, i) => i % 4 ? 0 : 1), 4));
  const bones = new THREE.SkinnedMesh(body, new THREE.MeshLambertMaterial()), bone = new THREE.Bone(); bones.add(bone); bones.bind(new THREE.Skeleton([bone]));
  const far = [new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ map: new THREE.Texture() })), new THREE.Mesh(new THREE.BoxGeometry(), pane), many, bones, new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial())];
  scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); for (const o of far) { o.position.x = 200; scene.add(o); } far[4].visible = false; scene.updateMatrixWorld();
  return { scene, camera, far };
}
/** Everything linked, one picture drawn. */
function page() {
  const c = canvas(), w = world(); c.seen.ready = true; c.renderer.compile(w.scene, w.camera); for (const p of c.renderer.info.programs as unknown as { isReady(): boolean }[]) p.isReady(); c.renderer.render(w.scene, w.camera); c.seen.ready = false;
  const ahead = new FirstDraws(c.renderer, w.scene), frame = (now: number, free = true) => { const { drawn } = c.seen, back = ahead.before(w.camera, now, free); c.renderer.render(w.scene, w.camera); back(); return c.seen.drawn - drawn; };
  return { ...c, ...w, ahead, frame };
}

void test('each linked program is drawn with once, one at a time, before anybody goes there, and nothing in the scene is changed', () => {
  const { seen, scene, camera, renderer, far, ahead, frame } = page(), children = [...scene.children], where = far.map((o) => o.matrixWorld.clone()), inverse = (far[3] as THREE.SkinnedMesh).bindMatrixInverse.clone(), { linked } = seen, plain = frame(0);
  let most = 0; for (let t = STILL_MS; t < STILL_MS + 20 * REST_MS; t += REST_MS) most = Math.max(most, frame(t) - plain);
  assert.equal(ahead.drawn, 5); assert.equal(most, 2, 'the pane has two sides'); assert.deepEqual([seen.linked - linked, seen.held], [0, 0]);
  assert.deepEqual(scene.children, children); far.forEach((o, i) => assert.ok(o.matrixWorld.equals(where[i]))); assert.ok((far[3] as THREE.SkinnedMesh).bindMatrixInverse.equals(inverse)); assert.equal((far[2] as THREE.InstancedMesh).count, 2); assert.equal(far[4].visible, false);
  assert.equal(frame(STILL_MS + 20 * REST_MS + LOOK_MS) - plain, 0, 'once'); void camera; void renderer;
});

void test('not while the camera moves, nor in the first second after, nor under a cover, nor while the card is still at the last one', () => {
  const { seen, camera, ahead, frame } = page(); frame(0); frame(STILL_MS - 1); assert.equal(ahead.drawn, 0); frame(STILL_MS, false); assert.equal(ahead.drawn, 0);
  frame(STILL_MS); assert.equal(ahead.drawn, 1); seen.open = 1; frame(STILL_MS + REST_MS); assert.equal(ahead.drawn, 1); seen.open = 0; frame(STILL_MS + REST_MS); assert.equal(ahead.drawn, 2);
  camera.rotation.y = 0.1; const t = STILL_MS + 2 * REST_MS; frame(t); frame(t + STILL_MS - 1); assert.equal(ahead.drawn, 2); frame(t + STILL_MS); assert.equal(ahead.drawn, 3);
});

void test('what nobody has linked is not asked for from here, and what is not ready is left', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); seen.ready = true; renderer.render(scene, camera); seen.ready = false; const { linked } = seen, ahead = new FirstDraws(renderer, scene);
  for (let t = 0; t < 9000; t += 100) ahead.before(camera, t)(); assert.deepEqual([ahead.drawn, seen.linked - linked, seen.held], [0, 0, 0]);
  renderer.compile(scene, camera); for (let t = 9000; t < 18_000; t += 100) ahead.before(camera, t)(); assert.deepEqual([ahead.drawn, seen.held], [0, 0]);
});
