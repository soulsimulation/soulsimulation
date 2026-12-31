// #11471: shaped ground on its way: the heights in between, and whatever lies on it.
import assert from 'node:assert/strict';
import test from 'node:test';
import { TILE_N } from '@souls/ground';
import { EASE_MS, GroundEase, heightAt, type Points } from './ground-ease.ts';

const flat = (h = 0) => new Float32Array(TILE_N * TILE_N).fill(h);
const hill = (h: number, i0 = 10, i1 = 20) => { const t = flat(); for (let j = i0; j <= i1; j++) for (let i = i0; i <= i1; i++) t[j * TILE_N + i] = h; return t; };
const points = (...at: [number, number, number][]): Points => ({ attr: null, array: Float32Array.from(at.flat()), stride: 3, offset: 0, count: at.length });
const y = (p: Points, n: number) => p.array[n * p.stride + 1]!;

test('what lies on the ground is where the ground is, all the way, and exactly there at the end', () => {
  const e = new GroundEase(), to = hill(4), was = flat(), road = points([15, 0.02, 15], [9.5, 0.02, 15], [40, 0.02, 40], [15, 0.02, 200]), square = points([15, 4, 15], [40, 0, 40]);
  assert.ok(e.begin([['0,0', to]], () => was, 1000)); e.add(road); e.add(square, true); e.step(1000); assert.deepEqual([y(road, 0), y(square, 0)].map((v) => Math.round(v * 1000)), [20, 0]);
  let last = 0;
  for (let t = 1000; t < 1000 + EASE_MS; t += 16) { assert.equal(e.step(t), false); const h = heightAt(e.tile('0,0')!, 15, 15); assert.ok(h >= last); last = h; assert.ok(Math.abs(y(road, 0) - 0.02 - h) < 1e-5); assert.ok(Math.abs(y(square, 0) - h) < 1e-5); assert.ok(Math.abs(y(road, 1) - 0.02 - heightAt(e.tile('0,0')!, 9.5, 15)) < 1e-5); }
  assert.equal(e.step(1000 + EASE_MS), true); assert.equal(e.busy, false); assert.equal(e.tile('0,0'), undefined); assert.equal(y(square, 0), 4); assert.ok(Math.abs(y(road, 0) - 4.02) < 1e-6);
  assert.deepEqual([y(road, 2), y(road, 3), y(square, 1)].map((v) => Math.round(v * 1000)), [20, 20, 0], 'what is elsewhere stays'); assert.equal(was[15 * TILE_N + 15], 0, 'the heights it came from are nobody\'s to change');
});

test('what is added on the way goes on from where the ground is', () => {
  const e = new GroundEase(); e.begin([['0,0', hill(4)]], () => flat(), 0); e.step(EASE_MS / 2); const h = heightAt(e.tile('0,0')!, 15, 15); assert.ok(Math.abs(h - 2) < 1e-6);
  const stone = points([15, h, 15]), square = points([15, 4, 15]); e.add(stone); e.add(square, true); e.step(EASE_MS / 2); assert.ok(Math.abs(y(stone, 0) - h) < 1e-6 && Math.abs(y(square, 0) - h) < 1e-6);
  e.step(EASE_MS); assert.deepEqual([y(stone, 0), y(square, 0)], [4, 4]);
});

test('copies and grass keep their own strides; a tile that goes, or too much ground at once, is not brought softly', () => {
  const e = new GroundEase(), m = new Float32Array(32); m[12] = 15; m[14] = 15; m[28] = 50; m[30] = 50; e.begin([['0,0', hill(4)]], () => flat(), 0); e.add({ attr: null, array: m, stride: 16, offset: 12, count: 2 }); e.step(EASE_MS); assert.deepEqual([m[13], m[29]], [4, 0]);
  assert.equal(e.begin([['0,0', null]], () => flat(), 0), false); assert.equal(e.begin(Array.from({ length: 20 }, (_, i) => [`${i},0`, flat(3)]), () => flat(), 0), false); assert.equal(e.busy, false);
  assert.equal(e.begin([['0,0', flat()]], () => flat(), 0), false, 'nothing to bring');
});
