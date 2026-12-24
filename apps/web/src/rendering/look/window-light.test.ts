import { test } from 'node:test';
import assert from 'node:assert/strict';
import { VolumeFill, type VolumeBox } from './light-volume.ts';
import { ShellMask, type ShellPart } from './shell-mask.ts';
import { WindowLight, type PanePart } from './window-light.ts';

type P3 = [number, number, number];
const BOX: VolumeBox = [-40, -2, -40, 40, 28, 40], CELL = 1;
/** Two triangles a quad, corners in order round it. */
const quads = (...of: P3[][]): ShellPart => ({ triangles: 2 * of.length, corner: (i, out) => { const [a, b, c, d] = of[Math.floor(i / 6)]; out.set([a, b, c, a, c, d][i % 6]); } });
/** A room 20 m wide and 8 m high round the middle: a window in the wall at x = 10, a door in the wall at z = 10, all else closed. */
const wall = (axis: 0 | 2, at: number, from: number, to: number, y0: number, y1: number): P3[] => ([[from, y0], [from, y1], [to, y1], [to, y0]] as const).map(([s, y]) => (axis === 0 ? [at, y, s] : [s, y, at]));
const roof: P3[] = [[-10, 8, -10], [10, 8, -10], [10, 8, 10], [-10, 8, 10]];
const clay = quads(roof, wall(0, -10, -10, 10, -2, 8), wall(2, -10, -10, 10, -2, 8), wall(2, 10, -10, -1.5, -2, 8), wall(2, 10, 1.5, 10, -2, 8), wall(2, 10, -1.5, 1.5, 3, 8), wall(0, 10, -10, -3, -2, 8), wall(0, 10, 3, 10, -2, 8), wall(0, 10, -3, 3, -2, 1), wall(0, 10, -3, 3, 5, 8));
const facing = quads(wall(0, 10, -3, 3, 1, 5)), window: PanePart = { ...facing, corner: (i, out) => facing.corner(i, out), through: (_i, out) => { out.set([0.1, 0.6, 0.5]); } };
function room(strength = 1, limit = 0) {
  const fill = new VolumeFill(BOX, [-6, 0, 6].flatMap((x) => [-6, 0, 6].map((z) => ({ x, y: 1, z, weight: 1, from: 'subject' as const }))), { cell: CELL, reach: 28, soft: 2, limit: 0.3 }), { nx, ny, nz } = fill.grid;
  const mask = new ShellMask(BOX, fill.grid, [clay, facing], 6); assert.ok(mask.step()); assert.ok(mask.closed);
  const lit = new VolumeFill(BOX, [-6, 0, 6].flatMap((x) => [-6, 0, 6].map((z) => ({ x, y: 1, z, weight: 1, from: 'subject' as const }))), { cell: CELL, reach: 28, soft: 2, limit: 0.3, mask: (x, y, z) => mask.share(x, y, z) }); assert.ok(lit.step());
  const before = lit.cells.slice(), light = new WindowLight(BOX, lit.grid, lit.cells, mask, [window], { strength, reach: 14, limit }); assert.ok(light.step());
  const at = (x: number, z: number, y = -0.5) => { const q = ((Math.floor(z - BOX[2]) * ny + Math.floor(y - BOX[1])) * nx + Math.floor(x - BOX[0])) * 4; return [...lit.cells.subarray(q, q + 4)]; };
  return { at, light, before, cells: lit.cells, n: nx * ny * nz };
}

void test('the ground before a window is lit in the colour of its pane, before an open door in the lamps\' own, and before a closed wall not at all', () => {
  const { at, light } = room(), [r, g, b, w] = at(13, 0);
  assert.ok(g > 0 && Math.abs(r / g - 1 / 6) < 1e-3 && Math.abs(b / g - 5 / 6) < 1e-3, `${r} ${g} ${b}`); assert.ok(Math.abs(w + Math.hypot(r, g, b)) < 1e-6, 'marked as light in the open');
  const door = at(0, 13); assert.ok(door[0] > 0 && door[0] === door[1] && door[1] === door[2]);
  for (const [x, z] of [[-13, 0], [-11, 6], [0, -13], [6, -11]]) assert.ok(at(x, z).every((v) => v === 0), `a closed wall at ${x}, ${z}`);
  assert.ok(light.pieces.every((p) => p.nx > 0.9 || p.nz > 0.9), 'nothing else sends light');
});

void test('it grows weaker and softer with the distance, ends at its reach, and is even from cell to cell', () => {
  const { at } = room(), g = (x: number, z: number) => at(x, z)[1];
  assert.ok(g(12, 0) > g(15, 0) && g(15, 0) > g(19, 0) && g(19, 0) > 0); assert.equal(g(26, 0), 0);
  assert.ok(g(12, 7) / g(12, 0) < g(18, 7) / g(18, 0), 'its sides are sharper near the window');
  for (let x = 12; x < 24; x++) for (let z = -8; z < 8; z++) assert.ok(Math.abs(g(x, z) - g(x + 1, z)) < 0.45 * g(12, 0) && Math.abs(g(x, z) - g(x, z + 1)) < 0.45 * g(12, 0), `${x} ${z}`);
});

void test('nothing changes inside, and twice the strength is twice the light', () => {
  const { before, cells, at } = room(), twice = room(2);
  for (let q = 0; q < cells.length; q += 4) if (before[q + 3] > 0) assert.equal(cells[q + 3], before[q + 3]);
  assert.ok(Math.abs(twice.at(13, 0)[1] / at(13, 0)[1] - 2) < 1e-3);
});

void test('with a limit no place gets more than that, far places keep nearly all, and the colour stays', () => {
  const own = room(40), held = room(40, 0.12), size = (c: number[]) => Math.hypot(c[0], c[1], c[2]); let most = 0;
  for (let x = 11; x < 25; x++) for (let z = -9; z < 9; z++) { const a = own.at(x, z), b = held.at(x, z); most = Math.max(most, size(b)); if (size(a) > 0) assert.ok(size(b) > 0 && size(b) < size(a) && Math.abs(b[0] / b[1] - a[0] / a[1]) < 1e-3); }
  assert.ok(most > 0.03 && most < 0.12, `${most}`); assert.ok(size(held.at(23, 0)) > 0.8 * size(own.at(23, 0)));
});
