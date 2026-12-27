import test from 'node:test';
import assert from 'node:assert/strict';
import { largestFirst, screenShare, type Block } from './arrival-order.ts';

const eye = [0, 75, 160], target = [0, 0, 0], block = (x: number, z: number, a = 5, high = 6): Block => ({ x, z, a, b: a, yaw: 0, y0: 0, y1: high });
const share = (b: Block) => screenShare(b, eye, target, 45, 390 / 844);

test('a thing\'s share of the picture: larger or nearer is more, out of it or behind the camera is nothing', () => {
  assert.ok(share(block(0, 0)) > 0 && share(block(0, 0, 10, 12)) > 2 * share(block(0, 0)) && share(block(0, 60)) > share(block(0, 0)));
  assert.equal(share(block(200, 0)), 0); assert.equal(share(block(0, 400)), 0); assert.equal(share(block(0, 155)), 0, 'under the camera, below the picture');
  assert.ok(Math.abs(screenShare(block(0, 0, 1000, 1000), [0, 20, 2000], [0, 20, 0], 45, 1) - 1) < .5);
});

test('from above the largest on the screen come first, then the rest of the picture, then what stands in houses or out of it', () => {
  const things = [{ id: 'path', b: null, near: true }, { id: 'far road', b: null, near: false }, { id: 'chair', b: block(0, 0, .3, 1), inside: true, near: true }, { id: 'post', b: block(2, 2, .1, 2), near: true }, { id: 'behind', b: block(0, 400), near: false }, { id: 'house', b: block(0, -40), near: false }, { id: 'hall', b: block(10, 50, 9, 9), near: false }] as { id: string; b: Block | null; near: boolean; inside?: true }[];
  const got = largestFirst(things, (e) => e.near, (e) => !e.inside, (e) => (e.b ? share(e.b) : null), 2);
  assert.deepEqual(got.list.map((e) => e.id), ['path', 'hall', 'house', 'post', 'far road', 'chair', 'behind']); assert.equal(got.first, 3); assert.equal(got.inView, 4);
});
