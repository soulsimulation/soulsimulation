import assert from 'node:assert/strict';
import { test } from 'node:test';
import { happenedIn } from './sound-record.ts';

const id = (n: number) => [new Uint8Array([1, 2]), n], create = (n: number) => new Map<number, unknown>([[1, 1], [2, id(n)], [3, 5]]), set = new Map<number, unknown>([[1, 4], [2, id(9)], [3, 7], [4, 1]]);
const event = (name: string, ...changes: number[]) => new Map<number, unknown>([[1, name], ...(changes.length ? [[3, changes] as [number, unknown]] : [])]);
const entry = (changes: unknown[], events: unknown[]) => new Map<number, unknown>([[2, 50], [6, id(1)], [7, changes], [8, events]]);

test("a creator's edit names each thing it placed; what else is made in the world has no such name", () => {
  const rows = happenedIn([entry([set, create(4), create(5)], [event('souls:changed', 0), event('souls:placed', 1), event('souls:placed', 2)]), entry([create(6)], [event('souls:started', 0)]), entry([create(7)], [])]);
  assert.deepEqual(rows.filter((r) => r.made).map((r) => [r.name, r.node, r.made]), [['souls:placed', '0102.1', '0102.4'], ['souls:placed', '0102.1', '0102.5']]);
  assert.equal(rows.filter((r) => r.name).length, 4);
  // a row that names no change, or one that made nothing, places nothing
  assert.deepEqual(happenedIn([entry([set], [event('souls:placed'), event('souls:placed', 0), event('souls:placed', 3)])]).filter((r) => r.made), []);
});
