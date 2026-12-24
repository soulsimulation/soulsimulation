import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { Unhurried } from './unhurried.ts';
import { ScenePasses } from './scene-passes.ts';
import { LookNext, registerLookPatch } from './index.ts';
import { insertShaderText } from './material-hooks.ts';
import { WorldPost } from '../WorldLook.ts';
import { LookSwitch } from './first-load.ts';
import { arrivalMark } from '../../arrival-marks.ts';
import { setTextureRenderer } from '../../gen-mesh/texture-budget.ts';
import { setTimeout as pause } from 'node:timers/promises';

/** Until it is so, five seconds at most: a busy machine takes its time. */
const until = async (so: () => boolean) => { for (let i = 0; i < 500 && !so(); i++) await pause(10); };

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

void test('three itself holds the page for every program in the frame that needs it first; unhurried, no draw does, and no program is linked twice', () => {
  const own = canvas(), a = world(); own.renderer.shadowMap.enabled = true; own.renderer.render(a.scene, a.camera);
  assert.ok(own.seen.held >= 4, `${own.seen.held}`); const { linked, drawn } = own.seen;

  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), before = { draw: renderer.renderBufferDirect }; renderer.shadowMap.enabled = true;
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); };
  assert.equal(calm.start(renderer), true); const left = frame(), shadows = seen.held;
  assert.equal(left, 4, 'the pane is drawn twice'); assert.ok(shadows > 0 && shadows <= 2, 'the map of the shadows is drawn whole at once'); assert.equal(seen.linked, linked, 'and all are asked for at once');
  assert.equal(frame(), 4); assert.equal(seen.held, shadows, 'nobody waits');
  // a picture that is kept, from another place: not whole, so it is drawn again; and then it is
  const above = new THREE.PerspectiveCamera(60, 1, 0.1, 100), kept = () => calm.whole(() => renderer.render(scene, above), 'soon'); above.position.z = 6; let made = 0; assert.equal(calm.whole(() => { made++; }), false); assert.equal(made, 0, 'behind the cover it isn\'t tried unless asked for'); assert.equal(kept(), false); assert.equal(calm.count(), 0, 'told apart from the picture itself'); assert.equal(seen.held, shadows);
  assert.equal(calm.whole(() => renderer.render(scene, above), 'first'), false); assert.ok(calm.count() > 0, 'the cover waits for this one');
  // a few first draws a frame, for each costs time: then all of it is there
  seen.ready = true; const lefts = [frame()]; while (lefts.at(-1)! && lefts.length < 9) lefts.push(frame()); assert.ok(lefts.length < 5 && lefts.every((n, i) => !i || n < lefts[i - 1]!), `${lefts}`); seen.drawn = 0; assert.equal(frame(), 0); assert.equal(seen.drawn, drawn); assert.equal(seen.linked, linked, 'none is linked twice'); assert.equal(seen.held, shadows);

  // afterwards only what is named is left out; the rest is three's own again, and so is everything once it has ended
  const add = () => { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); o.material.defines = { A: scene.children.length }; scene.add(o); return o.material; };
  seen.ready = false; const late = add(), at = seen.held; calm.watched(new Set([late])); assert.equal(frame(), 1); assert.equal(seen.held, at);
  add(); assert.equal(frame(), 1); assert.equal(seen.held, at + 1, 'not named: waited for, and drawn');
  (scene.children.at(-1) as THREE.Mesh).material = late; frame(); assert.equal(seen.held, at + 2, 'and it has been seen since: whatever it wears next is waited for');
  calm.stop(); assert.equal(renderer.renderBufferDirect, before.draw); assert.ok(!Object.hasOwn(renderer.info.programs!, 'push')); add(); assert.equal(frame(), 0); assert.equal(seen.held, at + 3);
});

void test('a material that brings its own surroundings: three turns them into its own form in the middle of a draw, and that render is whole and closed', () => {
  const { renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), sky = new THREE.DataTexture(new Uint8Array(64 * 32 * 4), 64, 32); sky.mapping = THREE.EquirectangularReflectionMapping; sky.needsUpdate = true;
  scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ envMap: sky }))); const lists = renderer.renderLists, get = lists.get, asked: [boolean, number][] = []; lists.get = (of, depth) => { asked.push([of === scene, depth]); return get(of, depth); };
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); };
  calm.start(renderer); assert.ok(frame() > 0, 'the scene is still not waited for'); assert.ok(asked.some(([own, depth]) => !own && depth === 1), 'they were made in the middle of it');
  const made = asked.length; frame(); frame(); assert.deepEqual(asked.slice(made), [[true, 0], [true, 0]], 'once, and nothing is left open'); calm.stop();
});

void test('once somebody looks, a few new programs a turn, and none for what has no copies yet, though the page had linked its material early', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), late = new Set<THREE.Material>(), own = new THREE.MeshPhongMaterial(), none = new THREE.InstancedMesh(new THREE.BoxGeometry(), own, 4); none.count = 0; none.frustumCulled = false;
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); }; calm.start(renderer); seen.ready = true; while (frame()); calm.watched(late); scene.add(none); let { linked } = seen;
  seen.ready = false; assert.equal(frame(), 0); assert.deepEqual([seen.linked, seen.held], [linked, 0]); assert.equal(calm.wore(own), false, 'so it is asked for with the rest');
  for (let i = 0; i < 5; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { B: i }; late.add(m); scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  for (const more of [2, 2, 1, 0]) { assert.equal(frame(), 5); assert.equal(seen.linked - linked, more); ({ linked } = seen); } assert.equal(seen.held, 0);
  seen.ready = true; let left = 5, n = 0; while (left && n++ < 9) { const now = frame(); assert.ok(left - now <= 2 ** n, `${left} ${now}`); left = now; } assert.equal(left, 0); calm.stop();
});

void test('what is drawn once and kept is never left out, and a renderer that cannot tell is left alone', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(); calm.start(renderer);
  renderer.render(scene, camera); assert.equal(calm.count(), 0); assert.ok(seen.held > 0, 'outside a turn');
  const kept = world(); calm.begin(scene); renderer.render(kept.scene, kept.camera); calm.end(); assert.equal(calm.count(), 0, 'another scene');
  calm.stop(); assert.equal(new Unhurried().start({ info: { programs: [] }, extensions: { has: () => false }, renderBufferDirect() {} } as unknown as THREE.WebGLRenderer), false);
});

void test('a kept picture is made again until it is whole, and once no program has come for five seconds it waits for what it lacks, once', (t) => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), told = t.mock.method(console, 'warn', () => {}); let now = 1000; t.mock.method(performance, 'now', () => now);
  const kept = () => calm.whole(() => renderer.render(scene, camera), 'soon'); calm.start(renderer); assert.equal(kept(), false); now += 15_000; assert.equal(kept(), false, 'behind the cover it may take longer');
  calm.watched(new Set()); now += 4900; assert.equal(kept(), false); assert.equal(seen.held, 0); now += 200; seen.drawn = 0; assert.equal(kept(), true); assert.ok(seen.held >= 3); assert.equal(seen.drawn, 4, 'all of it'); assert.equal(told.mock.calls.filter((c) => /still had no program/.test(String(c.arguments[0]))).length, 1);
  const { held } = seen; assert.equal(kept(), true); assert.equal(seen.held, held); assert.equal(told.mock.calls.length, 1); calm.stop();
});

void test('nothing is drawn for the first time while the graphics process is behind, for five seconds and no longer: a slow driver leaves nobody behind the cover', (t) => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), told = t.mock.method(console, 'warn', () => {}), gl = renderer.getContext() as unknown as Record<string, unknown>; let now = 1000, done = false; t.mock.method(performance, 'now', () => now);
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } now += 16; return calm.count(); }, all = (n = 0) => { while (frame() && n < 20) n++; return n; }; calm.start(renderer);
  assert.equal(frame(), 4); seen.ready = true; assert.equal(frame(), 4, 'ready, but the process is still busy'); done = true; assert.ok(all() < 5); assert.equal(told.mock.calls.length, 0);
  const add = () => { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); o.material.defines = { A: scene.children.length }; scene.add(o); };
  add(); done = false; frame(); now += 4000; assert.equal(frame(), 1); now += 1100; assert.equal(frame(), 0, 'drawn all the same'); assert.equal(told.mock.calls.length, 1); assert.match(String(told.mock.calls[0]!.arguments[0]), /graphics process was behind for 5 s/);
  add(); frame(); assert.equal(frame(), 0, 'and it is not asked again'); assert.equal(told.mock.calls.length, 1); calm.stop();
});

void test('once seen, what a frame began is waited for itself: the mark of an older frame says nothing about it', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), gl = renderer.getContext() as unknown as Record<string, unknown>, marks: object[] = [], over = new Set<unknown>();
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => { const m = {}; marks.push(m); return m; }, getSyncParameter: (m: unknown) => over.has(m) ? 3 : 2 });
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); }, late = new Set<THREE.Material>(), done = () => over.add(marks.at(-1)); calm.start(renderer); seen.ready = true;
  while (frame()) done(); const old = marks.at(-1); calm.watched(late); assert.notEqual(marks.at(-1), old, 'the first picture has a mark of its own'); over.add(old);
  for (const defines of [{ A: 1 }, { A: 2 }]) { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); o.material.defines = defines; late.add(o.material); scene.add(o); }
  assert.equal(frame(), 2, 'the first picture is not done'); done(); const n = marks.length; assert.equal(frame(), 1, 'one'); assert.ok(marks.length > n); assert.equal(frame(), 1, 'that one is not done'); done(); assert.equal(frame(), 0); calm.stop();
});

void test('a thing beside the first picture that needs another program for a material in it is left out until that is there; one that is new takes its place at once', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), things = new WeakSet<THREE.Object3D>(), worn = (scene.children.find((o) => (o as THREE.Mesh).isMesh) as THREE.Mesh).material as THREE.Material;
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); }; calm.start(renderer); seen.ready = true; while (frame()); calm.watched(new Set(), things); assert.ok(calm.wore(worn));
  const add = (known: boolean, colour: boolean) => { const g = new THREE.BoxGeometry(); if (colour) g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(72), 3)); worn.vertexColors = colour; const o = new THREE.InstancedMesh(g, worn, 1); o.frustumCulled = false; if (known) things.add(o); scene.add(o); return o; };
  seen.ready = false; const held = seen.held, a = add(true, false); assert.equal(frame(), 1); assert.equal(seen.held, held); seen.ready = true; assert.equal(frame(), 0); assert.ok(calm.showed(a));
  seen.ready = false; a.removeFromParent(); const b = add(false, false); b.setColorAt(0, new THREE.Color()); assert.equal(frame(), 0); assert.ok(seen.held > held, 'waited for'); calm.stop();
});

void test('the passes of the picture wait for nothing either, and only while the scene is drawn is it unhurried', () => {
  const told: unknown[] = [], calm = { begin: (s: unknown) => told.push(s), end: () => told.push('end') } as unknown as Unhurried, scene = new THREE.Scene(), passes = new ScenePasses(scene, calm);
  passes.begin(); passes.end(); assert.deepEqual(told, [scene, 'end']); passes.dispose();
});

/** A live view of the look over that canvas: the page's own way to draw a frame. */
function view(search = '?look=next', tier: 'full' | 'phone' = 'full') {
  const { seen, renderer } = canvas(), { scene, camera } = world(), post = new WorldPost(), draw = renderer.renderBufferDirect, asked: string[] = [];
  const look = new LookNext({ worldId: 'w', renderer, scene, available: true, tier, search, worlds: { w: { bloom: { strength: 1 }, occlusion: { strength: 1 } } } }), light = { sun: scene.children[0], hemi: new THREE.HemisphereLight(), setLookScale() {} };
  const frame = () => { if (look.on) look.frame({ camera, light, shot: false, daylight: 1, night: 0, hour: 12, dt: 0.016, seconds: 1, target: new THREE.Vector3(), groundHeight: () => 0 } as unknown as Parameters<LookNext['frame']>[0]); post.render(renderer, scene, camera); if (look.on) look.collect(); assert.equal(post.failed, false); };
  const put = (name: string, z: number, shown = true) => { const m = new THREE.MeshPhongMaterial({ name }), o = new THREE.Mesh(new THREE.BoxGeometry(), m); m.defines = { [name]: 1 }; m.onBeforeCompile = () => { asked.push(name); }; o.position.z = z; o.visible = shown; o.updateMatrixWorld(); o.geometry.computeBoundingSphere(); scene.add(o); return o; };
  return { seen, renderer, scene, camera, look, frame, put, asked, untouched: () => renderer.renderBufferDirect === draw && !Object.hasOwn(renderer.info.programs!, 'push') };
}

void test('without the look, on a phone, and where the world has no pass, the page links and draws as ever', () => {
  for (const v of [view(''), view('?look=off'), view('?look=next', 'phone')]) { v.look.scan(v.scene); assert.equal(v.look.asksItself(), false); assert.equal(v.look.waiting, false); v.frame(); assert.ok(v.untouched()); assert.ok(v.seen.held > 0); v.look.dispose(); }
  const page = readFileSync(new URL('../../LiveWorld.tsx', import.meta.url), 'utf8'), off = new LookSwitch({ available: true, search: '', worldId: 'w' } as unknown as ConstructorParameters<typeof LookSwitch>[0]);
  assert.deepEqual([off.look, off.asksItself(), off.waiting], [null, false, false]); // the two places the page asks
  assert.match(page, /if\(!shotMode&&!eyes&&lookNext\.asksItself\(\)\)return;[^\n]*\n\s*await compileSceneAsync\(renderer,scene,camera,3000,/); assert.match(page, /!holdDraw&&!lookNext\.waiting&&initialGate\?\.snapshot\(\)\.stage==='first-frame'/);
});

void test('a program that never gets ready keeps the cover for so long and no longer: then the page waits as ever, and says so', (t) => {
  const { seen, look, frame, scene, untouched } = view(), told = t.mock.method(console, 'warn', () => {}); let now = 1000; t.mock.method(performance, 'now', () => now);
  look.scan(scene); assert.equal(look.asksItself(), true); frame(); const { held } = seen; now += 19_000; frame(); assert.equal(look.waiting, true); assert.equal(seen.held, held);
  now += 2000; frame(); assert.ok(untouched()); assert.equal(told.mock.calls.filter((c) => /first picture/.test(String(c.arguments[0]))).length, 1); frame(); assert.equal(look.waiting, false); assert.ok(seen.held > held); look.dispose();
});

void test('the first picture: its cover stays until it is whole and nothing was held up for it; the rest is asked for afterwards, the nearest first', async () => {
  const undo = registerLookPatch({ id: 'test-mark', order: 1, applies: () => true, patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', '// marked') });
  try {
    const { seen, renderer, scene, camera, look, frame, put, asked, untouched } = view(), far = put('FAR', 60), near = put('NEAR', 20), spare = put('SPARE', 8, false), front = put('FRONT', 0);
    look.scan(scene); assert.equal(look.asksItself(), true); assert.equal(look.waiting, true);
    frame(); const { linked, held } = seen; assert.ok(linked > 8, `${linked}: the scene's and the passes'`); assert.equal(look.waiting, true);
    frame(); assert.deepEqual([seen.linked, seen.held], [linked, held], 'the second frame asks for nothing new and waits for nothing'); assert.equal(look.waiting, true);
    seen.ready = true; for (let i = 0; look.waiting && i < 9; i++) frame(); assert.equal(look.waiting, false); assert.deepEqual([seen.linked, seen.held], [linked, held], 'none is linked twice'); assert.deepEqual(asked, ['FRONT']);

    seen.ready = false; const release = setTextureRenderer(renderer, scene, camera); arrivalMark('card-done'); await until(() => asked.length > 3); assert.deepEqual(asked, ['FRONT', 'NEAR', 'FAR', 'SPARE'], 'what stands behind the camera is asked for now'); const after = linked + 3; assert.equal(seen.linked, after);
    near.position.z = far.position.z = 0; frame(); frame(); assert.deepEqual([seen.linked, seen.held], [after, held], 'in view before its program is there: it isn\'t drawn yet, and nobody waits');
    // what somebody has seen never goes: it is waited for, whether its own material changes or it is given one that is still on its way
    seen.drawn = 0; frame(); const all = seen.drawn; front.material.defines = { OTHER: 1 }; front.material.needsUpdate = true; frame(); assert.deepEqual([seen.held, seen.drawn], [held + 1, all * 2]);
    front.material = far.material; frame(); assert.deepEqual([seen.held, seen.drawn], [held + 2, all * 3]);
    // nor does one that takes the place of something seen; and no pass is ever left out
    spare.position.z = 0; spare.visible = true; frame(); assert.equal(seen.held, held + 3); seen.drawn = 0; frame(); const whole = seen.drawn; assert.equal(whole, all + 2, 'all but the near one');
    (look as unknown as { passes: { ends: Map<string, THREE.ShaderMaterial> } }).passes.ends.forEach((m) => { m.defines = { NEW: 1 }; m.needsUpdate = true; }); seen.drawn = 0; frame(); assert.deepEqual([seen.held, seen.drawn], [held + 4, whole], 'the last pass is waited for, and drawn');
    seen.ready = true; seen.drawn = 0; assert.ok(!untouched()); frame(); assert.equal(seen.drawn, whole + 1, 'the near one stands there with the first frame after its program'); await pause(60); frame(); assert.ok(!untouched(), 'the look\'s own pictures may still lack some'); (look as unknown as { shownAt: number }).shownAt -= 20_000; await until(() => { frame(); return untouched(); }); assert.ok(untouched(), 'all there, and 20 s are over: three\'s own again'); const last = seen.held; frame(); assert.equal(seen.held, last); assert.equal(look.asksItself(), false, 'only once'); release(); look.dispose();
  } finally { undo(); }
});
