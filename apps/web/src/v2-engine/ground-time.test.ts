// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/ground-time.test.ts
// The ground's versions: read from the tiles of a node, live and out of the past, each sharing what did not change.
import test from 'node:test';
import assert from 'node:assert/strict';
import { TILE_M, TILE_N, tileKey as libraryKey } from '@souls/ground';
import { groundTime, heightsOf, ownTiles, tileKey, type GroundField } from './ground-time.ts';
import { GroundPast, GroundSender, MOST_TILES, MOST_WINDOWS, differs, streamed } from './ground-versions.ts';

const S = 1_000_000;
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

test('the past: a bundle that holds the same ground sends nothing; the ground at a moment, both ways; the same as now is now\'s', () => {
  const t = new GroundPast(), w = new GroundSender(); groundTime.now = heights(0, 6000); const now = groundTime.now!;
  const one = w.news([{ at: 100 * S, ground: field(0, 0) }, { at: 110 * S, ground: field(0, 0) }, { at: 150 * S, ground: field(0, 3000) }])!;
  assert.equal(one.whole, true); assert.deepEqual(one.steps.map((s) => s.tiles.length), [2, 0, 1]);
  const two = w.news([{ at: 220 * S, ground: field(0, 6000) }])!, three = w.news([{ at: 340 * S, ground: field(0, 6000) }])!;
  assert.deepEqual([two.whole, two.steps[0].tiles.length, three.steps[0].tiles.length], [undefined, 1, 0]); assert.equal(w.news([]), undefined);
  const spans = [one, two].map((n, i) => ({ at: [100, 220][i] * S, span: t.told(n)! })); t.window(120 * S, 300 * S, spans);
  for (const [at, want] of [[120, [0, 0]], [160, [0, 3]], [230, [0, 6]], [160, [0, 3]], [121, [0, 0]]] as const) assert.deepEqual(seen(t.at(at * S)), want, `at ${at} s`);
  assert.equal(t.at(125 * S), t.at(140 * S), 'one ground, one object: nothing to do in a frame'); assert.equal(t.at(90 * S), null, 'not read');
  assert.deepEqual(differs(t.at(230 * S)!, now), [], 'the ground is as it is now: going live exchanges nothing');
  t.window(340 * S, 400 * S, [{ at: 340 * S, span: t.told(three)! }]); assert.deepEqual(differs(t.at(350 * S)!, now), []);
});

test('a new worker begins from nothing; a tile that is gone is said', () => {
  const t = new GroundPast(); groundTime.now = heights(0); t.told(new GroundSender().news([{ at: 0, ground: field(1000, 1000, 1000) }]));
  const w = new GroundSender(), span = t.told(w.news([{ at: 0, ground: field(2000, 2000) }, { at: S, ground: field(2000) }]))!;
  assert.deepEqual([seen(span.base), span.steps[0].tiles], [[2, 2], [['1,0', null]]]);
});

test('whatever is done to it, one ground is kept', () => {
  const none: number[] = Array(16).fill(0); groundTime.now = heights(...none);
  for (let e = 1; e <= 200; e++) streamed(field(...none.map((v, k) => (k === e % 16 ? e : v))));
  assert.equal(groundTime.now!.size, 16); assert.deepEqual([...groundTime.now!].filter(([, h]) => h[0]).map(([k, h]) => [k, +h[0].toFixed(3)]), [['8,0', 0.2]], 'the last edit\'s tile, and the others as they were');
});

test('a tile is the ground library\'s tile', () => {
  const tile = (side: number, n: number): GroundField => ({ tileSize: side, tiles: [[-1, 2, new Uint8Array(n * n * 4), new Uint8Array()]] });
  assert.equal(ownTiles(tile(TILE_M * 1000, TILE_N)).length, 1); assert.equal(ownTiles(tile(TILE_M * 500, TILE_N)).length, 0); assert.equal(ownTiles(tile(TILE_M * 1000, TILE_N - 1)).length, 0);
  assert.equal(heightsOf(new Uint8Array(TILE_N * TILE_N * 4)).length, TILE_N * TILE_N); assert.equal(tileKey(-1, 2), libraryKey(-1, 2));
});

test('what is kept of the past is bounded: windows, tiles, and a stretch with an edit in every step', () => {
  const t = new GroundPast(), w = new GroundSender(), none: number[] = Array(16).fill(0); groundTime.now = heights(...none);
  for (let i = 0; i < 30; i++) t.window(i * S, (i + 1) * S, [{ at: i * S, span: t.told(w.news([{ at: i * S, ground: field(...none.map(() => i + 1)) }]))! }]);
  assert.equal([...Array(30).keys()].filter((i) => t.at((i + 0.5) * S)).length, MOST_WINDOWS); assert.equal(t.at(5 * S), null);
  const news = w.news(Array.from({ length: 1200 }, (_, i) => ({ at: 100 * S + i * S / 10, ground: field(...none.map((v, k) => (k === i % 16 ? i + 100 : v))) })))!;
  t.window(100 * S, 220 * S, [{ at: 100 * S, span: t.told(news)! }]); assert.ok(t.tilesKept() <= MOST_TILES, `${t.tilesKept()} tiles`);
  assert.equal(+t.at(220 * S)!.get('15,0')![0].toFixed(3), 1.299, 'its last ground is the last'); assert.equal(seen(t.at(100 * S))![0], 0.1);
});

test('the history\'s ground is read from tiles; a large world, whose ground is files of its own, tells none', async () => {
  const { groundIn } = await import('./ground-versions.ts'), bytes = new Uint8Array(4), node = (kind: string, f25: unknown) => new Map<number, unknown>([[2, kind], [6, new Map<number, unknown>([[24, 64_000n], ...(f25 === undefined ? [] : [[25, f25] as [number, unknown]])])]]);
  assert.deepEqual(groundIn([node('souls:place@1', undefined), node('eden:ground@1', [[1, -2n, bytes, bytes]])], 7), [{ at: 7, ground: { tileSize: 64_000, tiles: [[1, -2, bytes, bytes]] } }]);
  assert.deepEqual(groundIn([node('eden:ground@1', new Map<number, unknown>([[1, 1], [2, []]]))], 7), []);
});

test('a history that tells a dug ground by its tiles shows each moment as one that tells it whole does', async () => {
  const { groundsOf } = await import('./ground-versions.ts'), land = [new Uint8Array([1, 2]), 7], other = [new Uint8Array([1, 2]), 8];
  const node = (...mm: number[]) => new Map<number, unknown>([[1, land], [2, 'eden:ground@1'], [6, new Map<number, unknown>([[24, 64_000n], [25, field(...mm).tiles]])]]), rows = (...t: [number, number][]) => t.map(([i, v]) => field(...Array(i + 1).fill(v)).tiles![i]);
  const moment = (at: number, nodes: unknown[], alone?: unknown[]) => new Map<number, unknown>([[1, at * S], [2, nodes], [3, []], ...(alone ? [[4, alone] as [number, unknown]] : [])]);
  // dug at 10 s, the same tile and another at 20 s, undone at 30 s, a tile more (told whole) at 40 s, dug there at 50 s; rows of another node are not the ground's
  const whole = new Map<number, unknown>([[1, 0n], [2, [node(0, 0, 0)]], [3, [moment(10, [node(0, 4000, 0)]), moment(20, [node(0, 5000, 6000)]), moment(30, [node(0, 0, 0)]), moment(40, [node(0, 0, 0, 0)]), moment(50, [node(0, 0, 0, 7000)])]]]);
  const alone = new Map<number, unknown>([[1, 0n], [2, [node(0, 0, 0)]], [3, [moment(10, [], [[land, 25n, rows([1, 4000])]]), moment(20, [], [[land, 25n, rows([1, 5000], [2, 6000])], [other, 25n, rows([0, 9000])]]), moment(30, [], [[land, 25n, rows([1, 0], [2, 0])]]), moment(40, [node(0, 0, 0, 0)]), moment(50, [], [[land, 25n, rows([3, 7000])]])]]]);
  groundTime.now = heights(0, 0, 0, 7000);
  const shown = [whole, alone].map((b) => { const t = new GroundPast(); t.window(0, 60 * S, [{ at: 0, span: t.told(new GroundSender().news(groundsOf(b)))! }]); return [5, 15, 25, 35, 45, 55, 25, 5].map((at) => seen(t.at(at * S))); });
  assert.deepEqual(shown[1], shown[0]); assert.deepEqual(shown[1].slice(0, 6), [[0, 0, 0], [0, 4, 0], [0, 5, 6], [0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 7]]);
});
