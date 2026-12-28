// #10945: a director that stays (`stays` on its choice) has its picture held as a scene stayed on is; the planner is the stand-in.
import test from 'node:test';
import assert from 'node:assert/strict';
import { WorldBroadcast } from '../src/WorldBroadcast.ts';
import { fakeStage, loaded, type FakeStage } from './broadcast-stage-fake.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';

let clock = 0; performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
const ground = { bounds: [-200, -200, 200, 200] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
type V = [number, number, number];
/** Two in talk by the origin, one 60 m off. The planner cuts to their other side every `every` s (they face both), `half` degrees off their front. */
async function open(stays: boolean, clear = false, every = 8, lenses: [number, number] = [45, 45], near: [number, number] = [6, 6], half = 50, move: string | null = null) {
  const stage: FakeStage = { answer: 'shot', calls: 0 }, b = new WorldBroadcast(fakeStage(stage), 1), frame: Record<string, SampledEntity> = {}, records: Record<string, Entity> = {};
  for (const [id, x] of [['ann', 0], ['bob', 1.5], ['cid', 60]] as const) { frame[id] = { p: [x, 0, 0], yaw: 0, pitch: 0, roll: 0, activity: 'idle', state: {} } as SampledEntity; records[id] = { kind: 'human', human: { soul: 's_' + id } } as Entity; }
  clock = 0; b.hints = () => ({ soulEntity: () => null, eden: false, past: false }); await loaded();
  let on = 'ann', told: number[] = [], t = 0, late = false, was = '', cutAt = 0, deg = 0, glide: [number, number, number] | null = null, aim: [number, number] | null = null, flip: [number, boolean] | null = null, walk: [number, number] | null = null, blocked = false, turned = Infinity, gone = Infinity, fixed = false, spoken: [number, number][] = []; const looks: V[] = []; const cuts: number[] = [], moves: number[] = [], at: number[] = [], eyes: V[] = [], fovs: number[] = [];
  const inner = b as unknown as { picker: object; framing: { cut: boolean; souls: string[] } | null; stage: { shot(...a: unknown[]): { pose: { eye: number[]; look: number[]; cut: boolean }; souls: string[]; lead: string } }; rendered: { reach(): number; clear(): boolean } };
  inner.rendered.reach = () => 1e9; inner.rendered.clear = () => walk ? !blocked : clear; // (nothing stands in the way of a look; a way round is free, or none is)
  inner.picker = { openingShown: false, choose: () => ({ kind: 'subjects', key: 'k:' + on, label: 'talk', score: 1, focus: on, members: on === 'ann' ? (t >= gone ? ['bob', 'cid'] : ['ann', 'bob']) : [on], phase: 'talk', twoShot: false, since: 0, ...(stays ? { stays: true } : {}), ...(spoken.some(([a, z]) => t >= a && t < z) ? { speaks: ['ann'] } : {}) }),
    reject() {}, remember() {}, noteCut: () => told.push(t), noteMove: () => moves.push(t), noteFresh() {}, restViews() {}, reset() {} };
  const shot = inner.stage.shot.bind(inner.stage);
  inner.stage.shot = (...a) => { const s = shot(...a), who = late ? 'ann' : on, x = frame[who].p[0]; s.pose.cut = was !== who || !fixed && t - cutAt >= every || t >= turned && t < turned + .05; if (s.pose.cut) { was = who; cutAt = t; deg = deg === half ? -half : half; }
    s.souls = who === 'ann' ? (gone < Infinity ? [t >= gone ? 'bob' : 'ann'] : ['ann', 'bob']) : [who]; s.lead = who; (s as { move?: string | null }).move = move; s.pose.look = [x, 1.4, aim && t >= aim[0] ? aim[1] : 0]; const k = deg === half ? 0 : 1, far = near[k] + (glide ? glide[2] * Math.max(0, Math.min(t, glide[1]) - glide[0]) : 0); s.pose.eye = [x + far * Math.cos(deg * Math.PI / 180), 1.6, far * Math.sin(deg * Math.PI / 180)]; (s.pose as { fov?: number }).fov = lenses[k]; if (flip && t >= flip[0]) { s.pose.eye[0] = 1.5 - s.pose.eye[0]; if (t - flip[0] < .05) s.pose.cut = true; } return s; };
  const play = (seconds: number) => { for (let i = 0; i < seconds * 20; i++) { t += .05; clock = t; if (walk && t >= walk[0]) { frame.cid.p = [60, 0, walk[1] * (t - walk[0])]; frame.cid.activity = 'walk'; } if (gone < Infinity) frame.ann.activity = frame.bob.activity = 'walk'; if (t >= turned) frame.cid.yaw = 110 * Math.PI / 180; if (flip?.[1] && t >= flip[0] - .5) for (const id of ['ann', 'bob']) frame[id].yaw = Math.PI; const s = b.sample(frame, records, ground, 100 + t * 20, .05, 16 / 9, t, .05); if (inner.framing?.cut) cuts.push(t); if (s?.pose) { eyes.push([...s.pose.position] as V); looks.push([...s.pose.target] as V); at.push(t); fovs.push(s.pose.fov); } } };
  // (as the page has it: when the last line began, long after it is over too; and who is in the middle of one by the world's facts)
  return { looks, stage, says: (...lines: [number, number][]) => { spoken = lines; Object.defineProperty(b, 'speaking', { get: () => { const last = lines.filter(([a]) => a <= t).at(-1); return new Map(last ? [['ann', last[0]]] : []); }, set() {} }); }, stands: () => { fixed = true; }, elsewhere: () => { cutAt = -Infinity; fixed = false; }, planner: inner.stage as unknown as { screened(eye: number[]): void }, walks: (from: number, z: number, block = false) => { walk = [from, z]; blocked = block; }, turns: (from: number) => { turned = from; }, leaves: (from: number) => { gone = from; }, aims: (from: number, z: number) => { aim = [from, z]; }, flips: (from: number, turn: boolean) => { flip = [from, turn]; }, spoils: (is: () => boolean) => Object.defineProperty(inner.stage, 'spoilt', { get: is, set() {} }), glides: (from: number, to: number, v: number) => { glide = [from, to, v]; }, play, cuts, moves, at, eyes, fovs, told, go: (id: string, slow = false) => { on = id; late = slow; }, arrive: () => { late = false; }, now: () => t };
}
const gaps = (c: number[]) => c.slice(1).map((x, i) => x - c[i]);

test('held: no picture under 15 s while its director stays; not held without `stays`', async () => {
  const held = await open(true), plain = await open(false); held.play(100); plain.play(100);
  assert.ok(gaps(held.cuts).length >= 2 && gaps(held.cuts).every((g) => g >= 15), gaps(held.cuts).map((g) => g.toFixed(1)).join());
  assert.ok(gaps(plain.cuts).every((g) => g < 9), 'automatic has the planner\'s own cuts');
  // (told of the cuts on screen only: it may not leave within 6 s of one)
  assert.deepEqual(held.told.map((t) => t.toFixed(2)), held.cuts.slice(-held.told.length).map((t) => t.toFixed(2)));
});
test('#10948: a picture of two in talk stands 30 s, up to 4 more till a line is over; a side they were filmed from is not gone back to for a minute', async () => {
  const first = async (...lines: [number, number][]) => { const w = await open(true, false, 25); w.says(...lines); w.play(150); return gaps(w.cuts); };
  const silent = await first([10, 13]), line = await first([28, 33]), long = await first([26, 150]), show = (g: number[]) => g.map((x) => x.toFixed(1)).join();
  assert.ok(silent[0] >= 30 && silent[0] < 32, show(silent)); assert.ok(line[0] > 32 && line[0] < 34.1, show(line)); assert.ok(long[0] >= 34 && long[0] < 35, show(long));
  for (const g of [silent, line, long]) assert.ok(g.length >= 2 && g.slice(1).every((x) => x >= 60), `there are two sides only: ${show(g)}`);
});
test('#10948: where the planner would stay at the very place its picture has an end too: another place is asked for once it has stood 30 s, and cut to', async () => {
  const w = await open(true, false, 25), asked: number[] = [], screened = w.planner.screened.bind(w.planner); let moved = false;
  w.stands(); w.planner.screened = (eye) => { asked.push(w.now()); screened(eye); if (!moved) { moved = true; w.elsewhere(); } }; w.play(90);
  assert.ok(asked.length >= 1 && asked[0] >= 30 && asked[0] < 31.5, asked.map((x) => x.toFixed(1)).join()); const g = gaps(w.cuts); assert.ok(g[0] >= 30 && g[0] < 32, g.map((x) => x.toFixed(1)).join());
  const never = await open(true, false, 25), again: number[] = []; never.stands(); never.planner.screened = () => { again.push(never.now()); }; never.play(90);
  assert.ok(again.length >= 2 && again.length <= 6 && gaps(again).every((x) => x >= 9.9), `asked in peace: ${again.map((x) => x.toFixed(1))}`);
});
test('#10948: the stage is told while its picture is held: what it films meanwhile is not on screen', async () => {
  const held = await open(true), plain = await open(false), told = (w: typeof held) => (w.planner as unknown as { held?: boolean }).held;
  held.play(12); plain.play(12); assert.equal(told(held), true); assert.ok(!told(plain));
});
test('the next choice is on screen at once, by one cut, and not before the planner films it', async () => {
  const w = await open(true); w.play(20); const n = w.cuts.length, at = w.now(); w.go('cid', true); w.play(3);
  assert.ok(w.eyes.at(-1)![0] < 20 && w.cuts.length - n <= 1, 'the old picture until then, not a cut a frame');
  const m = w.cuts.length; w.arrive(); w.play(10);
  assert.equal(w.cuts.length, m + 1); assert.ok(w.cuts.at(-1)! - at < 3.2); assert.ok(w.eyes.at(-1)![0] > 50);
});
test('its director hears of a slow move round them on every frame of it, and of none while the camera stands', async () => {
  const w = await open(true, true, 10, [45, 45], [6, 6], 3); w.play(60); assert.ok(w.moves.length > 40, `${w.moves.length} frames`);
  const goes = w.eyes.slice(1).map((e, i) => ({ t: w.at[i + 1], far: Math.hypot(e[0] - w.eyes[i][0], e[2] - w.eyes[i][2]) })).filter((x) => x.far > .001 && x.far < 1), told = new Set(w.moves.map((t) => t.toFixed(2)));
  assert.ok(goes.length > 40, `${goes.length} frames`); assert.ok(goes.every((x) => told.has(x.t.toFixed(2))), 'the camera goes and nobody is told');
  // (nor once it has come to a place of another lens, where the shot goes on with the one it had: one of the two keeps the lens, not both)
  const other = await open(true, true, 40, [45, 50], [6, 6], 3); other.play(75); assert.ok(other.moves.length > 40 && other.moves.length < 150, `${other.moves.length} frames`);
  const cuts = await open(true, false, 10); cuts.play(60); assert.equal(cuts.moves.length, 0, 'cuts only: no move');
});
/** The lenses shown between two cuts, each once. */
const lenses = (w: { cuts: number[]; at: number[]; fovs: number[] }) => { const all = w.cuts.map((c, i) => [...new Set(w.at.flatMap((t, k) => t >= c - .001 && t < (w.cuts[i + 1] ?? Infinity) - .001 ? [w.fovs[k].toFixed(2)] : []))]); return all; };
test('#11216: the lens on screen stands from cut to cut, also on the slow way to a picture with another', async () => {
  const w = await open(true, true, 10, [45, 50], [6, 6], 3); w.play(100);
  assert.ok(w.moves.length > 40, `${w.moves.length} frames of a slow move`);
  assert.ok(lenses(w).every((x) => x.length === 1), JSON.stringify(lenses(w)));
});
test('#11216: a picture of clearly another size is cut to when the one on screen has had its time, never gone to with the wrong lens', async () => {
  const w = await open(true, true, 20, [45, 24]); w.play(170);
  assert.equal(w.moves.length, 0); assert.ok(gaps(w.cuts).length >= 2 && gaps(w.cuts).every((g) => g >= 15), gaps(w.cuts).map((g) => g.toFixed(1)).join());
  assert.deepEqual([...new Set(lenses(w).flat())].sort(), ['24.00', '45.00']); assert.ok(lenses(w).every((x) => x.length === 1));
});
test('#11216: a picture that shows them far too large is not held for its time once there is a good one; one that began as a wide has its time', async () => {
  const longest = async (far: number, is: (d: number) => boolean) => { const w = await open(true, false, 8, [45, 45], [far, 6]); w.play(60); let run = 0, most = 0; for (const e of w.eyes) { run = is(Math.hypot(e[0], e[2])) ? run + .05 : 0; most = Math.max(most, run); } return most; };
  const large = await longest(1, (d) => d < 2), wide = await longest(30, (d) => d > 20);
  assert.ok(large > 0 && large < 11, `${large.toFixed(1)} s`); assert.ok(wide >= 29.9 && wide < 32, `${wide.toFixed(1)} s`);
});
test('no two cuts within 6 s, also while the camera arrives: the next picture of the same choice waits', async () => {
  for (const every of [1, 1.9, 4]) { const w = await open(true, false, every); w.play(40); const g = gaps(w.cuts); assert.ok(g.length >= 1 && g.every((x) => x >= 5.95), `${every}: ${g.map((x) => x.toFixed(1))}`); }
});
test('#11298: round Souls who stay the camera keeps under 0.5 m/s, whatever glide the planner is on; to a place far off it cuts', async () => {
  const pace = (w: { cuts: number[]; at: number[]; eyes: V[] }) => Math.max(...w.eyes.slice(1).map((e, i) => w.cuts.some((c) => Math.abs(c - w.at[i + 1]) < .001) ? 0 : Math.hypot(e[0] - w.eyes[i][0], e[1] - w.eyes[i][1], e[2] - w.eyes[i][2]) / .05));
  for (const from of [.5, 2, 4, 9]) { const w = await open(true, true, 100); w.glides(from, from + 3, 2); w.play(30); assert.ok(pace(w) <= .51, `a glide from ${from} s: ${pace(w).toFixed(2)} m/s`); }
  const far = await open(true, true, 10); far.play(170); assert.ok(far.cuts.length >= 3 && pace(far) < .5, `${far.cuts.length} cuts, ${pace(far).toFixed(2)} m/s`);
  // (a slow one is on screen as it is, whether the shot is about it or not)
  for (const move of ['push', null]) { const w = await open(true, true, 100, [45, 45], [6, 6], 50, move); w.glides(3, 8, .4); w.play(9); assert.equal(Math.hypot(w.eyes.at(-1)![0], w.eyes.at(-1)![2]) > 7.8, true, `${move}`); }
  // (a faster one is slowed, and goes to its end: 2 m/s for 2 s are 4 m)
  { const w = await open(true, true, 100, [45, 45], [6, 6], 50, 'push'); w.glides(3, 5, 2); w.play(20); assert.ok(pace(w) <= .51, `${pace(w).toFixed(2)} m/s`); assert.ok(Math.hypot(w.eyes.at(-1)![0], w.eyes.at(-1)![2]) > 9.8, 'to its end'); }
  // (nor a jump with no cut where the hold's own slow way ends while the planner glides)
  for (let from = 10; from < 40; from += 1.5) { const w = await open(true, true, 10, [45, 45], [6, 6], 3); w.glides(from, from + 6, 1); w.play(60); assert.ok(pace(w) <= .51, `the planner glides from ${from} s: ${pace(w).toFixed(2)} m/s`); }
  const by = await open(true, true, 10, [45, 45], [6, 6], 3); by.play(60); assert.ok(by.moves.length > 0 && pace(by) < .5, `${pace(by).toFixed(2)} m/s`);
});
test('#11329: a held picture that is covered is left for the planner\'s next, not within 6 s of a cut; a clear one has its time', async () => {
  const first = async (is: (t: number) => boolean) => { const w = await open(true, false, 4); w.spoils(() => is(w.now())); w.play(40); return gaps(w.cuts); };
  const covered = await first(() => true), clear = await first(() => false);
  assert.ok(covered.length >= 3 && covered.every((g) => g >= 5.95 && g < 10), covered.map((g) => g.toFixed(1)).join()); assert.ok(clear.length >= 1 && clear.every((g) => g >= 15), clear.map((g) => g.toFixed(1)).join());
});
/** The most the aim turns between two pictures with no cut (degrees). */
const swerves = (w: { cuts: number[]; at: number[]; eyes: V[]; looks: V[] }) => Math.max(...w.eyes.slice(1).map((e, i) => { if (w.cuts.some((c) => Math.abs(c - w.at[i + 1]) < .001)) return 0;
  const u = w.looks[i].map((x, k) => x - w.eyes[i][k]), v = w.looks[i + 1].map((x, k) => x - e[k]); return Math.acos(Math.min(1, u.reduce((o, x, k) => o + x * v[k], 0) / (Math.hypot(...u) * Math.hypot(...v)))) * 180 / Math.PI; }));
test('#11298: the aim never jumps without a cut: a small difference is faded, a large one is a cut, not within 6 s of the last', async () => {
  // (as in the film of 26 Dec: the planner is 3.5 degrees further on when a slowed move ends)
  for (const z of [.6, 1.2]) for (const from of [.3, 1, 4, 9]) { const w = await open(true, true, 100); w.aims(from, z); w.glides(from - .2, from, .5); w.play(20); assert.ok(swerves(w) <= 1.55, `${z} m at ${from} s: ${swerves(w).toFixed(1)} degrees`); assert.equal(w.cuts.length, 1); }
  const far = await open(true, true, 100); far.aims(3, 6); far.glides(2.9, 3.1, .5); far.play(20); assert.ok(swerves(far) <= 1.55, `${swerves(far).toFixed(1)} degrees`); assert.ok(gaps(far.cuts).every((g) => g >= 5.95), far.cuts.join());
  const w = await open(true, true, 100); w.aims(1, 1.2); w.glides(.9, 1, .5); w.play(5); assert.ok(Math.abs(w.looks.at(-1)![2] - 1.2) < .05, 'and it gets there');
});
test('#11346: a held picture of backs gives way to one of the same talk with faces, after 6 s; one with faces has its time', async () => {
  const backs = await open(true, false, 100); backs.flips(8, true); backs.play(14); assert.equal(backs.cuts.length, 2, backs.cuts.join()); assert.ok(backs.cuts[1] >= 8.9 && backs.cuts[1] < 9.6, backs.cuts.join());
  const soon = await open(true, false, 100); soon.flips(3, true); soon.play(14); assert.ok(gaps(soon.cuts).length >= 1 && gaps(soon.cuts)[0] >= 5.95 && gaps(soon.cuts)[0] < 7.2, soon.cuts.join());
  const faces = await open(true, false, 100); faces.flips(8, false); faces.play(14); assert.equal(faces.cuts.length, 1, faces.cuts.join());
});
test('#10945: no cut within 6 s of the last for somebody who walks past the camera: it goes along with them till then; where the way is not free it stands', async () => {
  for (const v of [1.4, -1.4]) for (const every of [.5, 2]) {
    const w = await open(true, false, every, [45, 45], [6, 6], 80); w.play(10); w.walks(w.now(), v); w.go('cid'); const n = w.at.length; w.play(12);
    const cuts = w.cuts.filter((c) => c > 10.01); assert.ok(cuts.length >= 2 && gaps(cuts).every((g) => g >= 5.95), `${v} m/s, every ${every} s: ${cuts.map((c) => c.toFixed(2))}`);
    const first = w.eyes.slice(n + 1, n + 118).map((e, i) => Math.hypot(e[0] - 60, e[2] - v * (w.at[n + 1 + i] - 10))); assert.ok(Math.min(...first) > 2.2 && (every > 1 || Math.max(...first) / Math.min(...first) < 1.8), `from ${Math.min(...first).toFixed(1)} to ${Math.max(...first).toFixed(1)} m`);
    const pace = w.eyes.slice(1).map((e, i) => w.cuts.some((c) => Math.abs(c - w.at[i + 1]) < .001) ? 0 : Math.hypot(e[0] - w.eyes[i][0], e[2] - w.eyes[i][2]) / .05); assert.ok(Math.max(...pace) < 1.5, `${Math.max(...pace).toFixed(1)} m/s`);
  }
  const w = await open(true, false, .5, [45, 45], [6, 6], 80); w.play(10); w.walks(w.now(), 1.4, true); w.go('cid'); w.play(2); const n = w.eyes.length; w.play(.5); assert.deepEqual(w.eyes.at(-1), w.eyes[n], 'it goes into a wall');
});
test('#10945: a turned back ends no picture within 6 s of a cut', async () => {
  for (const from of [1, 2, 4]) { const w = await open(true, false, 100); w.play(10); w.go('cid'); w.turns(10 + from); w.play(12); const g = gaps(w.cuts.filter((c) => c > 10)); assert.ok(g.length >= 1 && g[0] >= 5.95 && g[0] < 9, `${from}: ${g.map((x) => x.toFixed(2))}`); }
});
test('#10945: the planner\'s picture that goes on is no cut when the first of its people leave the scene', async () => {
  const w = await open(true, false, 100); w.leaves(7); w.play(10); assert.equal(w.cuts.length, 1, w.cuts.join());
});
