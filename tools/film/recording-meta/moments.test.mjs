import test from 'node:test';
import assert from 'node:assert/strict';
import { bundlesOf } from './moments.mjs';
import { encode } from '../../../apps/web/src/v2-engine/source/profile.ts';

const bytes = (s) => new TextEncoder().encode(s);
const index = (rows) => encode(new Map([[1, 1], [2, 0], [3, rows.map(([start, key]) => [start, bytes(key), bytes(`sha of ${key}`)])]]));
const DAY = 'bundles/00000000/index';

/** Reads every bundle of day 0 from `there` (key → bytes), with `between(n)` called after the nth read. */
async function read(there, between = () => {}) {
  let n = 0;
  const get = async (key) => { const got = there.get(key) ?? null; between(++n); return got; };
  const first = await get(DAY), out = [];
  for await (const { sha, stored } of bundlesOf(get, 0, first)) out.push([new TextDecoder().decode(sha), new TextDecoder().decode(stored)]);
  return out;
}

test('#10267: the open minute\'s copy that is gone meanwhile is read under its newer name, once', async () => {
  const there = new Map([[DAY, index([[0, 'a'], [60, 'b-1']])], ['a', bytes('first')], ['b-1', bytes('open')]]);
  assert.deepEqual(await read(there), [['sha of a', 'first'], ['sha of b-1', 'open']]);

  // The world saves the open minute again, begins the next, and lets go of the older copy after the index was read.
  const saved = () => { there.delete('b-1'); there.set('b', bytes('whole')); there.set('c-1', bytes('next')); there.set(DAY, index([[0, 'a'], [60, 'b'], [120, 'c-1']])); };
  assert.deepEqual(await read(there, (n) => n === 2 && saved()), [['sha of a', 'first'], ['sha of b', 'whole'], ['sha of c-1', 'next']]);

  // One that its index names and is not there is said by its name.
  there.delete('a');
  await assert.rejects(read(there), /no bundle a$/);
});
