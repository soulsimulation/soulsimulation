import { test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { ceramicMaps } from './ceramic/maps.ts';
import { SkyLight } from './environment/sky-light.ts';
import { FirstPicture, linkRest, plainly, programThere, type Whole } from './first-picture.ts';
import { BesidePicture } from './beside-picture.ts';
import { GroundDetail } from './ground/detail.ts';
import { ScenePasses } from './scene-passes.ts';
import { pageTarget, WorldPost, sceneFinish } from '../WorldLook.ts';
import { resolveLook } from './record.ts';
import { LookNext } from './runtime.ts';
import { GroundLight, type GroundLightNow } from './ground-light.ts';
import { quiet } from './ground/stones.ts';
import { registerLookFrame } from './registry.ts';
import { arrivalMark } from '../../arrival-marks.ts';
import './index.ts';
import { compileSceneAsync } from '../../gen-mesh/texture-budget.ts';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, askedGone: 0 }, ready = new WeakSet<object>(), gone = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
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
/** Three things of three makes, one of them seen through and drawn from both sides, in a sun that casts shadows. */
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide }); pane.forceSinglePass = false;
  for (const m of [new THREE.MeshStandardMaterial(), new THREE.MeshLambertMaterial(), pane]) { const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.castShadow = o.receiveShadow = true; scene.add(o); }
  return { scene, camera };
}

const begin = (first: FirstPicture, renderer: THREE.WebGLRenderer) => first.attach(renderer) && first.start();
const frames = (first: FirstPicture, renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera) => () => { first.frame(); first.drawing(scene); renderer.render(scene, camera); first.drawing(null); return first.over(); };

void test('three itself holds the page for every program; behind the cover no draw does, all are asked for at once, and the cover waits for the first whole picture', () => {
  const own = canvas(), a = world(); own.renderer.render(a.scene, a.camera); assert.ok(own.seen.held >= 3); const { linked, drawn } = own.seen;
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), draw = renderer.renderBufferDirect, frame = frames(first, renderer, scene, camera);
  assert.equal(begin(first, renderer), true); assert.equal(first.waiting, true);
  assert.equal(frame(), false); assert.equal(seen.linked, linked, 'all at once'); assert.equal(frame(), false); assert.deepEqual([seen.held, seen.drawn, first.waiting], [0, 0, true], 'nobody waits');
  seen.ready = true; let n = 1; while (!frame() && n < 9) n++; assert.ok(n < 5, `${n}`); assert.equal(first.waiting, false); first.detach(); assert.equal(renderer.renderBufferDirect, draw); assert.ok(!Object.hasOwn(renderer.info.programs!, 'push'));
  seen.drawn = 0; renderer.render(scene, camera); assert.equal(seen.drawn, drawn, 'and all of it is drawn'); assert.equal(seen.linked, linked);
});

void test('another scene drawn meanwhile waits as ever; drawn through `whole` nobody waits, and it is made again until nothing was left out; a renderer that cannot tell is left alone', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), kept = world(), other = world(), first = new FirstPicture(), draw = () => renderer.render(kept.scene, kept.camera); begin(first, renderer);
  first.frame(); first.drawing(scene); renderer.render(other.scene, other.camera); assert.ok(seen.held >= 3, 'as ever'); const { held } = seen;
  for (const m of kept.scene.children as THREE.Mesh[]) if (m.isMesh) (m.material as THREE.Material).defines = { KEPT: '' };
  assert.equal(first.whole(draw), false); assert.equal(seen.held, held, 'nobody waits'); first.over(); seen.ready = true;
  let n = 1; for (; n < 9; n++) { first.frame(); if (first.whole(draw)) break; first.over(); } assert.ok(n < 5, `${n}`); assert.equal(seen.held, held);
  first.detach(); seen.ready = false; assert.equal(first.whole(draw), true, 'without it a draw is a draw');
  assert.equal(new FirstPicture().attach({ info: { programs: [] }, extensions: { has: () => false }, renderBufferDirect() {} } as unknown as THREE.WebGLRenderer), false);
});

void test('a picture the first one needs keeps the cover, one it does not need lets it go', () => {
  for (const needed of [true, false]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), late = new THREE.Scene(); late.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial())); seen.ready = true; renderer.render(scene, camera); begin(first, renderer);
    let gone = false; for (let i = 0; i < 9 && !gone; i++) { first.frame(); seen.ready = false; first.whole(() => renderer.render(late, camera), needed); seen.ready = true; first.drawing(scene); renderer.render(scene, camera); first.drawing(null); gone = first.over(); }
    assert.equal(gone, !needed);
  }
});

void test('the light of the sky: behind the cover it is waited for by the cover alone; where none is up it is there with the first frame, never a dark world', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  for (const cover of [true, false]) {
    now = cover ? 1000 : 30_000; const { seen, renderer } = canvas(), { scene, camera } = world(), sun = new THREE.DirectionalLight(); sun.position.set(1, 3, 2); scene.background = new THREE.Color(0x88aadd); let lit = 0;
    const gl = renderer.getContext() as unknown as Record<string, () => void>, count = gl.drawElements; Object.assign(gl, { drawElements: () => { count(); if (renderer.getRenderTarget()?.texture === scene.environment) lit++; } });
    const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: { environment: { on: true } } } }); look.scan(scene); sceneFinish.set(scene, (look as unknown as { passes: ScenePasses }).passes); assert.equal(look.asksItself(), cover);
    const frame = () => { look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); };
    frame(); if (cover) { assert.deepEqual([lit, seen.held, look.waiting], [0, 0, true]); seen.ready = true; for (let i = 0; i < 9 && !lit; i++) { look.collect(); now += 20; frame(); } assert.equal(seen.held, 0); }
    assert.ok(lit > 0, cover ? 'behind the cover' : 'at once'); assert.equal(look.waiting, cover); look.dispose();
  }
});

void test('a shadow whose program is not there holds nobody: the maps are asked for again until they are whole, and only then may the cover go', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), { shadowMap } = renderer, asked: boolean[] = []; let settled = false;
  shadowMap.enabled = true; shadowMap.autoUpdate = false; shadowMap.needsUpdate = true; begin(first, renderer);
  const frame = () => { now += 50; first.frame(); first.drawing(scene); renderer.render(scene, camera); first.drawing(null); return first.over((anew) => { asked.push(anew); shadowMap.needsUpdate = true; }, () => settled); };
  assert.equal(frame(), false); assert.equal(seen.held, 0, 'nobody waits'); assert.equal(asked.at(-1), true, 'those of still things too'); assert.equal(frame(), false); assert.equal(seen.held, 0);
  seen.ready = true; let last = now; while (!asked.length || asked.at(-1)) { last = now; assert.equal(frame(), false); assert.ok(now < 3000); }
  assert.equal(asked.at(-1), false, 'drawn whole, but the page may not have drawn those of still things yet'); while (asked.length < 40 && shadowMap.needsUpdate) { asked.length = 0; assert.equal(frame(), false); if (!asked.length) break; }
  assert.ok(now - last >= 200, `${now - last}`); assert.equal(first.waiting, true, 'the look has a map of its own under way'); settled = true; assert.equal(frame(), true); assert.equal(seen.held, 0);
});

void test('where nothing throws a shadow the cover does not wait for one', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(); seen.ready = true; let asked = 0; begin(first, renderer); let n = 1;
  for (; n < 9; n++) { first.frame(); first.drawing(scene); renderer.render(scene, camera); first.drawing(null); if (first.over(() => { asked++; })) break; } assert.ok(n < 5, `${n}`); assert.equal(asked, 0);
});

void test('copies of which there are none ask for no program, behind the cover or after it', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), none = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial(), 4), frame = frames(first, renderer, scene, camera);
  none.count = 0; none.frustumCulled = false; seen.ready = true; begin(first, renderer); let n = 0; while (!frame() && n < 9) n++; begin(first, renderer); scene.add(none); const { linked } = seen; seen.ready = false; assert.equal(frame(), true); assert.equal(seen.linked, linked);
  const { held } = seen; assert.equal(first.waiting, false); frame(); assert.deepEqual([seen.linked, seen.held], [linked, held], 'nor after it'); none.count = 1; frame(); assert.equal(seen.linked, linked + 1, 'the first one there does');
});

void test('the cover does not stay for ever: after fifteen seconds the page waits for what is missing, says so once, and the cover goes with that picture, never with a part of it', (t) => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), told = t.mock.method(console, 'warn', () => {}), frame = frames(first, renderer, scene, camera); let now = 1000; t.mock.method(performance, 'now', () => now);
  const own = canvas(), a = world(); own.renderer.render(a.scene, a.camera); const { drawn } = own.seen;
  begin(first, renderer); assert.equal(frame(), false); now += 14_900; assert.equal(frame(), false); now += 200; assert.equal(frame(), false, 'nothing of it was there'); assert.deepEqual([seen.held, seen.drawn, first.waiting], [0, 0, true]);
  assert.equal(frame(), true); assert.equal(first.waiting, false); assert.ok(seen.held >= 3, 'behind the cover'); assert.equal(seen.drawn, drawn, 'all of it'); assert.equal(told.mock.calls.length, 1);
  const { held } = seen; assert.equal(frame(), false); assert.deepEqual([seen.held, seen.drawn], [held, 2 * drawn], 'and no hold after it');
});

void test('a page that was in the background behind its cover: the cover goes with the whole picture, not with the few that a frame begins with', (t) => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), frame = frames(first, renderer, scene, camera); let now = 1000; t.mock.method(performance, 'now', () => now); t.mock.method(console, 'warn', () => {});
  for (let i = 0; i < 6; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  begin(first, renderer); assert.equal(frame(), false); now += 60_000; seen.ready = true; let before = 0, n = 0; for (; n < 9; n++) { before = seen.drawn; if (frame()) break; now += 16; }
  assert.ok(n < 9); const last = seen.drawn - before; before = seen.drawn; frame(); assert.equal(last, seen.drawn - before, 'as many as in every frame after it'); assert.equal(seen.held, 0);
});

void test('when the time is up the shadows are there as well before the cover goes, those of still things too, which the page draws again only after a while', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now); t.mock.method(console, 'warn', () => {});
  const { renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), { shadowMap } = renderer; shadowMap.enabled = true; shadowMap.autoUpdate = false; shadowMap.needsUpdate = true; begin(first, renderer);
  const frame = () => { first.frame(); first.drawing(scene); renderer.render(scene, camera); first.drawing(null); return first.over(() => { shadowMap.needsUpdate = true; }); };
  assert.equal(frame(), false); now += 15_100; assert.equal(frame(), false); const last = now; let n = 0; do { now += 50; n++; } while (!frame() && n < 20); assert.ok(n < 20); assert.ok(now - last >= 200 && now - last <= 400, `${now - last}`);
});

void test('nothing new is begun while the graphics process is still at the last', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>, frame = frames(first, renderer, scene, camera); let done = false;
  for (let i = 0; i < 6; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  begin(first, renderer); frame(); seen.ready = true; frame(); const some = seen.drawn; assert.ok(some > 0); seen.drawn = 0; frame(); assert.equal(seen.drawn, some, 'only what was begun before'); done = true; seen.drawn = 0; frame(); assert.ok(seen.drawn > some); first.stop();
});

void test('a page that is slow for itself does not begin with fewer programs in a frame, a driver that is slow does', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  const run = (page: number, driver: number) => {
    const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>, frame = frames(first, renderer, scene, camera), made = new WeakSet<object>(); let until = 0, fresh = 0, most = 0, n = 1;
    for (let i = 0; i < 40; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
    // the driver works on a program in its first draw, on nothing else
    Object.assign(gl, { useProgram: (p: object) => { if (p && !made.has(p)) { made.add(p); fresh++; } }, SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => { until = Math.max(until, now) + fresh * driver; return {}; }, getSyncParameter: () => now >= until ? 3 : 2 });
    seen.ready = true; begin(first, renderer); for (; n < 400 && !frame(); n++) { most = Math.max(most, fresh); fresh = 0; now += page; } first.detach(); return { n, most };
  };
  const slowPage = run(500, 1), slowDriver = run(20, 100); assert.ok(slowPage.n <= 8, `${slowPage.n} frames`);
  assert.ok(slowDriver.n > 40, `${slowDriver.n} frames`); assert.ok(slowDriver.most <= 10, `${slowDriver.most} at once`);
});

/** Eden's first picture on a first visit, as measured: the order of its first draws. s: a short program, for a shadow or a pass; L: one of a hundred
 *  thousand characters; l: one of those that the driver still has from another day. */
const EDEN = 'ssssssLLLLsLLLLLLLLLsssLLLLLsLLLLLsLLLLLLLsssssss', ALIKE = 'L'.repeat(60), SHORT_BETWEEN = 'L'.repeat(8) + 's'.repeat(12) + 'L'.repeat(30), QUICK_FIRST = 'l'.repeat(6) + 'L'.repeat(30);
/** A visit with a graphics process that has one line of work: `first` ms for the first draw with a long program, 5 with a short or quick one, `cost` ms for
 *  the scene in every frame. Two frames may wait in it, then the page is held. When the cover went and what was still to be done then, the
 *  longest piece of work, and what the page did. */
function visit(t: TestContext, first: number, cost: number, order: string, page: 'all at once' | 'rests' | 'never answers') {
  let now = 1000, line = now, cur: object | null = null, longest = 0, frames = 0, rests = 0, drawing = 0; const n = order.length, clock = t.mock.method(performance, 'now', () => now), made = new WeakSet<object>(), ends: number[] = [];
  const { seen, renderer } = canvas(), scene = new THREE.Scene(), { camera } = world(), picture = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>; seen.ready = true;
  const work = () => { seen.drawn++; line = Math.max(line, now) + cost / n; if (!cur || made.has(cur)) return; made.add(cur); if (order[drawing] === 'L') line += first; else line += 5; };
  Object.assign(gl, { useProgram: (p: object) => { cur = p; }, drawElements: work, SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({ at: line }), getSyncParameter: (f: { at: number }) => page !== 'never answers' && now >= f.at ? 3 : 2 });
  for (let i = 0; i < n; i++) { const m = order[i] !== 's' ? new THREE.MeshPhongMaterial() : new THREE.ShaderMaterial(), o = new THREE.Mesh(new THREE.BoxGeometry(), m); m.defines = { A: i }; o.renderOrder = i; o.onBeforeRender = () => { drawing = i; }; scene.add(o); }
  const draw = () => { while (ends.length >= 2) now = Math.max(now, ends.shift()!); const from = Math.max(line, now); renderer.render(scene, camera); now += 5; ends.push(line); longest = Math.max(longest, line - from); frames++; };
  if (page === 'all at once') { draw(); now = line; } else { begin(picture, renderer); for (let i = 0; picture.waiting && i < 9000; i++) { now += 16; picture.frame(); if (picture.rest()) { rests++; continue; } picture.drawing(scene); draw(); picture.over(); } }
  const after = [picture.waiting, picture.rest()]; picture.detach(); clock.mock.restore(); return { cover: now - 1000, left: Math.max(0, line - now), longest, frames, rests, after };
}
void test('behind the cover a weak card opens hardly later than with everything at once, no frame begins much more than a second of work, and when the cover goes nothing is left but that frame itself', (t) => {
  t.mock.method(console, 'warn', () => {});
  for (const [name, first, cost, later] of [['a good card', 80, 10, 300], ['a small laptop', 100, 120, 700], ['a weak card', 100, 400, 1600], ['none', 20, 700, 3000]] as const) for (const [kind, order] of Object.entries({ EDEN, ALIKE, SHORT_BETWEEN, QUICK_FIRST })) {
    const least = visit(t, first, cost, order, 'all at once').cover, { cover, left, longest, rests, after } = visit(t, first, cost, order, 'rests'), what = `${name}, ${kind}`;
    assert.ok(cover <= least + later, `${what}: ${cover} ms, ${least} at once`); assert.ok(left <= cost + 10, `${what}: ${left} ms still to do when the cover goes`);
    assert.ok(longest <= 1500 + cost, `${what}: ${longest} ms in one piece`); assert.ok(rests > 0, what); assert.deepEqual(after, [false, false], 'and then every frame is drawn');
  }
});

void test('a graphics process that never says it is through: the frames are drawn all the same after three seconds, and the cover goes when the time is up', (t) => {
  const told = t.mock.method(console, 'warn', () => {}), { cover, frames, rests, after } = visit(t, 1, 1, 'L'.repeat(90), 'never answers');
  assert.ok(cover <= 19_000, `${cover} ms`); assert.ok(frames >= 5 && rests > 9 * frames, `${frames} drawn, ${rests} not`); assert.deepEqual(after, [false, false]); assert.equal(told.mock.calls.length, 1);
});

void test('what is drawn once and kept is drawn again until nothing was left out of it, and only then is it said to be there', () => {
  const things: [string, (r: THREE.WebGLRenderer) => (whole: Whole) => boolean][] = [
    ['the light of the sky', (r) => { const s = new SkyLight(r); return (whole) => s.shape(whole); }],
    ['the grain of the ground', (r) => { const d = new GroundDetail(16, 1); return (whole) => d.draw(r, whole); }],
    ['the marks in the clay', (r) => { const m = ceramicMaps(r, 16); return (whole) => m.draw(whole); }],
  ];
  for (const [name, make] of things) {
    const own = canvas(), plain = make(own.renderer); own.seen.drawn = 0; assert.equal(plain(plainly), true); const all = own.seen.drawn; assert.ok(all > 0, name);
    const { seen, renderer } = canvas(), draw = make(renderer), first = new FirstPicture(); begin(first, renderer); let last: boolean[] = [], drawn = 0;
    const whole: Whole = (what, needed) => { const was = seen.drawn, ok = first.whole(what, needed); if (ok) { drawn += seen.drawn - was; } last.push(ok); return ok; };
    for (let i = 0; i < 3; i++) { first.frame(); assert.equal(draw(whole), false, name); first.over(); } assert.equal(drawn, 0, `${name}: nothing of it counts`);
    seen.ready = true; let n = 0, done = false; for (; n < 20 && !done; n++) { last = []; first.frame(); done = draw(whole); first.over(); } assert.ok(done && last.every(Boolean), name);
    assert.equal(drawn, all, `${name}: made in one piece, as without all this`); assert.equal(seen.held, 0, `${name}: nobody waited`);
    seen.drawn = 0; assert.equal(draw(whole), true); assert.equal(seen.drawn, 0, `${name}: once`); first.detach();
  }
});

void test('the screen passes over the picture are left out as well, and once the picture is whole it is as without all this', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), passes = new ScenePasses(first, scene), post = new WorldPost();
  passes.choose(resolveLook('full', {}), 'full'); sceneFinish.set(scene, passes); begin(first, renderer); post.render(renderer, scene, camera); assert.equal(post.failed, false); assert.equal(seen.held, 0); assert.equal(first.over(), false); first.stop(); sceneFinish.delete(scene);
});

void test('the rest is linked after the cover, once for each way a material is drawn, and nobody waits; what is there is not linked again', async () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); seen.ready = true; renderer.render(scene, camera); const { linked, held } = seen, one = new THREE.MeshPhongMaterial(), hidden = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial()), dressed = new Set<THREE.Material>();
  hidden.visible = false; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), one), new THREE.InstancedMesh(new THREE.BoxGeometry(), one, 2), hidden);
  await linkRest(renderer, scene, camera, (m) => dressed.add(m), () => true); assert.equal(seen.linked, linked + 3); assert.equal(seen.held, held); assert.ok(dressed.has(one) && dressed.has(hidden.material));
  hidden.visible = true; renderer.render(scene, camera); assert.equal(seen.linked, linked + 3, 'and these are the ones the draws use');
  scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial())); await linkRest(renderer, scene, camera, () => {}, () => false); assert.equal(seen.linked, linked + 3, 'the look went off');
});

void test('a small pass with a program drawn with before goes through while the driver is at something new of others; a large picture waits, and so does a new program', () => {
  const { seen, renderer } = canvas(), { camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>, into = pageTarget(renderer, 8, 8, false); let done = true;
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 }); seen.ready = true; first.attach(renderer);
  const of = (m: THREE.Material) => { const s = new THREE.Scene(); s.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); return () => { renderer.setRenderTarget(into); renderer.render(s, camera); renderer.setRenderTarget(null); }; };
  const known = of(new THREE.MeshPhongMaterial()), fresh = of(new THREE.MeshToonMaterial()), other = of(new THREE.MeshLambertMaterial()), frame = (draw: () => void, small: boolean) => { first.frame(); const whole = first.whole(draw, false, small); first.over(); return whole; };
  for (let i = 0; i < 9 && !frame(known, true); i++); assert.ok(frame(known, true)); done = false; let n = 0; while (!frame(other, true) && n < 9) n++; assert.ok(n < 9, 'something new of others is begun');
  assert.equal(frame(known, true), true, 'known, small'); assert.equal(frame(known, false), false, 'known, large'); assert.equal(frame(fresh, true), false, 'new'); done = true; n = 0; while (!frame(fresh, true) && n < 9) n++; assert.ok(n < 9); assert.equal(seen.held, 0); first.detach();
});

void test('after the cover a frame begins with four short programs or with one of three\'s own, also when the driver is behind', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now); // a third of a second a turn, as in Little Martians
  for (const short of [true, false]) {
    const { seen, renderer } = canvas(), { camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>, into = pageTarget(renderer, 8, 8, false), many = new THREE.Scene(); let asked = 0;
    // the driver is through with what it was given last only when the page has asked twice: always a frame behind
    Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => { asked = 0; return {}; }, getSyncParameter: () => ++asked > 1 ? 3 : 2 }); seen.ready = true; first.attach(renderer);
    for (let i = 0; i < 8; i++) { const m = short ? new THREE.ShaderMaterial() : new THREE.MeshPhongMaterial(); m.defines = { A: i }; many.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
    Object.assign(first, { most: 1 }); // as it is when the cover has gone
    let most = 0, before = 0, n = 0, whole = false; for (; !whole && n < 60; n++) { now += 175; seen.drawn = 0; first.frame(); whole = first.whole(() => { renderer.setRenderTarget(into); renderer.render(many, camera); renderer.setRenderTarget(null); }); first.over(); if (seen.drawn) { most = Math.max(most, seen.drawn - before); before = seen.drawn; } }
    assert.ok(whole); assert.equal(most, short ? 4 : 1); assert.equal(seen.held, 0); first.detach();
  }
});

void test('while the look still makes something for the picture the rest gives way, but not what it lays on the ground, and not for ever', async (t) => {
  const { seen, renderer } = canvas(), { scene, camera } = world(); seen.ready = true; renderer.render(scene, camera); const { linked } = seen, order: string[] = [], put = (name: string, m: THREE.Material, z: number, laid = false) => { m.name = name; const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.position.z = z; o.userData.lookLater = laid; scene.add(o); scene.updateMatrixWorld(true); };
  put('near', new THREE.MeshPhongMaterial(), 4); put('stones', new THREE.MeshToonMaterial(), -50, true);
  let now = 0, making = true; t.mock.method(performance, 'now', () => now); const pause = (ms: number) => new Promise((r) => { setTimeout(r, ms); }), rest = () => linkRest(renderer, scene, camera, (m) => { if (['near', 'stones', 'other'].includes(m.name)) order.push(m.name); }, () => true, () => making);
  const all = rest(); await pause(60); assert.deepEqual([order, seen.linked - linked], [['stones'], 1], 'the rest waits'); making = false; await all; assert.deepEqual([order, seen.linked - linked], [['stones', 'near'], 2]);
  making = true; put('other', new THREE.MeshMatcapMaterial(), 4); const more = rest(); await pause(60); assert.equal(seen.linked - linked, 2); now = 4001; await more; assert.equal(seen.linked - linked, 3, 'four seconds at most');
});

void test('it is said when something that is kept, or laid on the ground later, is still without its program or its turn', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), own = new THREE.Scene(), stones = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial()), into = pageTarget(renderer, 8, 8, false); own.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial())); seen.ready = true; renderer.render(scene, camera); first.attach(renderer);
  const frame = (keep: boolean) => { first.frame(); if (keep) first.whole(() => { renderer.setRenderTarget(into); renderer.render(own, camera); renderer.setRenderTarget(null); }); renderer.render(scene, camera); first.over(); return first.unfinished; }, settles = (keep: boolean) => { let n = 0; while (frame(keep) && n < 9) n++; return n < 9; };
  assert.equal(frame(false), false, 'nothing of the kind'); seen.ready = false; assert.equal(frame(true), true, 'no program yet'); seen.ready = true; assert.ok(settles(true)); assert.equal(frame(true), false);
  seen.ready = false; stones.userData.lookLater = true; scene.add(stones); assert.equal(frame(false), true, 'the stones'); seen.ready = true; assert.ok(settles(false)); assert.equal(frame(false), false); first.detach();
});

void test('grass that comes into range after the cover has its program already: nobody waits; before its turn came it is waited for, as ever', async () => {
  for (const early of [false, true]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), frame = frames(first, renderer, scene, camera), grass = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshLambertMaterial({ name: 'grass' }), 4); grass.count = 0; grass.frustumCulled = false; scene.add(grass);
    seen.ready = true; begin(first, renderer); let n = 0; while (!frame() && n < 9) n++; const { linked, held } = seen;
    if (!early) { await linkRest(renderer, scene, camera, () => {}, () => true); assert.equal(seen.linked, linked + 1, 'linked though there is none of it yet'); }
    seen.ready = false; grass.count = 3; frame(); assert.deepEqual([seen.linked - linked, seen.held - held], [1, early ? 1 : 0]);
  }
});

void test('a program thrown away while it is being made is asked about no more, whoever waits for it', async () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), late = new THREE.MeshPhongMaterial(); scene.add(new THREE.Mesh(new THREE.BoxGeometry(), late));
  const ask = async (wait: Promise<unknown>) => { await new Promise((r) => { setTimeout(r, 40); }); late.dispose(); await new Promise((r) => { setTimeout(r, 60); }); seen.ready = true; await wait; const { askedGone } = seen; seen.askedGone = 0; seen.ready = false; return askedGone; };
  assert.equal(await ask(compileSceneAsync(renderer, scene, camera)), 0, 'the page\'s own wait'); assert.equal(await ask(linkRest(renderer, scene, camera, () => {}, () => true)), 0, 'the rest after the cover');
});

void test('a full-screen material is asked for beside the page, for the very target it will draw into', () => {
  const { seen, renderer } = canvas(), material = new THREE.ShaderMaterial({ depthTest: false, depthWrite: false, toneMapped: false }), to = new THREE.WebGLRenderTarget(4, 4), quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(9, 3)), material), flat = new THREE.Scene(); quad.frustumCulled = false; flat.add(quad);
  assert.equal(programThere(renderer, material, to), false); assert.equal(programThere(renderer, material, to), false); assert.deepEqual([seen.linked, seen.held, renderer.getRenderTarget()], [1, 0, null]);
  seen.ready = true; assert.equal(programThere(renderer, material, to), true); renderer.setRenderTarget(to); renderer.render(flat, new THREE.Camera()); assert.deepEqual([seen.linked, seen.held], [1, 0]);
});

void test('drawn roughly, what has no program is neither asked for nor missed, what is still being made neither; what the driver has only to finish is', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), to = new THREE.WebGLRenderTarget(8, 8, { type: THREE.HalfFloatType }), into = () => { renderer.setRenderTarget(to); renderer.render(scene, camera); renderer.setRenderTarget(null); };
  for (let i = 0; i < 6; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  seen.ready = true; into(); const { linked } = seen, new1 = new THREE.MeshPhongMaterial(), new2 = new THREE.MeshToonMaterial(); first.attach(renderer);
  for (const m of [new1, new2, new2]) scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); const before = seen.drawn;
  first.frame(); let whole = first.roughly(into); first.over(); assert.equal(seen.linked, linked, 'nothing new is asked for'); let n = 0; while (!whole && n < 9) { n++; first.frame(); whole = first.roughly(into); first.over(); } assert.ok(whole && n > 0 && n < 9, `${n}: a few at a time`); assert.ok(seen.drawn > before); assert.equal(seen.held, 0);
  seen.ready = false; first.frame(); assert.equal(first.whole(into), false, 'the whole of it asks'); first.over(); assert.ok(seen.linked > linked); first.frame(); assert.equal(first.roughly(into), true, 'three things of two programs that are being made'); first.over(); assert.equal(seen.held, 0);
  seen.ready = true; for (n = 0, whole = false; !whole && n < 9; n++) { first.frame(); whole = first.whole(into); first.over(); } assert.ok(whole); first.detach();
});

void test('the map from above is drawn into the page\'s own kind of target, for which the driver has finished the programs already', () => {
  const took: number[] = [];
  for (const own of [false, true]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), page = own ? pageTarget(renderer, 64, 64, false) : new THREE.WebGLRenderTarget(64, 64, { type: THREE.HalfFloatType }), hemi = new THREE.HemisphereLight(); scene.add(hemi);
    for (let i = 0; i < 12; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.position.set(i % 4, 0, i >> 2); scene.add(o); } scene.updateMatrixWorld(true);
    seen.ready = true; begin(first, renderer); let n = 0; do { first.frame(); first.drawing(scene); renderer.setRenderTarget(page); renderer.render(scene, camera); renderer.setRenderTarget(null); first.drawing(null); } while (!first.over() && ++n < 40); assert.ok(n < 40);
    const light = new GroundLight(), now = { renderer, scene, eye: new THREE.Vector3(), target: new THREE.Vector3(1, 0, 0), light: { sun: scene.children[0], baked: null, hemi }, dt: 0.1, seconds: 0, shot: false, tuning: { strength: 1, lamps: 1, walls: 1, across: 128, cut: 2.4, roof: 6, high: 60 }, lamps: null, shell: null, groundHeight: () => -1, whole: first.whole } as unknown as GroundLightNow;
    assert.equal(light.there(renderer), true); Object.assign(first, { most: 1 }); for (n = 0; ; n++) { first.frame(); const done = light.tried(renderer, first.whole); first.over(); if (done) break; assert.ok(n < 30); } assert.ok(n >= 1, `${n}: its own passes a few at a time`);
    for (n = 0; !light.drawings && n < 200; n++) { first.frame(); light.frame(now); first.over(); } assert.equal(light.drawings, 1); assert.equal(seen.held, 0); took.push(n); light.dispose(); first.detach();
  }
  assert.ok(took[1] < took[0], `${took}: from a page drawn into another kind it takes longer`);
});

void test('the first map from above, drawn in the rough, has every roof the full one has', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), hemi = new THREE.HemisphereLight(), sun = scene.children[0]; scene.add(hemi);
  for (let i = 0; i < 6; i++) { const o = i % 2 ? new THREE.InstancedMesh(new THREE.BoxGeometry(6, 0.2, 6), new THREE.MeshPhongMaterial(), 1) : new THREE.Mesh(new THREE.BoxGeometry(6, 0.2, 6), new THREE.MeshPhongMaterial()); o.position.set(i * 8 - 20, 4, i % 3 * 8 - 8); scene.add(o); } scene.updateMatrixWorld(true);
  seen.ready = true; const page = pageTarget(renderer, 64, 64, false); renderer.setRenderTarget(page); renderer.render(scene, camera); renderer.setRenderTarget(null); first.attach(renderer);
  const roofs = new Map<string, number>(), { render } = renderer; renderer.render = (s, c) => { const before = seen.drawn; render.call(renderer, s, c); if ((s as THREE.Scene).overrideMaterial) roofs.set(renderer.getRenderTarget()!.viewport.toArray().join(), seen.drawn - before); };
  const light = new GroundLight(), now = { renderer, scene, eye: new THREE.Vector3(), target: new THREE.Vector3(1, 0, 0), light: { sun, baked: null, hemi }, dt: 0.1, seconds: 0, shot: false, tuning: { strength: 1, lamps: 1, walls: 1, across: 128, cut: 2.4, roof: 6, high: 60 }, lamps: null, shell: null, groundHeight: () => 0, whole: first.whole, roughly: first.roughly as Whole | null } as unknown as GroundLightNow;
  const drawn = (drawings: number) => { roofs.clear(); for (let n = 0; light.drawings < drawings; n++) { assert.ok(n < 200); first.frame(); light.frame(now); first.over(); } return [...roofs.values()].reduce((a, b) => a + b, 0); };
  const rough = drawn(1); light.renew(); now.roughly = null; const full = drawn(2); assert.ok(full >= 6, `all six in full: ${full}`); assert.equal(rough, full, 'as many in the rough'); assert.equal(seen.held, 0); light.dispose(); first.detach();
});

void test('what the look lays on the ground after the cover appears when its program is there, and never goes again', () => {
  for (const laid of [false, true]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), frame = frames(first, renderer, scene, camera), wear = new THREE.MeshPhongMaterial(), drift = new THREE.Mesh(new THREE.BoxGeometry(), wear), other = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial()); if (laid) quiet(drift, 'drift');
    seen.ready = true; begin(first, renderer); let n = 0; while (!frame() && n < 9) n++; const { linked, held } = seen; seen.drawn = 0; frame(); const all = seen.drawn;
    seen.ready = false; scene.add(drift); for (let i = 0; i < 3; i++) { seen.drawn = 0; frame(); if (laid) assert.equal(seen.drawn, all, 'the rest of the picture is there'); } assert.deepEqual([seen.linked - linked, seen.held - held], [1, laid ? 0 : 1], 'a thing of the world is waited for');
    seen.ready = true; for (let i = 0; i < 3; i++) { seen.drawn = 0; frame(); } assert.equal(seen.drawn, all + 1, 'there');
    seen.ready = false; wear.defines = { A: 1 }; wear.needsUpdate = true; seen.drawn = 0; frame(); assert.equal(seen.drawn, all + 1, 'a new program for it later: waited for, it does not blink');
    const was = seen.held; scene.add(other); frame(); assert.equal(seen.held, was + 1, 'a thing of the world is waited for, as ever'); first.detach();
  }
});

/** A visit whose cover stays for what is out of the first picture. `later`: programs that are used for the first time once the cover is gone and the eye turns round. */
function besideVisit(t: TestContext, { stay = true, driver = 0 } = {}) {
  let now = 1000, fresh = 0, cur: object | null = null, line = 0; const clock = t.mock.method(performance, 'now', () => now), made = new Map<object, Set<string>>();
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), beside = new BesidePicture(renderer, scene), gl = renderer.getContext() as unknown as Record<string, unknown>; first.beside = beside;
  // what the driver has to finish: a program in its first draw, for each kind of target
  const work = () => { seen.drawn++; if (!cur) return; const kind = String(renderer.getRenderTarget()?.texture.type), of = made.get(cur) ?? new Set(); made.set(cur, of); if (!of.has(kind)) { of.add(kind); fresh++; line = Math.max(line, now) + driver; } };
  Object.assign(gl, { useProgram: (p: object) => { cur = p; }, drawElements: work, drawElementsInstanced: work, SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({ at: line }), getSyncParameter: (f: { at: number }) => now >= f.at ? 3 : 2 });
  renderer.shadowMap.enabled = true; const put = (o: THREE.Mesh, z = 12) => { o.position.z = z; o.castShadow = true; scene.add(o); return o; }, box = () => new THREE.BoxGeometry(), pane = new THREE.MeshPhysicalMaterial({ transparent: true, side: THREE.DoubleSide }); pane.forceSinglePass = false;
  const bones = new THREE.SkinnedMesh(box(), new THREE.MeshPhongMaterial()); for (const [k, n] of [['skinIndex', 4], ['skinWeight', 4]] as const) bones.geometry.setAttribute(k, new THREE.Float32BufferAttribute(24 * n, n)); const bone = new THREE.Bone(); bones.add(bone); bones.bind(new THREE.Skeleton([bone]));
  const behind = [put(new THREE.Mesh(box(), new THREE.MeshPhongMaterial())), put(new THREE.InstancedMesh(box(), new THREE.MeshToonMaterial(), 3)), put(new THREE.Mesh(box(), pane), 20), put(bones)], hidden = put(new THREE.Mesh(box(), new THREE.MeshMatcapMaterial())); hidden.visible = false;
  let begun = false; const more = () => { const starts = !begun; begun = true; return stay && (starts || beside.left); }, whole: number[] = [], flags = () => behind.every((o) => o.frustumCulled);
  const frame = () => {
    now += 16; first.frame(); if (first.rest()) return false; const was = seen.drawn; first.drawing(scene); if (first.resting) beside.begin(camera); try { renderer.render(scene, camera); } finally { beside.end(); first.drawing(null); }
    assert.ok(flags(), 'as before after every frame'); whole.push(seen.drawn - was); return first.over(() => {}, () => true, more);
  };
  seen.ready = true; begin(first, renderer);
  let n = 0; while (!frame() && n < 3000) n++; const cover = now - 1000; fresh = 0; const { linked, held } = seen; line = 0; const still = (() => { seen.drawn = 0; frame(); return seen.drawn; })();
  camera.position.z = 5; camera.rotation.y = Math.PI; camera.updateMatrixWorld(); seen.drawn = 0; frame(); const out = { cover, fresh, linked: seen.linked - linked, held: seen.held - held, turned: seen.drawn, still, frames: n, hidden: made.size }; first.detach(); clock.mock.restore(); return out;
}
void test('what is out of the first picture is drawn once behind the cover, in the form it is always drawn in: when the eye turns round nothing is new to the driver', (t) => {
  const without = besideVisit(t, { stay: false }), withIt = besideVisit(t);
  assert.ok(without.fresh >= 4, `${without.fresh}: one plain, one of copies, one with bones, one seen through from both sides`); assert.ok(without.linked >= 4);
  assert.deepEqual([withIt.fresh, withIt.linked, withIt.held], [0, 0, 0]); assert.equal(withIt.turned, without.turned, 'all of it is drawn'); assert.equal(withIt.still, without.still, 'and the picture itself with no more and no less');
  assert.ok(withIt.cover - without.cover < 1000, `${withIt.cover} against ${without.cover} ms`);
});
void test('a slow driver: the cover stays two and a half seconds longer at most, and then the page opens whatever is still missing', (t) => {
  const told = t.mock.method(console, 'warn', () => {}), quick = besideVisit(t, { stay: false, driver: 3000 }), slow = besideVisit(t, { driver: 3000 });
  assert.ok(slow.cover > quick.cover, 'it did stay'); assert.ok(slow.cover <= quick.cover + 2500 + 3100, `${slow.cover} against ${quick.cover} ms: one piece of work that was begun is waited for`); assert.equal(slow.held, 0); assert.equal(told.mock.calls.length, 0, 'nothing is wrong');
});
void test('what will be seen coming keeps the cover a little; the light begins behind it; without a look nothing of this is there', (t) => {
  let now = 1000, coming = true; t.mock.method(performance, 'now', () => now); const early: boolean[] = [], { seen, renderer } = canvas(), { scene, camera } = world(), sun = new THREE.DirectionalLight(); seen.ready = true;
  registerLookFrame({ id: 'comes' as never, order: 0, frame: ({ early: e }) => { early.push(e); }, coming: () => coming });
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: {} } }), first = (look as unknown as { first: FirstPicture }).first; look.scan(scene); sceneFinish.set(scene, (look as unknown as { passes: ScenePasses }).passes); assert.equal(look.asksItself(), true); first.worked = 1500;
  const frame = () => { now += 16; look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); if (look.rest()) return; first.drawing(scene); renderer.render(scene, camera); first.drawing(null); look.collect(); };
  let n = 0; while (!look.resting && n < 99) { frame(); n++; } assert.ok(n < 99); assert.equal(early.at(-1), true, 'behind the cover, before the picture is whole'); const from = now; while (now - from < 1500) frame(); assert.equal(look.waiting, true); assert.equal(early.at(-1), false);
  coming = false; const since = now; while (look.waiting && now - since < 4000) frame(); assert.ok(now - since >= 200 && now - since < 500, `${now - since} ms after the last of it`); assert.equal(look.resting, false); frame(); assert.equal(early.at(-1), false, 'and the light goes on');
  coming = true; assert.equal(look.asksItself(), true); first.worked = 1500; const again = now; while (look.waiting && now - again < 20_000) frame(); assert.ok(now - again >= 2500 && now - again < 3100, `${now - again} ms: not for ever`);
  assert.equal(look.asksItself(), true); const known = now; let rested = false; while (look.waiting && now - known < 20_000) { frame(); rested ||= look.resting; } assert.equal(rested, false, 'the driver knew all of it: the page opens as it always did'); assert.ok(now - known < 400, `${now - known} ms`); look.dispose();
});

/** Things behind the eye, each in a make of its own, that throw their shadows; every draw into the map takes the page 4 ms. */
function shadows(t: TestContext, { gap = false } = {}) {
  let now = 1000; t.mock.method(performance, 'now', () => now); const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), beside = new BesidePicture(renderer, scene), gl = renderer.getContext() as unknown as Record<string, unknown>; seen.ready = true; renderer.shadowMap.enabled = true; first.beside = beside;
  const behind = Array.from({ length: 12 }, (_, i) => { const m = new THREE.MeshPhongMaterial(); m.defines = { K: i }; const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.position.z = 7 + i / 10; o.castShadow = true; scene.add(o); return o; });
  const { shadow } = scene.children.find((o) => (o as THREE.DirectionalLight).isDirectionalLight) as THREE.DirectionalLight; Object.assign(shadow.camera, { left: -30, right: 30, top: 30, bottom: -30, near: -50, far: 50 }); shadow.camera.updateProjectionMatrix();
  let shade = false, cast = 0; const drawn = new Set<THREE.Object3D>(), draw = gl.drawElements as () => void; gl.drawElements = () => { if (shade) { cast++; now += 4; } draw(); }; begin(first, renderer); const patient = renderer.renderBufferDirect;
  renderer.renderBufferDirect = (c, s, g, m, o, ...r) => { shade = !s; const was = seen.drawn; try { return patient.call(renderer, c, s, g, m, o, ...r); } finally { if (s && seen.drawn > was) drawn.add(o); shade = false; } };
  if (gap) behind[3].material = [behind[3].material, undefined] as never;
  const frame = (late = false) => { now += 16; cast = 0; drawn.clear(); let again: boolean | null = null; first.frame(); const resting = first.resting; first.drawing(scene); if (resting || late) beside.begin(camera, late); try { renderer.render(scene, camera); } finally { beside.end(); first.drawing(null); } const over = first.over((anew) => { again = anew; }, () => true, () => resting ? beside.left : true); return { over, resting, cast, again: again as boolean | null, along: behind.filter((o) => drawn.has(o)).length }; };
  return { first, beside, behind, frame, scene, seen, time: () => now };
}
void test('a thing drawn along throws its shadow all the same: no map is drawn without one of them unless it is drawn again; and the shadows do not take the things their turn', (t) => {
  const { frame, time, scene, seen, behind } = shadows(t), from = time(); let at: ReturnType<typeof frame>, rests = 0, along = 0, late = 0;
  do {
    at = frame(); if (!at.resting) continue; along += at.along;
    // one more comes, still behind the cover, and the driver needs a while for its shadow, which is of another kind
    if (++rests === 1) { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial({ alphaTest: 0.5, map: new THREE.Texture() })); o.position.z = 9; o.castShadow = true; scene.add(o); behind.push(o); seen.ready = false; continue; }
    if (rests === 5) seen.ready = true; if (at.cast < 16) late++; assert.ok(at.cast === 16 || at.again, `${at.cast} of 16 in the map, asked for again: ${at.again}`);
  } while (!at.over && time() - from < 20_000);
  assert.ok(late > 0, 'its shadow did come late'); assert.ok(at.over); assert.equal(along, 13, 'all had their turn, the late one too'); assert.ok(time() - from < 2400, `${time() - from} ms: it did not take the limit to end it`);
});
void test('what is left when the cover goes is drawn along afterwards, one new program in a frame, and the shadows are left alone', (t) => {
  const { first, beside, frame } = shadows(t); let at: ReturnType<typeof frame>; let before = 0; do { at = frame(); before += at.along; } while (!at.over && !at.resting); assert.ok(before > 0 && before < 12, `${before}`); first.stop(); beside.left = true; first.goesOn = true;
  let along = 0, n = 0; for (; beside.left && n < 400; n++) { const f = frame(true); assert.ok(f.along <= 1, `${f.along} in one frame`); along += f.along; } assert.equal(along + before, 12, `${n} frames`); assert.ok(n < 400); first.goesOn = false;
});
void test('something that cannot be looked at, or not be drawn, costs neither the look nor the frame', (t) => {
  const told = t.mock.method(console, 'warn', () => {}), broken = shadows(t, { gap: true }); let at: ReturnType<typeof broken.frame>, n = 0; broken.behind[5].onBeforeRender = () => {}; (broken.behind[6].material as THREE.Material).onBeforeCompile = () => { throw new Error('no'); };
  do at = broken.frame(); while (!at.over && ++n < 200); assert.ok(at.over && n < 200, 'the page opens'); assert.ok(broken.behind.every((o) => o.frustumCulled)); assert.ok(told.mock.calls.length <= 3);
});

// last: it ends the arrival of this file's page
void test('what waits for the end of the arrival begins a few frames after the cover, before the rest is linked', async () => {
  const told: boolean[] = []; registerLookFrame({ id: 'probe' as never, order: 0, frame: ({ early }) => { told.push(early); } });
  const { seen, renderer } = canvas(), { scene, camera } = world(), sun = new THREE.DirectionalLight(); seen.ready = true;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: {} } }), at = look as unknown as { behind: boolean; camera: THREE.Camera; linkRest(): void }; at.behind = true; at.camera = camera; at.linkRest();
  const frame = () => { look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); return told.at(-1); };
  for (let i = 0; i < 6; i++) assert.equal(frame(), true, 'the cover is up'); arrivalMark('card-done'); seen.ready = false; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshMatcapMaterial())); const asked = seen.linked, pause = () => new Promise((r) => { setTimeout(r, 40); }); await pause();
  for (let i = 0; i < 3; i++) { assert.equal(seen.linked, asked, 'nothing is asked for in front of it'); assert.equal(frame(), true, 'the first frames are for what comes into view'); await pause(); } assert.equal(frame(), false); assert.ok(seen.linked > asked, 'then the rest'); assert.equal(at.behind, true, 'the rest is still being linked'); look.dispose();
});

void test('the page asks the look whether a frame is to be drawn: not while the card is at something new behind the cover, always without a cover', (t) => {
  let now = 1000, done = false; t.mock.method(performance, 'now', () => now); const { seen, renderer } = canvas(), { scene, camera } = world(), sun = new THREE.DirectionalLight(), gl = renderer.getContext() as unknown as Record<string, unknown>; seen.ready = true;
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: {} } }), first = (look as unknown as { first: FirstPicture }).first;
  const frame = () => { now += 16; look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); if (look.rest()) return false; first.drawing(scene); renderer.render(scene, camera); look.collect(); return true; };
  for (let i = 0; i < 12; i++) { const m = new THREE.MeshPhongMaterial(); m.defines = { A: i }; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), m)); }
  assert.ok(first.start()); assert.equal(frame(), true, 'the first one asks'); let n = 0; while (frame() && n < 9) n++; assert.ok(n < 9, 'something new was begun'); const { drawn } = seen;
  for (let i = 0; i < 5; i++) assert.equal(frame(), false); assert.equal(seen.drawn, drawn); assert.equal(look.waiting, true, 'the cover stays'); done = true; assert.equal(frame(), true);
  done = false; first.stop(); for (let i = 0; i < 5; i++) assert.equal(frame(), true, 'without a cover every frame is seen'); look.dispose();
});

void test('what was refused in a frame that was not drawn does not hold the cover in the next one', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), first = new FirstPicture(), gl = renderer.getContext() as unknown as Record<string, unknown>; let done = true; seen.ready = true;
  Object.assign(gl, { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  const draw = () => { first.drawing(scene); renderer.render(scene, camera); return first.over(); }; begin(first, renderer); first.frame(); assert.equal(draw(), false, 'all of it is begun, and the card still has to do it'); done = false;
  for (let i = 0; i < 3; i++) { first.frame(); assert.equal(first.whole(() => {}, true), false, 'a picture the first one needs'); assert.equal(first.rest(), true); }
  done = true; first.frame(); assert.equal(first.whole(() => {}, true), true); assert.equal(first.rest(), false); assert.equal(draw(), true, 'all of it is there'); first.detach();
});
