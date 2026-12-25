import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { NEAR_M, nearFor, seeFrom } from './near-plane.ts';
import { skyDepth, viewPast } from './atmosphere/sky-depth.ts';

/** How far apart two surfaces `z` metres away must lie to be told apart in a depth buffer of 24 bits. */
const apart = (near: number, z: number) => z * z / (near * 2 ** 24);

test('on foot, indoors and up to 20 m the picture begins where it always did', () => {
  for (const h of [-5, 0, 1.7, 8, 20]) assert.equal(nearFor(h), NEAR_M);
});
test('from high up paint a centimetre or two above the ground is told from it', () => {
  assert.ok(apart(nearFor(0), 1000) > 0.5); assert.ok(apart(nearFor(1000), 1000) < 0.015); assert.ok(apart(nearFor(100), 200) < 0.01);
  assert.ok(nearFor(100) > 0.4 && nearFor(100) <= 0.5); assert.ok(nearFor(1000) > 4.4 && nearFor(1000) <= 5.1); assert.ok(nearFor(1e6) <= 10);
});
test('it grows with the height without a jump', () => {
  for (let h = 0; h < 3000; h += 0.5) { const a = nearFor(h), b = nearFor(h + 0.5); assert.ok(b >= a && b < a * 1.1, `${h}`); }
});
test('what the camera follows is never cut, however high: a balloon eight metres away', () => {
  for (const d of [0.5, 2, 8, 40]) assert.ok(nearFor(900, d) <= Math.max(NEAR_M, d * 0.05));
});
test('a camera gets a new projection only when the value changes', () => {
  const c = new THREE.PerspectiveCamera(45, 1, 0.1, 2400); let made = 0; const own = c.updateProjectionMatrix.bind(c); c.updateProjectionMatrix = () => { made++; own(); };
  c.position.y = 12; seeFrom(c, 10); seeFrom(c, null); assert.equal(made, 0);
  c.position.y = 610; seeFrom(c, 10); seeFrom(c, 10); assert.equal(made, 1); assert.equal(c.near, nearFor(600));
  c.position.y = 12; seeFrom(c, 10); assert.equal(c.near, NEAR_M);
});
test('the sky stays behind all that is shown, in a usual view and in a long one', () => {
  for (const [end, land] of [[2400, 2112], [viewPast(3944), 3944]]) for (const h of [0, 100, 1000, 5000]) {
    const n = nearFor(h), depth = (end + n) / (end - n) - 2 * end * n / ((end - n) * land); assert.ok(depth < skyDepth(end), `${end} ${h}`);
  }
});
