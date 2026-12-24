// A stream part makes the next chunk of every body's path (takes.ts chunkOf): what that costs must not grow with the minute and a
// half of samples that is kept of a body. Counted here by how often a sample's time is read, which no machine's speed changes.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chunkOf, type Body } from './takes.ts';

const TICK = 50_000, NOW = 40_000;
/** A body that walks to and fro, sits a while on its way and has `kept` samples, five a second, up to a second past tick NOW; and
 *  how often their times have been read. */
function walker(kept: number): { body: Body; reads: () => number } {
  let reads = 0;
  const samples = Array.from({ length: kept }, (_, i) => {
    const k = kept - 1 - i, at = (NOW + 20) * TICK - k * 200_000, seated = k % 25 < 5;
    return { get at() { reads++; return at; }, p: [Math.abs(k % 40 - 20) * 240, 0, 0] as [number, number, number], ...(seated ? { seat: { height: 450, heading: 1 }, atSlot: true as const } : {}) };
  });
  return { body: { node: 'b.1', entity: 'v2:b_1', soul: 's', name: 'Wren', samples, heading: 0, held: [], said: [], gestures: [] } as unknown as Body, reads: () => reads };
}

test('a chunk of a body costs the same with a few seconds of its past as with a minute and a half', () => {
  const made = (kept: number) => { const w = walker(kept), chunk = chunkOf([w.body], NOW, { rulesVersion: 'x', datetime: null }, 10); return { reads: w.reads(), chunk: JSON.stringify(chunk) }; };
  const few = made(50), many = made(450);
  assert.equal(many.chunk, few.chunk, 'the same half second');
  assert.ok(many.reads < 2 * few.reads, `${many.reads} reads with 450 samples, ${few.reads} with 50`);
});
