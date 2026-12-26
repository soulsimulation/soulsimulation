// #10946: staying on people in a room. The room is written out: 6 m by 5 m, walls, a roof and one door that opens and shuts, on the
// page's own map with the indoor camera's own plans (camera/interior.ts); the rays run on the same boxes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Group } from 'three';
import { WorldBroadcast } from '../src/WorldBroadcast.ts';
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

let clock = 0; performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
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
/** The viewer stays on these people in the room; the planner's stand-in films from `eye`. `plans`: whether the page has its map. */
async function stay(who: Who, eye: V, plans = true) {
  const b = new WorldBroadcast(fakeStage(), 1), frame: Record<string, SampledEntity> = {}, records: Record<string, Entity> = {}, boxes = [...HOUSE], ids = Object.keys(who), pace = { on: true };
  const put = (id: string, at: V, to: V, activity = 'idle') => { frame[id] = { p: [at[0], 0, at[1]], yaw: Math.atan2(to[1]! - at[1]!, to[0]! - at[0]!), pitch: 0, roll: 0, activity, state: {} } as SampledEntity; records[id] = { kind: 'human', human: { soul: 's_' + id } } as Entity; };
  for (const [id, x] of Object.entries(who)) put(id, x.at, x.to, 'paint');
  put('far', [60, 0], [61, 0], 'dance');
  b.hints = () => ({ soulEntity: (s) => (frame[s.slice(2)] ? s.slice(2) : null), eden: false, past: false });
  clock = 0; const off = channels.subscribe(() => {}); await loaded(); while (!(b as unknown as { viewsModule: unknown }).viewsModule) await loaded();
  type Pose = { position: V; target: V };
  const inner = b as unknown as { pace: unknown; stage: { follow?: unknown; shot(...a: unknown[]): { pose: { eye: V; look: V }; souls: string[] } }; framing: { path: string; cut: boolean } | null; rendered: { reach(a: V, b: V): number; clear(): boolean; prepare(r: unknown): void; drawn<T>(run: () => T): T }; stay: SceneStay };
  inner.pace = { p95: 0, frame: () => pace.on }; inner.rendered.reach = (a, c) => reach(boxes, a, c); inner.rendered.clear = () => true;
  const planner = { eye }, shot = inner.stage.shot.bind(inner.stage); inner.stage.shot = (...a) => { const s = shot(...a); if (ids.includes(s.souls[0]!)) { s.pose.eye = planner.eye; s.souls = [s.souls[0]!, ...ids.filter((x) => x !== s.souls[0])]; } return s; };
  const map = plansOf(); if (plans) inner.stage.follow = { interior: { plans: map } };
  let t = 0; const drawn = [new Group()];
  const play = (seconds: number, each?: () => void) => { const rows: { t: number; pose: Pose; cut: boolean; plain: boolean }[] = []; for (let i = 0; i < seconds * 20; i++) { t += .05; clock = t; each?.(); const s = b.sample(frame, records, ground, 100 + t * 20, .05, 16 / 9, t, .05, drawn); rows.push({ t, pose: s!.pose as Pose, cut: !!inner.framing?.cut, plain: inner.framing?.path === 'view' }); } return rows; };
  play(5); channels.step(1); for (let i = 0; i < 5 && !(play(.1), inner.stay?.staying?.focus && ids.includes(inner.stay.staying.focus)); i++) channels.step(1);
  assert.ok(ids.includes(inner.stay.staying!.focus));
  const inside = (p: V) => map.map.roomAt(p[0]!, p[1]!, p[2]!) !== 0, sees = (p: V, id: string) => { const h = headOf(frame[id]!.p); return reach(boxes, p, h) >= Math.hypot(h[0]! - p[0]!, h[1]! - p[1]!, h[2]! - p[2]!) - .1 && !Object.keys(frame).some((x) => x !== id && besides(headOf(frame[x]!.p), p, h) < .25); };
  const face = (p: V, id: string) => { const e = frame[id]!; return (p[0]! - e.p[0]!) * Math.cos(e.yaw) + (p[2]! - e.p[2]!) * Math.sin(e.yaw) > 0; };
  const says = (id: string) => { speakingNow.clear(); speakingNow.set('s_' + id, { colour: '', since: clock * 1000, thread: 't', text: 'x'.repeat(200) }); };
  return { b, inner, frame, boxes, pace, planner, map, put, play, inside, sees, face, says, close: () => { off(); channels.automatic(); speakingNow.clear(); } };
}
const TWO: Who = { ada: { at: [3.4, 2.4], to: [4.8, 2.4] }, bo: { at: [4.8, 2.4], to: [3.4, 2.4] } }, THREE: Who = { ada: { at: [2.4, 2.5], to: [3.2, 2.5] }, bo: { at: [3.6, 3.2], to: [3.2, 2.5] }, cy: { at: [3.6, 1.8], to: [3.2, 2.5] } };
const roofed = (p: V) => reach(HOUSE, p, [p[0]!, p[1]! + 40, p[2]!]) < 39;
/** From outside, through the open door. */
const OUTSIDE: V = [-3, 1.6, 1.2];
const cuts = (rows: { t: number; cut: boolean }[]) => rows.filter((r) => r.cut).map((r) => r.t), apart = (at: number[]) => at.every((t, i) => !i || t - at[i - 1]! >= HOLD.turns - .1);

test('the planner films through the open door: with the map the picture is in the room with them within 2 s, and stays there; without it, once the door has shut, within 5 s', async () => {
  for (const plans of [true, false]) {
    const w = await stay(TWO, OUTSIDE, plans), open = w.play(12); assert.ok(open.slice(40).every((r) => w.inside(r.pose.position) === plans)); w.boxes.push(DOOR);
    const rows = w.play(60), late = rows.slice(100); assert.ok(late.every((r) => roofed(r.pose.position)), `under their roof, plans ${plans}`);
    if (plans) assert.ok(late.every((r) => w.inside(r.pose.position)));
    assert.ok(late.every((r) => w.sees(r.pose.position, 'ada') || w.sees(r.pose.position, 'bo')), 'somebody is seen'); assert.ok(late.slice(0, 200).some((r) => w.face(r.pose.position, 'ada') || w.face(r.pose.position, 'bo')), 'a face'); assert.ok(apart(cuts(rows)), `${cuts(rows)}`); w.close();
  }
});
test('the door opens and shuts again and again: the picture changes at most once in 10 s', async () => {
  for (const plans of [true, false]) { const w = await stay(TWO, OUTSIDE, plans); w.play(5); const rows = w.play(90, () => { const shut = Math.floor(clock / 3) % 2 === 0, at = w.boxes.indexOf(DOOR); if (shut && at < 0) w.boxes.push(DOOR); else if (!shut && at >= 0) w.boxes.splice(at, 1); });
  assert.ok(apart(cuts(rows)), `${cuts(rows)}`); w.close(); }
});
test('nobody can be seen from anywhere: the planner\'s view, the plain one, then the wide one of the place, 10 s apart, and that stands', async () => {
  const w = await stay(TWO, OUTSIDE); w.play(5); const heads = ['ada', 'bo'].map((id) => headOf(w.frame[id]!.p)); w.inner.rendered.reach = (a, c) => (heads.some((h) => Math.hypot(c[0]! - h[0]!, c[2]! - h[2]!) < .5 || Math.hypot(a[0]! - h[0]!, a[2]! - h[2]!) < .5) ? 0 : reach(w.boxes, a, c));
  const rows = w.play(30), later = w.play(60); assert.ok(apart(cuts(rows)) && cuts(rows).length <= 3, `${cuts(rows)}`); assert.ok(rows.at(-1)!.plain); assert.ok(w.inside(rows.at(-1)!.pose.position), 'of the place'); assert.deepEqual(cuts(later), []); w.close();
});
test('two and three people talk: whoever speaks is seen, with a face, and nobody stands before them', async () => {
  for (const who of [TWO, THREE]) for (const id of Object.keys(who)) {
    const w = await stay(who, OUTSIDE); w.says(id); w.play(2); w.boxes.push(DOOR); w.play(6, () => w.says(id)); const p = w.play(1, () => w.says(id)).at(-1)!.pose.position;
    assert.ok(w.inside(p) && w.sees(p, id) && w.face(p, id), `${Object.keys(who).length}, ${id} speaks: ${p}`); w.close();
  }
});
test('a body steps before the one who speaks, in the planner\'s view too: after some seconds a place that shows them; before one who only listens it is no reason', async () => {
  // (from the south, both side on; the third comes between the camera and one of them)
  const run = async (covered: string) => { const w = await stay(TWO, [4.1, 1.5, 4.7]); w.play(6, () => w.says('ada')); const at = w.frame[covered]!.p; w.put('zed', [(at[0]! + 4.1) / 2, (at[2]! + 4.7) / 2], [4.1, 2.4]);
    const rows = w.play(7, () => w.says('ada')), p = rows.at(-1)!.pose.position; const r = { n: cuts(rows).length, sees: w.sees(p, 'ada'), face: w.face(p, 'ada') }; w.close(); return r; };
  assert.deepEqual(await run('ada'), { n: 1, sees: true, face: true }); assert.equal((await run('bo')).n, 0);
});
test('the indoor camera\'s place for several people at once is taken where the page has it, and its rays and limits are put back', async () => {
  const w = await stay(TWO, OUTSIDE), plans = w.map as unknown as { look: unknown; most: number; bodyView: unknown }, best: V = [4.1, 1.6, 4.4], look = () => true; plans.look = look; plans.most = 40; let asked: unknown[] = [];
  plans.bodyView = function* (...a: unknown[]) { asked = a; yield; (a[6] as { best: unknown }).best = { shot: { kind: 'hold', anchor: best, fov: 50 }, fill: .5, kind: 'corner' }; };
  w.boxes.push(DOOR); const p = w.play(8).at(-1)!.pose.position; assert.deepEqual([...p].map((x) => +x.toFixed(2)), best); assert.equal((asked[1] as V[]).length, 2); assert.equal(plans.look, look); assert.equal(plans.most, 40); w.close();
});
test('a page that does not keep time: the hold looks for itself, once a second and never on a ride, and still leaves a shut door; a page that does asks nothing of its own', async () => {
  const run = async (slow: boolean, away = false) => { const w = await stay(TWO, OUTSIDE); w.play(4); w.pace.on = !slow; const r = w.inner.rendered; let looks = 0, lists = 0; const own = () => new Error().stack!.includes('slowly');
    const drawn = r.drawn.bind(r), prepare = r.prepare.bind(r); r.drawn = (go) => { if (own()) looks++; return drawn(go); }; r.prepare = (x) => { if (own()) lists++; return prepare(x); };
    if (away) w.b.hints = () => ({ soulEntity: () => null, eden: false, past: false, carriers: [{ p: [4, 0, 2.4], yaw: 0 }] });
    w.play(20); const n = [looks, lists]; if (!away) { w.boxes.push(DOOR); assert.ok(w.inside(w.play(8).at(-1)!.pose.position), `slow ${slow}`); } w.close(); return n; };
  const [looks, lists] = await run(true); assert.ok(looks! >= 12 && looks! <= 20, `${looks}`); assert.ok(lists! >= 3 && lists! <= 5, `${lists}`); assert.deepEqual(await run(false), [0, 0]); assert.deepEqual(await run(true, true), [0, 0]);
});
test('somebody stands just inside the open door and looks out: the plain view is under their roof, not out there where the face is and the most room', async () => {
  const w = await stay({ ada: { at: [.9, 1.5], to: [-5, 1.5] } }, [4, 1.6, 4], false); w.play(3); w.inner.stage.shot = () => 'reject' as never;
  const rows = w.play(20).slice(60); assert.ok(rows.every((r) => r.plain)); assert.ok(rows.every((r) => roofed(r.pose.position)), `${rows[0]!.pose.position}`); w.close();
});
test('of places that show both, the one with the face of who speaks', async () => {
  for (const id of ['ada', 'bo']) { const w = await stay(TWO, OUTSIDE), at = (anchor: V) => ({ shot: { kind: 'hold', anchor, fov: 50 }, fill: .5, kind: 'corner' }), sides: V[] = [[2, 1.6, 3.6], [6 - .3, 1.6, 3.8]]; // (behind Ada, behind Bo)
    (w.inner.stay as unknown as { roomPlaces: unknown }).roomPlaces = () => (id === 'ada' ? sides : [...sides].reverse()).map(at); w.says(id); w.boxes.push(DOOR);
    const p = w.play(8, () => w.says(id)).at(-1)!.pose.position; assert.deepEqual([...p].map((x) => +x.toFixed(2)), id === 'ada' ? sides[1] : sides[0], `${id} speaks`); w.close(); }
});
test('the plain view is spoilt as well, soon after it came: 10 s after that the wide one, once', async () => {
  const w = await stay(TWO, OUTSIDE), first = w.play(3), p = first.at(-1)!.pose.position, on = w.inner.stay.staying!; assert.ok(!on.wide && w.inside(p)); assert.equal(cuts(first).length, 1);
  // (something is put before the camera there)
  w.inner.rendered.reach = (a, b) => (Math.hypot(a[0]! - p[0]!, a[2]! - p[2]!) < .3 ? 0 : reach(w.boxes, a, b)); const rows = w.play(14); assert.equal(on.wide, true); rows.push(...w.play(46)); assert.equal(cuts(rows).length, 1); assert.ok(apart([...cuts(first), ...cuts(rows)]), `${cuts(first)} ${cuts(rows)}`); assert.ok(w.inside(rows.at(-1)!.pose.position)); w.close();
});
test('seen well in the room, and the planner goes on to a view through the open door, or to their backs: the camera stands for minutes', async () => {
  // (Ada and Bo beside each other, both facing east)
  const who: Who = { ada: { at: [3, 1.8], to: [5, 1.8] }, bo: { at: [3, 3.2], to: [5, 3.2] } };
  for (const next of [OUTSIDE, [.6, 1.6, 2.5]]) { const w = await stay(who, [5.4, 1.6, 2.5]); w.play(5); const p = w.play(1).at(-1)!.pose.position; assert.ok(w.face(p, 'ada') && w.inside(p)); w.planner.eye = next; const rows = w.play(150); assert.deepEqual(cuts(rows), [], `${next}`); assert.ok(rows.every((r) => w.face(r.pose.position, 'ada') && w.inside(r.pose.position))); w.close(); }
});
test('only their backs, in the planner\'s view too: a place with a face is looked for; is there none, the picture stands', async () => {
  const who: Who = { ada: { at: [3, 1.8], to: [5, 1.8] }, bo: { at: [3, 3.2], to: [5, 3.2] } };
  const w = await stay(who, [.6, 1.6, 2.5]), rows = w.play(60); assert.ok(rows.slice(140).every((r) => w.face(r.pose.position, 'ada') || w.face(r.pose.position, 'bo'))); assert.ok(cuts(rows).length <= 1, `${cuts(rows)}`); w.close();
  // (they stand with their faces at the east wall)
  const at: Who = { ada: { at: [5.75, 1.8], to: [7, 1.8] }, bo: { at: [5.75, 3.2], to: [7, 3.2] } }, x = await stay(at, [3, 1.6, 2.5]), none = x.play(60); assert.deepEqual(cuts(none), []); x.close();
});
test('a place so near that its lens holds neither of two is none, though nothing stands between', async () => {
  const w = await stay(TWO, OUTSIDE), near: V = [4.1, 1.4, 3], good: V = [4.1, 1.6, 4.6]; w.inner.stay.reset(); (w.inner.stay as unknown as { roomPlaces: unknown }).roomPlaces = () => [near, good].map((anchor) => ({ shot: { kind: 'hold', anchor, fov: 50 }, fill: .5, kind: 'near' }));
  channels.step(1); for (let i = 0; i < 5 && !(w.play(.1), ['ada', 'bo'].includes(w.inner.stay.staying?.focus ?? '')); i++) channels.step(1);
  assert.deepEqual([...w.play(6).at(-1)!.pose.position].map((x) => +x.toFixed(2)), good); w.close();
});
