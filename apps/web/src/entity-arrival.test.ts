// node --test apps/web/src/entity-arrival.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { ARRIVAL_AT, ARRIVAL_MAX, ARRIVAL_MIN, busiestSpot, entityArrivalPose, standOff } from './entity-arrival.ts';
const flat = () => 0;
const d = (p: { eye: number[]; target: number[] }) => Math.hypot(p.eye[0] - p.target[0], p.eye[1] - p.target[1], p.eye[2] - p.target[2]);
test('an empty plain: the middle of the world at the near distance, low enough to keep the horizon (not 320 m away)', () => {
  const p = entityArrivalPose([-120, -120, 120, 120], 0, flat, 45, 1280 / 860);
  assert.deepEqual(p.target, [0, 0, 0]);
  assert.ok(Math.abs(d(p) - ARRIVAL_MIN) < 1e-6, String(d(p)));
  assert.ok(Math.abs(p.eye[1] - ARRIVAL_MIN * Math.sin(16 * Math.PI / 180)) < 1e-6);
});
test('a built world: centred on what was built, distance fits it but stays within the human range', () => {
  const small = entityArrivalPose([-8, -8, 8, 8], 3, flat, 45, 1.5);
  assert.deepEqual(small.target, [0, 0, 0]); assert.equal(small.distance, ARRIVAL_MIN);
  const mid = entityArrivalPose([0, -30, 40, 10], 6, () => 2, 45, 1.5);
  assert.deepEqual(mid.target, [20, 2, -10]); assert.ok(mid.distance > ARRIVAL_MIN && mid.distance <= ARRIVAL_MAX, String(mid.distance));
  const huge = entityArrivalPose([-500, -500, 500, 500], 40, flat, 45, 1.5);
  assert.equal(huge.distance, ARRIVAL_MAX);
  for (const p of [small, mid, huge]) { assert.ok(Math.abs(d(p) - p.distance) < 1e-6); assert.ok(p.eye[1] > p.target[1]); }
});
test('ground height and bad input', () => {
  const hill = entityArrivalPose([10, 10, 20, 20], 1, () => 7);
  assert.equal(hill.target[1], 7); assert.ok(hill.eye[1] > 7);
  const off = entityArrivalPose([NaN, 0, 1, 1] as unknown as [number, number, number, number], 2, () => null);
  assert.ok(off.eye.every(Number.isFinite) && off.target.every(Number.isFinite));
});
test('the god panel covers the right of the view: what was built lands in the uncovered middle, not under the panel', () => {
  const full = entityArrivalPose([-10, -10, 10, 10], 4, flat, 45, 1.5, 1), covered = entityArrivalPose([-10, -10, 10, 10], 4, flat, 45, 1.5, 0.7);
  assert.deepEqual(full.target, [0, 0, 0]);
  // the target moved to the camera's right: right = forward × up, forward = target − eye (horizontal)
  const fx = covered.target[0] - covered.eye[0], fz = covered.target[2] - covered.eye[2], rx = -fz, rz = fx;
  assert.ok(covered.target[0] * rx + covered.target[2] * rz > 0);
  // and the built centre (0,0,0) projects left of the screen centre by about (1 − 0.7)/2 of the view width
  const n = Math.hypot(rx, rz), along = -(covered.target[0] * rx + covered.target[2] * rz) / n;
  const width = 2 * covered.distance * Math.tan(22.5 * Math.PI / 180) * 1.5;
  assert.ok(Math.abs(along / width + 0.15) < 0.01, String(along / width));
});

test('portrait phone: a large built world is framed nearer than on a landscape screen, landscape unchanged', () => {
  const big: [number, number, number, number] = [-100, -100, 100, 100], g = () => 0;
  const wide = entityArrivalPose(big, 50, g, 45, 16 / 9), tall = entityArrivalPose(big, 50, g, 45, 390 / 844);
  assert.equal(wide.distance, 110);
  assert.ok(tall.distance < 60 && tall.distance >= 22, `portrait distance ${tall.distance}`);
});
test('a world with its own arrival spot (Little Martians: the flag named arrival at the Ceramic Commons) is framed there, near', () => {
  const big: [number, number, number, number] = [-135, -135, 135, 135];
  const p = entityArrivalPose(big, 435, () => 1, 45, 1.5, 1, [0, 18]);
  assert.deepEqual([p.target[0], p.target[2]], [0, 18]); assert.equal(p.target[1], 1);
  assert.equal(p.distance, ARRIVAL_AT); assert.ok(Math.abs(d(p) - ARRIVAL_AT) < 1e-6);
  const phone = entityArrivalPose(big, 435, flat, 45, 390 / 844, 1, [0, 18]);
  assert.ok(phone.distance <= ARRIVAL_AT && phone.distance >= ARRIVAL_MIN, String(phone.distance));
  const none = entityArrivalPose(big, 435, flat, 45, 1.5, 1, null), bad = entityArrivalPose(big, 435, flat, 45, 1.5, 1, [NaN, 3]);
  assert.deepEqual(none, bad); assert.equal(none.distance, ARRIVAL_MAX);
});

// #10604: a storm front and a few rocks a kilometre out pulled the middle of a world's box onto empty land
const hall: [number, number][] = Array.from({ length: 60 }, (_, i) => [(i % 10) * 6 - 27, Math.floor(i / 10) * 6 - 15]), far: [number, number][] = [[1450, -150], [1230, -130], [-460, 200], [900, 470]];
test('the busiest spot is where most things stand, not the middle of the box round them', () => {
  const c = busiestSpot([...far, ...hall])!; assert.ok(Math.hypot(c[0], c[1]) < 2, String(c));
  assert.equal(busiestSpot([]), null); assert.deepEqual(busiestSpot([[7, -3]]), [7, -3]); assert.deepEqual(busiestSpot([[NaN, 0], [7, -3]]), [7, -3]);
  const camps: [number, number][] = [[-300, 0], [-299, 0], [300, 0], [301, 0]]; assert.deepEqual(busiestSpot(camps), [-299.5, 0], 'the first of two equal ones, every time');
});
test('a world too wide to be shown whole opens on its busiest spot; one that fits is framed whole, as before', () => {
  const box: [number, number, number, number] = [-460, -150, 1450, 470], c = busiestSpot([...far, ...hall])!, p = entityArrivalPose(box, 64, flat, 45, 1.6, 1, null, { c, wide: 0 });
  assert.deepEqual([p.target[0], p.target[2], p.distance], [c[0], c[1], ARRIVAL_MAX]);
  const near: [number, number, number, number] = [0, -30, 40, 10]; assert.deepEqual(entityArrivalPose(near, 6, flat, 45, 1.5, 1, null, { c: [3, 3], wide: 0 }), entityArrivalPose(near, 6, flat, 45, 1.5));
});
test('inside a wide building the camera stands back from its middle; the world\'s own arrival spot still wins', () => {
  const box: [number, number, number, number] = [-460, -150, 1450, 470], spot = { c: [0, 0] as [number, number], wide: 211 }, p = entityArrivalPose(box, 64, flat, 45, 1.6, 1, null, spot);
  assert.equal(p.distance, standOff(211)); assert.ok(Math.hypot(p.eye[0], p.eye[2]) > 211 / 2 + 40, 'well outside its walls');
  assert.deepEqual(entityArrivalPose(box, 64, flat, 45, 1.6, 1, [0, 18], spot), entityArrivalPose(box, 64, flat, 45, 1.6, 1, [0, 18]));
});
