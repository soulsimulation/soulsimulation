// #10275: the page keeps the things of the last half minute to draw hands and loads at a moment (recorded-carry.ts). An edit of the
// ground names the whole ground, a third of a megabyte: its tiles are not kept there.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CarriedParts } from './take-parts.ts';

const Q = 2 ** 30, T0 = 1e12, S = 1e6, place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
const ground = () => ({ ...place, id: 'g.1', kind: 'eden:ground@1', parent: 'w.0', tileSize: 64_000, tiles: [[0, 0, new Uint8Array(16_900), new Uint8Array(4096)]] });
/** The bytes that can be reached from `of`. */
function bytes(of: unknown): number {
  let n = 0; const seen = new Set<unknown>(), next = [of];
  while (next.length) { const x = next.pop(); if (!x || typeof x !== 'object' || seen.has(x)) continue; seen.add(x); if (ArrayBuffer.isView(x)) n += x.byteLength; else next.push(...(x instanceof Map ? [...x.keys(), ...x.values()] : x instanceof Set ? x : Object.values(x))); }
  return n;
}

test('many edits of the ground: none of them is kept with the things of the last half minute', () => {
  const parts = new CarriedParts({ apply: () => {} }); parts.receive({ t: 'snapshot', s: { nodes: [place, ground()], removed: [] } } as never);
  for (let i = 0; i < 40; i++) parts.receive({ t: 'part', p: { number: i, from: T0 + i * S / 2, to: T0 + (i + 1) * S / 2, nodes: [ground()], removed: [], samples: [] } } as never);
  assert.equal(bytes(parts.recorded), 0); assert.ok(bytes(parts) <= 21_000 * 2, `${bytes(parts)}`);
  assert.equal([...parts.recorded.nodesAt(T0 + 15 * S)].find((n) => n.id === 'g.1')?.parent, 'w.0', 'where the ground is, is known');
});
