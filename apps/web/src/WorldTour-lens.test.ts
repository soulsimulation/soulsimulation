// #11457: the lens belongs to the shot: where one move of the idle tour goes over into the next, it stays as it is.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { makeMove, WorldTour, type MoveType, type TourMove, type TourPose, type TourView } from './WorldTour.ts';

const TYPES: MoveType[] = ['flyover', 'crane-up', 'crane-down', 'dolly', 'orbit', 'push', 'glide', 'detail'];
const view: TourView = { id: 'square', label: 'Square', p: [30, 26, 30], target: [0, 2, 0] };

test('every pair of tour moves, the second begun near the first\'s end: the lens never changes without a cut', () => {
  let glides = 0;
  for (const a of TYPES) for (const b of TYPES) for (const side of [1, -1] as const) {
    const tour = new WorldTour([view], 1), moves = [makeMove(view, a, 14, side)], inner = tour as unknown as { choose(): TourMove };
    const end = moves[0]!.at(1), at0 = makeMove(view, b, 14, side).at(0), by = end.position.map((x, i) => x - at0.position[i]! + (i ? 0 : 3)) as [number, number, number];
    // (the same view moved to where the first one ends, so that the second is a glide)
    moves.push(makeMove({ ...view, p: view.p.map((x, i) => x + by[i]!) as unknown as TourView['p'], target: view.target.map((x, i) => x + by[i]!) as unknown as TourView['target'] }, b, 14, side));
    inner.choose = () => moves.shift()!; let last: TourPose | null = null;
    for (let i = 0; i < 27 * 30; i++) { const p = tour.pose(i / 30, { daylight: null }); if (last && !p.cut) assert.equal(p.fov, last.fov, `${a} to ${b} at ${(i / 30).toFixed(1)} s`); if (last && i === 14 * 30 && !p.cut) glides++; last = p; }
    assert.equal(moves.length, 0);
  }
  assert.ok(glides > 60, `${glides} of 128 go over without a cut`);
});

test('a flyover shows as much round its target as through its former lens of 50 degrees, a detail as through 40', () => {
  const tall = (p: TourPose) => 2 * Math.hypot(...p.position.map((x, i) => x - p.target[i]!)) * Math.tan(p.fov * Math.PI / 360), d = [30, 24, 30], r = Math.hypot(...d);
  assert.ok(Math.abs(tall(makeMove(view, 'detail', 12, 1).at(0)) / (2 * 16 * Math.tan(20 * Math.PI / 180)) - 1) < 1e-9);
  const fly = makeMove(view, 'flyover', 20, 1).at(.5), y = 26 * 1.06 - 2, was = 2 * Math.hypot(30, y, 30) * Math.tan(25 * Math.PI / 180); assert.ok(Math.abs(tall(fly) / was - 1) < 1e-9, `${tall(fly)} ${was} ${r}`);
});
