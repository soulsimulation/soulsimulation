// The page's short lists of the first Eden's names say what the world's own files say.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/eden-place-names.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { EDEN_ENCLOSED, EDEN_PLACE_NAMES } from './eden-place-names.ts';

const json = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
test('every place of the first Eden has its name, and every spot its label', () => {
  assert.deepEqual(EDEN_PLACE_NAMES, Object.fromEntries(json('../../../worlds/eden/places.v1.json').places.map((p: { id: string; name: string }) => [p.id, p.name])));
  assert.deepEqual(json('./eden-spot-names.json'), Object.fromEntries(json('../../../worlds/eden/activity-spots.v1.json').spots.filter((s: { label?: string }) => s.label).map((s: { id: string; label: string }) => [s.id, s.label])));
});
test('an enclosed place has a name, a level, a depth and at least three corners', () => {
  assert.equal(EDEN_ENCLOSED.length, 80);
  for (const [id, level, depth, ...corners] of EDEN_ENCLOSED) assert.ok(EDEN_PLACE_NAMES[id] && Number.isInteger(level) && depth > 0 && corners.length >= 6 && corners.length % 2 === 0, id);
});
