import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { fitNearPlane, setDepthFitCut, setDepthFitView } from '../../../mars/viewer/lib/depth-fit.ts';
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

test('#11663: a camera with a cut draws nothing over it and everything under it, through every shader, until the cut is taken off', () => {
  const c = new THREE.PerspectiveCamera(35, 1.33, 0.1, 2400); c.position.set(6, 14, 5); c.lookAt(0, 1, 0); c.updateMatrixWorld();
  const at = (x: number, y: number, z: number) => { const p = new THREE.Vector3(x, y, z).project(c); return Math.abs(p.x) <= 1 && Math.abs(p.y) <= 1 && p.z >= -1 && p.z <= 1; }, plain = fitNearPlane(c) && c.projectionMatrix.clone();
  assert.ok(at(0, 2.2, 0) && at(1, 1, 1));
  setDepthFitCut(c, 2.05); fitNearPlane(c); fitNearPlane(c); // a picture is drawn in more than one pass
  for (const [x, z] of [[0, 0], [1, 1], [-2, 1], [2, -2]]) { assert.ok(at(x, 2.0, z), `under the cut at ${x}, ${z}`); assert.ok(at(x, 0, z)); assert.ok(!at(x, 2.1, z), `over the cut at ${x}, ${z}`); }
  const near = new THREE.Vector3(0, 1.5, 0).project(c).z, far = new THREE.Vector3(0, 0, 0).project(c).z; assert.ok(near < far, 'what is nearer is still in front');
  const back = new THREE.Vector3(0.5, 1, 0.5).project(c).unproject(c); assert.ok(back.distanceTo(new THREE.Vector3(0.5, 1, 0.5)) < 1e-3, 'a depth is still read back as a place');
  setDepthFitCut(c, null); c.updateProjectionMatrix(); fitNearPlane(c);
  assert.deepEqual(c.projectionMatrix.elements, plain.elements);
});
