import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldTour, type TourPose, type TourView } from './WorldTour.ts';
import { WorldBroadcast } from './WorldBroadcast.ts';
import { arrivalMark } from '../start/arrival-marks.ts';
import { fakeStage, loaded } from '../../test/broadcast-stage-fake.ts';

// #11193: in a small world the overview swung round to its other side at 10 to 20 m/s for one to two seconds.
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
/** Ten minutes of a tour: how each move after the first began, and the fastest the camera went without a cut (m/s). */
function tenMinutes(views: TourView[], seed: number) {
  const tour = new WorldTour(views, seed), began: { cut: boolean; way: number; size: number }[] = []; let last: TourPose | null = null, move = tour.current, fastest = 0;
  for (let i = 0; i < 600 * 30; i++) {
    const p = tour.pose(i / 30, { daylight: .9 });
    if (last && !p.cut) fastest = Math.max(fastest, apart(p.position, last.position) * 30);
    if (last && tour.current !== move) { const b = tour.current!.at(0); began.push({ cut: p.cut, way: apart(b.position, last.position), size: apart(b.position, b.target) }); }
    last = p; move = tour.current;
  }
  return { began, fastest };
}
const overview: TourView = { id: 'world:overview', label: 'Overview', p: [14, 9, 14], target: [0, 1, 0] };

test('#11193: a small world with one view: no swing in ten minutes, the other side is a cut, and a short way is still a glide', () => {
  for (let seed = 1; seed <= 8; seed++) { const { began, fastest } = tenMinutes([overview], seed);
    assert.ok(fastest < 8, `seed ${seed}: ${fastest.toFixed(1)} m/s`);
    assert.ok(began.some((b) => b.cut) && began.some((b) => !b.cut), `seed ${seed}: ${began.filter((b) => b.cut).length} cuts of ${began.length}`); }
});

test('#11193: between two views of a small world: a cut', () => {
  for (let seed = 1; seed <= 8; seed++) { const { began, fastest } = tenMinutes([overview, { id: 'well', label: 'Well', p: [-10, 8, 12], target: [-8, 1, 0] }], seed);
    assert.ok(fastest < 8, `seed ${seed}: ${fastest.toFixed(1)} m/s`); const far = began.filter((b) => b.way > b.size);
    assert.ok(far.length > 5 && far.every((b) => b.cut), `seed ${seed}: ${far.filter((b) => !b.cut).length} of ${far.length} glide`); }
});

test('#11193: a large world glides wherever it did, up to 40 m', () => {
  const views: TourView[] = [{ id: 'world:overview', label: 'Overview', p: [120, 80, 120], target: [0, 0, 0] }, { id: 'built:0,0', label: 'Built', p: [40, 30, 40], target: [0, 0, 0] }, { id: 'built:1,1', label: 'Built', p: [70, 30, 60], target: [30, 0, 20] }];
  let glides = 0;
  for (let seed = 1; seed <= 8; seed++) for (const b of tenMinutes(views, seed).began) { assert.equal(b.cut, b.way >= 40, `seed ${seed}: ${b.way.toFixed(0)} m, ${b.size.toFixed(0)} m from what it looks at`); if (!b.cut) glides++; }
  assert.ok(glides >= 5, `${glides} glides`);
});

/** Ten minutes of Broadcast with one idle Soul and one view: when it cut, and whether the Soul was ever filmed. */
async function cutsWithOneIdle(daylight: number, seed: number) {
  const c = new WorldBroadcast(fakeStage(), seed), cuts: number[] = []; let souls = 0, path = '';
  const frame = { ann: { p: [2, 0, 1] as [number, number, number], yaw: 0, pitch: 0, roll: 0, activity: 'idle', state: {} } }, records = { ann: { kind: 'human', human: { activity: 'idle', level: 0 } } };
  arrivalMark('first-live-frame'); // (before the page has arrived, every move is the short opening one)
  c.hints = () => ({ soulEntity: () => null, eden: false, daylight, views: [overview] }); await loaded();
  (c as unknown as { watchEmpty(): void }).watchEmpty = () => {}; // (its frame time is a real page's)
  const scene = { bounds: [-50, -50, 50, 50], levels: [], surfaces: [], obstacles: [], links: [] };
  for (let i = 0; i < 600 * 10; i++) {
    const shot = c.sample(frame, records as never, scene as never, 100 + i * 2, .1, 16 / 9, i / 10, .1), on = (c as unknown as { framing: { path: string; cut: boolean } | null }).framing;
    if (!shot?.pose || !on) continue; if (on.cut || on.path !== path) { cuts.push(i / 10); if (on.path === 'planner') souls++; } path = on.path;
  }
  return { cuts, souls };
}
// (by day a world with one view shows its idle Soul since #11185; without that the day has only the overview's own cuts)
for (const [name, daylight] of [['night', 0], ['day', .9]] as const) test(`#11193: one idle Soul and one view by ${name}: never two cuts within 6 s, also not when the overview comes back`, async () => {
  for (let seed = 1; seed <= 6; seed++) { const { cuts, souls } = await cutsWithOneIdle(daylight, seed), short = cuts.slice(1).flatMap((t, i) => t - cuts[i] < 6 ? [`${cuts[i]} and ${t}`] : []);
    assert.ok(cuts.length > 10 && (daylight || souls > 5), `seed ${seed}: ${cuts.length} cuts, ${souls} to the Soul`); assert.deepEqual(short, [], `seed ${seed}: cuts at ${short.join(', ')}`); }
});

test('#11193: a tour that comes back with under 6 s left begins its next move at once; with more it goes on; a short stall is no absence', () => {
  const comesBack = (left: number, away: number) => { const tour = new WorldTour([overview], 3), ctx = { daylight: .9 }; assert.ok(tour.pose(100, ctx).cut); const first = tour.current!, end = 100 + first.seconds;
    for (let t = 100; t < end - left - away; t += .1) tour.pose(t, ctx); tour.pose(end - left - away, ctx); assert.equal(tour.current, first);
    tour.pose(end - left, ctx); return tour.current !== first; };
  assert.equal(comesBack(5.5, 4), true); assert.equal(comesBack(6.5, 4), false); assert.equal(comesBack(5.5, .5), false);
});

test('no close look at a thing so wide that the look would end over its roof; at a small one, and where nobody said how wide, as before', () => {
  const at = (more: Partial<TourView>): TourView[] => ['a', 'b'].map((id, k) => ({ id, label: 'Built place', p: [k * 90 + 14, 7.3, 12], target: [k * 90, 2.4, 0], ...more }));
  const close = (views: TourView[]) => { let n = 0; for (let seed = 1; seed <= 4; seed++) { const tour = new WorldTour(views, seed); let move = tour.current; for (let t = 0; t < 600; t++) { tour.pose(t, { daylight: .9 }); if (tour.current !== move) { move = tour.current; if (move!.type === 'detail') n++; } } } return n; };
  const today = close(at({})); assert.ok(today > 10, `${today}`); assert.equal(close(at({ reach: 3.6 })), today); assert.equal(close(at({ reach: 7 })), 0);
  assert.ok(close(at({ dull: true })) > 10); assert.equal(close(at({ dull: true, reach: 7 })), 0, 'nor of one with little in it');
});
