import assert from 'node:assert/strict';
import { test } from 'node:test';
import { encode } from 'cborg';
import { happenedIn, happenedInPart, unpack } from './sound-record.ts';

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

test('unpack reads replica\'s packing: literals, a match, the end', () => {
  const abc = [...'abc'].map((c) => c.charCodeAt(0));
  assert.equal(new TextDecoder().decode(unpack(new Uint8Array([12, 3, ...abc, 6, 3, 0, 0]))), 'abcabcabcabc');
  assert.throws(() => unpack(new Uint8Array([12, 3, ...abc, 6, 4, 0, 0])), /outside/);
});

/** Literals only, which `unpack` reads as replica packs them. */
function packed(raw: Uint8Array): Uint8Array {
  const v = (n: number) => { const o: number[] = []; while (n >= 0x80) { o.push((n & 0x7f) | 0x80); n >>>= 7; } o.push(n); return o; };
  return new Uint8Array([...v(raw.length), ...v(raw.length), ...raw, 0]);
}

test('a part\'s rows: each field set and named event at its entry\'s time', () => {
  const at = (us: number, node: number, changes: unknown[], events: unknown[] = []) => new Map<number, unknown>([[1, 0], [2, us], [6, id(node)], [7, changes], [8, events]]);
  const to = (v: number) => new Map<number, unknown>([[1, 4], [2, id(7)], [3, 6], [4, v]]);
  const entries = [at(1_000_000, 7, [to(1)]), at(1_500_000, 9, [], [event('souls:seated')]), at(2_000_000, 7, [to(0)])];
  const rows = [{ at: 1_000_000, node: '0102.7', field: 6, to: 1 }, { at: 1_500_000, node: '0102.9', name: 'souls:seated' }, { at: 2_000_000, node: '0102.7', field: 6, to: 0 }];
  assert.deepEqual(happenedIn(entries), rows);
  const file = encode(new Map<number, unknown>([[1, 0], [6, packed(encode(new Map<number, unknown>([[1, new Uint8Array(32)], [2, entries]])))]]));
  assert.deepEqual(happenedInPart(file), rows);
});
