// The written-down rectangles of the interiors lane's buildings are the ones their plans give, in the same order
// (node --test apps/web/src/atmosphere/indoors.test.ts). The page reads only the numbers: the plans, with their furniture,
// were 33 KB of its first load.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FLOOR, NEW_BUILDINGS, worldRect } from '../../../../mars/viewer/app/engine-view/content/assets/eden-interiors/buildings.ts';
import { INDOOR_RECTS, insideBuilding } from './indoors.ts';

test('every planned building has its rectangle, exactly as planned', () => {
  const planned = NEW_BUILDINGS.map((k) => [k.id, ...worldRect(k, -k.w / 2, -k.d / 2, k.w / 2, k.d / 2), FLOOR + k.h + .12]);
  assert.ok(planned.length > 0);
  assert.deepEqual(INDOOR_RECTS.slice(-planned.length), planned);
  assert.equal(new Set(INDOOR_RECTS.map((r) => r[0])).size, INDOOR_RECTS.length, 'a building is listed twice');
});

test('a point on a planned building\'s floor is inside, one above its ceiling is not', () => {
  for (const k of NEW_BUILDINGS) {
    assert.equal(insideBuilding(k.cx, FLOOR + 1, k.cz), true, k.id);
    assert.equal(insideBuilding(k.cx, FLOOR + k.h + 1, k.cz), false, k.id);
  }
});
