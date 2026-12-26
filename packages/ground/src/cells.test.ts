import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EDGE_M, OWN_REACH, eachCell, ownReach, ownRect, type Rect } from './cells.ts';

const WORLD: Rect = [-500, -500, 500, 500];
const cells = (box: Rect, cell: number, world: Rect | null) => { const out: string[] = []; eachCell(box, cell, world, (i, j) => out.push(`${i},${j}`)); return out; };

test('a box inside the world has every cell it reaches, row by row', () => {
  assert.deepEqual(cells([-1, 0, 16, 15.9], 16, WORLD), ['-1,0', '0,0', '1,0']);
  assert.deepEqual(cells([-1, 0, 16, 15.9], 16, null), ['-1,0', '0,0', '1,0']);
  assert.deepEqual(cells([3, 3, 3, 3], 16, WORLD), ['0,0']);
});
test('a box larger than the world, or beyond its edge, has the world\'s cells and those 500 m round them', () => {
  assert.equal(EDGE_M, 500);
  assert.equal(cells([-5e4, -5e4, 5e4, 5e4], 16, WORLD).length, 126 * 126);
  assert.deepEqual(cells([970, 0, 9000, 1], 16, WORLD), ['60,0', '61,0', '62,0']);
  assert.deepEqual(cells([1010, 0, 1100, 1], 16, WORLD), [], 'wholly outside');
  assert.deepEqual(cells([600, 0, 700, 1], 16, WORLD), cells([600, 0, 700, 1], 16, null), 'at the edge: as it is');
});
test('a box with an end that is no number has no cells; one without an end is cut to the world', () => {
  assert.deepEqual(cells([NaN, 0, 1, 1], 16, WORLD), []);
  assert.deepEqual(cells([-Infinity, -Infinity, Infinity, Infinity], 16, null), []);
  assert.equal(cells([-Infinity, 0, Infinity, 1], 16, WORLD).length, 126);
});
test('a thing\'s own box counts 1 km across at most, round its middle', () => {
  assert.equal(ownReach(12), 12); assert.equal(ownReach(5e4), OWN_REACH);
  assert.deepEqual(ownRect([0, 0, 40, 40]), [0, 0, 40, 40]);
  assert.deepEqual(ownRect([1000, 0, 101000, 40]), [50500, 0, 51500, 40]);
});
