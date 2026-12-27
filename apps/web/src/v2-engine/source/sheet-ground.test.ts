// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/source/sheet-ground.test.ts
// #10191: a large world's ground from its sheets is drawn as from its tiles, and answers with what is drawn.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Terrain, TILE_M, TILE_N, tileKey, type Ground } from '@souls/ground';
import { FarGround } from '../../FarGround.ts';
import { BLOCK_M } from '../../ground-size.ts';
import { NO_GROUND, type Sheet, type SquareName, type Tile } from './far-ground.ts';
import { SheetGround } from './sheet-ground.ts';
import { fixTerrain } from './scene-offer.ts';
import { groundTime } from '../ground-time.ts';
import { SceneFromStream, streamSnapshot } from './stream-scene.ts';
import type { NodeRec } from './source.ts';

const HALF = 1536; // m: 12 squares a side, over four sheets that each hold ground in one corner
const mmAt = (x: number, z: number) => Math.round(1500 * Math.sin(x / 97) * Math.cos(z / 131) + 900 * Math.sin((x + 2 * z) / 41) + (x > 200 && x < 260 ? 9000 : 0));
const bytes = (tx: number, tz: number) => { const b = new Int32Array(TILE_N * TILE_N); for (let j = 0; j < TILE_N; j++) for (let i = 0; i < TILE_N; i++) b[j * TILE_N + i] = mmAt(tx * TILE_M + i, tz * TILE_M + j); return new Uint8Array(b.buffer); };
const inside = (x: number, z: number) => Math.abs(x) <= HALF && Math.abs(z) <= HALF;
/** A sheet as the world writes it (far-ground.ts `Sheet`), worked out here from the same heights. */
function sheet(X: number, Z: number): Sheet & { changed: [number, number][] } {
  const P = 65, heights = new Int32Array(P * P), slopeX = new Int16Array(P * P), slopeZ = new Int16Array(P * P), steepest = new Uint8Array(P * P), lowest = new Int32Array(64 * 64), highest = new Int32Array(64 * 64), squares: SquareName[] = [], miss = new Map<string, number>();
  const cell = (x: number, z: number) => x >= -HALF && z >= -HALF && x < HALF && z < HALF;
  for (let j = 0; j < P; j++) for (let i = 0; i < P; i++) {
    const x = X * 2048 + i * 32, z = Z * 2048 + j * 32, o = j * P + i; if (!inside(x, z)) { heights[o] = NO_GROUND; continue; } heights[o] = mmAt(x, z);
    let sx = 0, sz = 0, n = 0, steep = 0;
    for (const [dx, dz] of [[-16, -16], [0, -16], [-16, 0], [0, 0]]) { if (!cell(x + (dx ? -1 : 0), z + (dz ? -1 : 0))) continue; let a = 0, b = 0; for (let e = 0; e <= 16; e++) { const w = e === 0 || e === 16 ? 0.5 : 1; a += w * (mmAt(x + dx + 16, z + dz + e) - mmAt(x + dx, z + dz + e)); b += w * (mmAt(x + dx + e, z + dz + 16) - mmAt(x + dx + e, z + dz)); } sx += a / 256000; sz += b / 256000; n++; }
    for (let v = -32; v < 32; v++) for (let u = -32; u < 32; u++) if (cell(x + u, z + v)) { const y = mmAt(x + u, z + v); steep = Math.max(steep, Math.hypot(mmAt(x + u + 1, z + v) - y, mmAt(x + u, z + v + 1) - y) / 1000); }
    slopeX[o] = Math.round(sx / n * 1024); slopeZ[o] = Math.round(sz / n * 1024); steepest[o] = Math.min(255, Math.round(steep * 255));
    if (i < 64 && j < 64 && cell(x, z)) {
      let lo = Infinity, hi = -Infinity, off = 0; const a = mmAt(x, z), b = mmAt(x + 32, z), c = mmAt(x, z + 32), d = mmAt(x + 32, z + 32);
      for (let v = 0; v <= 32; v++) for (let u = 0; u <= 32; u++) { const y = mmAt(x + u, z + v), s = u / 32, r = v / 32; lo = Math.min(lo, y); hi = Math.max(hi, y); off = Math.max(off, Math.abs(y - (s + r <= 1 ? a + (b - a) * s + (c - a) * r : d + (c - d) * (1 - s) + (b - d) * (1 - r)))); }
      lowest[j * 64 + i] = lo; highest[j * 64 + i] = hi; const k = `${Math.floor(x / 256)},${Math.floor(z / 256)}`; miss.set(k, Math.max(miss.get(k) ?? 0, Math.ceil(off)));
    }
  }
  for (const [k, off] of miss) { const [x, z] = k.split(',').map(Number); squares.push({ x, z, hash: `h${k}`, bytes: 1, miss: off }); }
  return { x: X, z: Z, hash: `s${X},${Z}`, bytes: 1, heights, slopeX, slopeZ, steepest, lowest, highest, classes: new Uint8Array(64 * 64), squares, changed: squares.map((q) => [q.x, q.z]) };
}
const NAMES = [[-1, -1], [0, -1], [-1, 0], [0, 0]], SHEETS = NAMES.map(([x, z]) => sheet(x, z));
const square = (x: number, z: number) => ({ t: 'square' as const, ground: 'g', x, z, hash: `h${x},${z}`, tiles: Array.from({ length: 16 }, (_, k): Tile => [x * 4 + k % 4, z * 4 + (k >> 2), bytes(x * 4 + k % 4, z * 4 + (k >> 2)), new Uint8Array(0)]) });
const whole = () => { const g = new SheetGround(); g.receive({ t: 'sheets', ground: 'g', sheets: SHEETS, gone: [] }); return g; };
const EXTENT: [number, number, number, number] = [-HALF, -HALF, HALF, HALF];
const terrain = () => new Terrain({ base: 0, extent: EXTENT, landforms: [], waters: [] } as unknown as Ground);

test('the simple ground from sheets is the one from tiles: corners, light, rock, bounds, which squares need their real ground', () => {
  const land = whole(), tiles = new Map<string, Float32Array>(), tile = (tx: number, tz: number) => { const k = tileKey(tx, tz); let t = tiles.get(k); if (!t) { const mm = new Int32Array(bytes(tx, tz).buffer); tiles.set(k, t = Float32Array.from(mm, (v) => v / 1000)); } return t; };
  const make = (source: ConstructorParameters<typeof FarGround>[0]) => { const f = new FarGround(source, new THREE.MeshStandardMaterial()); for (const _ of f.lay((at, done) => done(new Float32Array(at.length / 4 * 3).fill(0.5)))) { /* whole */ } return f; };
  const a = make({ extent: EXTENT, tile }), b = make({ extent: EXTENT, tile: () => { throw new Error('no tile is asked for'); }, form: land.form, point: land.point });
  const most = (name: string) => { const p = a.mesh.geometry.attributes[name].array, q = b.mesh.geometry.attributes[name].array; let d = 0; for (let i = 0; i < p.length; i++) d = Math.max(d, Math.abs(p[i] - q[i])); return d; };
  assert.ok(most('position') < 0.0021, `corners ${most('position')}`); assert.ok(most('normal') < 0.002, `light ${most('normal')}`); assert.ok(most('_steep') <= 1, `rock ${most('_steep')}`); assert.deepEqual(b.mesh.geometry.index!.array, a.mesh.geometry.index!.array);
  for (let k = 0; k < a.miss.length; k++) { assert.ok(Math.abs(a.miss[k] - b.miss[k]) < 0.0015); assert.ok(Math.abs(a.low[k] - b.low[k]) < 1e-4 && Math.abs(a.high[k] - b.high[k]) < 1e-4); }
  for (const eye of [{ x: 0, y: 10, z: 0 }, { x: 900, y: 40, z: -700 }]) assert.deepEqual(b.wanted(eye, 1300), a.wanted(eye, 1300));
});

test('what stands on far ground stands on what is drawn; with a square\'s tiles here, on the ground itself, and they are given back', () => {
  const land = whole(), t = terrain(), asked: [number, number][][] = [], heard: [number, string][] = []; land.ask = (s) => asked.push(s); land.on = (k, what) => heard.push([k.size, what]); fixTerrain(t, land);
  assert.deepEqual(land.covered(), [-HALF, -HALF, HALF, HALF]);
  const c = [mmAt(224, 32), mmAt(256, 32), mmAt(224, 64)]; assert.ok(Math.abs(t.sample(232, 40) * 1000 - (c[0] + (c[1] - c[0]) / 4 + (c[2] - c[0]) / 4)) < 1e-2, 'on the triangle'); assert.equal(t.peek(232, 40), t.sample(232, 40)); assert.equal(t.tile(3, 0)[8 * 65 + 40], Math.fround(t.sample(232, 8)));
  land.want(['0,0', '1,0', '99,0']); land.want(['1,0', '0,0']); assert.deepEqual(asked, [[[0, 0], [1, 0]]], 'the same squares are not asked for twice, nor what is no ground');
  land.receive(square(0, 0)); assert.deepEqual(heard, [[16, 'square']]); assert.equal(Math.round(t.sample(232, 40) * 1000), mmAt(232, 40)); assert.ok(land.held('0,0') && land.rough('0,0'));
  assert.equal(land.as((k) => k === '0,0', () => t.sample(232, 40)), t.sample(232, 40)); // as if a square weren't here (#11198): the simple form, only while it is asked so
  const real = t.sample(232, 40), slope = t.slope(232, 40), simple = land.as(() => false, () => [t.sample(232, 40), t.peek(232, 40), t.tile(3, 0)[40 * 65 + 40], t.slope(232, 40)]); assert.ok(Math.abs(simple[0] - land.height(232, 40)!) < 1e-6); assert.equal(simple[1], simple[0]); assert.equal(simple[2], Math.fround(simple[0])); assert.notEqual(simple[3], slope);
  assert.throws(() => land.as(() => false, () => { throw Error('a builder failed'); })); assert.equal(t.sample(232, 40), real);
  land.want(['5,5']); assert.ok(!land.held('0,0')); assert.equal(land.size, 0); assert.ok(Math.abs(t.sample(232, 40) * 1000 - mmAt(232, 40)) > 100, 'simple again');
  assert.equal(t.sample(5000, 0), 0, 'no ground there'); assert.equal(t.slope(5000, 0), 0);
});

test('the first picture waits for the ground near its camera, not for longer than it may', async () => {
  const land = whole(); let got: [number, number][] = []; land.ask = (s) => { got = s; };
  const near = land.first([[10, 10]], 200, 60_000); assert.ok(got.length >= 4 && got.length <= 9, `${got.length} squares`); assert.deepEqual(got[0], [0, 0]); for (const [x, z] of got) land.receive(square(x, z)); await near;
  const t0 = Date.now(); await land.first([[900, 900]], 200, 30); assert.ok(Date.now() - t0 < 5000); // none comes
});

test('the scene is offered once its ground\'s sheets are here; its size is the ground\'s', () => {
  const far = SHEETS.map(({ x, z, hash }) => ({ x, z, hash, bytes: 1 })), node = { id: 'g', kind: 'content:ground@1', parent: null, far } as unknown as NodeRec;
  let offered = 0; const from = new SceneFromStream('w', () => { offered++; }); from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(0, 2), gone: [] });
  from.receive({ t: 'snapshot', s: { nodes: [node], removed: [] } }); assert.equal(offered, 0); from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(2), gone: [] }); assert.equal(offered, 1);
  assert.deepEqual(streamSnapshot([node], 'w', undefined, undefined, whole()).ground.extent, [-1500, -1500, 1500, 1500]);
});

test('a sheet that is late does not hold up the picture where the ground says how large it is: level until it comes', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const far = SHEETS.map(({ x, z, hash }) => ({ x, z, hash, bytes: 1 })), node = { id: 'g', kind: 'content:ground@1', parent: null, far, farBox: EXTENT } as unknown as NodeRec;
  let offered = 0; const from = new SceneFromStream('w', () => { offered++; }); from.receive({ t: 'snapshot', s: { nodes: [node], removed: [] } }); from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(0, 3), gone: [] });
  t.mock.timers.tick(2900); assert.equal(offered, 0); t.mock.timers.tick(200); assert.equal(offered, 1); from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(3), gone: [] }); assert.equal(offered, 1, 'offered once');
  from.receive({ t: 'part', p: { nodes: [{ ...node, farBox: [-HALF, -HALF, HALF + 256, HALF] }], removed: [] } }); assert.deepEqual(groundTime.box, [-HALF, -HALF, HALF + 256, HALF], 'land made larger later is told to the layer'); groundTime.box = null;
  const land = new SheetGround(); land.receive({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(0, 3), gone: [] }); assert.deepEqual(streamSnapshot([node], 'w', undefined, undefined, land).ground.extent, [-1500, -1500, 1500, 1500]);
  const ground = terrain(); fixTerrain(ground, land); assert.equal(ground.sample(700, 700), 0); assert.equal(land.form(3, 3), null);
});

test('a world that grows large while the page is open says so once its sheets are here, and again when it is small', () => {
  const tiles = (mm: number) => [[0, 0, new Uint8Array(new Int32Array(TILE_N * TILE_N).fill(mm).buffer), new Uint8Array(0)]], ground = (more: object) => ({ id: 'g', kind: 'content:ground@1', parent: null, ...more }) as unknown as NodeRec;
  const from = new SceneFromStream('w', () => {}), part = (n: NodeRec) => from.receive({ t: 'part', p: { nodes: [n], removed: [] } }), names = SHEETS.map(({ x, z, hash }) => ({ x, z, hash, bytes: 1 }));
  Object.assign(groundTime, { sheets: undefined, box: null, now: null, named: null });
  try {
    from.receive({ t: 'snapshot', s: { nodes: [ground({ tileSize: 64_000, tiles: tiles(1000) })], removed: [] } }); assert.ok(!groundTime.sheets);
    part(ground({ far: names, farBox: EXTENT })); from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(1), gone: [] }); assert.ok(!groundTime.sheets, 'one is not here yet');
    from.ground({ t: 'sheets', ground: 'g', sheets: SHEETS.slice(0, 1), gone: [] }); assert.ok(groundTime.sheets); assert.deepEqual(groundTime.box, EXTENT);
    part(ground({ tileSize: 64_000, tiles: tiles(3000) })); assert.ok(groundTime.sheets === null); assert.equal(groundTime.now!.get('0,0')![0], 3); assert.equal(groundTime.named, null);
    // and a page that was opened when it was large
    const late = new SceneFromStream('w', () => {}); late.ground({ t: 'sheets', ground: 'g', sheets: SHEETS, gone: [] }); late.receive({ t: 'snapshot', s: { nodes: [ground({ far: names, farBox: EXTENT })], removed: [] } }); assert.ok(groundTime.sheets);
    late.receive({ t: 'part', p: { nodes: [ground({ tileSize: 64_000, tiles: tiles(4000) })], removed: [] } }); assert.ok(groundTime.sheets === null); assert.equal(groundTime.now!.get('0,0')![0], 4);
  } finally { Object.assign(groundTime, { sheets: undefined, box: null, now: null, named: null }); }
});
