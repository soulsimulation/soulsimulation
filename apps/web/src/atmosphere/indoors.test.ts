// The written-down rectangles of the interiors lane's eight buildings are the ones their plans gave
// (node --test apps/web/src/atmosphere/indoors.test.ts). The plans went with the old engine's drawings (#12300); the digest was
// taken from them before.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { INDOOR_RECTS, insideBuilding } from './indoors.ts';

const planned = INDOOR_RECTS.slice(-8), FLOOR = 0.15;

test('every planned building has its rectangle, exactly as planned', () => {
  assert.equal(createHash('sha256').update(JSON.stringify(planned)).digest('hex').slice(0, 16), '2b210608cae0ff1f');
  assert.equal(new Set(INDOOR_RECTS.map((r) => r[0])).size, INDOOR_RECTS.length, 'a building is listed twice');
});

test('a point on a planned building\'s floor is inside, one above its ceiling is not', () => {
  for (const [id, x0, z0, x1, z1, top] of planned) {
    assert.equal(insideBuilding((x0 + x1) / 2, FLOOR + 1, (z0 + z1) / 2), true, id);
    assert.equal(insideBuilding((x0 + x1) / 2, top + 0.88, (z0 + z1) / 2), false, id);
  }
});
