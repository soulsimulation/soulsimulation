import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { hallGives, hallPlan, LOOKS, SEEN, onDome, sumShell, thickPanes, withThickPanes } from './hall-light.ts';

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

const sentBack = (shell: Parameters<typeof hallGives>[0], plan: Parameters<typeof hallGives>[1], now: { floor: THREE.Color; lamps: THREE.Color; sky: THREE.Color; sun?: THREE.Color }) => {
  const g = hallGives(shell, plan), out = new THREE.Color(0, 0, 0); for (const k of ['floor', 'lamps', 'sky', 'sun'] as const) if (now[k]) out.add(g[k].multiply(now[k]!)); return out;
};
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

void test('thick panes let in what their glass leaves, and glow in the sun by the colour that is in them', () => {
  const pane = (r: number, g: number, b: number, metres = 0.1) => { const m = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial()); m.geometry.setAttribute('color', new THREE.Float32BufferAttribute([r, g, b], 3)); m.geometry.setAttribute('_pane', new THREE.Float32BufferAttribute([metres, 1, 1], 3)); return m; };
  assert.equal(thickPanes([pane(0.1, 0.3, 0.3)], {}), null, 'a look without thick glass'); assert.equal(thickPanes([new THREE.Mesh()], { thickness: 0.2 }), null, 'panes without numbers');
  const teal = thickPanes([pane(0.09, 0.36, 0.36)], { thickness: 0.2, body: 0.8 })!; assert.ok(Math.abs(teal.through.r - 0.92 * 0.3) < 1e-6 && Math.abs(teal.through.g - 0.92 * 0.6) < 1e-6, 'half the thickness, the root of the colour');
  assert.ok(teal.glow.g > 2 * teal.glow.r); assert.ok(thickPanes([pane(0.5, 0.5, 0.5)], { thickness: 0.2, body: 0.8 })!.glow.g < 1e-9, 'clear glass does not glow');
  const plan = { floor: Math.PI * 1600, high: 30 }, seen = withThickPanes(sumShell(pictures(0.5, colour(0.4), 0, colour(1))), teal), light = (sun: number) => sentBack(seen, plan, { floor: colour(0), lamps: colour(0), sky: colour(0.7), sun: colour(sun) });
  assert.ok(light(0).r < light(0).g && light(1).g > light(0).g); assert.ok(light(1).g < 0.5 * 0.7 + 0.2, 'no more than came');
  assert.equal(onDome(1), 0.5); assert.equal(onDome(-1), 0);
});
