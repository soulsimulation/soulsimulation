import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { hallPlan, LOOKS, SEEN, sentBack, sumShell } from './hall-light.ts';

const colour = (r: number, g = r, b = r) => new THREE.Color(r, g, b);
/** Pictures of a shell that is `cover` frame (in stripes) of one colour, with panes of another over all of it. */
function pictures(cover: number, frame: THREE.Color, veil: number, pane: THREE.Color) {
  const data = new Float32Array(SEEN * SEEN * 12 * 4);
  for (let n = 0; n < LOOKS.length; n++) for (let j = 0; j < SEEN; j++) for (let i = 0; i < SEEN; i++) {
    const at = (j * SEEN * 6 + n * SEEN + i) * 4; if ((i * 7 + j * 3) % 10 < cover * 10) data.set([frame.r, frame.g, frame.b, 1], at);
    data.set([pane.r, pane.g, pane.b, veil], at + SEEN * SEEN * 6 * 4);
  }
  return data;
}

void test('the plan says where the hall is, how high it is there, and a place to stand in it', () => {
  const inside = (x: number, y: number, z: number) => (Math.hypot(x, z) < 20 && y > 0 && y < 12 - Math.hypot(x, z) / 4 ? 1 : 0);
  const plan = hallPlan({ at: inside, box: [-32, -2, -32, 32, 14, 32], grid: { nx: 32, ny: 8, nz: 32, dx: 2, dy: 2, dz: 2 } })!;
  const at = (x: number, z: number) => plan.data.slice((Math.floor((z + 32) / 2) * 32 + Math.floor((x + 32) / 2)) * 2).slice(0, 2);
  assert.deepEqual([...at(1, 1)], [1, 14]); assert.equal(at(15, 1)[1], 10); assert.deepEqual([...at(25, 1)], [0, 0]);
  assert.equal(inside(...(plan.middle.toArray() as [number, number, number])), 1); assert.ok(Math.abs(plan.floor - Math.PI * 400) < 60, String(plan.floor));
  assert.equal(hallPlan({ at: () => 0, box: [0, 0, 0, 4, 4, 4], grid: { nx: 2, ny: 2, nz: 2, dx: 2, dy: 2, dz: 2 } }), null);
});

void test('frame and panes are told apart, and an opening lets all light through as it is', () => {
  const s = sumShell(pictures(0.4, colour(0.8, 0.7, 0.5), 0.5, colour(0, 1, 0.5)));
  assert.ok(Math.abs(s.share - 0.4) < 0.02, String(s.share)); assert.ok(Math.abs(s.frame.r / s.share - 0.8) < 1e-3); assert.ok(Math.abs(s.pane.r / (1 - s.share) - 0.5) < 1e-3 && Math.abs(s.pane.g / (1 - s.share) - 1) < 1e-3);
  const open = sumShell(pictures(0, colour(0), 0, colour(0))); assert.equal(open.share, 0); assert.ok(Math.abs(open.pane.g - 1) < 1e-6);
});

void test('a pale frame passes the floor\'s light on, paler than a dark one, and no hall gives out more than comes in', () => {
  const plan = { floor: Math.PI * 1600, high: 30 }, now = { floor: colour(1, 0.4, 0.2), lamps: colour(0), sky: colour(1) }, hall = (frame: THREE.Color, pane = colour(1)) => sentBack(sumShell(pictures(0.5, frame, 1, pane)), plan, now);
  const pale = hall(colour(0.8)), dark = hall(colour(0.1));
  assert.ok(pale.r > dark.r && pale.r > pale.b, 'the red floor shows in it'); assert.ok(pale.r < 1 && pale.b > 0.2);
  const teal = hall(colour(0.8), colour(0.3, 0.9, 0.8)); assert.ok(teal.g > teal.r, 'and so do the panes');
  const nothing = sentBack(sumShell(pictures(0, colour(0), 0, colour(0))), plan, { floor: colour(0), lamps: colour(0), sky: colour(0.7) }); assert.ok(Math.abs(nothing.g - 0.7) < 0.07, 'no shell to speak of: the open sky');
});
