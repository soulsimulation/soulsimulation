import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldTour, type TourPose, type TourView } from './WorldTour.ts';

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
