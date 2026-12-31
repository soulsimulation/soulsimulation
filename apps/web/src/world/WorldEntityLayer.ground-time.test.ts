// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.ground-time.test.ts
// The layer draws the ground of the moment shown: the old one until the new one is made, then all of it in one frame.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { TILE_M, TILE_N, waterLevelAt } from '@souls/ground';
import { groundTime, type Heights } from '../v2-engine/ground-time.ts';
import { GroundPast } from '../v2-engine/ground-versions.ts';
import { fixTerrain } from '../v2-engine/source/scene-offer.ts';
import type { FarGround } from '../ground/FarGround.ts';

type Inner = { model: WorldModel; seq: number; far: FarGround | null; fromStream: boolean; groundShown: Heights; groundMaker: { busy: boolean } | null; sectors: Map<string, THREE.Mesh>; rebuildTerrain(): void };
const flat = (half: number) => { const n = Math.ceil(half / TILE_M), out = new Map<string, Float32Array>(), h = new Float32Array(TILE_N * TILE_N); for (let z = -n; z < n; z++) for (let x = -n; x < n; x++) out.set(`${x},${z}`, h); return out; };
const raised = (h: Heights, y: number, ...keys: string[]) => new Map([...h].map(([k, v]) => [k, keys.includes(k) ? new Float32Array(v.length).fill(y) : v]));
async function layerOf(half: number, palette?: string, soft = false) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer, loadFarGround } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await loadFarGround();
  const model = new WorldModel({ constants: { ground: 'land', extent: half * 2 }, seed: 'ground', ...(palette ? { state: { ground: { palette } } as never } : {}) }), heights = flat(half); model.library = coreLibrary(); fixTerrain(model.terrain, heights); groundTime.now = heights;
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; Object.assign(self, { model, seq: 1, fromStream: true, groundShown: heights }); layer.active = true;
  layer.streamFrom(new THREE.Vector3(0, 10, 0)); self.rebuildTerrain(); if (!soft) (layer as unknown as { reducedMotion(): boolean }).reducedMotion = () => true; // all of it in one frame
  /** What the layer draws at a place: the highest corner of the drawn square there. */
  const drawn = (key: string) => { const p = self.sectors.get(key)!.geometry.attributes.position; let y = -Infinity; for (let i = 0; i < p.count; i++) y = Math.max(y, p.getY(i)); return y; };
  const settle = async (us: number | null) => { if (!self.groundMaker) groundTime.named ??= {}; const want = us === null ? groundTime.now : groundTime.past?.at(us) ?? self.groundShown; for (let i = 1; i < 4000; i++) { layer.followGround(us); if (!self.groundMaker?.busy && self.groundShown === want) return i; await new Promise((r) => setTimeout(r)); } throw Error('never done'); };
  return { layer, self, heights, drawn, settle };
}

test('an edit while the page is open: only the squares it touches, picture and heights in one frame, and a signal', async () => {
  const { layer, self, heights, drawn, settle } = await layerOf(300), before = new Map(self.sectors); layer.followGround(null); assert.equal(self.groundMaker, null, 'nothing to do, nothing loaded'); assert.equal(layer.groundChangedSince(0), null);
  const tile = new Int32Array(TILE_N * TILE_N).fill(6000); groundTime.named = { tileSize: 64_000, tilesChanged: ['1,1'], tiles: [...heights.keys()].map((k) => [...k.split(',').map(Number), new Uint8Array(k === '1,1' ? tile.buffer : new ArrayBuffer(TILE_N * TILE_N * 4)), new Uint8Array(0)] as [number, number, Uint8Array, Uint8Array]) };
  for (let i = 0; i < 4000; i++) { layer.followGround(null); assert.equal(layer.groundAt(100, 100), drawn('0,0'), 'whoever asks for the height gets that of the picture'); if (layer.groundChanges.count && !self.groundMaker!.busy) break; await new Promise((r) => setTimeout(r)); }
  assert.equal(layer.groundAt(100, 100), 6); assert.deepEqual([...before].filter(([k, m]) => self.sectors.get(k) !== m).map(([k]) => k), ['0,0']);
  assert.equal(layer.groundChanges.count, 1); assert.deepEqual(layer.groundChangedSince(0), [64, 64, 128, 128]); assert.equal(layer.groundChangedSince(1), null);
  groundTime.now = raised(groundTime.now!, 6, '-3,2'); await settle(null); assert.deepEqual(layer.groundChangedSince(1), [-192, 128, -128, 192]); assert.deepEqual(layer.groundChangedSince(0), [-192, 64, 128, 192]);
  groundTime.now = new Map([...heights].map(([k, v]) => [k, new Float32Array(v.length).fill(3)])); await settle(null); const n = layer.groundChanges.count; assert.deepEqual(layer.groundChangedSince(n - 1), [-320, -320, 320, 320], 'a ground that is new all over: all of it');
  layer.dispose();
});

test('the slider over an edit, both ways, and a change of mind halfway', async () => {
  const { layer, self, heights, drawn, settle } = await layerOf(300), hill = raised(heights, 9, '0,0', '1,0', '-2,-2'); groundTime.now = hill; await settle(null); assert.equal(drawn('0,0'), 9);
  const past = new GroundPast(); groundTime.past = past; past.window(0, 100, [{ at: 0, span: { base: heights, steps: [{ at: 50, tiles: [['0,0', hill.get('0,0')!], ['1,0', hill.get('1,0')!], ['-2,-2', hill.get('-2,-2')!]] }] } }]);
  await settle(10); assert.deepEqual([drawn('0,0'), drawn('-1,-1'), layer.groundAt(5, 5)], [0, 0, 0]); await settle(60); assert.deepEqual([drawn('0,0'), drawn('-1,-1'), layer.groundAt(5, 5)], [9, 9, 9]);
  const n = layer.groundChanges.count; await settle(null); assert.equal(layer.groundChanges.count, n, 'after the edit the past has the ground of now: nothing is made again');
  layer.followGround(10); assert.ok(self.groundMaker!.busy); assert.equal(drawn('0,0'), 9); await settle(null); assert.deepEqual([drawn('0,0'), layer.groundAt(5, 5)], [9, 9]);
  await settle(5_000_000); assert.equal(drawn('0,0'), 9, 'a moment whose ground is not known keeps the one shown'); layer.dispose();
});

test('a large world: the far form follows too, near and far', async () => {
  const { layer, self, heights, settle } = await layerOf(1500), far = self.far!; assert.ok(far); assert.ok(!self.sectors.has('5,5'));
  groundTime.now = raised(heights, 40, '0,0', '20,20'); await settle(null);
  const high = (key: string) => { const [x, z] = key.split(',').map(Number); return far.high[(z - far.blocks.z) * far.blocks.nx + x - far.blocks.x]; };
  assert.deepEqual([high('0,0'), high('5,5'), high('3,3')], [40, 40, 0]); groundTime.now = heights; await settle(null); assert.deepEqual([high('0,0'), high('5,5')], [0, 0]); layer.dispose();
});

test('edits faster than the work takes are shown all the same, and the last one stays', async () => {
  const { layer, self, heights, drawn, settle } = await layerOf(300); let last = heights; groundTime.named = {};
  for (let e = 1; e <= 400; e++) { groundTime.now = last = raised(heights, e / 100, '0,0'); layer.followGround(null); await new Promise((r) => setTimeout(r)); }
  assert.ok(layer.groundChanges.count > 3, `${layer.groundChanges.count} shown while they came`); await settle(null); await settle(null); assert.equal(self.groundShown, last); assert.equal(drawn('0,0'), 4); layer.dispose();
});

test('a square drawn for the first time while the ground is made is of the new ground too', async (t) => {
  let ms = 0; t.mock.method(performance, 'now', () => ms += 5); // each look at the clock uses up a frame's share, so the ground takes several frames on any computer
  const { layer, self, heights, drawn, settle } = await layerOf(300), more = self as unknown as { dropSector(key: string): void; placeSector(key: string, mesh: THREE.Mesh): void; sectorMesh(x: number, z: number, tiles: number[], fine: boolean): THREE.Mesh; tileRange(): number[] };
  groundTime.now = raised(heights, 1, '0,0'); await settle(null); more.dropSector('-1,0'); groundTime.now = raised(heights, 7, '0,0', '-1,0'); layer.followGround(null); assert.ok(self.groundMaker!.busy);
  more.placeSector('-1,0', more.sectorMesh(-1, 0, more.tileRange(), true)); assert.equal(drawn('-1,0'), 0); await settle(null); assert.deepEqual([drawn('0,0'), drawn('-1,0')], [7, 7]); layer.dispose();
});

test('the land grows while the page is open: the new squares, the bounds, the horizon and the sea, with no reload; and it goes again', async () => {
  const { layer, self, heights, drawn, settle } = await layerOf(300), more = self as unknown as { horizon: THREE.Mesh; waterGroup: THREE.Group }, n = self.sectors.size;
  const sea = () => { const b = new THREE.Box3().setFromObject(more.waterGroup.children[0]); return Math.round((b.min.x + b.max.x) / 2); };
  self.model.ground().seaLevel = -1; (layer as unknown as { rebuildWater(): boolean }).rebuildWater(); const edge = more.horizon; assert.equal(sea(), 0);
  assert.deepEqual(layer.groundExtent(), [-300, -300, 300, 300]); assert.ok(!self.sectors.has('2,0'));
  // 256 m to the east, 2 m high; the stream names the ground's tiles as it does for any edit
  const grown = new Map(heights), high = new Float32Array(TILE_N * TILE_N).fill(2); for (let z = -5; z < 5; z++) for (let x = 5; x < 9; x++) grown.set(`${x},${z}`, high);
  groundTime.now = grown; await settle(null);
  assert.deepEqual(layer.groundExtent(), [-300, -300, 576, 300]); assert.equal(layer.groundAt(500, 10), 2); assert.equal(layer.worldExtent(), 876);
  assert.deepEqual([drawn('1,0'), drawn('2,0')], [2, 2], 'the square the old edge cut, and one that was not there'); assert.equal(self.sectors.size, n + 4);
  assert.notEqual(more.horizon, edge); assert.equal(sea(), 138); assert.deepEqual(layer.groundChangedSince(0), [320, -320, 576, 320]);
  groundTime.now = heights; await settle(null); // undone
  assert.deepEqual(layer.groundExtent(), [-300, -300, 300, 300]); assert.equal(self.sectors.size, n); assert.equal(drawn('1,0'), 0); assert.equal(sea(), 0); layer.dispose();
});

test('back from a moment whose land was that of now: the bounds the world itself says are there again', async () => {
  const { layer, self, heights, settle } = await layerOf(300), more = self as unknown as { horizon: THREE.Mesh }, grown = new Map(heights), high = new Float32Array(TILE_N * TILE_N).fill(3);
  for (let z = -5; z < 5; z++) for (let x = 5; x < 7; x++) grown.set(`${x},${z}`, high);
  try {
    groundTime.bounds = [-320, -320, 448, 320]; groundTime.now = grown; await settle(null); assert.deepEqual(layer.groundExtent(), [-320, -320, 448, 320]);
    const past = new GroundPast(); groundTime.past = past; past.window(0, 100, [{ at: 0, span: { base: heights, steps: [{ at: 50, tiles: [...grown].filter(([k]) => !heights.has(k)) }] } }]);
    await settle(10); assert.deepEqual(layer.groundExtent(), [-300, -300, 300, 300], 'before the land came'); await settle(60); const edge = more.horizon, n = layer.groundChanges.count;
    await settle(null); assert.deepEqual(layer.groundExtent(), [-320, -320, 448, 320]); assert.equal(layer.worldExtent(), 768); assert.notEqual(more.horizon, edge, 'the far land begins there'); assert.equal(layer.groundChanges.count, n, 'no height is another');
  } finally { groundTime.bounds = null; groundTime.past = null; layer.dispose(); }
});

test('a large world made larger within its outermost squares: the simple ground has the new strip too', async () => {
  const { layer, self, heights, settle } = await layerOf(1500), high = new Float32Array(TILE_N * TILE_N).fill(2); let land = heights;
  /** Triangles of the simple ground that lie past x. */
  const past = (x: number) => { const g = self.far!.mesh.geometry, ix = g.index!.array, p = g.attributes.position; let n = 0; for (let t = 0; t < ix.length; t += 3) { const [a, b, c] = [ix[t], ix[t + 1], ix[t + 2]]; if (a !== b && b !== c && a !== c && (p.getX(a) + p.getX(b) + p.getX(c)) / 3 > x) n++; } return n; };
  try {
    for (const x of [24, 25, 26]) { // 64 m each time: the first needs new squares, the others lie in them
      const more = new Map(land); for (let z = -24; z < 24; z++) more.set(`${x},${z}`, high); groundTime.now = land = more; groundTime.bounds = [-1536, -1536, (x + 1) * 64, 1536]; await settle(null);
      assert.equal(layer.groundExtent()?.[2], (x + 1) * 64); assert.ok(past(x * 64) > 0, `drawn from ${x * 64} to ${(x + 1) * 64} m`);
    }
  } finally { groundTime.bounds = null; layer.dispose(); }
});

test('200 edits leave nothing behind', async () => {
  const { layer, self, heights, settle } = await layerOf(300), children = () => { let n = 0; layer.group.traverse(() => n++); return n; }, n = children(), squares = self.sectors.size; let made = 0, gone = 0;
  const watch = () => { for (const m of self.sectors.values()) if (!m.userData.watched) { m.userData.watched = true; made++; m.geometry.addEventListener('dispose', () => gone++); } }; watch();
  for (let e = 1; e <= 200; e++) { groundTime.now = raised(heights, e / 10, `${e % 4},${e % 3}`); await settle(null); watch(); }
  assert.equal(children(), n); assert.equal(self.sectors.size, squares); assert.equal(made - gone, squares, 'every square that was replaced is given back'); assert.equal(layer.groundChanges.count, 200);
  assert.deepEqual(layer.groundChangedSince(199), [0, 64, 256, 192], 'the last edit alone: its tile, and the one before it as it was'); assert.equal(layer.groundChangedSince(200), null, 'null only when nothing has changed');
  const all = self.model.ground().extent; assert.deepEqual(layer.groundChangedSince(100), all, 'longer ago than is kept: all of the ground'); assert.deepEqual(layer.groundChangedSince(500), all, 'a count of another layer: all of it');
  layer.dispose();
});

test('a pond dug while the page is open has its water, in a large world far away too; edits leave no shape behind, and a river that draws itself is left to it', async () => {
  const { layer, self, heights } = await layerOf(1500), pond = (id: string, x: number, level: number) => ({ id, area: [[x, 0], [x + 8, 0], [x + 8, 8]] as [number, number][], level });
  const shapes = () => { const out: THREE.Mesh[] = []; layer.group.traverse((o) => { if (o.name === 'entity-water') out.push(o as THREE.Mesh); }); return out; }; let gone = 0;
  const show = (...waters: NonNullable<typeof groundTime.waters>) => { groundTime.waters = waters; layer.followGround(null); for (const m of shapes()) if (!m.userData.watched) { m.userData.watched = true; made++; m.geometry.addEventListener('dispose', () => gone++); } return shapes().length; }; let made = 0;
  (self as { groundShown: Heights | null }).groundShown = null; // a large world: its ground comes in pieces
  assert.equal(show(pond('e_pond1', 0, 1)), 1); const own = shapes()[0]; assert.deepEqual([show(pond('e_pond1', 0, 1), pond('e_dug', 1400, 2)), shapes()[0] === own], [2, true], 'the one that was there is not made again');
  assert.deepEqual([waterLevelAt(self.model.ground(), 1406, 3), waterLevelAt(self.model.ground(), 700, 3)], [2, null]);
  const box = new THREE.Box3().setFromObject(shapes()[1]); assert.ok(box.min.x === 1400 && box.max.x === 1408 && Math.abs(box.max.y - 2) < .1);
  for (let e = 0; e < 100; e++) assert.equal(show(pond('e_pond1', 0, 1), pond('e_dug', 1400, 3 + e / 10)), 2);
  assert.equal(show(pond('e_pond1', 0, 1)), 1); assert.deepEqual([made - gone, waterLevelAt(self.model.ground(), 1406, 3)], [1, null]);
  const line = { id: 'e_river', path: [[0, 0], [0, 50], [50, 50]] as [number, number][], w: 4, level: 0 }; assert.equal(show(line), 1);
  self.model.entities.set('e_river', { id: 'e_river' } as never); assert.equal(show({ ...line }), 0); groundTime.waters = null; self.groundShown = heights; layer.dispose(); assert.equal(made, gone);
});

test('a worker that never answers: a hill raised in a small world waits a few seconds for its finer colours, then it is there', async () => {
  const host = globalThis as { Worker?: unknown }, was = host.Worker, clock = performance.now.bind(performance); let asked = 0, ahead = 0;
  host.Worker = class { postMessage() { asked++; } terminate() {} }; performance.now = () => clock() + ahead;
  try {
    const { layer, self, heights, drawn, settle } = await layerOf(300, 'playa'), frames = async (n: number) => { for (let i = 0; i < n; i++) { layer.followGround(null); await new Promise((r) => setTimeout(r)); } };
    assert.equal(self.far, null, 'a small world'); const before = asked; groundTime.now = raised(heights, 8, '0,0', '-1,0'); groundTime.named = {}; await frames(300);
    assert.ok(asked > before, 'the worker was asked'); assert.deepEqual([drawn('0,0'), layer.groundAt(5, 5), self.groundMaker!.busy], [0, 0, true], 'it waits, on the ground as it was');
    ahead = 4100; await frames(50); assert.deepEqual([drawn('0,0'), drawn('-1,0'), layer.groundAt(5, 5), self.groundMaker!.busy], [8, 8, 8, false]);
    groundTime.now = raised(heights, 2, '0,0'); ahead = 4100; const next = settle(null); for (let i = 0; i < 4; i++) { await frames(20); ahead += 4100; } await next; assert.deepEqual([drawn('0,0'), drawn('-1,0')], [2, 0], 'and the next one'); layer.dispose();
  } finally { host.Worker = was; performance.now = clock; }
});

test('#11471: a hill comes in softly: picture, heights and what stands on it together, from the height seen till then; the past is there at once', async (t) => {
  let ms = 1000; t.mock.method(performance, 'now', () => ms); const { layer, self, heights, drawn } = await layerOf(300, undefined, true), low = layer as unknown as { rising: Map<string, number>; drawn: Map<string, unknown>; live: Set<string> };
  const bench = { obj: new THREE.Object3D(), from: { p: new THREE.Vector3(10, 1, 10), s: 1 }, to: { p: new THREE.Vector3(10, 1, 10), s: 1 }, settled: true }; low.drawn.set('e_bench', bench);
  const hill = raised(heights, 8, '0,0'), go = (dt: number) => { ms += dt; layer.followGround(null); const h = layer.groundAt(5, 5)!; assert.ok(Math.abs(drawn('0,0') - h) < 1e-5, 'the picture has the height that is told'); return h; };
  groundTime.now = hill; low.rising.set('e_bench', 9); if (!self.groundMaker) { groundTime.named ??= {}; layer.followGround(null); while (!self.groundMaker) await new Promise((r) => setTimeout(r)); }
  let h = 0, n = 0; while (self.groundShown !== hill) { h = go(0); assert.equal(bench.to.p.y, 1, 'nothing goes up before the ground does'); assert.ok(n++ < 4000); }
  assert.equal(h, 0); assert.equal(layer.groundChanges.count, 0, 'nobody is told before it has come');
  const seen = Array.from({ length: 20 }, () => { h = go(16); assert.ok(Math.abs(bench.to.p.y - 1 - h) < 1e-4, 'the bench stands on the ground'); return h; });
  assert.ok(seen.every((v, i) => !i || v > seen[i - 1]!)); assert.ok(Math.max(...seen.map((v, i) => v - (seen[i - 1] ?? 0))) < 0.5, 'never far in one picture'); const mid = seen.at(-1)!; assert.ok(mid > 4 && mid < 7);
  // another edit meanwhile: from where it is
  const lower = raised(heights, 2, '0,0'); groundTime.now = lower; low.rising.set('e_bench', 3); while (self.groundShown !== lower) { h = go(0); assert.ok(Math.abs(h - mid) < 1e-4); assert.ok(n++ < 8000); }
  for (let i = 0; i < 60; i++) go(16); assert.deepEqual([layer.groundAt(5, 5), drawn('0,0'), bench.to.p.y, low.rising.size, layer.groundChanges.count], [2, 2, 3, 0, 2]); assert.equal(self.groundMaker!.busy, false);
  // looking back, and to the present again: at once
  const past = new GroundPast(); groundTime.past = past; past.window(0, 100, [{ at: 0, span: { base: heights, steps: [] } }]); const at = async (us: number | null, want: Heights) => { for (let i = 0; i < 4000 && self.groundShown !== want; i++) { layer.followGround(us); await new Promise((r) => setTimeout(r)); } return layer.groundAt(5, 5); };
  assert.equal(await at(10, past.at(10)!), 0); assert.equal(await at(null, lower), 2); groundTime.past = null; layer.dispose();
});
