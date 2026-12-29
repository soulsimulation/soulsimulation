import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { fitNearPlane, setDepthFitView } from '../../../mars/viewer/lib/depth-fit.ts';
import { skyDepth, viewPast } from './atmosphere/sky-depth.ts';

/** Where the picture of a camera at height `y` begins; `known`: what the page tells of it. */
const near = (y: number, known?: { ground: number | null; subject?: number }) => {
  const c = new THREE.PerspectiveCamera(45, 1, 0.1, 2400); c.position.y = y; c.updateMatrixWorld(); if (known) setDepthFitView(c, known.ground, known.subject); fitNearPlane(c); return c.near;
};
const close = (a: number, b: number) => assert.ok(Math.abs(a - b) <= b * 0.021, `${a}, not ${b}`);

test('on ground 30 m above zero the picture begins right before the camera, as on ground at zero (#10677)', () => {
  close(near(31.7), 1.11);   // a camera of which the page says nothing, as before
  close(near(31.7, { ground: 30 }), 0.1); close(near(41.2, { ground: 40 }), 0.1);
  close(near(31.7, { ground: 0, subject: 2 }), 0.1);   // on a roof, which is no ground: by what it follows
});
test('from high up it begins farther out, and never nearer than before', () => {
  close(near(1000, { ground: 0 }), 5); close(near(1040, { ground: 40 }), 5); close(near(1e5, { ground: 0 }), 10); close(near(1000, { ground: null }), 5);
  let last = 0; for (let h = 0; h < 3000; h += 5) { const n = near(h, { ground: 0 }); assert.ok(n >= last * 0.979 && n >= near(h) * 0.979, `${h} m`); last = n; }
});
test('what the camera follows is never cut, and a Soul\'s own eyes begin at the least', () => {
  for (const d of [0, 2, 8, 40]) assert.ok(near(900, { ground: 0, subject: d }) <= Math.max(0.1, d * 0.05) * 1.021, `${d} m`);
});
test('the sky stays behind all that is shown, in a usual view and in a long one', () => {
  for (const [end, land] of [[2400, 2112], [viewPast(3944), 3944]]) for (const h of [0, 100, 1000, 5000]) {
    const n = near(h, { ground: 0 }), depth = (end + n) / (end - n) - 2 * end * n / ((end - n) * land); assert.ok(depth < skyDepth(end), `${end} ${h}`);
  }
});
