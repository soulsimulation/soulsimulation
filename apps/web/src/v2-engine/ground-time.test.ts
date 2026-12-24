// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/ground-time.test.ts
// The ground's versions: read from the tiles of a node, each sharing what did not change.
import test from 'node:test';
import assert from 'node:assert/strict';
import { TILE_N } from '@souls/ground';
import { groundTime, heightsOf, type GroundField } from './ground-time.ts';
import { differs, streamed } from './ground-versions.ts';

/** Ground of tiles `0,0`, `1,0`, …, each flat at so many mm. */
const field = (...mm: number[]): GroundField => ({ tileSize: 64_000, tiles: mm.map((v, i) => { const h = new Int32Array(TILE_N * TILE_N).fill(v); return [i, 0, new Uint8Array(h.buffer), new Uint8Array(0)]; }) });
const heights = (...mm: number[]) => new Map(field(...mm).tiles!.map(([x, z, b]) => [`${x},${z}`, heightsOf(b)]));
const seen = (h: ReadonlyMap<string, Float32Array> | null) => (h ? [...h].sort(([a], [b]) => (a < b ? -1 : 1)).map(([, v]) => +v[0].toFixed(3)) : null);

test('live: a named ground with nothing new in it changes nothing; an edit exchanges its tiles and shares the rest', () => {
  assert.equal(streamed(field(0, 0)), false, 'no picture yet'); assert.equal(groundTime.now, null);
  groundTime.now = heights(0, 0, 0); const was = groundTime.now!;
  assert.equal(streamed(field(0, 0, 0)), false); assert.equal(groundTime.now, was);
  assert.equal(streamed({ ...field(0, 6000, 0), tilesChanged: ['1,0'] }), true); const is = groundTime.now!;
  assert.deepEqual(seen(is), [0, 6, 0]); assert.deepEqual(differs(was, is).map(([k]) => k), ['1,0']); assert.equal(is.get('0,0'), was.get('0,0'));
  assert.equal(streamed({ tileSize: 32_000, tiles: field(1).tiles }), false, 'tiles of another size are not the page\'s'); assert.equal(groundTime.now, is);
});

test('whatever is done to it, one ground is kept', () => {
  const none: number[] = Array(16).fill(0); groundTime.now = heights(...none);
  for (let e = 1; e <= 200; e++) streamed(field(...none.map((v, k) => (k === e % 16 ? e : v))));
  assert.equal(groundTime.now!.size, 16); assert.deepEqual([...groundTime.now!].filter(([, h]) => h[0]).map(([k, h]) => [k, +h[0].toFixed(3)]), [['8,0', 0.2]], 'the last edit\'s tile, and the others as they were');
});
