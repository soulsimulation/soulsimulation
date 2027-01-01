// #8120: the heights of a world's open ground are held once in a page. The terrain that is drawn and the camera's map read
// one array a tile, made of the record's bytes when somebody first asks; the map's worker sends none of its own.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import { startSpaceMap } from './client.ts';
import { terrainOf, type MapNode } from './inputs.ts';
import { terrainAt, tileKey, type SpaceMap } from './space-map.ts';
import { SpaceWorkerState, answer, type SpaceIn } from './space-map.worker.ts';
import { groundTime, heightsOf, tileHeights, type Heights } from '../../v2-engine/ground-time.ts';
import { streamed } from '../../v2-engine/ground-versions.ts';

const Q = 2 ** 30, SIDE = 65, AT: [number, number][] = []; for (let z = -3; z < 3; z++) for (let x = -3; x < 3; x++) AT.push([x, z]);
const hill = (x: number, z: number, up: number) => Math.round(9000 * Math.sin(x / 37) * Math.cos(z / 29) + up);
const bytes = (tx: number, tz: number, up = 0) => new Uint8Array(Int32Array.from({ length: SIDE * SIDE }, (_, i) => hill(tx * 64 + i % SIDE, tz * 64 + Math.floor(i / SIDE), up)).buffer);
const record = (up: (tx: number, tz: number) => number = () => 0): MapNode =>
  ({ id: 'ground', kind: 'eden:ground', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], tileSize: 64_000, tiles: AT.map(([x, z]) => [x, z, bytes(x, z, up(x, z)), new Uint8Array(0)]) });
const post: MapNode = { id: 'post', kind: 'eden:post', parent: null, slot: null, pos: [9e6, 0, 9e6], rot: [Q, 0, 0, 0], solids: [[0, 0, 500, 500, 0, 0, 12_000, 1, 0]] };

/** The page's map, its worker the real one's state; `whole`: a worker that hands its own heights over, as it did before. */
function page(whole = false) {
  const state = new SpaceWorkerState(); let hear: (e: unknown) => void = () => {}; const terrains: unknown[] = [];
  const space = startSpaceMap(() => ({ addEventListener: (_: string, f: (e: unknown) => void) => { hear = f; }, terminate() {},
    postMessage: (m: SpaceIn) => { const u = state.receive(structuredClone(m))!, told = structuredClone(whole ? u : answer(u)); if (told.terrain) terrains.push(told.terrain.tiles); hear({ data: { t: 'tiles', u: told, ms: 1 } }); } }) as unknown as Worker);
  return { space, state, terrains };
}
const snapshot = (...nodes: MapNode[]) => ({ t: 'snapshot', s: { nodes, removed: [] } }), part = (...nodes: MapNode[]) => ({ t: 'part', p: { nodes, removed: [] } });
const read = (m: SpaceMap) => m.bytes() - bare(m), bare = (m: SpaceMap) => { const t = m.terrain; m.terrain = null; const b = m.bytes(); m.terrain = t; return b; };
function sameRays(a: SpaceMap, b: SpaceMap): number {
  let blocked = 0;
  for (let i = 0; i < 600; i++) {
    const r = (k: number) => { const v = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453; return v - Math.floor(v); }, x = r(1) * 380 - 190, z = r(2) * 380 - 190, y = hill(x, z, 0) / 1000 + 1 + 3 * r(3);
    const ray = [x, y, z, x + r(4) * 120 - 60, y + r(5) * 6 - 3, z + r(6) * 120 - 60] as const, s = a.sight(...ray);
    assert.deepEqual(s, b.sight(...ray), `ray ${i}`); if (JSON.stringify(s) !== JSON.stringify(a.sight(x, 500, z, x, 501, z))) blocked++;
    assert.equal(a.groundAt(x, z), b.groundAt(x, z));
  }
  return blocked;
}

test('#8120: the worker sends no heights, and every ray and every height is what it was with its own', () => {
  const now = page(), was = page(true), land = record(), m = snapshot(land, post);
  now.space.feed(m); was.space.feed(m);
  assert.deepEqual(now.terrains, [null]); assert.equal((was.terrains[0] as Map<number, unknown>).size, AT.length);
  assert.equal(read(now.space.map), 0, 'nobody has asked'); assert.equal(read(was.space.map), AT.length * SIDE * SIDE * 4);
  assert.ok(sameRays(now.space.map, was.space.map) > 50, 'some rays meet the ground');
  assert.ok(now.state.builder.terrain!.tiles.size === AT.length, 'the worker keeps what it draws from');
  const up = part(record((x) => (x === 1 ? 4000 : 0))); now.space.feed(up); was.space.feed(up); sameRays(now.space.map, was.space.map);
  assert.equal(now.space.map.groundAt(100, 20), was.space.map.groundAt(100, 20)); assert.ok(now.space.map.groundAt(100, 20) > hill(100, 20, 3900) / 1000);
});

test('#8120: the terrain that is drawn and the camera\'s map read one array, before an edit and after it', () => {
  const { space } = page(), land = record(); groundTime.now = tileHeights(land); space.feed(snapshot(land));
  const shared = () => AT.filter(([x, z]) => groundTime.now!.get(`${x},${z}`) === space.map.terrain!.tiles.get(tileKey(x, z))).length;
  assert.equal(shared(), AT.length);
  const first = groundTime.now.get('0,0'), next = { ...record((x, z) => (x === 1 && z === 1 ? 700 : 0)) };
  assert.equal(streamed(next), true); space.feed(part(next));
  assert.equal(groundTime.now.get('0,0'), first, 'the tiles nobody touched stay the same arrays'); assert.equal(shared(), AT.length); assert.equal(terrainAt(space.map.terrain, 64, 64), Math.fround(hill(64, 64, 700) / 1000));
  groundTime.now = null;
});

test('#8120: a tile is read when it is asked for, as the record says it, and a ground reads as a map does', () => {
  const land = record(), h = tileHeights(land), plain: Heights = new Map(land.tiles!.map(([x, z, b]) => [`${x},${z}`, heightsOf(b)])), held = () => (h as unknown as { byteLength: number }).byteLength;
  assert.equal(h.size, AT.length); assert.deepEqual([...h.keys()], [...plain.keys()]); assert.equal(h.has('0,0'), true); assert.equal(h.get('9,9'), undefined); assert.equal(held(), 0);
  assert.deepEqual(h.get('0,0'), plain.get('0,0')); assert.equal(h.get('0,0'), h.get('0,0')); assert.equal(held(), SIDE * SIDE * 4);
  assert.deepEqual(new Map(h), plain); assert.deepEqual([...h.values()], [...plain.values()]); let n = 0; h.forEach((a, k) => { n++; assert.equal(a, h.get(k)); }); assert.equal(n, AT.length);
  assert.deepEqual([...terrainOf(land)!.tiles.values()], [...plain.values()]);
});

test('#8120: the heights of an earlier ground die with it', async () => {
  setFlagsFromString('--expose-gc'); const gc = runInNewContext('gc') as () => void, { space } = page();
  const gone = (() => { const land = record(); groundTime.now = tileHeights(land); space.feed(snapshot(land)); return [land.tiles![0]![2], groundTime.now.get('-3,-3')!, space.map.terrain!.tiles.get(tileKey(-3, -3))!].map((a) => new WeakRef(a)); })();
  await new Promise((r) => setTimeout(r)); gc(); assert.ok(gone.every((r) => r.deref()), 'the page holds them');
  (() => { const next = record(() => 50); streamed(next); space.feed(part(next)); })();
  for (let i = 0; i < 5; i++) { await new Promise((r) => setTimeout(r)); gc(); }
  assert.deepEqual(gone.map((r) => r.deref()), [undefined, undefined, undefined]); groundTime.now = null;
});
