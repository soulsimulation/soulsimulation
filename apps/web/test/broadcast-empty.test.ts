import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { scenesPiece } from '../src/camera/scenes-load.ts';
import { SHUT, SHUT_ONCE, SLOW_LOOK, SLOW_SCENE, WorldBroadcast, spanInFrame } from '../src/camera/WorldBroadcast.ts';
import { WorldRenderedVisibility } from '../src/camera/WorldRenderedVisibility.ts';
import { COVER_AREA, COVER_GRID, EMPTY, EMPTY_GRID, acrossShare, coverShare, emptyWhy, BadPictures, EmptyWatch, FramePace, PACE, bodyPoints } from '../src/camera/broadcast-empty.ts';
import { MIN_CUT } from '../src/camera/WorldDirector.ts';
import type { Entity } from '../src/things/catalog/types.ts';
import type { SampledEntity } from '../src/replay/take/replay.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';

// #7924: Broadcast never holds a shot with nothing to see: a Soul behind a wall, a stair filling the frame near the lens.
// The stand-in planner (broadcast-stage-fake.ts) films a Soul at the origin from (6, 2, 6), looking at (0, 1, 0).
const scene = { bounds: [-22, -22, 22, 22] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
const frame: Record<string, SampledEntity> = { a: { p: [0, 0, 0], yaw: Math.PI / 4, pitch: 0, roll: 0, activity: 'presenting', state: {} } };
const records = { a: { kind: 'human' } } as Record<string, Entity>;
const eden = () => ({ soulEntity: () => null, eden: true, daylight: .8 });
const material = new THREE.MeshBasicMaterial();
const EYE = new THREE.Vector3(6, 2, 6), LOOK = new THREE.Vector3(0, 1, 0);

/** A box `w` wide, `h` tall and `d` deep, its near face `at` metres from the eye along the line to the look point, square to
 *  that line, standing from `y0`. */
function slab(at: number, w: number, y0: number, h: number, d: number): THREE.Mesh {
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), c = EYE.clone().addScaledVector(forward, at + d / 2);
  const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), material);
  m.position.set(c.x, y0 + h / 2, c.z); m.rotation.y = Math.atan2(forward.x, forward.z); m.updateMatrixWorld(true);
  return m;
}
/** A wall 3.5 m from the lens, between it and the Soul, that hides the Soul whole. */
const wall = () => { const g = new THREE.Group(); g.add(slab(3.5, 4, 0, 3.5, .3)); g.updateMatrixWorld(true); return g; };
/** A staircase's side, 1.5 m from the lens, filling the lower part of the frame up to just under the Soul's head (as
 *  the issue's still: the stair fills two thirds of the frame and the Soul is still in sight above it). */
const stair = () => { const g = new THREE.Group(); for (let k = 0; k < 3; k++) g.add(slab(1.5 + k * .2, 3, 0, 1.87 - k * .01, .2)); g.updateMatrixWorld(true); return g; };

/** Whether the shot of `key` was left: for another choice, or (Broadcast follows a scene, which stays) for another place to film it from. */
const gone = (camera: WorldBroadcast, key: string | null, t: number) => { const c = camera as unknown as { choice: { key: string } | null; stay: { staying: { plain: number } | null } | null }; return c.choice?.key !== key || t < (c.stay?.staying?.plain ?? -Infinity); };
/** Films the Soul with these drawn surfaces for up to `seconds`; when the shot of the Soul was left (the director's choice
 *  changed), the reasons the shot was measured with, and the seconds it was on screen. */
async function film(roots: THREE.Object3D[], seconds = 12, fps = 60) {
  const g = globalThis as unknown as { __soulsBroadcastEmpty?: { key: string; why: string }[] };
  g.__soulsBroadcastEmpty = [];
  const camera = new WorldBroadcast(fakeStage()); camera.hints = eden;
  await loaded();
  const inner = camera as unknown as { choice: { key: string; kind: string } | null };
  let on: number | null = null, left: number | null = null, key: string | null = null;
  for (let i = 0; i < seconds * fps && left === null; i++) {
    const t = i / fps, s = camera.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps, roots);
    assert.ok(s?.pose, `${t} s: a view`);
    if (on === null && 'planned' in s!) { on = t; key = inner.choice!.key; }
    else if (on !== null && gone(camera, key, t)) left = t;
  }
  // (the reasons the shot of the Soul was measured with: the town view before it has no Soul in view, #7964)
  return { on, left, why: new Set(g.__soulsBroadcastEmpty.filter((x) => x.key === key).map((x) => x.why).filter(Boolean)) };
}

test('#7924: a shot of a Soul behind a wall is left within a few seconds, before MIN_CUT', async () => {
  const r = await film([wall()]);
  assert.ok(r.on !== null, 'the planner filmed the Soul');
  assert.ok(r.left !== null, 'the shot was left');
  assert.ok(r.left! - r.on! >= EMPTY.gone && r.left! - r.on! < EMPTY.gone + .5 && r.left! - r.on! < MIN_CUT, `left ${(r.left! - r.on!).toFixed(2)} s after it began`);
  assert.deepEqual([...r.why], ['gone']);
});
test('#12300: one who goes down a stair is never followed with an empty floor: the picture is left before nothing of them is seen', async () => {
  const floor = new THREE.Group(), m = new THREE.Mesh(new THREE.BoxGeometry(60, .1, 60), material); m.position.y = -.05; floor.add(m); floor.updateMatrixWorld(true);
  const camera = new WorldBroadcast(fakeStage()); camera.hints = eden; await loaded();
  const inner = camera as unknown as { choice: { key: string } | null }; let on: number | null = null, left: number | null = null, key = '', y = 0;
  for (let i = 0; i < 20 * 60 && left === null; i++) {
    const t = i / 60; y = on === null ? 0 : Math.min(0, -(t - on - 3) * .8); const at = Object.fromEntries(Object.entries(frame).map(([id, e]) => [id, id === 'a' ? { ...e, p: [e.p[0], y, e.p[2]] as [number, number, number] } : e]));
    const s = camera.sample(at, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / 60, [floor]);
    if (on === null && s && 'planned' in s) { on = t; key = inner.choice!.key; } else if (on !== null && gone(camera, key, t)) left = t;
  }
  assert.ok(left !== null && y < -.5 && y > -1.75, `left with the feet ${(-y).toFixed(2)} m under the floor`);
});

test('#12300: a page that does not keep time leaves who goes up or down a stair soon too, and does not turn after them for long', async () => {
  if (!scenesPiece()) return; // (test/broadcast-with-scenes.test.ts)
  const floor = new THREE.Group(), m = new THREE.Mesh(new THREE.BoxGeometry(60, .1, 60), material); m.position.y = 3.2; floor.add(m); floor.updateMatrixWorld(true);
  // (the camera stands and turns after them)
  const load = fakeStage(), inner = load.load;
  load.load = async () => { const m = await inner(), P = (m.BroadcastStage as unknown as { prototype: { shot(...a: unknown[]): unknown } }).prototype, was = P.shot; P.shot = function (...a) { const r = was.apply(this, a) as { pose?: { eye: number[] } } | null; if (r?.pose) r.pose.eye = [...EYE.toArray()]; return r; }; return m; };
  const camera = new WorldBroadcast(load); camera.hints = eden; await loaded();
  let on: number | null = null, left: number | null = null, key = '', y = 0;
  for (let i = 0; i < 20 * 12 && left === null; i++) {
    const t = i / 12; y = on === null ? 0 : Math.max(0, (t - on - 4) * .8); const at = Object.fromEntries(Object.entries(frame).map(([id, e]) => [id, id === 'a' ? { ...e, p: [e.p[0], y, e.p[2]] as [number, number, number] } : e]));
    const s = camera.sample(at, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / 12, [floor]);
    if (on === null && s && 'planned' in s) { on = t; key = (camera as unknown as { choice: { key: string } }).choice.key; } else if (on !== null && gone(camera, key, t)) left = t;
  }
  // (nothing of them is seen from below with the feet 2.3 m up)
  assert.ok(left !== null && y > 1.2 && y < 2.3 + .8 * 1.25, `left with the feet ${y.toFixed(2)} m up`);
});
test('#7924: a shot whose frame is mostly a staircase near the lens is left within a few seconds', async () => {
  const r = await film([stair()]);
  assert.ok(r.on !== null && r.left !== null, 'filmed, then left');
  assert.ok(r.left! - r.on! < EMPTY.hold + 1, `left ${(r.left! - r.on!).toFixed(2)} s after it began`);
  assert.deepEqual([...r.why], ['near'], 'the Soul is in sight above the stair: it is the near surface that empties the frame');
});

test('#7924: with nothing in the way, or only far behind the Soul, the shot is held', async () => {
  const back = new THREE.Group(); back.add(slab(10, 30, 0, 8, .3)); back.updateMatrixWorld(true);   // a wall 1.5 m behind the Soul
  for (const roots of [[], [back]]) {
    const r = await film(roots, 8);
    assert.ok(r.on !== null, 'the planner filmed the Soul');
    assert.equal(r.left, null, 'never left for nothing to see');
    assert.equal(r.why.size, 0);
  }
});

test('#7924: the rule on the drawn scene\'s depths', () => {
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 };
  const depths = (o: THREE.Object3D) => { v.prepare([o]); return v.evaluate(() => v.depths(pose, 16 / 9, EMPTY_GRID, EMPTY.wall + 1)); };
  const look = EYE.distanceTo(LOOK);
  assert.equal(emptyWhy(depths(stair()), look, true), 'near');
  assert.equal(emptyWhy(depths(wall()), look, false), 'hidden');
  const facade = new THREE.Group(); facade.add(slab(6, 20, -2, 14, .3)); facade.updateMatrixWorld(true);
  assert.equal(emptyWhy(depths(facade), look, null), 'wall', 'a view of no Soul that is all facade');
  assert.equal(emptyWhy(depths(wall()), look, null), null, 'a wall with sky and ground round it is a view');
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(200, 200), material); ground.rotation.x = -Math.PI / 2; ground.updateMatrixWorld(true);
  assert.equal(emptyWhy(depths(ground), look, true), null, 'a floor seen from above never fills the frame');
  assert.equal(emptyWhy(depths(ground), look, null), null);
  const w = new EmptyWatch();
  assert.equal(w.update(0, 'k', 'near'), false); assert.equal(w.update(1, 'k', null), false); assert.equal(w.update(1.5, 'k', 'near'), false);
  assert.equal(w.update(3.4, 'k', 'near'), false); assert.equal(w.update(3.5, 'k', 'near'), true, 'two seconds running');
  assert.equal(w.update(3.6, 'other', 'near'), false, 'another framing starts again');
  const bad = new BadPictures(), runs = (from: number, to: number, is: boolean) => { let out = false; for (let t = from; t < to; t += .25) out = bad.update(t, 's', is) || out; return out; };
  assert.equal(runs(0, 5, true), false); assert.equal(runs(5, 8, false), false); assert.equal(runs(8, 13, true), false, 'good pictures count back'); assert.equal(runs(13, 15, true), true, '6 s: given up');
});

test('#7924: the check runs all the time only while the page keeps time (frame-time p95 over the last 2 s at most 33 ms), else now and then', async () => {
  const p = new FramePace();
  for (let i = 0; i <= 120; i++) assert.equal(p.frame(i / 60), true, '60 fps keeps time');
  let slowAt = NaN;
  for (let i = 1; i <= 60; i++) if (!p.frame(2 + i / 15) && Number.isNaN(slowAt)) slowAt = i / 15;
  assert.ok(slowAt > 0 && slowAt < 1, `15 fps closes the gate within a second (${slowAt})`);
  assert.ok(p.p95 > PACE.p95);
  let back = NaN;
  for (let i = 1; i <= 240; i++) if (p.frame(6 + i / 60) && Number.isNaN(back)) back = i / 60;
  assert.ok(back > 0 && back <= PACE.window + .05, `back to 60 fps: open again within the window (${back})`);
  // a Soul behind a stair near the lens on a page at 15 fps: looked at every SLOW_LOOK s (#10945), so left a little later; the gate's state is on the page
  const g = globalThis as unknown as { __soulsBroadcastEmptyGate?: { paced: boolean; p95Ms: number } };
  const see = WorldRenderedVisibility.prototype.depths; let looks = 0; WorldRenderedVisibility.prototype.depths = function (...a) { looks++; return see.apply(this, a); };
  const r = await film([stair()], 12, 15).finally(() => { WorldRenderedVisibility.prototype.depths = see; });
  assert.ok(r.on !== null, 'the planner filmed the Soul');
  assert.ok(r.left !== null && r.left - r.on! < SLOW_LOOK * 2 + EMPTY.hold + .5, `left ${r.left} s`);
  assert.ok(looks > 0 && looks <= 4 + r.left! / (scenesPiece() ? SLOW_SCENE : SLOW_LOOK) * 2, `${looks} looks in ${r.left} s`);
  assert.equal(g.__soulsBroadcastEmptyGate?.paced, false);
  assert.ok(g.__soulsBroadcastEmptyGate!.p95Ms > 33);
});

// #7964: a speaker on its stand between the lens and the Soul, covering its body with its head beside it (the studio shot
// of the 0.180 review): the line to the head alone was clear, so the shot was held. The body's points are read now.
test('#7964: a nearer solid that covers the Soul\'s body, its head in clear sight, makes the shot change', async () => {
  // (a box 0.6 m wide from 1.0 to 1.7 m up, 5.1 m from the lens: under the line to the head, across chest and hips)
  const speaker = () => { const g = new THREE.Group(); g.add(slab(5.1, .6, 1, .7, .4)); g.updateMatrixWorld(true); return g; };
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 };
  v.prepare([speaker()]);
  const head = [0, 1.75 * .92, 0] as [number, number, number];
  assert.equal(v.evaluate(() => v.seen(pose, ['a'], { a: { p: [0, 0, 0], yaw: 0, points: [head] } })), 1, 'the head alone is in clear sight');
  assert.ok(v.evaluate(() => v.seen(pose, ['a'], { a: { p: [0, 0, 0], yaw: 0, points: bodyPoints([0, 0, 0], 1.75, EYE.toArray()) } })) < EMPTY.clear, 'most of the body is not');
  const r = await film([speaker()]);
  assert.ok(r.on !== null && r.left !== null, 'filmed, then left');
  assert.ok(r.left! - r.on! < EMPTY.hold + 1, `left ${(r.left! - r.on!).toFixed(2)} s after it began`);
  assert.deepEqual([...r.why], ['hidden']);
});

// #7964: the programme over three minutes of a world whose Souls stand about, none where a town view looks: Broadcast was
// mostly town views over empty ground (the 0.180 review: 13 stills in 18 with no Soul). A frame with no Soul in view is an
// establishing beat now, and the director's next shots are of Souls.
const SOULS: Record<string, SampledEntity> = Object.fromEntries([[0, 0], [37, -21], [-44, 12], [15, 48], [-20, -55], [62, 30]].map(([x, z], i) =>
  ['s' + i, { p: [x, 0, z], yaw: i, pitch: 0, roll: 0, activity: 'idle', state: {} } satisfies SampledEntity]));
const SOUL_RECORDS = Object.fromEntries(Object.keys(SOULS).map(id => [id, { kind: 'human' }])) as Record<string, Entity>;
async function programme(measure: boolean, seconds = 180, fps = 20) {
  const camera = new WorldBroadcast(fakeStage(), 7964); camera.hints = eden;
  if (!measure) (camera as unknown as { watchEmpty(): void }).watchEmpty = () => {};
  await loaded();
  let seen = 0, run = 0, longest = 0;
  for (let i = 0; i < seconds * fps; i++) {
    const t = i / fps, s = camera.sample(SOULS, SOUL_RECORDS, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps);
    assert.ok(s?.pose, `${t} s: a view`);
    const any = Object.values(SOULS).some(b => spanInFrame(s!.pose!, 16 / 9, b.p, 1.75) >= EMPTY.least);
    if (any) { seen++; run = 0; } else { run += 1 / fps; longest = Math.max(longest, run); }
  }
  return { share: seen / (seconds * fps), longest };
}
test('#7964: over three minutes with Souls about, most of the time a Soul is in view, and no frame without one holds past its establishing beat', async () => {
  const before = await programme(false), after = await programme(true);
  // (with the scenes' piece loaded, test/broadcast-with-scenes.test.ts, nobody is left for a view at all)
  assert.ok(before.share < .5 || scenesPiece(), `before: a Soul in view ${(before.share * 100).toFixed(0)} % of the time (the town tour)`);
  assert.ok(after.share >= .8, `a Soul in view ${(after.share * 100).toFixed(0)} % of the time`);
  assert.ok(after.longest <= EMPTY.establish + EMPTY.every + .1, `the longest run with no Soul in view: ${after.longest.toFixed(2)} s`);
  console.log(`#7964 programme: a Soul in view ${(before.share * 100).toFixed(0)} % before, ${(after.share * 100).toFixed(0)} % after; longest run with none ${before.longest.toFixed(1)} s before, ${after.longest.toFixed(1)} s after`);
});

// #7980: a solid 1.5 m from the lens covering the left third of the frame, the Soul in clear sight beside it (an open
// door in the showcase's stills): the planner is asked for another place for the same subject, or the shot is left.
const screen = () => {
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), left = new THREE.Vector3(forward.z, 0, -forward.x).negate();
  const c = EYE.clone().addScaledVector(forward, 1.55).addScaledVector(left, .8);
  const m = new THREE.Mesh(new THREE.BoxGeometry(.9, 4, .1), material);
  m.position.set(c.x, 2, c.z); m.rotation.y = Math.atan2(forward.x, forward.z); m.updateMatrixWorld(true);
  const g = new THREE.Group(); g.add(m); g.updateMatrixWorld(true); return g;
};
async function filmScreened(moves: boolean, seconds = 10, fps = 60) {
  const g = globalThis as unknown as { __soulsBroadcastEmpty?: { key: string; why: string }[] };
  g.__soulsBroadcastEmpty = [];
  const loader = fakeStage({ answer: 'shot', calls: 0, moves }), camera = new WorldBroadcast(loader); camera.hints = eden;
  await loaded();
  const inner = camera as unknown as { choice: { key: string } | null };
  const roots = [screen()];
  let on: number | null = null, left: number | null = null, key: string | null = null;
  for (let i = 0; i < seconds * fps && left === null; i++) {
    const t = i / fps, s = camera.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps, roots);
    if (on === null && s && 'planned' in s) { on = t; key = inner.choice!.key; }
    else if (on !== null && gone(camera, key, t)) left = t;
  }
  const whys = g.__soulsBroadcastEmpty.filter((x) => x.key === key).map((x) => x.why);
  return { on, left, screens: loader.stage.screens ?? 0, whys };
}
test('#7980: the rule: a quarter of the frame covered near the lens, facing it, between the lens and the subject', () => {
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 };
  v.prepare([screen()]);
  const depths = v.evaluate(() => v.depths(pose, 16 / 9, EMPTY_GRID, EMPTY.near + .05)), look = EYE.distanceTo(LOOK);
  assert.equal(emptyWhy(depths, look, true, true, look), 'cover');
  assert.equal(emptyWhy(depths, look, true, true, 1.2), null, 'a solid behind the subject is not between it and the lens');
  // a wall along the line of sight (a corridor's side, met edge on) is no screen
  const side = new THREE.Mesh(new THREE.BoxGeometry(.1, 4, 3), material), f = LOOK.clone().sub(EYE).setY(0).normalize();
  side.position.copy(EYE.clone().addScaledVector(f, 1.6).addScaledVector(new THREE.Vector3(-f.z, 0, f.x), 1.1)).setY(2); side.rotation.y = Math.atan2(f.x, f.z); side.updateMatrixWorld(true);
  v.prepare([side]);
  assert.equal(emptyWhy(v.evaluate(() => v.depths(pose, 16 / 9, EMPTY_GRID, EMPTY.near + .05)), look, true, true, look), null);
});
test('#7980: a shot covered near the lens: the planner films the same subject from another place', async () => {
  const r = await filmScreened(true);
  assert.ok(r.on !== null, 'the planner filmed the Soul');
  assert.ok(r.screens >= 1, 'the planner was told');
  assert.equal(r.left, null, 'the same subject, from elsewhere: not left');
  assert.ok(r.whys.includes('cover') && r.whys.at(-1) === '', `covered, then clear: ${[...new Set(r.whys)]}`);
});
test('#7980: a shot that stays covered near the lens is left', async () => {
  const r = await filmScreened(false);
  assert.ok(r.on !== null && r.left !== null, 'filmed, then left');
  assert.ok(r.left! - r.on! >= (scenesPiece() ? EMPTY.hold : EMPTY.screen) && r.left! - r.on! < (scenesPiece() ? EMPTY.hold : EMPTY.screen) + 1, `left ${(r.left! - r.on!).toFixed(2)} s after it began`);
  assert.deepEqual([...new Set(r.whys.filter(Boolean))], ['cover']);
});

/** #7991: a leaf on a hinge 1.6 m from the lens, beside the line to the Soul, 0.5 m wide and 2 m tall, drawn as the
 *  page draws a thing's moving part: a pivot turned under its thing, the thing's matrices brought up to date. Shut, it
 *  lies along the line of sight, away from the lens; open, it faces the lens, about a fifth of the frame wide and two thirds of it high. */
function hinged() {
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), left = new THREE.Vector3(forward.z, 0, -forward.x).negate();
  const thing = new THREE.Group(), pivot = new THREE.Group(), leaf = new THREE.Mesh(new THREE.BoxGeometry(.5, 2, .04), material);
  const hinge = EYE.clone().addScaledVector(forward, 1.6).addScaledVector(left, .75);
  pivot.position.set(hinge.x, 0, hinge.z); leaf.position.set(.25, 1, 0); pivot.add(leaf); thing.add(pivot);
  const open = Math.atan2(forward.x, forward.z);
  const turn = (angle: number) => { pivot.rotation.y = angle; thing.updateMatrixWorld(true); };
  turn(open - Math.PI / 2);
  return { thing, shut: () => turn(open - Math.PI / 2), open: () => turn(open) };
}
test('#7991: the probe sees a hinged leaf where it is drawn, turned open after the meshes were gathered', () => {
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 }, look = EYE.distanceTo(LOOK);
  const leaf = hinged();
  v.prepare([leaf.thing]);   // gathered shut, as WorldBroadcast gathers once a second
  const cover = () => coverShare(v.drawn(() => v.depths(pose, 16 / 9, COVER_GRID, look)), look, COVER_AREA);
  assert.equal(cover(), 0, 'shut, along the line of sight: no cover');
  leaf.open();
  const open = cover();
  assert.ok(open >= EMPTY.cover && open <= .18, `open: ${open.toFixed(3)} of the frame's area`);
  assert.equal(emptyWhy(v.drawn(() => v.depths(pose, 16 / 9, EMPTY_GRID, look)), look, true, true, look, open), 'cover');
  leaf.shut();
  assert.equal(cover(), 0, 'shut again');
});
test('#7991: cover is a share of the frame\'s area: a post a twentieth of the frame wide is not one, a leaf a fifth wide is', () => {
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 }, look = EYE.distanceTo(LOOK);
  const share = (o: THREE.Object3D) => { v.prepare([o]); return coverShare(v.evaluate(() => v.depths(pose, 16 / 9, COVER_GRID, look)), look, COVER_AREA); };
  const post = new THREE.Group(); post.add(slab(1.6, .1, 0, 3, .1)); post.updateMatrixWorld(true);
  assert.ok(share(post) < EMPTY.cover, `post: ${share(post).toFixed(3)}`);
  const leaf = hinged(); leaf.open();
  const covered = share(leaf.thing);
  // the leaf spans about 0.21 of the width and 0.64 of the height: 0.135 of the area
  assert.ok(Math.abs(covered - .135) < .03, `leaf: ${covered.toFixed(3)}`);
  // the depth grid alone reads it under a sixth (#7980's bound) and on its columns' spacing
  assert.ok(coverShare(v.evaluate(() => v.depths(pose, 16 / 9, EMPTY_GRID, look)), look) < .15);
});
test('#7991: a near wall at the frame\'s edge (the jamb a room is seen past) is framing, not cover', () => {
  const v = new WorldRenderedVisibility(), pose = { position: EYE.toArray(), target: LOOK.toArray(), fov: 45 }, look = EYE.distanceTo(LOOK);
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), side = new THREE.Vector3(forward.z, 0, -forward.x);
  // a wall facing the lens 1.6 m off, over the outer eighth of the frame's width on one side, full height
  const c = EYE.clone().addScaledVector(forward, 1.65).addScaledVector(side, 1.05), m = new THREE.Mesh(new THREE.BoxGeometry(.3, 4, .1), material);
  m.position.set(c.x, 2, c.z); m.rotation.y = Math.atan2(forward.x, forward.z); m.updateMatrixWorld(true);
  const g = new THREE.Group(); g.add(m); g.updateMatrixWorld(true); v.prepare([g]);
  assert.ok(coverShare(v.evaluate(() => v.depths(pose, 16 / 9, EMPTY_GRID, look)), look) > 0, 'the depth grid meets it');
  assert.equal(coverShare(v.evaluate(() => v.depths(pose, 16 / 9, COVER_GRID, look)), look, COVER_AREA), 0);
});
/** #7991: films the Soul behind the stair near the lens for `seconds`: the places given up (BroadcastStage.screen) and
 *  the sides the Soul's shots begun after the first was given up were filmed from. */
async function filmGiven(places: boolean, seconds = 60, fps = 60) {
  const loader = fakeStage({ answer: 'shot', calls: 0, places }), camera = new WorldBroadcast(loader); camera.hints = eden;
  await loaded();
  const roots = [stair()], after = new Set<number>();
  for (let i = 0; i < seconds * fps; i++) {
    const t = i / fps, s = camera.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps, roots);
    if (s && 'planned' in s && s.planned.cut && loader.stage.given?.length) after.add(Math.sign(s.pose.position[0]));
  }
  return { given: loader.stage.given ?? [], after };
}
test('#7991: a shot left on near twice is not re-picked from the same place: the place is given up for its subject', async () => {
  // a stage that kept no places: the same Soul, from the same place, left again and again (the loop of the showcase)
  const loop = await filmGiven(false);
  assert.ok(loop.given.length >= 2, `left ${loop.given.length} times`);
  assert.ok(loop.given.every((g) => g.subject === 'a' && Math.hypot(g.eye[0] - 6, g.eye[2] - 6) < .1), 'each time from the same place');
  assert.ok(loop.given.every((g, i) => i === 0 || g.until - loop.given[i - 1].until >= 2), 'each a fresh leave');
  // the stage keeps them: chosen again, the Soul is filmed from elsewhere, and is not left again
  const kept = await filmGiven(true);
  // (in a scene that is followed the good place is given up too, once its picture has stood its time)
  assert.equal(kept.given.filter((g) => !scenesPiece() || g.eye[0] > 0).length, 1, `left ${kept.given.length} times`);
  assert.deepEqual([...kept.after], [-1], 'filmed again from the other side only');
});

test('#10945: a cut to a picture with something right before the lens is never on screen: the same Soul is there from another place at once', async () => {
  const loader = fakeStage({ answer: 'shot', calls: 0, places: true }), camera = new WorldBroadcast(loader); camera.hints = eden;
  const roots = [stair()], sides: number[] = [];
  for (let i = 0; i < 120; i++) { if (i === 90) await loaded(); // (the page has drawn for a while: the stairs are known when the planner's first cut comes)
    const t = i / 60, s = camera.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / 60, roots);
    if (s && 'planned' in s) sides.push(Math.sign(s.pose.position[0])); }
  assert.ok(sides.length > 10); assert.deepEqual([...new Set(sides)], [-1], 'not one picture from behind the stairs');
});

/** #11329: a round thing 5 m across, as a tree's crown is, `side` m beside the line from the lens to the Soul and `up` m over the ground, its middle `at` m off. */
function round(at: number, side: number, up: number): THREE.Mesh {
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), m = new THREE.Mesh(new THREE.IcosahedronGeometry(2.5, 1), material);
  m.position.copy(EYE).addScaledVector(forward, at).addScaledVector(new THREE.Vector3(forward.z, 0, -forward.x), side).setY(up); m.updateMatrixWorld(true);
  return m;
}
const POSE = { position: EYE.toArray() as [number, number, number], target: LOOK.toArray() as [number, number, number], fov: 45 };

test('#11329: a round thing close beside the lens, over a third of the picture, is in the way though it is seen at a slant; the ground is not', () => {
  const at = (m: THREE.Object3D, above = EMPTY.foot) => { const v = new WorldRenderedVisibility(); v.prepare([m]); return v.depths(POSE, 16 / 9, COVER_GRID, 7, above); }, subject = EYE.distanceTo(LOOK);
  const crown = at(round(1.8, 2.5, 1)), slant = coverShare(crown, subject, COVER_AREA), across = acrossShare(crown, subject);
  assert.ok(across > EMPTY.across, `${across} of the picture`); assert.ok(slant < EMPTY.cover, `of it only ${slant} faces the lens`);
  assert.equal(emptyWhy([9, 0, 0], subject, true, true, subject, slant, across), 'cover'); assert.equal(emptyWhy([9, 0, 0], subject, true, true, subject, slant), null);
  const land = new THREE.Mesh(new THREE.PlaneGeometry(80, 80).rotateX(-Math.PI / 2), material); land.updateMatrixWorld(true);
  assert.equal(acrossShare(at(land), subject), 0, 'the ground they stand on'); assert.ok(acrossShare(at(land, -Infinity), subject) > 0.2, 'which is met');
});

test('#11329: a shot behind a round thing close beside the lens is left, the Soul in sight past it', async () => {
  const r = await film([round(1.8, 2.5, 1)]);
  assert.ok(r.on !== null && r.left !== null && r.left - r.on < EMPTY.screen + 1, `left ${r.left}`); assert.deepEqual([...r.why], ['cover']);
});

test('#11329: a wall along the picture\'s edge is what a room is seen past, not in the way, while half of the picture is left', async () => {
  const forward = LOOK.clone().sub(EYE).setY(0).normalize(), right = new THREE.Vector3(-forward.z, 0, forward.x), subject = EYE.distanceTo(LOOK);
  // (a wall 5.5 m long beside the lens, along the line to the Soul)
  const along = (side: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(.2, 3, 5.5), material); m.position.copy(EYE).addScaledVector(forward, 2.95).addScaledVector(right, side + .1).setY(1.5); m.rotation.y = Math.atan2(forward.x, forward.z); m.updateMatrixWorld(true); return m; };
  const share = (...m: THREE.Object3D[]) => { const v = new WorldRenderedVisibility(), planes: number[] = []; v.prepare(m); const d = v.depths(POSE, 16 / 9, COVER_GRID, .75 * subject + .05, EMPTY.foot, planes); return [acrossShare(d, subject), acrossShare(d, subject, planes)]; };
  const [all, left] = share(along(.35)); assert.ok(all > EMPTY.across && all < EMPTY.left && left < .05, `${all} covered, ${left} of what is left beside the wall`);
  const [most, little] = share(along(-.1)); assert.ok(most > EMPTY.left && little === most, `${most}: hardly a picture is left`);
  const [, crown] = share(round(1.8, 2.5, 1)); assert.ok(crown > EMPTY.across, `${crown}: a round thing has no flat`);
});

// #10945: a rider shut in a cabin is no scene: no picture shows them. The ride is looked at before it is shown, from every side.
const CAR = { p: [40, 8, 0], yaw: 0 };
/** What the rider sits in: a roof on four posts, or with its walls. */
function cabin(shut: boolean) {
  const g = new THREE.Group(), add = (w: number, h: number, d: number, x: number, y: number, z: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), material); m.position.set(40 + x, 8 + y, z); g.add(m); };
  add(2, .1, 2, 0, 2.2, 0);
  if (shut) { add(2, 2.2, .05, 0, 1.1, .9); add(2, 2.2, .05, 0, 1.1, -.9); add(.05, 2.2, 2, .9, 1.1, 0); add(.05, 2.2, 2, -.9, 1.1, 0); }
  g.updateMatrixWorld(true); return g;
}
/** Seconds the ride is on screen and what was logged, over a minute in which one Soul works and another gets on the ride after 12 s. */
async function rideOnScreen(shut: boolean, fps: number, seconds = 60) {
  const camera = new WorldBroadcast(fakeStage(), 5); let on = 0; camera.hints = () => ({ ...eden(), eden: false, carriers: [CAR] });
  await loaded(); const roots = [cabin(shut)];
  for (let i = 0; i < seconds * fps; i++) { const t = i / fps;
    const souls: Record<string, SampledEntity> = { a: { ...frame.a }, r: { p: t < 12 ? [20, 0, 20] : [40, 8, 0], yaw: 0, pitch: 0, roll: 0, activity: t < 12 ? 'idle' : 'sit', state: {} } };
    const s = camera.sample(souls, { a: { kind: 'human' }, r: { kind: 'human' } } as Record<string, Entity>, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps, roots);
    if (s?.pose && s.pose.target[0] > 30) on += 1 / fps; }
  return on;
}
test('#10945: a ride whose rider is shut in is not shown; one whose rider can be seen is', async () => {
  for (const fps of [60, 12]) {
    const open = await rideOnScreen(false, fps), shut = await rideOnScreen(true, fps);
    assert.ok(open >= 8, `${fps} pictures a second: the open ride on screen ${open.toFixed(1)} s`);
    assert.equal(shut, 0, `${fps} pictures a second: the shut one ${shut.toFixed(1)} s`);
  }
});

test('#10945: a page that does not keep time carries the word of its last look only for the picture it looked at', async () => {
  // (a board comes before the lens at 6 s; the stand-in then films the same Soul from the other side)
  const board = new THREE.Group(); board.add(slab(3, 1.1, 0, 2.6, .1)); board.children[0].position.x += .55; board.children[0].position.z -= .55; board.updateMatrixWorld(true);
  const far = new THREE.Mesh(new THREE.BoxGeometry(.1, .1, .1), material); far.position.set(-30, 0, -30); far.updateMatrixWorld(true);
  for (const fps of [60, 12]) {
    const told: number[][] = [], load = fakeStage({ answer: 'shot', calls: 0, moves: true }), inner = load.load;
    load.load = async () => { const m = await inner(), P = (m.BroadcastStage as unknown as { prototype: { screened(e: readonly number[]): void } }).prototype, was = P.screened; P.screened = function (e) { told.push([...e]); was.call(this, e); }; return m; };
    const camera = new WorldBroadcast(load); camera.hints = eden; await loaded();
    for (let i = 0; i < 14 * fps; i++) { const t = i / fps; camera.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / fps, [t < 6 ? far : board]); }
    assert.deepEqual(told, [[6, 2, 6]], `${fps} pictures a second`);
  }
});

test('#10945: a rider hidden for once is looked for again soon, one hidden again only after a minute', async () => {
  const camera = new WorldBroadcast(fakeStage()) as unknown as { lost(id: string, now: number): void; shut: Map<string, number> };
  const until = (now: number) => { camera.lost('r', now); return camera.shut.get('r')! - now; };
  assert.deepEqual([until(0), until(15), until(500)], [SHUT_ONCE, SHUT, SHUT_ONCE]);
});
