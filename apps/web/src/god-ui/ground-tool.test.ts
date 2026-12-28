// #11471: what Build's Ground tool says and shows, and its switch.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { GROUND_TOOL, groundTool } from './features.ts';
import type { BuildNode } from '../v2-engine/creator-build.ts';
import { GroundRing, done, radiusOf, roundThing } from './ground-tool.ts';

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

test('what stands in the way is ringed as wide as it is, not with a ring lost on a house', () => {
  const nodes = new Map<string, BuildNode>([
    { id: 'g', kind: 'souls:ground@1', parent: null, pos: [0, 0, 0] }, { id: 'h', kind: 'x:hall@1', parent: 'g', pos: [10e6, 0, -4e6] }, { id: 's', kind: 'x:somebody@1', parent: 'g', pos: [1e6, 0, 1e6] },
  ].map((n) => [n.id, { rot: [1 << 30, 0, 0, 0], ...n } as BuildNode])), entries = [{ kind: 'x:hall', geometry: { bounds_mm: [12000, 5000, 9000] } }];
  const it = roundThing(nodes, 'h', entries)!; assert.deepEqual(it.c, [10, -4]); assert.ok(Math.abs(it.r - 7.8) < 1e-9);
  assert.equal(roundThing(nodes, 's', entries), null, 'no size known: the small ring'); assert.equal(roundThing(nodes, 'gone', entries), null);
});

test('while one drags, the ring shows the ground as it would be; where it can\'t be made, only the ring', () => {
  const scene = new THREE.Group(), ring = new GroundRing(scene), form = scene.getObjectByName('ground-to-be')!, flat = () => 5;
  const heights = () => { const p = (form.children[0] as THREE.Mesh).geometry.attributes.position!; return Array.from({ length: p.count }, (_, i) => [Math.hypot(p.getX(i) - 2, p.getZ(i) - 3), p.getY(i) - 0.08] as const); };
  ring.show([2, 3], 12, flat, 20, 'raise'); assert.equal(form.visible, true);
  const up = heights(); assert.ok(Math.abs(Math.max(...up.map((h) => h[1])) - 8) < 1e-4, '3 m up in the middle'); for (const [r, y] of up) if (r > 11.99) assert.ok(Math.abs(y - 5) < 1e-4, 'and nothing at the ring');
  ring.show([2, 3], 12, flat, 20, 'lower'); assert.ok(Math.abs(Math.min(...heights().map((h) => h[1])) - 2) < 1e-4);
  ring.show([2, 3], 12, (x) => x, 20, 'flat'); for (const [r, y] of heights()) if (r < 6) assert.ok(Math.abs(y - 2) < 0.5, `flat inside: ${r} ${y}`);
  ring.show([2, 3], 12, (x) => x, 20, 'water'); assert.equal(form.visible, false, 'too steep for a pond'); assert.equal(ring.shown, true);
  ring.show([2, 3], 12, flat, 20, 'water'); assert.equal(form.visible, true); ring.show([2, 3], 12, flat); assert.equal(form.visible, false, 'round a thing: only the ring');
  ring.show([2, 3], 12, flat, 20, 'raise'); ring.hide(); assert.equal(form.visible, false); ring.dispose(); assert.equal(scene.children.length, 0);
});
