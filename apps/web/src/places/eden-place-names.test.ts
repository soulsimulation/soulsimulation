// The page's short lists of the first Eden's names say what the world's own files say.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/places/eden-place-names.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { EDEN_ENCLOSED, EDEN_PLACE_NAMES } from './eden-place-names.ts';
import { EDEN_VIEWER_PLACES } from './WorldEdenPlaceData.ts';

const json = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
test('every place of the first Eden has its name, and every spot its label', () => {
  assert.deepEqual(EDEN_PLACE_NAMES, Object.fromEntries(json('../../../../worlds/eden/places.v1.json').places.map((p: { id: string; name: string }) => [p.id, p.name])));
  assert.deepEqual(json('./eden-spot-names.json'), Object.fromEntries(json('../../../../worlds/eden/activity-spots.v1.json').spots.filter((s: { label?: string }) => s.label).map((s: { id: string; label: string }) => [s.id, s.label])));
});
test('an enclosed place has the level, the depth and the outline of the whole table', () => {
  const by = new Map(EDEN_VIEWER_PLACES.map((p) => [p.id, p])), depth = (id: string): number => { const up = by.get(id)?.parent; return up ? 1 + depth(up) : 0; };
  assert.deepEqual(EDEN_ENCLOSED, EDEN_VIEWER_PLACES.filter((p) => p.enclosed).map((p) => [p.id, p.level, depth(p.id), ...p.polygon.flat()]));
  assert.equal(EDEN_ENCLOSED.length, 80);
});
