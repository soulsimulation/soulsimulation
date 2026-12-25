import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { FirstPicture, linkRest, programThere } from './first-picture.ts';
import { ScenePasses } from './scene-passes.ts';
import { WorldPost, sceneFinish } from '../WorldLook.ts';
import { resolveLook } from './record.ts';
import './index.ts';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false }, ready = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    getProgramParameter: (p: object, what: number) => { if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p)) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };
/** Three things of three makes, one of them seen through and drawn from both sides, in a sun that casts shadows. */
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide }); pane.forceSinglePass = false;
  for (const m of [new THREE.MeshStandardMaterial(), new THREE.MeshLambertMaterial(), pane]) { const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.castShadow = o.receiveShadow = true; scene.add(o); }
  return { scene, camera };
}

const frames = (first: FirstPicture, renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera) => () => { first.drawing(scene); renderer.render(scene, camera); first.drawing(null); return first.over(); };

void test('three itself holds the page for every program; behind the cover no draw does, all are asked for at once, and the cover waits for the first whole picture', () => {
  const own = canvas(), a = world(); own.renderer.render(a.scene, a.camera); assert.ok(own.seen.held >= 3); const { linked, drawn } = own.seen;
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), draw = renderer.renderBufferDirect, frame = frames(first, renderer, scene, camera);
  assert.equal(first.start(renderer), true); assert.equal(first.waiting, true);
  assert.equal(frame(), false); assert.equal(seen.linked, linked, 'all at once'); assert.equal(frame(), false); assert.deepEqual([seen.held, seen.drawn, first.waiting], [0, 0, true], 'nobody waits');
  seen.ready = true; let n = 1; while (!frame() && n < 9) n++; assert.ok(n < 5, `${n}`); assert.equal(first.waiting, false); assert.equal(renderer.renderBufferDirect, draw); assert.ok(!Object.hasOwn(renderer.info.programs!, 'push'));
  seen.drawn = 0; renderer.render(scene, camera); assert.equal(seen.drawn, drawn, 'and all of it is drawn'); assert.equal(seen.linked, linked);
});

void test('what is drawn once and kept, and a shadow map, are never left out; a renderer that cannot tell is left alone', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(); renderer.shadowMap.enabled = true; first.start(renderer);
  const kept = world(); first.drawing(scene); renderer.render(kept.scene, kept.camera); assert.ok(seen.held >= 3, 'kept'); first.stop();
  const own = canvas(), shaded = new FirstPicture(); own.renderer.shadowMap.enabled = true; shaded.start(own.renderer); shaded.drawing(scene); own.renderer.render(scene, camera); assert.ok(own.seen.held > 0 && own.seen.drawn > 0, 'the map of the shadows is drawn whole'); shaded.stop();
  assert.equal(new FirstPicture().start({ info: { programs: [] }, extensions: { has: () => false }, renderBufferDirect() {} } as unknown as THREE.WebGLRenderer), false);
});

void test('copies of which there are none yet are not missing', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), none = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial(), 4), frame = frames(first, renderer, scene, camera);
  none.count = 0; none.frustumCulled = false; seen.ready = true; first.start(renderer); let n = 0; while (!frame() && n < 9) n++; first.start(renderer); scene.add(none); const { linked } = seen; seen.ready = false; assert.equal(frame(), true); assert.equal(seen.linked, linked);
});

void test('the cover does not stay for ever: after fifteen seconds the page waits for what is missing, and says so once', (t) => {
  const { renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), told = t.mock.method(console, 'warn', () => {}), frame = frames(first, renderer, scene, camera); let now = 1000; t.mock.method(performance, 'now', () => now);
  first.start(renderer); assert.equal(frame(), false); now += 14_900; assert.equal(frame(), false); now += 200; assert.equal(frame(), true); assert.equal(first.waiting, false); assert.equal(told.mock.calls.length, 1);
});

void test('nothing new is begun while the graphics process is still at the last', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>, frame = frames(first, renderer, scene, camera); let done = false;
  for (let i = 0; i < 6; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  first.start(renderer); frame(); seen.ready = true; frame(); const some = seen.drawn; assert.ok(some > 0); seen.drawn = 0; frame(); assert.equal(seen.drawn, some, 'only what was begun before'); done = true; seen.drawn = 0; frame(); assert.ok(seen.drawn > some); first.stop();
});

void test('the screen passes over the picture are left out as well, and once the picture is whole it is as without all this', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), passes = new ScenePasses(first, scene), post = new WorldPost();
  passes.choose(resolveLook('full', {}), 'full'); sceneFinish.set(scene, passes); first.start(renderer); post.render(renderer, scene, camera); assert.equal(post.failed, false); assert.equal(seen.held, 0); assert.equal(first.over(), false); first.stop(); sceneFinish.delete(scene);
});

void test('the rest is linked after the cover, once for each way a material is drawn, and nobody waits; what is there is not linked again', async () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); seen.ready = true; renderer.render(scene, camera); const { linked, held } = seen, one = new THREE.MeshPhongMaterial(), hidden = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial()), dressed = new Set<THREE.Material>();
  hidden.visible = false; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), one), new THREE.InstancedMesh(new THREE.BoxGeometry(), one, 2), hidden);
  await linkRest(renderer, scene, camera, (m) => dressed.add(m), () => true); assert.equal(seen.linked, linked + 3); assert.equal(seen.held, held); assert.ok(dressed.has(one) && dressed.has(hidden.material));
  hidden.visible = true; renderer.render(scene, camera); assert.equal(seen.linked, linked + 3, 'and these are the ones the draws use');
  scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial())); await linkRest(renderer, scene, camera, () => {}, () => false); assert.equal(seen.linked, linked + 3, 'the look went off');
});

void test('a full-screen material is asked for beside the page, for the very target it will draw into', () => {
  const { seen, renderer } = canvas(), material = new THREE.ShaderMaterial({ depthTest: false, depthWrite: false, toneMapped: false }), to = new THREE.WebGLRenderTarget(4, 4), quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(9, 3)), material), flat = new THREE.Scene(); quad.frustumCulled = false; flat.add(quad);
  assert.equal(programThere(renderer, material, to), false); assert.equal(programThere(renderer, material, to), false); assert.deepEqual([seen.linked, seen.held, renderer.getRenderTarget()], [1, 0, null]);
  seen.ready = true; assert.equal(programThere(renderer, material, to), true); renderer.setRenderTarget(to); renderer.render(flat, new THREE.Camera()); assert.deepEqual([seen.linked, seen.held], [1, 0]);
});
