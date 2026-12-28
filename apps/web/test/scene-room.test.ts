// #10946: staying on people in a room. The room is written out: 6 m by 5 m, walls, a roof and one door that opens and shuts, on the
// page's own map with the indoor camera's own plans (camera/interior.ts); the rays run on the same boxes.
import { INTERIOR } from '../src/camera/interior.ts';
import { LOOK } from '../src/scene-stay.ts';
import test from 'node:test';
import assert from 'node:assert/strict';
import { Group } from 'three';
import type { CameraPose } from '../../../mars/viewer/engine/camera/shots.ts';
import { inFrame, WorldBroadcast } from '../src/WorldBroadcast.ts';
import { channels } from '../src/scene-channels.ts';
import { besides, HOLD } from '../src/scene-hold.ts';
import { SceneStay } from '../src/scene-stay.ts';
import { loadScenes } from '../src/scenes-load.ts';
import { speakingNow } from '../src/dialogue-speaking.ts';
import { RoomPlans } from '../src/camera/interior.ts';
import { SpaceMap } from '../src/camera/space-map/space-map.ts';
import { SpaceWorkerState } from '../src/camera/space-map/space-map.worker.ts';
import type { MapNode } from '../src/camera/space-map/inputs.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';

/** The page's clock; `spent`: what the rays of this picture have cost (ms). */
let clock = 0, spent = 0; performance.now = () => clock * 1000 + spent; Date.now = () => 1.7e12 + clock * 1000;
await loadScenes(async () => ({ SceneStay, channels, SceneLine: null as never }));
type V = readonly number[]; type Box = [number, number, number, number, number, number];
const ground = { bounds: [-200, -200, 200, 200] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
/** Walls (the door in the west one at z 1 to 2) and the roof: x, y, z from and to. */
const HOUSE: Box[] = [[-.2, 0, -.2, 6.2, 2.6, 0], [-.2, 0, 5, 6.2, 2.6, 5.2], [6, 0, 0, 6.2, 2.6, 5], [-.2, 0, 0, 0, 2.6, 1], [-.2, 0, 2, 0, 2.6, 5], [-.2, 2.1, 1, 0, 2.6, 2], [-.4, 2.6, -.4, 6.4, 2.8, 5.4]], DOOR: Box = [-.15, 0, 1, -.05, 2.1, 2];
const reach = (boxes: readonly Box[], a: V, b: V) => {
  const len = Math.hypot(b[0]! - a[0]!, b[1]! - a[1]!, b[2]! - a[2]!); let first = 1;
  for (const x of boxes) { let lo = 0, hi = 1; for (let i = 0; i < 3; i++) { const d = b[i]! - a[i]!; if (Math.abs(d) < 1e-9) { if (a[i]! < x[i]! || a[i]! > x[i + 3]!) hi = -1; continue; } const s = (x[i]! - a[i]!) / d, e = (x[i + 3]! - a[i]!) / d; lo = Math.max(lo, Math.min(s, e)); hi = Math.min(hi, Math.max(s, e)); } if (lo <= hi) first = Math.min(first, lo); }
  return first * len;
};
const Q = 2 ** 30, node = (id: string, kind: string, extra: Partial<MapNode> = {}): MapNode => ({ id, kind, parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], ...extra });
function plansOf(): RoomPlans {
  const st = new SpaceWorkerState(), map = new SpaceMap(), wall = (id: string, x: number, z: number, hx: number, hz: number) => node(id, 'eden:wall', { pos: [x * 1e6, 0, z * 1e6], solids: [[0, 0, hx * 1000, hz * 1000, 0, 0, 2600, 1, 0]] });
  const u = st.receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world'), node('r', 'eden:room', { outline: [[0, 0], [6000, 0], [6000, 5000], [0, 5000]], fields: { 9: 2600 } }), node('doors', 'eden:house', { doorways: [[0, 1500, 90000, 1000, 2100]] }),
    wall('n', 3, -.1, 3.2, .1), wall('s', 3, 5.1, 3.2, .1), wall('e', 6.1, 2.5, .1, 2.7), wall('w1', -.1, .5, .1, .5), wall('w2', -.1, 3.5, .1, 1.5)], removed: [] } });
  if (u) map.apply(u); return new RoomPlans(map);
}
const headOf = (p: V): V => [p[0]!, 1.75 * .92, p[2]!];
type Who = Record<string, { at: [number, number]; to: [number, number] }>;
/** The times as they are; the cases on where the camera goes are asked without them, and those with no map with the ones they were written with. */
const PACE = { least: HOLD.least, quiet: HOLD.quiet, pause: HOLD.pause };
/** The viewer stays on these people in the room; the planner's stand-in films from `eye`. `plans`: whether the page has its map. */
async function stay(who: Who, eye: V, plans = true, aspect = 16 / 9, pace = false) {
  Object.assign(HOLD, pace ? PACE : plans ? { least: 1e9, quiet: 1e9 } : { least: 15, quiet: 30 });
  const b = new WorldBroadcast(fakeStage(), 1), frame: Record<string, SampledEntity> = {}, records: Record<string, Entity> = {}, boxes = [...HOUSE], ids = Object.keys(who), keeps = { on: true };
  const put = (id: string, at: V, to: V, activity = 'idle') => { frame[id] = { p: [at[0], 0, at[1]], yaw: Math.atan2(to[1]! - at[1]!, to[0]! - at[0]!), pitch: 0, roll: 0, activity, state: {} } as SampledEntity; records[id] = { kind: 'human', human: { soul: 's_' + id } } as Entity; };
  for (const [id, x] of Object.entries(who)) put(id, x.at, x.to, 'paint');
  put('far', [60, 0], [61, 0], 'dance');
  b.hints = () => ({ soulEntity: (s) => (frame[s.slice(2)] ? s.slice(2) : null), eden: false, past: false });
  clock = 0; const off = channels.subscribe(() => {}); await loaded(); while (!(b as unknown as { viewsModule: unknown }).viewsModule) await loaded();
  type Pose = { position: V; target: V };
  const inner = b as unknown as { pace: unknown; stage: { follow?: unknown; shot(...a: unknown[]): { pose: { eye: V; look: V }; souls: string[] } }; framing: { path: string; cut: boolean } | null; rendered: { reach(a: V, b: V): number; clear(): boolean; prepare(r: unknown): void; drawn<T>(run: () => T): T }; stay: SceneStay };
  inner.pace = { p95: 0, frame: () => keeps.on }; inner.rendered.reach = (a, c) => reach(boxes, a, c); inner.rendered.clear = () => true;
  const planner = { eye, asked: 0 }, shot = inner.stage.shot.bind(inner.stage); inner.stage.shot = (...a) => { planner.asked++; const s = shot(...a); if (ids.includes(s.souls[0]!)) { s.pose.eye = planner.eye; s.souls = [s.souls[0]!, ...ids.filter((x) => x !== s.souls[0])]; } return s; };
  const map = plansOf(); if (plans) inner.stage.follow = { interior: { plans: map } };
  let t = 0; const drawn = [new Group()];
  const play = (seconds: number, each?: () => void) => { const rows: { t: number; pose: Pose; cut: boolean; plain: boolean }[] = []; for (let i = 0; i < seconds * 20; i++) { t += .05; clock = t; each?.(); const s = b.sample(frame, records, ground, 100 + t * 20, .05, aspect, t, .05, drawn); rows.push({ t, pose: s!.pose as Pose, cut: !!inner.framing?.cut, plain: inner.framing?.path === 'view' }); } return rows; };
  play(5); channels.step(1); for (let i = 0; i < 5 && !(play(.1), inner.stay?.staying?.focus && ids.includes(inner.stay.staying.focus)); i++) channels.step(1);
  assert.ok(ids.includes(inner.stay.staying!.focus));
  const inside = (p: V) => map.map.roomAt(p[0]!, p[1]!, p[2]!) !== 0, sees = (p: V, id: string) => { const h = headOf(frame[id]!.p); return reach(boxes, p, h) >= Math.hypot(h[0]! - p[0]!, h[1]! - p[1]!, h[2]! - p[2]!) - .1 && !Object.keys(frame).some((x) => x !== id && besides(headOf(frame[x]!.p), p, h) < .25); };
  const face = (p: V, id: string) => { const e = frame[id]!; return (p[0]! - e.p[0]!) * Math.cos(e.yaw) + (p[2]! - e.p[2]!) * Math.sin(e.yaw) > 0; };
  const says = (id: string) => { speakingNow.clear(); speakingNow.set('s_' + id, { colour: '', since: clock * 1000, thread: 't', text: 'x'.repeat(200) }); };
  /** The viewer comes to it anew. */
  const again = () => { inner.stay.reset(); channels.step(1); for (let i = 0; i < 5 && !(play(.1), ids.includes(inner.stay.staying?.focus ?? '')); i++) channels.step(1); };
  const at = () => play(.05)[0]!.pose.position.map((x) => +x.toFixed(2));
  return { b, again, at, inner, frame, boxes, pace: keeps, planner, map, put, play, inside, sees, face, says, close: () => { off(); channels.automatic(); speakingNow.clear(); } };
}
const TWO: Who = { ada: { at: [3.4, 2.4], to: [4.8, 2.4] }, bo: { at: [4.8, 2.4], to: [3.4, 2.4] } }, THREE: Who = { ada: { at: [2.4, 2.5], to: [3.2, 2.5] }, bo: { at: [3.6, 3.2], to: [3.2, 2.5] }, cy: { at: [3.6, 1.8], to: [3.2, 2.5] } };
const roofed = (p: V) => reach(HOUSE, p, [p[0]!, p[1]! + 40, p[2]!]) < 39;
/** From outside, through the open door. */
const OUTSIDE: V = [-3, 1.6, 1.2];
const cuts = (rows: { t: number; cut: boolean }[]) => rows.filter((r) => r.cut).map((r) => r.t), apart = (at: number[]) => at.every((t, i) => !i || t - at[i - 1]! >= HOLD.turns - .1), apartBy = (at: number[], by: number) => at.every((t, i) => !i || t - at[i - 1]! >= by);

/** Whose head is whole in the picture and hidden by nothing. */
const whole = (w: Awaited<ReturnType<typeof stay>>, id: string) => { const pose = w.play(.05)[0]!.pose as unknown as CameraPose, h = headOf(w.frame[id]!.p); return w.sees(pose.position, id) && [.2, -.2].every((y) => inFrame(pose, 16 / 9, [h[0]!, h[1]! + y, h[2]!])); };
const places = (w: Awaited<ReturnType<typeof stay>>, list: V[], look: V = [4.1, 1.4, 2.4]) => { (w.inner.stay as unknown as { places: unknown }).places = function* () { return list.map((position) => ({ position, target: look, fov: 60 })); }; };

// with the page's map: one place for all of them
test('in a room the camera takes a place there at once, both heads whole and both faces, and keeps it for minutes, whatever the planner would show; it is not asked', async () => {
  const w = await stay(TWO, OUTSIDE), p = w.at(), asked = w.planner.asked; assert.ok(w.inside(p)); for (const id of ['ada', 'bo']) assert.ok(whole(w, id) && w.face(p, id), id);
  w.boxes.push(DOOR); w.planner.eye = [.6, 1.6, 2.5]; const rows = w.play(180); assert.deepEqual(cuts(rows), []); assert.deepEqual(w.at(), p); assert.equal(w.planner.asked, asked); w.close();
});
test('three in a ring: all three heads whole, and at least two faces', async () => {
  const w = await stay(THREE, OUTSIDE), p = w.at(); for (const id of Object.keys(THREE)) assert.ok(whole(w, id), id); assert.ok(Object.keys(THREE).filter((id) => w.face(p, id)).length >= 2); w.close();
});
test('two places that show both faces, the first from the far end, where they are small: the nearer one; the far one where no other shows as much', async () => {
  const w = await stay({ ada: { at: [5.3, 1.2], to: [0, 1.6] }, bo: { at: [5.3, 2.2], to: [0, 1.6] } }, OUTSIDE), far: V = [-1.5, 1.6, 1.5], near: V = [2.2, 1.6, 1.7]; places(w, [far, near]); w.again(); assert.deepEqual(w.at(), near);
  places(w, [far]); w.again(); assert.deepEqual(w.at(), far); w.close();
});
test('an open door between the camera and one of them: that place is none while another shows both', async () => {
  const w = await stay(TWO, OUTSIDE), a: V = [4.1, 1.6, 4.7], b: V = [4.1, 1.6, .3]; w.boxes.push([4.5, 0, 3, 5, 2.1, 3.05]); assert.ok(!w.sees(a, 'bo') && w.sees(a, 'ada')); places(w, [a, b]); w.again(); assert.deepEqual(w.at(), b); w.close();
});
test('one step of the search is enough for one look of the indoor camera: with less it would never end', () => { assert.ok(LOOK >= INTERIOR.direct.lead && LOOK >= INTERIOR.direct.body); });
test('the search is spread over pictures, some 10 ms of each at most, and what was on screen stands till the best is known: when they come in, and when they move', async () => {
  const w = await stay(TWO, OUTSIDE), r = w.inner.rendered, cheap = r.reach, list = r.prepare.bind(r), query = r.drawn.bind(r); let most = 0, busy = 0;
  // (a ray costs 1 ms, to list the scene 8: never both on one picture when they come in)
  let both = false, listed = false; const own = () => new Error().stack!.includes('roomShot'); r.prepare = (x) => { listed ||= own(); spent += 8; return list(x); }; r.drawn = (go) => { both ||= listed && own(); return query(go); };
  r.reach = (a, b) => { spent += 1; return cheap(a, b); }; const each = () => { listed = false; most = Math.max(most, spent); if (spent > 6) busy++; spent = 0; };
  const p = w.at(); w.play(12, each); most = busy = 0; const h = w.frame.ada!.p; w.put('zed', [(h[0]! + p[0]!) / 2, (h[2]! + p[2]!) / 2], [4.1, 2.4]); const rows = w.play(6, each);
  assert.equal(cuts(rows).length, 1); assert.equal(new Set(rows.map((x) => `${x.pose.position}`)).size, 2); assert.ok(busy >= 2, `${busy} pictures`); assert.ok(most <= 32, `${most} ms`); assert.ok(whole(w, 'ada') && whole(w, 'bo'));
  // (they were in no room till now: the picture before stands, then one cut)
  most = 0; const before = `${w.play(.05)[0]!.pose.position}`; w.inner.stay.staying!.room = null; spent = 0; both = listed = false; const came = w.play(.8, each); assert.ok(!both, 'listed and looked on one picture'); assert.equal(`${came[0]!.pose.position}`, before); assert.equal(cuts(came).length, 1); assert.ok(most <= 32, `${most} ms`); assert.ok(w.inside(w.at()));
  spent = 0; w.close();
});
test('a place from which one of them stands before another is none, while another shows all', async () => {
  const w = await stay({ ...TWO, cy: { at: [4.53, 3.3], to: [4.53, 9] } }, OUTSIDE), a: V = [4.1, 1.6, 4.7], b: V = [4.1, 1.6, .3]; // (Cy turns their back to the other place)
  assert.ok(!w.sees(a, 'bo') && ['ada', 'bo', 'cy'].every((id) => w.sees(b, id)));
  places(w, [a, b], [4.1, 1.4, 2.8]); w.again(); assert.equal(w.inner.stay.staying!.room!.who, 'ada,bo,cy'); assert.deepEqual(w.at(), b); w.close();
});
// (it demanded a camera that never turns: whoever then walked about in the room was out of the picture for seconds, and got a cut each time)
test('they stand up, and their heads leave the picture: the camera turns after them, softly and with no cut, and stands again', async () => {
  const w = await stay(TWO, OUTSIDE), sit = (activity: string) => { for (const id of ['ada', 'bo']) { w.frame[id]!.activity = activity; w.frame[id]!.p = [w.frame[id]!.p[0]!, activity === 'sit' ? -.3 : 0, 2.4]; } };
  (w.inner.stay as unknown as { places: unknown }).places = function* () { return [{ position: [4.1, 1.2, 4.2] as V, target: [4.1, .9, 2.4] as V, fov: 40 }]; };
  sit('sit'); w.again(); w.play(20); sit('idle'); const rows = w.play(20), tilt = rows.map((r) => r.pose.target[1]!); assert.deepEqual(cuts(rows), []); assert.equal(new Set(rows.map((r) => `${r.pose.position}`)).size, 1);
  assert.ok(soft(rows)); for (const id of ['ada', 'bo']) assert.ok(whole(w, id), id); assert.ok(tilt.at(-1)! - tilt[0]! > .5); assert.equal(new Set(tilt.slice(100)).size, 1, 'it stands'); w.close();
});
/** The camera starts and stops turning gently: no more than so much faster or slower from one picture to the next (degrees/s). */
const turns = (rows: { pose: { position: V; target: V } }[]) => rows.map(({ pose: { position: p, target: q } }) => Math.atan2(q[2]! - p[2]!, q[0]! - p[0]!) * 180 / Math.PI), rates = (rows: { pose: { position: V; target: V }; cut: boolean }[]) => turns(rows).slice(1).map((a, i, all) => { const by = a - (i ? all[i - 1]! : turns(rows)[0]!); return rows[i + 1]!.cut ? 0 : (((by + 540) % 360) - 180) * 20; });
const soft = (rows: { pose: { position: V; target: V }; cut: boolean }[], most = 12) => { const r = rates(rows); return r.slice(1).every((x, i) => rows[i + 2]!.cut || rows[i + 1]!.cut || Math.abs(x - r[i]!) <= most); };
test('somebody walks up and down the room, 4 m: in the picture all but always, the camera turning after them softly, and no more than five cuts a minute; on a phone too', async () => {
  for (const aspect of [16 / 9, 390 / 844]) { const w = await stay({ ada: { at: [1, 2.5], to: [2, 2.5] } }, OUTSIDE, true, aspect); w.play(5); let out = 0, longest = 0, run = 0; const from = clock, rows: ReturnType<typeof w.play> = [];
    for (let i = 0; i < 2400; i++) { const k = ((clock - from) * 1.1 / 4) % 2, there = k < 1, x = 1 + 4 * (there ? k : 2 - k); w.put('ada', [x, 2.5], [there ? 9 : -9, 2.5], 'walk'); const r = w.play(.05)[0]!; rows.push(r); if (inFrame(r.pose as unknown as CameraPose, aspect, headOf([x, 0, 2.5]) as never)) run = 0; else { out++; longest = Math.max(longest, ++run); } }
    const n = cuts(rows).length / 2, share = out / rows.length;
    assert.ok(n <= 5, `${n} cuts a minute`); assert.ok(share < .05 && longest <= 20, `out ${share}, ${longest / 20} s at once`); assert.ok(soft(rows)); w.close(); }
});
test('somebody shifts about where they stand, 30 cm to and fro: the camera does not move, nor after it has gone with them a while', async () => {
  const w = await stay({ ada: { at: [2, 2.5], to: [4, 2.5] } }, OUTSIDE); w.play(5); const from = clock; w.play(2, () => w.put('ada', [2 + (clock - from) / 2, 2.5], [4, 2.5], 'walk')); w.play(8); const rows = w.play(60, () => w.put('ada', [3 + .3 * Math.sin(clock * 2), 2.5], [4, 2.5])); assert.equal(new Set(rows.map((r) => `${r.pose.position}|${r.pose.target}`)).size, 1); w.close();
});
test('one of two goes out: the camera turns to who stays, and never past them', async () => {
  const w = await stay(TWO, OUTSIDE); w.play(5); const x0 = w.play(.05)[0]!.pose.target[0]!; w.put('bo', [-9, 2.4], [-8, 2.4], 'walk'); const rows = w.play(2.9), ada = w.frame.ada!.p[0]!, way = Math.sign(ada - x0), x = rows.map((r) => r.pose.target[0]!); assert.deepEqual(cuts(rows), []); assert.ok(Math.abs(x.at(-1)! - ada) < .1, `${x.at(-1)}, ${ada}`); assert.ok(x.every((q) => (q - ada) * way < .05), `${Math.max(...x)}`); w.close();
});
test('somebody alone turns round every 4 s: a shot still has its 10 s', async () => {
  const w = await stay({ ada: { at: [3, 2.5], to: [4, 2.5] } }, OUTSIDE); w.play(12); const at = cuts(w.play(120, () => w.put('ada', [3, 2.5], [Math.floor(clock / 4) % 2 ? 9 : -9, 2.5]))); assert.ok(at.length > 0 && apart(at), `${at}`); w.close();
});
test('people first seen side on who all turn their backs to it: after 3 to 4 s one cut to where their faces are, for one and for two; while one of them shows a cheek, none', async () => {
  const side: V = [4.1, 1.6, .3], front: V = [4.1, 1.6, 4.6];
  for (const [ids, both] of [[['ada'], true], [['ada', 'bo'], true], [['ada', 'bo'], false]] as const) {
    const w = await stay(Object.fromEntries(ids.map((id) => [id, TWO[id]!])), OUTSIDE); places(w, [side, front]); w.frame.ada!.yaw = Math.PI; if (w.frame.bo) w.frame.bo.yaw = 0; w.again(); w.play(12); assert.deepEqual(w.at(), side);
    for (const id of both ? ids : ['ada']) w.frame[id]!.yaw = Math.PI / 2; const t = clock, at = cuts(w.play(60)); assert.equal(at.length, both ? 1 : 0, `${ids} ${at}`); if (both) { assert.ok(at[0]! - t >= 3 && at[0]! - t <= 4.5, `${at[0]! - t}`); assert.deepEqual(w.at(), front); } w.close();
  }
});
test('both show only their backs, and no place shows both faces: one face, the other hidden, is better than two backs; two sides are never left for one face', async () => {
  const side: V = [4.1, 1.6, .3], front: V = [4.1, 1.6, 4.6];
  for (const backs of [true, false]) {
    const w = await stay(TWO, OUTSIDE); w.boxes.push([4.5, 0, 3, 5.6, 3, 3.1]); places(w, [side, front]); w.frame.ada!.yaw = Math.PI; w.frame.bo!.yaw = 0; w.again(); w.play(12); assert.deepEqual(w.at(), side); assert.ok(!w.sees(front, 'bo'));
    if (backs) w.frame.ada!.yaw = w.frame.bo!.yaw = Math.PI / 2; const rows = w.play(60); assert.equal(cuts(rows).length, backs ? 1 : 0); assert.deepEqual(w.at(), backs ? front : side); w.close();
  }
});
test('from one face back to both: they face each other again, and the place that shows both is taken within its 15 s, once, and not while one of them walks; a place that shows more backs is not better', async () => {
  const side: V = [4.1, 1.6, .3], front: V = [4.1, 1.6, 4.6], w = await stay(TWO, OUTSIDE); w.boxes.push([4.5, 0, 3, 5.6, 3, 3.1]); places(w, [side, front]);
  w.frame.ada!.yaw = w.frame.bo!.yaw = Math.PI / 2; w.again(); w.play(20); assert.deepEqual(w.at(), front); assert.equal(cuts(w.play(120)).length, 0, 'their backs are no reason to go back');
  w.frame.ada!.yaw = Math.PI; w.frame.bo!.yaw = 0; w.frame.bo!.activity = 'walk'; assert.equal(cuts(w.play(40)).length, 0); w.frame.bo!.activity = 'idle'; w.frame.ada!.yaw = w.frame.bo!.yaw = Math.PI / 2; w.play(3);
  w.frame.ada!.yaw = Math.PI; w.frame.bo!.yaw = 0; const rows = w.play(300); assert.equal(cuts(rows).length, 1); assert.ok(cuts(rows)[0]! - rows[0]!.t < 17); assert.deepEqual(w.at(), side); w.close();
  // the same face, and the other's back as well: hardly more; and three backs, however many, are less than one face
  const little = await stay(TWO, OUTSIDE); little.boxes.push([4.5, 0, 3, 5.6, 3, 3.1]); places(little, [side, front]); little.frame.ada!.yaw = little.frame.bo!.yaw = Math.PI / 2; little.again(); little.play(20); assert.deepEqual(little.at(), front);
  little.frame.ada!.yaw = 0; assert.equal(cuts(little.play(60)).length, 0); little.close();
  const three = await stay({ ada: { at: [3, 2.4], to: [3, 5] }, bo: { at: [5.2, 2.4], to: [5.2, 5] }, cy: { at: [4.1, 2.4], to: [4.1, 5] } }, OUTSIDE); three.boxes.push([3.6, 0, 3, 5.6, 3, 3.1]); places(three, [side, front]); three.again(); three.play(20); assert.deepEqual(three.at(), front);
  assert.equal(cuts(three.play(60)).length, 0); three.close();
});
test('the second look finds no free place at all: the one on screen stays, with no cut; taken for bad, it is given up as before', async () => {
  const side: V = [4.1, 1.6, .3], front: V = [4.1, 1.6, 4.6];
  for (const gone of [false, true]) {
    const w = await stay(TWO, OUTSIDE); w.boxes.push([4.5, 0, 3, 5.6, 3, 3.1]); places(w, [side, front]); w.frame.ada!.yaw = w.frame.bo!.yaw = Math.PI / 2; w.again(); w.play(20); assert.deepEqual(w.at(), front);
    w.inner.rendered.clear = () => false; if (gone) w.boxes.push([2, 0, 3, 5.6, 3, 3.1]);
    const rows = w.play(60); if (gone) assert.ok(rows.some((r) => r.pose.position[2] !== front[2])); else { assert.equal(cuts(rows).length, 0); assert.ok(rows.every((r) => r.pose.position.every((x, i) => x === front[i]))); } w.close();
  }
});
test('somebody alone wanders about the room, stops and goes on: at least 5 s between two cuts, and no more than five a minute', async () => {
  for (const seed of [1, 2, 3, 4]) {
    const w = await stay({ ada: { at: [3, 2.5], to: [4, 2.5] } }, OUTSIDE); w.play(5); let r = seed * 7919, rest = 0, at: [number, number] = [3, 2.5], to: [number, number] = [3, 2.5]; const random = () => (r = r * 16807 % 2147483647) / 2147483647;
    const c = cuts(w.play(180, () => { const d = Math.hypot(to[0] - at[0], to[1] - at[1]); if (d >= .06) { const from = at; at = [at[0] + (to[0] - at[0]) * .05 / d, at[1] + (to[1] - at[1]) * .05 / d]; w.put('ada', at, [at[0] * 2 - from[0], at[1] * 2 - from[1]], 'walk'); } else if (!rest) rest = clock + 1 + random() * 6; else if (clock > rest) { rest = 0; to = [1 + random() * 4, 1 + random() * 3]; } }));
    assert.ok(c.length <= 15 && c.every((t, i) => !i || t - c[i - 1]! >= 4.9), `${c}`); w.close();
  }
});
test('somebody steps before one of them, soon after the last cut too: after 3 to 4 s one cut to a place that shows both; gone again within 2 s, none', async () => {
  for (const goes of [false, true]) { const w = await stay(TWO, OUTSIDE), p = w.at(), h = w.frame.ada!.p; w.play(2); w.put('zed', [(h[0]! + p[0]!) / 2, (h[2]! + p[2]!) / 2], [4.1, 2.4]); const t = clock;
    if (goes) { w.play(1.8); w.put('zed', [40, 40], [41, 40]); } const at = cuts(w.play(15));
    if (goes) assert.deepEqual(at, []); else { assert.equal(at.length, 1); assert.ok(at[0]! - t >= 3 && at[0]! - t <= 4.2, `${at[0]! - t}`); assert.ok(whole(w, 'ada') && whole(w, 'bo')); } w.close(); }
});
test('a desk before the nearer place covers them up to the chest: the farther one, which shows more of them', async () => {
  const w = await stay(TWO, OUTSIDE), a: V = [4.1, 1.3, 4.7], b: V = [4.1, 1.3, .1]; places(w, [a, b]); w.again(); assert.deepEqual(w.at(), a);
  w.boxes.push([2.8, 0, 3.0, 5.4, 1.35, 3.1]); assert.ok(whole(w, 'ada') && whole(w, 'bo')); w.again(); assert.deepEqual(w.at(), b); w.close();
});
test('they go apart till their heads leave the picture: one cut to a place that has both whole', async () => {
  const w = await stay(TWO, OUTSIDE); w.play(12); w.put('ada', [.7, 2.4], [3, 2.4]); w.put('bo', [5.4, 2.4], [3, 2.4]); assert.equal(cuts(w.play(14)).length, 1); assert.ok(whole(w, 'ada') && whole(w, 'bo')); w.close();
});
test('nobody can be seen from anywhere, or one of them never: a place in the room stands, and the picture does not cut on and on', async () => {
  for (const all of [true, false]) { const w = await stay(TWO, OUTSIDE), hidden = (all ? ['ada', 'bo'] : ['bo']).map((id) => headOf(w.frame[id]!.p)); w.inner.rendered.reach = (a, c) => (hidden.some((h) => Math.hypot(c[0]! - h[0]!, c[2]! - h[2]!) < .4) ? 0 : reach(w.boxes, a, c)); w.again();
    assert.ok(w.inside(w.at())); assert.deepEqual(cuts(w.play(90)), [], `all ${all}`); assert.ok(all || whole(w, 'ada')); w.close(); }
});
test('somebody is hidden from everywhere: the place stands, a better one is asked for again every 10 s, and taken once there is one', async () => {
  const w = await stay({ ada: TWO.ada! }, OUTSIDE), inner = w.inner.stay as unknown as { places(...a: unknown[]): Generator }, own = inner.places.bind(inner); let asked = 0, dark = false; inner.places = (...a) => { asked++; return own(...a); };
  w.play(5); const plain = w.inner.rendered.reach; w.inner.rendered.reach = (a, b) => (dark && Math.hypot(b[0]! - w.frame.ada!.p[0]!, b[2]! - w.frame.ada!.p[2]!) < .4 ? 0 : plain(a, b)); dark = true; asked = 0;
  assert.deepEqual(cuts(w.play(60)), []); assert.ok(asked >= 4 && asked <= 6, `${asked}`); dark = false; const p = w.at(), h = w.frame.ada!.p; w.put('zed', [(h[0]! + p[0]!) / 2, (h[2]! + p[2]!) / 2], [60, 60]); assert.equal(cuts(w.play(14)).length, 1); assert.ok(w.sees(w.at(), 'ada')); w.close();
});
test('they walk out of the room: at the picture that shows none of them any more, not on an empty room for longer, the picture is where they are, with a cut; the planner films again', async () => {
  const w = await stay(TWO, [-9, 1.6, 6]); w.play(12); const asked = w.planner.asked; w.put('ada', [-9, 2.4], [-8, 2.4], 'walk'); w.put('bo', [-8, 2.4], [-9, 2.4], 'walk'); const t = clock, rows = w.play(12), at = cuts(rows);
  assert.ok(w.planner.asked > asked); assert.ok(at[0]! - t <= .2, `${at[0]! - t}`); assert.ok(rows.filter((r) => r.t > at[0]!).every((r) => !w.inside(r.pose.position))); assert.equal(at.length, 1); w.close();
});
test('all go out of the room and come back after 1 to 6 s, once and again: no picture is shown for less than 3 s', async () => {
  const DOORSIDE: Who = { ada: { at: [1, 1.1], to: [1, 2.1] }, bo: { at: [1, 2.1], to: [1, 1.1] } }; let left = 0;
  for (let k = 0; k < 10; k++) for (const gone of [1.2, 1.8, 2.6, 3.4, 4.5, 6]) for (const home of [.6, 8]) {
    const w = await stay(DOORSIDE, [-9, 1.6, 6]); w.play(12 + k / 10); const rows: ReturnType<typeof w.play> = [];
    for (let n = 0; n < 2; n++) { for (const id of Object.keys(DOORSIDE)) w.put(id, [-.9, id === 'ada' ? 1.1 : 1.9], [-3, 1.5], 'walk'); rows.push(...w.play(gone)); for (const [id, x] of Object.entries(DOORSIDE)) w.put(id, x.at, x.to); rows.push(...w.play(home)); }
    rows.push(...w.play(6)); const at = cuts(rows); left += at.length; assert.ok(at.every((c, i) => !i || c - at[i - 1]! >= 2.95), `${k}, out for ${gone} s, in for ${home}: ${at.map((c) => (c - rows[0]!.t).toFixed(2))}`); assert.ok(w.inside(w.at()), 'back in the room at the end'); w.close(); }
  assert.ok(left > 0, 'it is left');
});
test('all go out of the room and stand where no place shows them: no cut to a place that shows nobody, the empty room is left after some 10 s, and that place is not taken later either', async () => {
  const DOORSIDE: Who = { ada: { at: [1, 1.1], to: [1, 2.1] }, bo: { at: [1, 2.1], to: [1, 1.1] } };
  for (let k = 0; k < 10; k++) { const w = await stay(DOORSIDE, [-9, 1.6, 6]); for (const [x, z, X, Z] of [[-16, 0, -15.8, 4], [-12.2, 0, -12, 4], [-16, 0, -12, .2], [-16, 3.8, -12, 4]]) w.boxes.push([x!, 0, z!, X!, 4, Z!]); w.boxes.push([-16, 4, 0, -12, 4.2, 4]);
    w.play(12 + k / 10); const t = clock, rows: ReturnType<typeof w.play> = []; for (const x of [-5, -10, -14]) { for (const id of Object.keys(DOORSIDE)) w.put(id, [x, id === 'ada' ? 1.4 : 2.4], [x, id === 'ada' ? 2.4 : 1.4], 'idle'); rows.push(...w.play(x > -14 ? .05 : 40)); }
    const at = cuts(rows).map((c) => c - t); assert.ok(at[0]! >= 9 && at[0]! <= 12.1, `${k}: ${at.map((c) => c.toFixed(2))}`);
    assert.ok(rows.filter((r) => r.cut).slice(1).every((r) => Object.keys(DOORSIDE).some((id) => w.sees(r.pose.position, id))), `${k}: every later cut shows one of them`); assert.equal((w.inner.stay.staying as unknown as { room: unknown }).room, null, 'the planner has it'); w.close(); }
});
test('all are back in the room while the picture taken instead shows none of them: the room is back after 2 to 2.5 s', async () => {
  for (let k = 0; k < 10; k++) { const w = await stay(TWO, [-9, 1.6, 6]); w.play(12 + k / 10); for (const id of Object.keys(TWO)) w.put(id, [-4, id === 'ada' ? 1.1 : 1.9], [-6, 1.5], 'walk'); const rows = w.play(2.2); for (const [id, x] of Object.entries(TWO)) w.put(id, x.at, x.to);
    rows.push(...w.play(6)); const at = cuts(rows); assert.equal(at.length, 2, `${k}`); assert.ok(!Object.keys(TWO).some((id) => w.sees([-9, 1.6, 6], id)), 'the planner sees none of them'); assert.ok(at[1]! - at[0]! >= 1.95 && at[1]! - at[0]! <= 2.5, `${k}: ${(at[1]! - at[0]!).toFixed(2)}`); w.close(); }
});
test('the planner makes cuts of its own while they are out: the room is not back within 2 s of one', async () => {
  let own = 0; for (let k = 0; k < 40; k++) { const w = await stay(TWO, [-9, 1.6, 6]), stage = w.inner.stage, shot = stage.shot.bind(stage); let next = Infinity;
    stage.shot = (...a) => { const s = shot(...a); if (s?.pose && clock >= next) { (s.pose as { cut?: boolean }).cut = true; next = clock + 4; own++; } return s; };
    w.play(12); for (const id of Object.keys(TWO)) w.put(id, [-4, id === 'ada' ? 1.1 : 1.9], [-6, 1.5], 'walk'); next = clock + 4; const rows = w.play(4 + k / 10); for (const [id, x] of Object.entries(TWO)) w.put(id, x.at, x.to); rows.push(...w.play(8));
    const at = cuts(rows); assert.ok(at.every((c, i) => !i || c - at[i - 1]! >= 1.95), `${k}: ${at.map((c) => (c - rows[0]!.t).toFixed(2))}`); assert.ok(w.inside(w.at()), `${k}: back in the room at the end`); w.close(); }
  assert.ok(own >= 40);
});
test('all are gone from a room its picture was only just taken of: it stands 2 s, then it is left', async () => {
  for (let k = 0; k < 20; k++) { const w = await stay(TWO, [-9, 1.6, 6]); w.play(12); w.again(); const taken = w.inner.stay as unknown as { cutAt: number }; w.play(k / 10); const c = taken.cutAt; assert.ok(w.inside(w.at()));
    for (const id of Object.keys(TWO)) w.put(id, [-3, id === 'ada' ? 3 : 4], [-9, 3], 'walk'); const t = clock, at = cuts(w.play(6)); assert.ok(at.length >= 1 && at[0]! - c >= 1.95 && at[0]! <= Math.max(c + 2, t) + .3, `${k}: ${(at[0]! - c).toFixed(2)} s after the cut, ${(at[0]! - t).toFixed(2)} s after they left`); w.close(); }
});
test('they are somewhere else from one picture to the next, a viewer jumps ahead in the past say: the old place goes at once, indoors and outdoors', async () => {
  const spots: V[] = [[3.4, 2.4], [30, 30], [30, 90], [42, 30]];
  for (const a of spots) for (const b of spots) { if (a === b) continue; const at = (p: V): Who => ({ ada: { at: [p[0]!, p[1]!], to: [p[0]! + 1.4, p[1]!] }, bo: { at: [p[0]! + 1.4, p[1]!], to: [p[0]!, p[1]!] } });
    const w = await stay(at(a), [a[0]!, 1.6, a[1]! + 8]); w.play(12); w.planner.eye = [b[0]!, 1.6, b[1]! + (b === spots[0] ? 2 : 8)]; for (const [id, x] of Object.entries(at(b))) w.put(id, x.at, x.to); const t = clock, rows = w.play(3), c = cuts(rows);
    assert.ok(c.length && c[0]! - t <= .3, `${a} to ${b}: ${c.map((x) => (x - t).toFixed(2))}`); assert.ok(rows.filter((r) => r.t - t > .3).every((r) => ['ada', 'bo'].some((id) => w.sees(r.pose.position, id))), `${a} to ${b}: one of them is seen`); w.close(); }
});
test('two ride off and get out elsewhere: their old place is not shown again, one of them is seen, and no two cuts come within 2 s', async () => {
  const LAWN2: Who = { ada: { at: [30.8, 30], to: [32, 30] }, bo: { at: [32, 30], to: [30.8, 30] } };
  for (let k = 0; k < 12; k++) { const w = await stay(LAWN2, [30.8, 1.6, 40]), hints = w.b.hints!; let car: { id: string; p: V; yaw: number } | null = null; w.b.hints = () => ({ ...hints(), carriers: car ? [car] : [] }) as never; w.play(12);
    const t0 = clock; let rode = false; w.play(10 + k / 10, () => { const x = 30.8 + 4 * (clock - t0); car = { id: 'car', p: [x + .4, 0, 30], yaw: 0 }; Object.keys(LAWN2).forEach((id, i) => w.put(id, [x + i * .8, 30], [x + 9, 30])); rode ||= w.inner.framing?.path === 'ride'; }); assert.ok(rode, 'it is shown as a ride');
    car = null; const x = 30.8 + 4 * (clock - t0); w.planner.eye = [x + .8, 1.6, 40]; const out = clock, takes = .3 + k / 8, rows = w.play(12, () => { const part = Math.min(1, (clock - out) / takes); Object.keys(LAWN2).forEach((id, i) => w.put(id, [x + i * 1.6, 30 + 2 * part], part < 1 ? [x + i * 1.6, 40] : [x + 1.6 - i * 1.6, 32], part < 1 ? 'walk' : 'idle')); }), at = cuts(rows);
    assert.ok(apartBy(at, 1.95), `${k}: ${at.map((c) => (c - rows[0]!.t).toFixed(2))}`); assert.ok(rows.slice(4).every((r) => Object.keys(LAWN2).some((id) => w.sees(r.pose.position, id)) && Math.hypot(r.pose.position[0]! - x, r.pose.position[2]! - 32) < 15), `${k}: near them`); w.close(); }
});
/** Two on the lawn beside a ride that stands there. From `walks` s on Ada gets in, in 3 s; Bo goes a way of their own (seconds, x, z), and the
 *  ride moves by `drives` (m, by seconds). The page knows a second ahead. When the ride's shot begins; the cuts; and whom the camera is on. */
async function gettingIn(bo: (s: number) => [number, number], seconds: number, drives: (s: number) => number = () => 0, knows = true, cy: ((s: number) => [number, number]) | null = null) {
  const w = await stay({ ada: { at: [30, 34], to: [31, 34] }, bo: { at: [31, 34], to: [30, 34] }, ...(cy ? { cy: { at: [30.5, 35] as [number, number], to: [30.5, 34] as [number, number] } } : {}) }, [30, 1.6, 44]), hints = w.b.hints!, seat = 30; let from = Infinity;
  const at = (id: string, t: number): V => { const s = t - from; if (id === 'ride') return [seat + drives(Math.max(0, s)), seat]; if (s < 0) return id === 'ada' ? [30, 34] : id === 'bo' ? [31, 34] : [30.5, 35]; const [x, z] = (id === 'cy' ? cy! : bo)(s); return id === 'ada' ? [seat + drives(s), Math.max(seat, 34 - 1.34 * s)] : [z === seat ? x + drives(s) : x, z]; };
  const who = cy ? ['ada', 'bo', 'cy'] : ['ada', 'bo'], ids = [...who, 'ride'], tracks = () => Object.fromEntries(ids.map((id) => [id, Array.from({ length: 24 }, (_, i) => { const t = clock + (i - 2) / 20, p = at(id, t); return [100 + t * 20, p[0]! * 1000, 0, p[1]! * 1000]; })]));
  w.b.hints = () => ({ ...hints(), carriers: [{ id: 'ride', p: [at('ride', clock)[0], 0, seat], yaw: 0 }], chunks: knows ? [{ fromTick: 0, toTick: 100 + (clock + 1) * 20, take: { startTick: 0, tracks: tracks() } }] : [] }) as never;
  w.play(20); from = clock; let rides: number | null = null; const focus: string[] = [];
  const rows = w.play(seconds, () => { for (const id of who) { const p = at(id, clock); w.put(id, p, [p[0]! + 1, p[1]!], 'walk'); } if (w.inner.framing?.path === 'ride') rides ??= clock - .05 - from; focus.push(w.inner.stay.staying?.focus ?? ''); });
  const last = w.inner.framing?.path; w.close(); return { rides, last, cuts: cuts(rows).map((t) => t - from), focus };
}
/** The last of them is in after so many seconds. */
const comesIn = (s: number): [number, number] => [30.4, Math.max(30, 36 - 1.2 * s)], IN = 5, late = (s: number): [number, number] => [30.4, Math.max(32.5, 36 - .6 * s)];
test('one of two sits in a ride and the other still comes: the picture stays on the ground with that one; the ride is shown when both are in, and no picture before it stood less than 4 s', async () => {
  const r = await gettingIn(comesIn, 14); assert.equal(r.focus[80], 'bo'); assert.ok(r.rides! >= IN - .5 && r.rides! < IN + 4, `the ride's shot after ${r.rides} s`);
  assert.ok(r.cuts.length <= 2 && r.cuts.every((t, i) => !i || t - r.cuts[i - 1]! >= 3.95), `cuts at ${r.cuts}`);
});
test('it sets off before both are in, or as soon as they are: the ride is shown then, and what was cut to just before stands 2.5 s all the same', async () => {
  for (const [bo, at, fast] of [[late, 5, 2], [late, 5, .4], [comesIn, IN, 1], [comesIn, 3.2, 1]] as const) { const r = await gettingIn(bo, 14, (s) => Math.max(0, s - at) * fast);
    assert.ok(r.rides! >= at - 1.1 && r.rides! < at + 2.1, `sets off after ${at} s: ${r.rides}`); if (at !== IN || bo === late) assert.equal(r.focus.at(-1), 'ada'); assert.ok(r.cuts.every((t, i) => !i || t - r.cuts[i - 1]! >= 2.45), `cuts at ${r.cuts}`); }
});
test('the other stops at its very door and does not get in: when it leaves, the picture goes with who sits in it', async () => {
  for (const off of [.7, .9, 1.1]) for (const fast of [1, 3]) { const r = await gettingIn((s) => [30, Math.max(30 + off, 36 - 1.2 * s)], 24, (s) => Math.max(0, s - 10) * fast);
    assert.equal(r.focus.at(-1), 'ada', `${off} m off`); assert.ok(r.rides !== null && r.rides < 12.1, `${off} m off: the ride's shot after ${r.rides} s`); assert.equal(r.last, 'ride', `${off} m off`); assert.ok(r.cuts.every((t, i) => !i || t - r.cuts[i - 1]! >= 2.45), `cuts at ${r.cuts}`); }
});
test('a second one stops at its door while a third still comes, and gets in or not: when it leaves, the picture goes with who sits in it', async () => {
  for (const off of [.7, 1]) for (const [x, end] of [[29.6, 30], [29.2, 30.9], [27, 24]] as const) for (const slow of [.7, 1]) {
    const r = await gettingIn((s) => [30, Math.max(30 + off, 36 - 1.2 * s)], 26, (s) => Math.max(0, s - 13) * 2, true, (s) => [x, Math.max(end, 37 - slow * s)]), what = `${off} m off, the third to ${x}, ${end} at ${slow} m/s`;
    assert.equal(r.last, 'ride', what); assert.notEqual(r.focus.at(-1), 'bo', what); assert.ok(r.cuts.every((t, i) => !i || t - r.cuts[i - 1]! >= 2.45), `${what}: cuts at ${r.cuts}`); }
});
test('the other stops on the way, turns away or never came, or the page knows nothing ahead: the ride is shown all the same', async () => {
  const cases: [string, (s: number) => [number, number], boolean][] = [['stops', (s) => [30.4, Math.max(33, 36 - 1.2 * s)], true], ['goes away', (s) => [30.4, 34 + s], true], ['stands there', () => [31, 34], true], ['not known', late, false]];
  for (const [what, bo, knows] of cases) { const r = await gettingIn(bo, 14, () => 0, knows); assert.ok(r.rides !== null && r.rides < 8.5, `${what}: ${r.rides}`); assert.ok(r.cuts.every((t, i) => !i || t - r.cuts[i - 1]! >= 1.95), `${what}: cuts at ${r.cuts}`); }
});
test('after a ride the planner gives nothing and there is no plain view: the ride\'s last picture does not stay, their room is shown after 2 to 3.5 s', async () => {
  for (let k = 0; k < 6; k++) { const w = await stay(TWO, [-9, 1.6, 6]), hints = w.b.hints!; let car: { id: string; p: V; yaw: number } | null = null; w.b.hints = () => ({ ...hints(), carriers: car ? [car] : [] }) as never; w.play(12);
    const t0 = clock; let rode = false; w.play(8 + k / 5, () => { const x = -60 + 4 * (clock - t0); car = { id: 'car', p: [x + .4, 0, 30], yaw: 0 }; Object.keys(TWO).forEach((id, i) => w.put(id, [x + i * .8, 30], [x + 9, 30])); rode ||= w.inner.framing?.path === 'ride'; }); assert.ok(rode, 'it is shown as a ride');
    car = null; w.inner.stage.shot = () => null as never; w.inner.stay.plainShot = () => null; for (const [id, x] of Object.entries(TWO)) w.put(id, x.at, x.to); const t = clock, rows = w.play(8), first = rows.find((r) => w.inside(r.pose.position));
    assert.ok(first && first.t - t >= 1.95 && first.t - t <= 3.5, `${k}: ${first ? (first.t - t).toFixed(2) : 'never'}`); w.close(); }
});
test('a plain view from before they were in the room does not come back when it is left: one cut, to the planner\'s picture', async () => {
  const w = await stay(TWO, [-9, 1.6, 6]); w.play(12); const on = w.inner.stay.staying as unknown as { badAt: number | null; plain: number; view: unknown }; Object.assign(on, { badAt: clock - 50, plain: clock + 1e3, view: { position: [-30, 1.6, -30], target: [-3, 1.5, 3], fov: 45 } }); w.play(1);
  w.planner.eye = [-6, 1.6, 6]; for (const id of Object.keys(TWO)) w.put(id, [-3, id === 'ada' ? 2.4 : 3.4], [-9, 3], 'walk'); const rows = w.play(5); assert.equal(cuts(rows).length, 1); assert.ok(rows.slice(4).every((r) => r.pose.position[0]! > -12), 'not the old view'); w.close();
});
test('all are out of the room for less than a second and still seen through the door: it is not left, also when one turned away or went first', async () => {
  // (two beside the door, so that the scene stays theirs with one inside and one out; at every moment of the look once a second)
  const DOORSIDE: Who = { ada: { at: [1, 1.1], to: [1, 2.1] }, bo: { at: [1, 2.1], to: [1, 1.1] } }, out = (w: Stage, id: string) => w.put(id, [-.9, id === 'ada' ? 1.1 : 1.9], [-3, 1.5], 'walk');
  for (let k = 0; k < 10; k++) for (const before of ['nothing', 'backs', 'one first']) for (const gone of [.4, .85]) {
    const w = await stay(DOORSIDE, [-9, 1.6, 6]); w.play(12 + k / 10); const p = w.at(); assert.ok(w.inside(p)); if (before === 'backs') for (const [id, x] of Object.entries(DOORSIDE)) w.put(id, x.at, [2 * x.at[0] - p[0]!, 2 * x.at[1] - p[2]!]); if (before === 'one first') out(w, 'ada'); if (before !== 'nothing') w.play(1.9);
    for (const id of Object.keys(DOORSIDE)) out(w, id); const t = clock, rows = w.play(gone); for (const [id, x] of Object.entries(DOORSIDE)) w.put(id, x.at, x.to); rows.push(...w.play(3)); assert.deepEqual(cuts(rows).map((c) => +(c - t).toFixed(2)), [], `${before}, out for ${gone} s, ${k}`); w.close(); }
});
// #11109: under the open sky, the same for several who stand or sit together
const LAWN: Who = { ada: { at: [30, 30], to: [31, 30] }, bo: { at: [31.6, 30], to: [30, 30] }, cy: { at: [30.8, 31.4], to: [30.8, 30] } };
test('outdoors: a group that stands together has one place that shows every head and foot, and it stands', async () => {
  const w = await stay(LAWN, [30.8, 1.6, 40]); const rows = w.play(60), late = rows.slice(20), p = late[0]!.pose; assert.ok(late.every((r) => `${r.pose.position}` === `${p.position}` && !r.cut));
  for (const id of Object.keys(LAWN)) { assert.ok(w.sees(p.position, id), id); for (const y of [0, 1.75]) assert.ok(inFrame(p as never, 16 / 9, [w.frame[id]!.p[0]!, y, w.frame[id]!.p[2]!] as never), `${id} at ${y} m`); }
  assert.ok(Object.keys(LAWN).filter((id) => w.face(p.position, id)).length >= 2, 'two faces'); w.close();
});
test('outdoors: somebody steps before one of them and stays: after 3 to 4 s one cut to a place that shows all; who only passes is no reason', async () => {
  for (const stays of [false, true]) { const w = await stay(LAWN, [30.8, 1.6, 40]); w.play(12); const p = w.at(), h = w.frame.ada!.p, t = clock; w.put('zed', [(h[0]! * 2 + p[0]!) / 3, (h[2]! * 2 + p[2]!) / 3], [60, 60]);
    const rows = w.play(stays ? 12 : 2); if (!stays) { w.put('zed', [60, 60], [61, 60]); rows.push(...w.play(10)); }
    const at = cuts(rows); assert.equal(at.length, stays ? 1 : 0); if (stays) { assert.ok(at[0]! - t >= 3 && at[0]! - t <= 4.5, `${at[0]! - t}`); for (const id of Object.keys(LAWN)) assert.ok(w.sees(w.at(), id), id); } w.close(); }
});
test('outdoors: a fourth steps up to the group: in the picture with them already, whole and hidden by nothing, is no cut; else one, to a place that shows all four', async () => {
  let shown = 0, not = 0; for (let k = 0; k < 24; k++) {
    const w = await stay(LAWN, [30.8, 1.6, 40]); w.play(15); const a = k * Math.PI / 12; w.put('dee', [30.8 + 1.5 * Math.cos(a), 30.5 + 1.5 * Math.sin(a)], [30.8, 30.5], 'idle');
    const all = [...Object.keys(LAWN), 'dee'], were = all.every((id) => whole(w, id)), rows = w.play(30), n = cuts(rows).length; were ? shown++ : not++;
    if (were) assert.equal(n, 0, `at ${k * 15} degrees`); else { assert.equal(n, 1, `at ${k * 15} degrees`); for (const id of all) assert.ok(whole(w, id), `${id} at ${k * 15} degrees`); }
    w.close(); }
  assert.ok(shown > 5 && not > 2, `${shown} ${not}`);
});
test('outdoors: one of the group goes to work 12 m off: the picture stays by those who are together, and near', async () => {
  const w = await stay(LAWN, [30.8, 1.6, 40]); w.play(12); w.put('cy', [30.8, 43], [30.8, 60], 'paint'); w.play(12); const p = w.at(); for (const id of ['ada', 'bo']) assert.ok(w.sees(p, id), id); assert.ok(Math.hypot(p[0]! - 30.8, p[2]! - 30) < 7, `${p}`); w.close();
});
/** How much of a body shows past the others (0 to 1): points up and across it; a body is .15 m round at the head, .24 at the trunk, .17 at the legs. */
const shown = (w: Awaited<ReturnType<typeof stay>>, p: V, id: string) => {
  const wide = (y: number) => y > 1.45 ? .15 : y > .85 ? .24 : .17, e = w.frame[id]!.p, dx = e[0]! - p[0]!, dz = e[2]! - p[2]!, L = dx * dx + dz * dz, l = Math.sqrt(L); let n = 0, free = 0;
  for (let y = .1; y < 1.75; y += .1) for (const x of [-.9, -.45, 0, .45, .9]) {
    const qx = dx - dz / l * wide(y) * x, qz = dz + dx / l * wide(y) * x;
    n++; free += +!Object.entries(w.frame).some(([o, { p: b }]) => { const bx = b[0]! - p[0]!, bz = b[2]! - p[2]!, k = (bx * qx + bz * qz) / L, h = p[1]! + (y - p[1]!) * k; return o !== id && k > 0 && k < 1 && h > 0 && h < 1.75 && Math.hypot(qx * k - bx, qz * k - bz) < wide(h); });
  }
  return free / n;
};
/** A dance as it was: four in a square, each turned to its middle. */
const SQUARE: Who = { ada: { at: [18.13, 45.98], to: [17.53, 45.77] }, bo: { at: [17.74, 45.17], to: [17.53, 45.77] }, cy: { at: [16.93, 45.56], to: [17.53, 45.77] }, dov: { at: [17.32, 46.37], to: [17.53, 45.77] } };
test('outdoors: of places as good, the one that shows the face of who speaks; it alone is no reason for a cut', async () => {
  const w = await stay(SQUARE, [17.5, 1.6, 56]), ids = Object.keys(SQUARE), find = () => { const g = (w.inner.stay as unknown as { find(...a: unknown[]): Generator<undefined, { pose: { position: V }; seen: number }> }).find(-1, ids, 16 / 9); for (;;) { const n = g.next(); if (n.done) return n.value; } };
  for (const id of ids) { w.says(id); w.play(2); const top = find(); assert.equal(top.seen, 4, id); assert.ok(w.face(top.pose.position, id), id); }
  w.play(12); let n = 0; for (const id of ids) { w.says(id); n += cuts(w.play(8)).length; } assert.equal(n, 0); w.close();
});
test('outdoors: four in a square, each of them shows, at least three quarters of the body', async () => {
  const w = await stay(SQUARE, [17.5, 1.6, 56]), p = w.at(); for (const id of Object.keys(SQUARE)) assert.ok(w.sees(p, id) && shown(w, p, id) >= .75, `${id} ${shown(w, p, id).toFixed(2)}`);
  // (of all those places only the likeliest are looked at: three lines of sight for each of them, here from one place)
  let lines = 0; const r = w.inner.rendered, ray = r.reach; r.reach = (a, c) => { lines++; return ray(a, c); }; for (const _ of (w.inner.stay as unknown as { find(...a: unknown[]): Generator }).find(-1, Object.keys(SQUARE), 16 / 9)); assert.ok(lines > 0 && lines <= 36, `${lines} lines of sight`); w.close();
});
test('outdoors: two at a table and a row of four are shown no worse than from half as many places', async () => {
  const ROW: Who = Object.fromEntries(['ada', 'bo', 'cy', 'dov'].map((id, i) => [id, { at: [30 + i * .8, 30], to: [30 + i * .8, 33] }])), TABLE: Who = { ada: { at: [30, 30], to: [31.4, 30] }, bo: { at: [31.4, 30], to: [30, 30] } };
  for (const [who, activity] of [[TABLE, 'sit'], [ROW, 'paint']] as const) {
    const w = await stay(who, [30.8, 1.6, 40]); for (const [id, x] of Object.entries(who)) w.put(id, x.at, x.to, activity);
    const s = w.inner.stay as unknown as { places(...a: unknown[]): Generator<undefined, unknown[]>; staying: { room: { seen: number; worth: number } } }, all = s.places;
    w.again(); const is = { ...s.staying.room }, p = w.at(), least = Math.min(...Object.keys(who).map((id) => shown(w, p, id)));
    s.places = function* (...a) { return (yield* all.apply(s, a)).filter((_, i) => i % 2 === 0); }; w.again(); const was = s.staying.room, q = w.at();
    assert.equal(is.seen, Object.keys(who).length); assert.ok(is.seen >= was.seen && is.worth >= was.worth); assert.ok(least >= Math.min(...Object.keys(who).map((id) => shown(w, q, id))) - .01, `${least}`); w.close();
  }
});
test('outdoors: they all walk off: after 3 to 4 s the planner\'s picture, and that jump is a cut though the planner calls it none', async () => {
  const w = await stay(LAWN, [30.8, 1.6, 40]); w.play(12); const p = w.at(), t = clock; for (const [id, x] of Object.entries(LAWN)) w.put(id, x.at, x.to, 'walk');
  const rows = w.play(12), jumps = rows.filter((r, i) => i && Math.hypot(...r.pose.position.map((x, k) => x - rows[i - 1]!.pose.position[k]!)) > .5); assert.equal(jumps.length, 1); assert.ok(jumps[0]!.cut, 'marked'); assert.ok(jumps[0]!.t - t >= 3 && jumps[0]!.t - t <= 4.5, `${jumps[0]!.t - t}`);
  assert.deepEqual(cuts(rows), [jumps[0]!.t]); assert.notDeepEqual(w.at(), p); w.close();
});
test('outdoors: behind a wall is no place', async () => {
  const w = await stay({ ada: LAWN.ada!, bo: LAWN.bo! }, [30.8, 1.6, 40]); w.boxes.push([20, 0, 31, 42, 3, 31.2]); w.again(); const p = w.at(); assert.ok(w.sees(p, 'ada') && w.sees(p, 'bo'), `${p}`); assert.ok(p[2]! < 31, `${p}`); w.close();
});
/** Broadcast chooses by itself, and the planner's stand-in films the group from `eye`; `beat`: what kind of picture it says that is. */
async function alone(who: Who, eye: V, outdoors = true) {
  const w = await stay(who, eye); delete w.frame.far; const stage = w.inner.stage, shot = stage.shot.bind(stage), beat = { kind: 'scene', wide: false, cut: false }; channels.automatic(); (w.inner.stay as unknown as { outdoors: boolean }).outdoors = outdoors;
  stage.shot = (...a) => { const s = shot(...a) as ReturnType<typeof shot> & { beat: object; pose: { cut: boolean } }; s.beat = { ...s.beat, kind: beat.kind, wide: beat.wide }; if (beat.cut) { s.pose.cut = true; beat.cut = false; } return s; };
  beat.wide = true; beat.cut = true; const rows = w.play(3); return { w, beat, rows, count: (id: string) => w.sees(w.at(), id) };
}
test('automatic, the planner cuts to a group outdoors from behind two of them: one cut, to the place that shows all, and it stands; the same people in another framing are no reason to leave it', async () => {
  const { w, beat, rows } = await alone(LAWN, [30.8, 1.6, 33]); assert.equal(cuts(rows).length, 1, `${cuts(rows)}`); const p = w.at(); assert.notDeepEqual(p, [30.8, 1.6, 33]); for (const id of Object.keys(LAWN)) assert.ok(w.sees(p, id), id);
  beat.wide = false; beat.cut = true; assert.deepEqual(cuts(w.play(2.5)), []); assert.deepEqual(w.at(), p);
  // (one of them alone: the planner's, with a cut)
  beat.kind = 'soul'; const next = w.play(2); assert.equal(cuts(next).length, 1); assert.deepEqual(w.at(), [30.8, 1.6, 33]); w.close();
});
test('automatic: a picture of the planner that shows them as well stays the planner\'s; so does one it glides to, one of who walks, and all where this is off', async () => {
  const { w } = await alone(LAWN, [30.8, 1.6, 40]), best = w.at(); w.close(); const good = await alone(LAWN, best, false); places(good.w, [[30.8, 1.6, 33]], [30.8, 1, 30.5]); (good.w.inner.stay as unknown as { outdoors: boolean }).outdoors = true; good.beat.wide = false; good.beat.cut = true; good.w.play(2); assert.deepEqual(good.w.at(), best); good.w.close();
  const off = await alone(LAWN, [30.8, 1.6, 33], false); assert.deepEqual(off.w.at(), [30.8, 1.6, 33]);
  (off.w.inner.stay as unknown as { outdoors: boolean }).outdoors = true; off.beat.wide = false; off.w.play(3); assert.deepEqual(off.w.at(), [30.8, 1.6, 33], 'no cut'); off.w.close();
  const go = await alone(LAWN, [30.8, 1.6, 33], false); for (const [id, x] of Object.entries(LAWN)) go.w.put(id, x.at, x.to, 'walk'); (go.w.inner.stay as unknown as { outdoors: boolean }).outdoors = true; go.beat.wide = false; go.beat.cut = true; go.w.play(3); assert.deepEqual(go.w.at(), [30.8, 1.6, 33], 'they walk'); go.w.close();
});
test('automatic is as it was: the place for a group outdoors is switched off there', async () => {
  const w = await stay(LAWN, [30.8, 1.6, 40]); assert.equal((w.inner.stay as unknown as { outdoors: boolean }).outdoors, false); w.close();
});
test('outdoors: a third is there but hidden, and the two who stand take a step at the same moment: the place is not given up for it', async () => {
  const PAIR: Who = { ada: { at: [30, 30], to: [31.4, 30] }, bo: { at: [31.4, 30], to: [30, 30] } };
  for (let k = 0; k < 20; k++) { // (at every moment of the look once a second)
    const w = await stay(PAIR, [30.7, 1.6, 40]); w.play(12 + k / 20); const p = w.at(), behind = (s: number): [number, number] => [30.7 + (30.7 - p[0]!) * s, 30 + (30 - p[2]!) * s], [x, z] = behind(.35);
    w.put('dee', behind(.5), [30.7, 30], 'idle'); w.boxes.push([x - .3, 0, z - .3, x + .3, 2.2, z + .3]); assert.ok(!w.sees(p, 'dee')); w.play(4);
    for (const id of ['ada', 'bo']) w.frame[id]!.activity = 'walk'; const t = clock, rows = w.play(.8); for (const id of ['ada', 'bo']) w.frame[id]!.activity = 'idle'; rows.push(...w.play(4)); const at = cuts(rows);
    assert.ok(at.every((c, i) => !i || c - at[i - 1]! >= 3), `${k}: ${at.map((c) => (c - t).toFixed(2))}`); w.close(); }
});
test('outdoors: two who stand take steps again and again: the place is not given up for it; they go: it is, after 3 to 4 s', async () => {
  const PAIR: Who = { ada: { at: [30, 30], to: [31.4, 30] }, bo: { at: [31.4, 30], to: [30, 30] } };
  for (let k = 0; k < 20; k++) for (const [step, stand] of [[.5, .5], [.8, 4.2]] as const) {
    const w = await stay(PAIR, [30.7, 1.6, 40]); w.play(12 + k / 20); const rows: ReturnType<typeof w.play> = [], set = (a: string) => { for (const id of ['ada', 'bo']) w.frame[id]!.activity = a; };
    for (let s = 0; s < 15; s += step + stand) { set('walk'); rows.push(...w.play(step)); set('idle'); rows.push(...w.play(stand)); }
    assert.deepEqual(cuts(rows), [], `${k}: ${step} s of walking, ${stand} s of standing`);
    set('walk'); const t = clock, gone = cuts(w.play(6))[0]! - t; assert.ok(gone >= 3 && gone <= 4.2, `${k}: left after ${gone}`); w.close(); }
});
test('automatic: somebody steps before them and stays: after 3 to 4 s the planner\'s picture, with a cut; another kind of shot between ends the place', async () => {
  const { w, beat } = await alone(LAWN, [30.8, 1.6, 33]), p = w.at(), t = clock; for (const [i, id] of Object.keys(LAWN).entries()) { const h = w.frame[id]!.p; w.put('z' + i, [(h[0]! + p[0]!) / 2, (h[2]! + p[2]!) / 2], [60, 60]); }
  const at = cuts(w.play(6)); assert.ok(at[0]! - t >= 3 && at[0]! - t <= 4.5, `${at.map((x) => x - t)}`); assert.deepEqual(w.at(), [30.8, 1.6, 33]); w.close();
  const v = await alone(LAWN, [30.8, 1.6, 33]), g = v.w.inner.stay as unknown as { group: { at: unknown; asked: number } }; assert.ok(g.group.at); g.group.asked -= 1; v.w.play(.05); assert.ok(!g.group?.at); v.w.close();
});
test('outdoors: who walks, and who is alone, stays the planner\'s', async () => {
  for (const [who, activity] of [[LAWN, 'walk'], [{ ada: LAWN.ada! }, 'paint']] as const) { const w = await stay(who, [30.8, 1.6, 40]); for (const [id, x] of Object.entries(who)) w.put(id, x.at, x.to, activity); w.play(6); const n = w.planner.asked, p = w.play(10).at(-1)!.pose.position; assert.ok(w.planner.asked > n, activity); assert.ok(Math.abs(p[2]! - 40) < 1, `${p}`); w.close(); }
});
test('the indoor camera\'s place for several people at once is asked for where the page has it, and its rays and limits are put back', async () => {
  const w = await stay(TWO, OUTSIDE), plans = w.map as unknown as { look: unknown; most: number; bodyView: unknown }, best: V = [4.1, 1.6, 4.4], look = () => true; plans.look = look; plans.most = 40; let asked: unknown[] = [];
  plans.bodyView = function* (...a: unknown[]) { asked = a; yield; (a[6] as { best: unknown }).best = { shot: { kind: 'hold', anchor: best, fov: 50 }, fill: .5, kind: 'corner' }; };
  w.again(); assert.deepEqual(w.at(), best); assert.equal((asked[1] as V[]).length, 2); assert.equal(plans.look, look); assert.equal(plans.most, 40); w.close();
});
test('the place is judged once a second, on a page that does not keep time once in two, and never on a ride', async () => {
  const run = async (slow: boolean, away = false) => { const w = await stay(TWO, OUTSIDE); w.play(4); w.pace.on = !slow; w.play(2); const r = w.inner.rendered, drawn = r.drawn.bind(r); let looks = 0; r.drawn = (go) => { if (new Error().stack!.includes('roomShot')) looks++; return drawn(go); };
    if (away) w.b.hints = () => ({ soulEntity: () => null, eden: false, past: false, carriers: [{ p: [4, 0, 2.4], yaw: 0 }] }); w.play(20); w.close(); return looks; };
  const fast = await run(false), slow = await run(true); assert.ok(fast >= 18 && fast <= 20, `${fast}`); assert.ok(slow >= 9 && slow <= 10, `${slow}`); assert.equal(await run(true, true), 0);
});

// a page without a map (or a roof that is no room): the planner's view, and the plain one by rays
test('no map: the planner films through the open door; it shuts: within 5 s the picture is under their roof, and stays there', async () => {
  const w = await stay(TWO, OUTSIDE, false); w.play(12); w.boxes.push(DOOR); const rows = w.play(60), late = rows.slice(100); assert.ok(late.every((r) => roofed(r.pose.position)));
  assert.ok(late.every((r) => w.sees(r.pose.position, 'ada') || w.sees(r.pose.position, 'bo')), 'somebody is seen'); assert.ok(late.slice(0, 200).some((r) => w.face(r.pose.position, 'ada') || w.face(r.pose.position, 'bo')), 'a face'); assert.ok(apart(cuts(rows)), `${cuts(rows)}`); w.close();
});
test('no map, the door opens and shuts again and again: the picture changes at most once in 10 s', async () => {
  const w = await stay(TWO, OUTSIDE, false); w.play(5); const rows = w.play(90, () => { const shut = Math.floor(clock / 3) % 2 === 0, at = w.boxes.indexOf(DOOR); if (shut && at < 0) w.boxes.push(DOOR); else if (!shut && at >= 0) w.boxes.splice(at, 1); });
  assert.ok(apart(cuts(rows)), `${cuts(rows)}`); w.close();
});
test('no map, two and three people talk: whoever speaks is seen, with a face, and nobody stands before them', async () => {
  for (const who of [TWO, THREE]) for (const id of Object.keys(who)) {
    const w = await stay(who, OUTSIDE, false); w.says(id); w.play(2); w.boxes.push(DOOR); w.play(6, () => w.says(id)); const p = w.play(1, () => w.says(id)).at(-1)!.pose.position;
    assert.ok(roofed(p) && w.sees(p, id) && w.face(p, id), `${Object.keys(who).length}, ${id} speaks: ${p}`); w.close();
  }
});
test('no map, a body steps before the one who speaks, in the planner\'s view too: after some seconds a place that shows them; before one who only listens it is no reason', async () => {
  // (from the south, both side on; the third comes between the camera and one of them)
  const run = async (covered: string) => { const w = await stay(TWO, [4.1, 1.5, 4.7], false); w.play(6, () => w.says('ada')); const at = w.frame[covered]!.p; w.put('zed', [(at[0]! + 4.1) / 2, (at[2]! + 4.7) / 2], [4.1, 2.4]);
    const rows = w.play(7, () => w.says('ada')), p = rows.at(-1)!.pose.position; const r = { n: cuts(rows).length, sees: w.sees(p, 'ada'), face: w.face(p, 'ada') }; w.close(); return r; };
  assert.deepEqual(await run('ada'), { n: 1, sees: true, face: true }); assert.equal((await run('bo')).n, 0);
});
test('no map, the one who speaks has their back to the camera, and to the planner\'s: after 4 to 5 s a plain view with their face; who only listens is no reason', async () => {
  for (const id of ['ada', 'bo']) { const w = await stay({ ada: { at: [3.3, 2.4], to: [9, 2.4] }, bo: { at: [4.9, 2.4], to: [9, 2.6] } }, [.8, 1.6, 2.4], false); w.boxes.length = 0; w.play(6); const t = clock, rows = w.play(7, () => { if (id === 'ada') w.says('ada'); }), at = cuts(rows);
    if (id === 'ada') { assert.ok(at[0]! - t >= 3.9 && at[0]! - t <= 5.2, `${at.map((x) => x - t)}`); assert.ok(w.face(rows.at(-1)!.pose.position, 'ada')); } else assert.deepEqual(at, []); w.close(); }
});
test('no map, somebody steps before the plain view and stays there: within 15 s another side, and the face is seen', async () => {
  const w = await stay({ ada: TWO.ada! }, OUTSIDE, false); w.play(3); w.boxes.push(DOOR); const p = w.play(20).at(-1)!, h = w.frame.ada!.p; assert.ok(p.plain && w.sees(p.pose.position, 'ada')); const q = p.pose.position;
  w.put('zed', [h[0]! + (q[0]! - h[0]!) * .4, h[2]! + (q[2]! - h[2]!) * .4], [60, 60]); assert.ok(!w.sees(q, 'ada')); const rows = w.play(15); assert.ok(w.sees(rows.at(-1)!.pose.position, 'ada')); assert.ok(cuts(rows).length <= 1, `${cuts(rows)}`); w.close();
});
test('no map, somebody comes before the camera wherever it goes: the picture changes at most once in 10 s', async () => {
  for (const slow of [false, true]) { const w = await stay({ ada: TWO.ada! }, OUTSIDE, false); w.play(12); w.pace.on = !slow; const on = w.inner as unknown as { onScreen: { position: V } };
  const at = cuts(w.play(60, () => { const h = w.frame.ada!.p, q = on.onScreen.position; w.put('zed', [h[0]! + (q[0]! - h[0]!) * .4, h[2]! + (q[2]! - h[2]!) * .4], [60, 60]); })); assert.ok(at.length > 1 && apart(at), `slow ${slow}: ${at}`); w.close(); }
});
test('no map, nobody can be seen from anywhere: the planner\'s view, then the plain one, 10 s apart, and that stands', async () => {
  const w = await stay(TWO, OUTSIDE, false); w.play(5); const heads = ['ada', 'bo'].map((id) => headOf(w.frame[id]!.p)); w.inner.rendered.reach = (a, c) => (heads.some((h) => Math.hypot(c[0]! - h[0]!, c[2]! - h[2]!) < .5 || Math.hypot(a[0]! - h[0]!, a[2]! - h[2]!) < .5) ? 0 : reach(w.boxes, a, c));
  const rows = w.play(30), later = w.play(60); assert.ok(apart(cuts(rows)) && cuts(rows).length <= 3, `${cuts(rows)}`); assert.ok(rows.at(-1)!.plain); assert.deepEqual(cuts(later), []); w.close();
});
test('no map, walled in closely, nobody seen from anywhere: a cut is marked where the picture jumps, and nowhere else, whatever the planner calls it', async () => {
  let left = 0;
  for (const says of [true, false]) for (const eye of [[4.1, 1.6, 9], [9, 1.6, 2.4], [-3, 1.6, 6]] as V[]) {
    const w = await stay(TWO, [4.1, 1.6, -5], false), stage = w.inner.stage, shot = stage.shot; if (!says) stage.shot = (...a) => { const s = shot(...a); (s.pose as unknown as { cut: boolean }).cut = false; return s; };
    w.boxes.length = 0; w.play(12); w.planner.eye = eye; let last = w.play(3).at(-1)!.pose; const [x0, x1, z0, z1] = [2.9, 5.3, 1.2, 3.6];
    w.boxes.push([x0 - .2, 0, z0, x0, 3, z1], [x1, 0, z0, x1 + .2, 3, z1], [x0, 0, z0 - .2, x1, 3, z0], [x0, 0, z1, x1, 3, z1 + .2], [x0, 2.4, z0, x1, 2.6, z1]);
    for (const r of w.play(40)) { const d = Math.hypot(...r.pose.position.map((v, i) => v - last.position[i]!)), turned = Math.hypot(...r.pose.target.map((v, i) => v - last.target[i]!)); if (r.cut) assert.ok(d > .3 || turned > .5, `${eye} at ${r.t.toFixed(1)}: nothing jumps`); else assert.ok(d < 1, `${eye} at ${r.t.toFixed(1)}: ${d.toFixed(1)} m without a mark`); left += +(d > 1); last = r.pose; } w.close();
  }
  assert.ok(left >= 2, 'it did go to another view');
});
test('no map, a page that does not keep time: the hold looks for itself, once in two seconds and never on a ride, and still leaves a shut door; a page that does asks nothing of its own', async () => {
  const run = async (slow: boolean, away = false) => { const w = await stay(TWO, OUTSIDE, false); w.play(4); w.pace.on = !slow; const r = w.inner.rendered; let looks = 0, lists = 0; const own = () => new Error().stack!.includes('slowly');
    const drawn = r.drawn.bind(r), prepare = r.prepare.bind(r); r.drawn = (go) => { if (own()) looks++; return drawn(go); }; r.prepare = (x) => { if (own()) lists++; return prepare(x); };
    if (away) w.b.hints = () => ({ soulEntity: () => null, eden: false, past: false, carriers: [{ p: [4, 0, 2.4], yaw: 0 }] });
    w.play(20); const n = [looks, lists]; if (!away) { w.boxes.push(DOOR); assert.ok(roofed(w.play(9).at(-1)!.pose.position), `slow ${slow}`); } w.close(); return n; };
  const [looks, lists] = await run(true); assert.ok(looks! >= 7 && looks! <= 10, `${looks}`); assert.ok(lists! >= 3 && lists! <= 5, `${lists}`); assert.deepEqual(await run(false), [0, 0]); assert.deepEqual(await run(true, true), [0, 0]);
});

// #11512: the pace while the viewer stays
/** How far round the middle of these people the camera goes at each cut (degrees), and whether the lens changed on any other picture. */
const sidesOf = (w: Awaited<ReturnType<typeof stay>>, ids: string[], rows: ReturnType<typeof w.play>) => {
  const mid = [0, 2].map((a) => ids.reduce((s, i) => s + w.frame[i]!.p[a]!, 0) / ids.length), way = (p: V) => Math.atan2(p[2]! - mid[1]!, p[0]! - mid[0]!);
  return { round: rows.flatMap((r, i) => { const d = i ? way(r.pose.position) - way(rows[i - 1]!.pose.position) : 0; return i && r.cut ? [Math.abs(Math.atan2(Math.sin(d), Math.cos(d))) * 180 / Math.PI] : []; }), lens: rows.some((r, i) => i && !r.cut && (r.pose as unknown as CameraPose).fov !== (rows[i - 1]!.pose as unknown as CameraPose).fov) };
};
const HELD: [string, Who, V][] = [['two in a room', TWO, OUTSIDE], ['three in a room', THREE, OUTSIDE], ['a group outdoors', LAWN, [30.8, 1.6, 40]], ['a square outdoors', SQUARE, [17.5, 1.6, 56]]];
const paced = async (who: Who, eye: V, activity: string) => { const w = await stay(who, eye, true, 16 / 9, true); for (const [id, x] of Object.entries(who)) w.put(id, x.at, x.to, activity); return w; };
test('still or lively goes by what each of them does, whatever the director calls it: people who only sit together or listen are still, in a joint activity too; not while one dances, builds, plays, tells or walks, nor in a short break of it', async () => {
  for (const [label, phase] of [['together', 'working'], ['group', 'working'], ['resting', 'idle']]) {
    const w = await paced(SQUARE, [17.5, 1.6, 56], 'sit'), ids = Object.keys(SQUARE), still = (s: number) => { let q = false; for (let i = 0; i < s * 4; i++) { w.play(.25); q = (w.inner.stay as unknown as { quiet(c: object, now: number): boolean }).quiet({ phase, label, key: w.inner.stay.staying!.id, members: ids }, clock); } return q; };
    assert.equal(still(1), true, label);
    for (const does of ['dance', 'operate', 'play-game', 'jumping-jacks', 'tell-story', 'walk', 'carry', 'ride']) {
      w.frame[ids[1]!]!.activity = does; assert.equal(still(8), false, `${label}: ${does}`);
      w.frame[ids[1]!]!.activity = 'idle'; assert.equal(still(3), false, `${label}: a pause of ${does}`); assert.equal(still(14), true, `${label}: after ${does}`); }
    w.says(ids[0]!); assert.equal(still(1), false, label); w.close(); }
});
test('it does not go to and fro between still and lively: a sip every 10 s leaves four at a table still, a dance with short breaks stays lively', async () => {
  for (const [does, on, off, want] of [['drink', 1.5, 8.5, true], ['drink', 1.5, 7, true], ['dance', 12, 5, false], ['operate', 5, 5, false]] as const) {
    const w = await paced(SQUARE, [17.5, 1.6, 56], 'sit'), ids = Object.keys(SQUARE), seen: boolean[] = [];
    for (let i = 0; i < 90 * 4; i++) { w.frame[ids[1]!]!.activity = (i / 4) % (on + off) < on ? does : 'sit'; w.play(.25); const q = (w.inner.stay as unknown as { quiet(c: object, now: number): boolean }).quiet({ phase: 'working', label: 'group', key: w.inner.stay.staying!.id, members: ids }, clock); if (i > 25 * 4) seen.push(q); }
    assert.ok(seen.every((q) => q === want), `${does} ${on} s of ${on + off}: ${seen.filter((q, i) => i && q !== seen[i - 1]).length} changes`); w.close(); }
});
test('a talk stays lively in the pauses between its lines, and is still 30 s after the last one began', async () => {
  const w = await paced(TWO, OUTSIDE, 'sit'), ids = Object.keys(TWO), still = () => (w.inner.stay as unknown as { quiet(c: object, now: number): boolean }).quiet({ phase: 'idle', label: 'resting', key: w.inner.stay.staying!.id, members: ids }, clock), at: number[] = [];
  let last = 0; for (let k = 0; k < 5; k++) { w.says(ids[k % 2]!); last = clock; at.push(...cuts(w.play(9, () => { if (clock > last + .5) assert.equal(still(), false, `line ${k}`); }))); if (k < 4) at.push(...cuts(w.play(k % 2 ? 19 : 9, () => assert.equal(still(), false, `the pause after line ${k}`)))); }
  assert.ok(at.every((t, i) => !i || t - at[i - 1]! >= PACE.least - .1), `${at}`); w.play(last + 29 - clock, () => assert.equal(still(), false)); w.play(3); assert.equal(still(), true); w.close();
});
test('the pace: everybody still, another side of the same people about every 12 s; they do something, about every 30 s; all of them seen, and the lens changes with a cut only', async () => {
  assert.ok(PACE.quiet < PACE.least);
  for (const [name, who, eye] of HELD) for (const [activity, time] of [['idle', PACE.quiet], ['paint', PACE.least]] as const) {
    const w = await paced(who, eye, activity), ids = Object.keys(who), rows = w.play(100), at = cuts(rows), { round, lens } = sidesOf(w, ids, rows);
    assert.ok(at.length >= 2, `${name} ${at}`); assert.ok(at.every((t, i) => { const d = t - (i ? at[i - 1]! : rows[0]!.t); return d >= time - .1 && d <= time + 2; }), `${name}, ${activity}: ${at}`);
    assert.ok(round.every((d) => d >= 57), `${name}: ${round}`); assert.ok(!lens, name);
    for (const t of at) { const p = rows.find((r) => r.t === t)!.pose.position; for (const id of ids) assert.ok(w.sees(p, id), `${name}: ${id}`); assert.ok(ids.some((id) => w.face(p, id)), name); } w.close(); }
});
test('the pace: no cut in the middle of a line: it waits till the line is over, but no longer than some seconds', async () => {
  for (const long of [false, true]) { const w = await paced(TWO, OUTSIDE, 'paint'), from = clock; w.play(PACE.least - 2); w.says('ada'); const start = clock, rows = w.play(2 + PACE.pause + 3, () => { if (!long && clock >= start + 4) speakingNow.clear(); }), at = cuts(rows);
    assert.equal(at.length, 1); const t = at[0]! - from; if (long) assert.ok(t >= PACE.least + PACE.pause - .1 && t <= PACE.least + PACE.pause + 2, `${t}`); else assert.ok(t >= PACE.least + 1.9 && t <= PACE.least + PACE.pause, `${t}`); w.close(); }
});
test('the pace: two who talk keep their sides of the picture', async () => {
  const w = await paced(TWO, OUTSIDE, 'idle'); let n = 0, next = 0; const left = (p: V) => { const a = w.frame.ada!.p, b = w.frame.bo!.p; return (a[0]! - p[0]!) * (b[2]! - p[2]!) - (a[2]! - p[2]!) * (b[0]! - p[0]!) > 0; };
  const rows = w.play(200, () => { if (clock >= next) { w.says(n++ % 2 ? 'ada' : 'bo'); next = clock + 9; } }); assert.ok(cuts(rows).length >= 4); assert.equal(new Set(rows.map((r) => left(r.pose.position))).size, 1); w.close();
});
// (as on the page: the last line of each is kept while others speak)
test('the pace: two who talk keep their sides of the picture in the pauses between their lines too, by themselves and among others', async () => {
  const LAWN_TWO: Who = { ada: { at: [30, 30], to: [31.4, 30] }, bo: { at: [31.4, 30], to: [30, 30] } };
  for (const [who, eye] of [[TWO, OUTSIDE], [LAWN_TWO, [30.7, 1.6, 40]], [SQUARE, [17.5, 1.6, 56]]] as [Who, V][]) for (const pauses of [[6], [6, 19], [10, 8, 12]]) {
    const w = await paced(who, eye, 'sit'); let n = 0, next = 0; const left = (p: V) => { const a = w.frame.ada!.p, b = w.frame.bo!.p; return (a[0]! - p[0]!) * (b[2]! - p[2]!) - (a[2]! - p[2]!) * (b[0]! - p[0]!) > 0; };
    const rows = w.play(300, () => { if (clock >= next) { speakingNow.set(n % 2 ? 's_ada' : 's_bo', { colour: '', since: clock * 1000, thread: 't', text: 'a line of nine seconds' }); next = clock + 9 + pauses[n++ % pauses.length]!; } }), of = rows.filter((r, i) => i > 25 * 20 && r.t > 0); w.close();
    assert.ok(cuts(rows).length >= 5, `${pauses}: ${cuts(rows)}`); assert.equal(new Set(of.map((r) => left(r.pose.position))).size, 1, `${Object.keys(who).length} of them, pauses of ${pauses} s`);
  }
});
test('the pace: no other side shows them all, or as well: no cut; once slowly nearer, both heads whole and the lens as it is, and there it stays', async () => {
  const w = await paced(TWO, OUTSIDE, 'idle'), p = w.at() as V, wall: Box = p[2]! > 2.4 ? [0, 0, 1.9, 6, 2.6, 1.95] : [0, 0, 2.85, 6, 2.6, 2.9]; w.boxes.push(wall, [3, 0, 0, 3.05, 2.6, 5], [5.2, 0, 0, 5.25, 2.6, 5]); assert.ok(w.sees(p, 'ada') && w.sees(p, 'bo'));
  const rows = w.play(120), far = rows.map((r) => Math.hypot(...r.pose.position.map((x, i) => x - p[i]!))), step = far.slice(1).map((d, i) => Math.abs(d - far[i]!)); assert.deepEqual(cuts(rows), []); assert.ok(!sidesOf(w, ['ada', 'bo'], rows).lens);
  assert.ok(Math.max(...far) > .1, `${Math.max(...far)}`); assert.ok(Math.max(...step) < .004, `slowly: ${Math.max(...step)}`); assert.ok(step.every((d, i) => !i || Math.abs(d - step[i - 1]!) < .0002), 'it begins and ends unnoticed'); assert.ok(far.every((d, i) => !i || d >= far[i - 1]! - 1e-6), 'never back'); assert.equal(far[60 * 20], far.at(-1)); assert.equal(new Set(rows.map(() => w.inner.framing!.cut)).size, 1);
  for (const r of rows.filter((_, i) => i % 20 === 0)) for (const id of ['ada', 'bo']) { const h = headOf(w.frame[id]!.p); assert.ok(w.sees(r.pose.position, id) && [.2, -.2].every((y) => inFrame(r.pose as unknown as CameraPose, 16 / 9, [h[0]!, h[1]! + y, h[2]!])), `${id} ${r.t}`); } w.close();
});
test('the pace: nearer, but no name that can be read goes under the bar at the top of the page', async () => {
  // (as filmed: two at a table in a room, 2.5 m away; a plate hangs 23 cm over a sitter's head)
  const w = await paced(TWO, OUTSIDE, 'sit'), of = w.inner.stay as unknown as { nearer(at: object, ids: string[], aspect: number, now: number): void }, p: V = [35.12, 1.7, 10.4], to: V = [37.2, 1.142, 11.6], l = Math.hypot(...to.map((x, i) => x - p[i]!));
  const top = (q: V, h: V) => { const f = to.map((x, i) => (x - p[i]!) / l), flat = Math.hypot(f[0]!, f[2]!), d = h.map((x, i) => x - q[i]!), a = (d[0]! * f[0]! + d[2]! * f[2]!) / flat; return .5 - (d[1]! * flat - a * f[1]!) / (a * flat + d[1]! * f[1]!) / Math.tan(31.87 * Math.PI / 360) / 2; };
  w.put('ada', [36.57, 11.6], [37.8, 11.6], 'sit'); w.put('bo', [37.83, 11.6], [36.5, 11.6], 'sit'); w.boxes.length = 0; for (const id of ['ada', 'bo']) w.frame[id]!.p = [w.frame[id]!.p[0], .1, w.frame[id]!.p[2]];
  const at = { pose: { position: p, target: to, fov: 31.87 } } as { pose: object; goes?: { to: V } }; of.nearer(at, ['ada', 'bo'], 16 / 9, 0); assert.ok(at.goes, 'it goes nearer');
  for (const id of ['ada', 'bo']) { const e = w.frame[id]!.p, y = top(at.goes!.to, [e[0]!, e[1]! + 1.35 * .92 + .23, e[2]!]) * 720; assert.ok(y - 9 >= 98, `${id}: ${y.toFixed(0)} px`); } w.close();
});
test('who tells the others something: the first place shows that face, and so does the next side; nobody is hidden for it', async () => {
  for (const [ring, n] of [[1.2, 3], [1.6, 5]] as const) for (const aspect of [16 / 9, .4615]) for (const tells of ['tell-story', 'idle']) {
    const ids = ['ada', 'bo', 'cy', 'dov', 'eva'].slice(0, n), who: Who = Object.fromEntries(ids.map((id, i) => [id, { at: [30 + ring * Math.cos(i * 2 * Math.PI / n), 30 + ring * Math.sin(i * 2 * Math.PI / n)] as [number, number], to: [30, 30] as [number, number] }]));
    const w = await stay(who, [30, 1.6, 40], true, aspect, true); for (const id of ids) w.put(id, who[id]!.at, [30, 30], id === 'ada' ? tells : 'listen'); w.again(); const rows = w.play(70), at = cuts(rows);
    for (const p of [rows[0]!.pose.position, ...at.map((t) => rows.find((r) => r.t === t)!.pose.position)]) { assert.ok(w.face(p, 'ada'), `${n}, ${aspect.toFixed(2)}, ${tells}`); /* (five on a phone: no place shows more than four) */ assert.ok(ids.filter((id) => w.sees(p, id)).length >= (n === 5 && aspect < 1 ? 4 : n), `${n}, ${aspect.toFixed(2)}, ${tells}: seen`); } w.close(); }
});
test('who tells is shown from the front where the others are seen as well; not where more backs are the price', async () => {
  const into = (w: Stage, id: string, p: V) => { const e = w.frame[id]!, x = p[0]! - e.p[0]!, z = p[2]! - e.p[2]!; return (x * Math.cos(e.yaw) + z * Math.sin(e.yaw)) / Math.hypot(x, z); };
  for (const aspect of [16 / 9, .4615]) for (const tells of ['ada', 'bo', 'cy']) { // (three in a ring: half turned beside another and a back, or from the front and two cheeks)
    const ids = ['ada', 'bo', 'cy'], ring: Who = Object.fromEntries(ids.map((id, i) => [id, { at: [30 + 1.2 * Math.cos(i * 2 * Math.PI / 3), 30 + 1.2 * Math.sin(i * 2 * Math.PI / 3)] as [number, number], to: [30, 30] as [number, number] }]));
    const w = await stay(ring, [30, 1.6, 40], true, aspect, true); for (const id of ids) w.put(id, ring[id]!.at, [30, 30], id === tells ? 'tell-story' : 'listen'); w.again(); const p = w.at(); assert.ok(into(w, tells, p) > .8, `${tells} at ${aspect.toFixed(2)}: ${into(w, tells, p).toFixed(2)}`); assert.equal(ids.filter((id) => w.sees(p, id)).length, 3);
    for (const id of ids) w.put(id, ring[id]!.at, [30, 30], 'listen'); w.again(); assert.ok(ids.filter((id) => into(w, id, w.at()) > .2).length >= 2, 'nobody tells: two faces as before'); w.close(); }
  const at = (deg: number, x: number, z: number) => ({ at: [x, z] as [number, number], to: [x + Math.cos(deg * Math.PI / 180), z + Math.sin(deg * Math.PI / 180)] as [number, number] });
  const front: V = [35, 1.6, 30], half: V = [30, 1.6, 35], look: V = [30, 1.2, 30.8];
  for (const [name, bo, cy, from, to] of [['half turned, all of them', 130, 130, .2, 1], ['half turned, and two cheeks', 195, 172, -.35, .2]] as const) for (const order of [[front, half], [half, front]]) {
    const who: Who = { ada: at(30, 30, 30), bo: at(bo, 31, 31.2), cy: at(cy, 29, 31.2) }, w = await stay(who, [30, 1.6, 40], true, 16 / 9, true); for (const [id, x] of Object.entries(who)) w.put(id, x.at, x.to, id === 'ada' ? 'tell-story' : 'listen');
    assert.ok(into(w, 'ada', front) > .8 && into(w, 'ada', half) > .2 && into(w, 'ada', half) < .8); for (const id of ['bo', 'cy']) assert.ok(into(w, id, front) < -.35 && into(w, id, half) > from && into(w, id, half) < to, `${id} ${into(w, id, front).toFixed(2)} ${into(w, id, half).toFixed(2)}`);
    places(w, order, look); w.again(); assert.deepEqual(w.at(), half, name); w.close(); }
});
test('three in a small room on a phone: who tells is in the first picture, also where not all fit into it', async () => {
  for (const k of [25, 35, 65, 115]) { const c: [number, number] = [3, 2.5], r = 1.18 + .15 * (k % 3), who: Who = Object.fromEntries(['ada', 'bo', 'cy'].map((id, i) => { const a = (k * 9 + i * 120) * Math.PI / 180; return [id, { at: [c[0] + r * Math.cos(a), c[1] + r * Math.sin(a)] as [number, number], to: c }]; }));
    const w = await stay(who, [-3, 1.6, 1.2], true, .4615, true), s = w.inner.stay as unknown as { judge(v: unknown, ids: string[], a: number): { seen: number } }; for (const id of Object.keys(who)) w.frame[id]!.activity = id === 'ada' ? 'tell-story' : 'listen';
    w.again(); const v = w.play(.2).at(-1)!.pose; assert.equal(w.inner.rendered.drawn(() => s.judge(v, ['ada'], .4615).seen), 1, `ring ${k}`); w.close(); }
});
test('who tells and a listener who answers keep their sides of the picture: the front of who tells counts for the first one only', async () => {
  let all = 0, changed = 0;
  for (let k = 0; k < 12; k++) for (const aspect of [16 / 9, .4615]) { // (rings of three, each a little uneven)
    const ids = ['ada', 'bo', 'cy'], who: Who = Object.fromEntries(ids.map((id, i) => { const a = (i * 120 + 25 * Math.sin(k * 7 + i * 3)) * Math.PI / 180, r = 1.2 + .3 * Math.sin(k * 5 + i); return [id, { at: [30 + r * Math.cos(a), 30 + r * Math.sin(a)] as [number, number], to: [30, 30] as [number, number] }]; }));
    const w = await stay(who, [30, 1.6, 40], true, aspect, true); for (const id of ids) w.put(id, who[id]!.at, [30, 30], id === 'ada' ? 'tell-story' : 'listen'); w.again(); let n = 0, next = 0;
    const left = (p: V) => { const a = w.frame.ada!.p, b = w.frame.bo!.p; return (a[0]! - p[0]!) * (b[2]! - p[2]!) - (a[2]! - p[2]!) * (b[0]! - p[0]!) > 0; };
    const rows = w.play(130, () => { if (clock >= next) { speakingNow.set(n % 2 ? 's_bo' : 's_ada', { colour: '', since: clock * 1000, thread: 't', text: 'a line of nine seconds' }); next = clock + 9 + [6, 10, 8][n++ % 3]!; } });
    rows.forEach((r, i) => { if (i && r.cut) { all++; if (left(r.pose.position) !== left(rows[i - 1]!.pose.position)) changed++; } }); w.close(); }
  assert.ok(all >= 60, `${all}`); assert.ok(changed <= 1, `${changed} of ${all}`);
});
test('a newcomer is taken in while the camera turns after the others: the turn goes on, it does not stop dead', async () => {
  let taken = 0; for (let k = 0; k < 24; k++) for (const wait of [1.6, 2.2]) {
    const w = await stay(LAWN, [30.8, 1.6, 40]), ids = [...Object.keys(LAWN), 'dee'], a = k * Math.PI / 12; w.play(15); w.put('dee', [30.8 + 1.5 * Math.cos(a), 30.5 + 1.5 * Math.sin(a)], [30.8, 30.5], 'idle'); if (!ids.every((id) => whole(w, id))) { w.close(); continue; } w.play(wait);
    const from = Object.fromEntries(ids.map((id) => [id, [...w.frame[id]!.p]])), t0 = clock; let at = -1, n = 0; const rows = w.play(6, () => { n++; if (at < 0 && w.inner.stay.staying!.room?.of.includes('dee')) at = n - 2; for (const id of ids) w.frame[id]!.p = [from[id]![0]! + Math.min(2, (clock - t0) * .5), 0, from[id]![2]!] as never; });
    const r = rates(rows); if (at < 4 || rows.slice(at - 3, at + 4).some((x) => x.cut) || Math.abs(r[at - 2]!) < 1) { w.close(); continue; }
    taken++; for (let i = at - 2; i < at + 2; i++) assert.ok(Math.abs(r[i]! - r[i - 1]!) < 3, `${k * 15} degrees: ${r.slice(at - 3, at + 4).map((x) => x.toFixed(1))}`); w.close(); }
  assert.ok(taken >= 3, `${taken}`);
});

// #11512: every case of still and lively in one table, so that mending one does not break another unseen
type Stage = Awaited<ReturnType<typeof stay>>;
/** What they do at second `s`; `ids`: who they are, `mid`: their middle. */
type Case = { name: string; lively: (s: number) => boolean; act: (w: Stage, s: number, ids: string[], mid: [number, number]) => void };
const all = (w: Stage, ids: string[], activity: string) => { for (const id of ids) w.frame[id]!.activity = activity; };
/** Lines begin at these seconds: 6 to 19 s between the end of one (9 s on screen) and the next. */
const LINES = [2, 17, 41, 59, 87, 102, 128, 145, 172], spoken = new Set<number>();
const line = (w: Stage, s: number, ids: string[], until = Infinity) => { const k = LINES.findIndex((l) => l <= s && l > s - .2 && l < until); if (k >= 0 && !spoken.has(k)) { spoken.add(k); w.says(ids[k % ids.length]!); } };
const CASES: Case[] = [
  { name: 'they sit silently', lively: () => false, act: (w, _, ids) => all(w, ids, 'sit') },
  { name: 'one sips every 10 s', lively: () => false, act: (w, s, ids) => { all(w, ids, 'sit'); for (const id of ids) w.frame[id]!.state = { baseActivity: 'sit' } as never; if (s % 10 < 1.5) w.frame[ids[1]!]!.activity = 'drink'; } },
  { name: 'a talk', lively: () => true, act: (w, s, ids) => { all(w, ids, 'sit'); line(w, s, ids); } },
  { name: 'a talk that ends', lively: (s) => s < 59 + 30, act: (w, s, ids) => { all(w, ids, 'sit'); line(w, s, ids, 60); } },
  { name: 'a dance with breaks of 5 s', lively: () => true, act: (w, s, ids) => all(w, ids, s % 17 < 12 ? 'dance' : 'idle') },
  { name: 'one works, the others watch', lively: () => true, act: (w, _, ids) => { all(w, ids, 'idle'); w.frame[ids[0]!]!.activity = 'operate'; } },
  { name: 'they read, wait and look at the stars', lively: () => false, act: (w, _, ids) => ids.forEach((id, i) => { w.frame[id]!.activity = ['read', 'wait', 'stargaze'][i % 3]!; }) },
  { name: 'a story circle', lively: () => true, act: (w, _, ids) => { all(w, ids, 'listen'); w.frame[ids[0]!]!.activity = 'tell-story'; } },
  { name: 'a game in turns', lively: () => true, act: (w, s, ids) => { all(w, ids, 'sit'); for (const id of ids) w.frame[id]!.state = { baseActivity: 'sit' } as never; if (s % 8 < 6) w.frame[ids[Math.floor(s / 8) % ids.length]!]!.activity = 'play-game'; } },
  { name: 'throws of 3 s, 3 s between', lively: () => true, act: (w, s, ids) => { all(w, ids, 'idle'); if (s % 6 < 3) w.frame[ids[Math.floor(s / 6) % ids.length]!]!.activity = 'throw'; } },
  { name: 'somebody walks through them', lively: () => false, act: (w, s, ids, mid) => { all(w, ids, 'sit'); const at = s % 45, x = at < 4 ? -2.5 + at * 1.3 : 2.6; w.put('eve', at < 4 ? [mid[0] + x, mid[1]] : [mid[0] + 2.6 + Math.min(at - 4, 9) * 1.3, mid[1] + 9], [mid[0] + 60, mid[1]], at < 13 ? 'walk' : 'idle'); } },
];
/** Plays a case for 200 s: the seconds between its cuts while it is still and while it is lively, and how often a minute the page changed its mind. */
async function measured(c: Case, who: Who, eye: V) {
  spoken.clear(); const w = await paced(who, eye, 'sit'), ids = Object.keys(who), mid = [0, 1].map((a) => ids.reduce((s, i) => s + who[i]!.at[a]!, 0) / ids.length) as [number, number], from = clock, said: [number, boolean][] = [];
  const stay = w.inner.stay as unknown as { quiet(...a: unknown[]): boolean }, asks = stay.quiet.bind(stay); stay.quiet = (...a) => { const q = asks(...a); said.push([clock - from, q]); return q; };
  const at = cuts(w.play(200, () => c.act(w, clock - from, ids, mid))).map((t) => t - from); w.close();
  const sides = (lively: boolean) => at.flatMap((t, i) => { const a = i ? at[i - 1]! : 0; return a > 25 && c.lively(a) === lively && c.lively(t) === lively ? [t - a] : []; }), late = said.filter(([s]) => s > 25);
  // (one change is the case's own where it ends)
  return { still: sides(false), lively: sides(true), changes: late.filter(([, q], i) => i && q !== late[i - 1]![1]).length / (175 / 60), right: late.filter(([s, q]) => q !== c.lively(s)).length / Math.max(1, late.length), at };
}

for (const [place, who, eye] of [['outdoors', SQUARE, [17.5, 1.6, 56]], ['in a room', THREE, OUTSIDE]] as [string, Who, V][]) test(`the pace, case by case, ${place}: a new side after about 12 s where little happens, 25 to 45 s where something does, and no to and fro`, async () => {
  for (const c of CASES) {
    const m = await measured(c, who, eye), told = `${c.name}: ${JSON.stringify(m)}`;
    assert.ok(m.right > .98, 'still or lively as expected; ' + told); assert.ok(m.changes <= 2, told);
    assert.ok(m.still.every((s) => s >= 11.5 && s <= 17) && m.lively.every((s) => s >= 25 && s <= 45), told); assert.ok(m.still.length + m.lively.length >= 4, told);
    if (c.name.startsWith('throws')) assert.ok(m.at.every((s) => s % 6 >= 2.95 || s % 6 < .1), 'never in the middle of a throw; ' + told);
  }
});
