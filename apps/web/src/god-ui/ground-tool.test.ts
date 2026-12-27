// #11471: what Build's Ground tool says and shows, and its switch.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { GROUND_TOOL, groundTool } from './features.ts';
import { GroundRing, done, radiusOf } from './ground-tool.ts';

test('the tool is off until it is approved; the address decides for one page', () => {
  assert.equal(GROUND_TOOL, false); assert.deepEqual(['', '?ground=1', '?ground=0', '?x=1'].map((s) => groundTool(s)), [GROUND_TOOL, true, false, GROUND_TOOL]);
});

test('a drag gives a size in half metres, never less than 2 m or more than `land` takes', () => {
  assert.deepEqual([radiusOf([0, 0], [3, 4]), radiusOf([0, 0], [0.1, 0]), radiusOf([1, 1], [1, 7.3]), radiusOf([0, 0], [9000, 0])], [5, 2, 6.5, 400]);
});

test('what was done is said with its size and what went along', () => {
  assert.equal(done('raise', 12, 0), 'Raised the ground: 24 m across, 3 m up.');
  assert.equal(done('water', 5, 1), 'Dug a pond: 10 m across, 1.2 m deep. One thing went along.');
  assert.equal(done('flat', 6, 3), 'Made the ground flat: 12 m across, as high as its middle. 3 things went along.');
});

test('the ring lies on the ground at every point, and is wider from afar', () => {
  const scene = new THREE.Group(), ring = new GroundRing(scene), mesh = scene.children[0] as THREE.Mesh, height = (x: number, z: number) => x / 10 + Math.sin(z);
  assert.equal(ring.shown, false); ring.show([4, -2], 6, height); assert.equal(ring.shown, true);
  const p = mesh.geometry.attributes.position!, wide = () => 6 - Math.hypot(p.getX(0) - 4, p.getZ(0) + 2);
  for (let i = 0; i < p.count; i++) assert.ok(Math.abs(p.getY(i) - height(p.getX(i), p.getZ(i)) - 0.08) < 1e-5); assert.ok(Math.abs(Math.hypot(p.getX(1) - 4, p.getZ(1) + 2) - 6) < 1e-5);
  const near = wide(); ring.show([4, -2], 6, height, 100); assert.ok(wide() > near * 3); ring.hide(); assert.equal(ring.shown, false); ring.dispose(); assert.equal(scene.children.length, 0);
});
