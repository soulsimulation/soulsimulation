import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { VolumeFill, type VolumeBox, type VolumeLamp } from './light-volume.ts';
import { STEP, VolumeFade } from './volume-fade.ts';

const { toHalfFloat, fromHalfFloat } = THREE.DataUtils, BOX: VolumeBox = [-40, -3, -30, 40, 20, 30];
const lamps = (moved: number): VolumeLamp[] => Array.from({ length: 40 }, (_, i) => ({ x: (i * 61.8) % 70 - 35 + (i === 7 ? moved : 0), y: 1, z: (i * 38.2) % 50 - 25, weight: 1, from: 'subject' }));
const filled = (moved: number) => { const f = new VolumeFill(BOX, lamps(moved), { cell: 1.4, reach: 12, soft: 1, limit: 0.35 }, toHalfFloat); f.step(); return f; };

void test('from one state of the lamps to the next in steps nobody sees, and only what changes is sent', () => {
  const was = filled(0), next = filled(1), { grid } = was, { nx, ny, nz } = grid, card = was.half!.slice(), shown = was.half!.slice(), fade = new VolumeFade(grid, shown, next.cells, next.half!, 2, toHalfFloat, fromHalfFloat);
  let pictures = 0, sent = 0, largest = 0, longest = 0, total = 0;
  while (!fade.done && pictures < 1000) {
    const before = card.slice(), from = performance.now();
    fade.step(1 / 60, Infinity, ({ x, y, z, nx: w, ny: h }) => { sent += w * h; for (let j = y; j < y + h; j++) { const q = ((z * ny + j) * nx + x) * 4; card.set(shown.subarray(q, q + w * 4), q); } });
    const ms = performance.now() - from; total += ms; longest = Math.max(longest, ms); pictures++;
    for (let q = 3; q < card.length; q += 4) if (card[q] !== before[q]) { const a = fromHalfFloat(before[q]), b = fromHalfFloat(card[q]); largest = Math.max(largest, Math.abs(b - a) / Math.max(0.02, a, fromHalfFloat(next.half![q]), fromHalfFloat(was.half![q]))); }
  }
  assert.ok(pictures >= 120 && pictures < 400, `${pictures} pictures of 1/60 s`);
  assert.deepEqual(card, next.half, 'and then it is the next state, to the last bit');
  assert.ok(largest <= STEP * 1.5, `the largest step ${largest}`); // half floats round
  assert.ok(sent < 8 * nx * ny * nz, `${(sent / (nx * ny * nz)).toFixed(2)} grids sent`);
  console.log(`${pictures} pictures, largest step ${(100 * largest).toFixed(2)} %, ${(sent / (nx * ny * nz)).toFixed(2)} grids sent, ${(total / pictures).toFixed(2)} ms a picture, the first ${longest.toFixed(1)} ms`);
});

void test('it keeps to its time in a picture, and the same lamps are no work', () => {
  const was = filled(0), next = filled(3), fade = new VolumeFade(was.grid, was.half!.slice(), next.cells, next.half!, 2, toHalfFloat, fromHalfFloat); let n = 0;
  while (!fade.done && n++ < 100_000) { let sent = 0; fade.step(1 / 60, 0, () => { sent++; }); assert.ok(sent <= 1, 'one slice, and the time is up'); }
  assert.ok(fade.done);
  const none = new VolumeFade(was.grid, was.half!.slice(), was.cells, was.half!, 2, toHalfFloat, fromHalfFloat); let sent = 0; none.step(1 / 60, Infinity, () => { sent++; }); assert.ok(none.done && sent === 0);
});
