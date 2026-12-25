import test from 'node:test';
import assert from 'node:assert/strict';
import { landIn, landOfTiles } from './ground-size.ts';

test('a side of whole hundreds of metres ends there, a grown one where its tiles do', () => {
  assert.deepEqual(landIn([-512, -512, 512, 512]), [-500, -500, 500, 500]);
  assert.deepEqual(landIn([-1216, -640, 1216, 640]), [-1200, -600, 1200, 600]);
  assert.deepEqual(landIn([-512, -512, 576, 512]), [-500, -500, 576, 500], 'by one tile: not back to 500, which would leave it out');
  assert.deepEqual(landIn([-64, 0, 64, 128]), [-64, 0, 64, 100]);
  assert.deepEqual(landIn([-1000, -1000, 1000, 1050]), [-1000, -1000, 1000, 1050], 'bounds that are no tile\'s edge are as they are said');
  assert.deepEqual(landOfTiles(['-8,-8', '7,7', '0,3']), [-500, -500, 500, 500]); assert.equal(landOfTiles([]), null);
});
