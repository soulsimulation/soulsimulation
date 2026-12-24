// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.far-ground.test.ts
// #10191: a large world's ground in the layer: every square is drawn once, simple or real, on every frame of a drive; a world
// up to 1.5 km is drawn whole, as it was, and none of this runs there.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { REAL_WITHIN_M, type FarGround } from './FarGround.ts';
import { BLOCK_M } from './ground-size.ts';
import { NO_GROUND, type Sheet, type Tile } from './v2-engine/source/far-ground.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';
import { SheetGround } from './v2-engine/source/sheet-ground.ts';

type Inner = { model: WorldModel; seq: number; now: number; far: FarGround | null; sectors: Map<string, THREE.Mesh>; terrainGroup: THREE.Group; rebuildTerrain(only?: Set<string>): void; perM: number };
async function layerOf(half: number, search = '', { palette, loaded = true }: { palette?: string; loaded?: boolean } = {}) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture' + search);
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer, loadFarGround } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); if (loaded) await loadFarGround();
  const model = new WorldModel({ constants: { ground: 'land', extent: half * 2 }, seed: 'far', ...(palette ? { state: { ground: { palette } } as never } : {}) }); model.library = coreLibrary();
  const [x0, z0, x1, z1] = model.ground().extent; assert.deepEqual([x1 - x0, z1 - z0], [half * 2, half * 2]);
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; self.model = model; layer.active = true; self.seq = 1;
  layer.streamFrom(new THREE.Vector3(0, 10, 0)); self.rebuildTerrain();
  let now = 1000; const frame = (x: number, y: number, z: number) => { now += 16; layer.streamFrom(new THREE.Vector3(x, y, z)); layer.update(0.016, now); };
  return { layer, self, frame, loadFarGround };
}

// first: once loaded, the file stays for the tests after it
test('a world that grew large while it was open: whole until the simple ground\'s file is here, then by distance', async () => {
  const { layer, self, loadFarGround } = await layerOf(1000, '', { loaded: false }), simple = (): FarGround | null => self.far; assert.equal(simple(), null); assert.equal(self.sectors.size, 64, 'no hole meanwhile');
  await loadFarGround(); await new Promise((r) => setTimeout(r)); const far = simple(); assert.ok(far, 'the simple ground came by itself'); assert.ok(self.sectors.size < 64 && self.sectors.has('0,0'), `${self.sectors.size} real squares`); assert.ok(far.isHidden('0,0') && !far.isHidden('3,3'));
  layer.dispose(); assert.equal(self.terrainGroup.children.length, 0);
});

test('today\'s sizes: the ground is drawn whole, no simple ground', async () => {
  for (const half of [500, 600, 750]) {
    const { layer, self, frame } = await layerOf(half); for (let i = 0; i < 5; i++) frame(300, 5, 0);
    assert.equal(self.far, null); assert.equal(self.sectors.size, Math.ceil(half / BLOCK_M) ** 2 * 4); assert.equal(self.terrainGroup.children.length, self.sectors.size); assert.equal(layer.viewEnd, 0, 'the usual view');
    assert.ok([...self.sectors.values()].every((m) => !m.children.length)); layer.dispose();
  }
});

test('a drive through a large world: every square simple or real, never both or neither; what is left behind is given back', async () => {
  const { layer, self, frame } = await layerOf(1500), far = self.far!; assert.ok(far); assert.ok(layer.viewEnd > 3000 * Math.SQRT2 + 300, 'from one corner over the land past the other');
  const check = () => { for (let k = 0; k < far.blocks.nx * far.blocks.nz; k++) { const key = `${far.blocks.x + k % far.blocks.nx},${far.blocks.z + Math.floor(k / far.blocks.nx)}`; assert.equal(far.isHidden(key), self.sectors.has(key), key); } assert.equal(self.terrainGroup.children.length, self.sectors.size + 1); };
  check(); const start = self.sectors.size; assert.ok(start >= 9 && start < 40, `${start} real squares at the start`);
  let most = 0; for (let x = 0; x <= 1200; x += 4) { frame(x, 10, 0); check(); most = Math.max(most, self.sectors.size); }
  for (let i = 0; i < 400; i++) frame(1200, 10, 0); check();
  assert.ok(self.sectors.has('4,0') && self.sectors.has('4,-1'), 'the ground under the camera is real'); assert.ok(!self.sectors.has('-1,0'), 'the start is simple again'); assert.ok(most < 60, `${most} at most`);
  assert.ok(!layer.terrainMeshes().some((m) => m.name === '') && layer.terrainMeshes().includes(far.mesh));
  for (let i = 0; i < 3; i++) frame(1200, 1400, 0); assert.ok(self.sectors.size <= 0 + [...self.sectors.keys()].filter((k) => far.missOf(k) * self.perM * 1.3 > 1000 - REAL_WITHIN_M).length, 'from high up flat ground is simple'); check();
  layer.dispose(); assert.equal(self.far, null); assert.equal(self.terrainGroup.children.length, 0);
});

test('`?stream=0` draws a large ground whole, to compare with', async () => {
  const { layer, self } = await layerOf(900, '?stream=0'); assert.equal(self.far, null); assert.equal(self.sectors.size, 64); layer.dispose();
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
});

test('a ground that comes in pieces: real only where its tiles are here, simple meanwhile, and what is left behind is given back', async () => {
  const { layer, self, frame } = await layerOf(1500); const land = self as unknown as { land: SheetGround | null; landFrom(l: SheetGround | null): void };
  // flat sheets over 3 km, with a hill 300 m east that a 32 m step misses
  const sheets = [[-1, -1], [0, -1], [-1, 0], [0, 0]].map(([x, z]): Sheet & { changed: [number, number][] } => {
    const n = 65 * 65, heights = new Int32Array(n), squares = []; for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) if (Math.abs(x * 2048 + i * 32) > 1536 || Math.abs(z * 2048 + j * 32) > 1536) heights[j * 65 + i] = NO_GROUND;
    for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) { const q = [x * 8 + i, z * 8 + j]; if (q.every((v) => v >= -6 && v < 6)) squares.push({ x: q[0], z: q[1], hash: `h${q}`, bytes: 1, miss: q[0] === 1 && q[1] === 0 ? 900 : 0 }); }
    return { x, z, hash: 's', bytes: 1, heights, slopeX: new Int16Array(n), slopeZ: new Int16Array(n), steepest: new Uint8Array(n), lowest: new Int32Array(4096), highest: new Int32Array(4096), classes: new Uint8Array(4096), squares, changed: [] };
  });
  const ground = new SheetGround(); let asked: [number, number][] = []; ground.ask = (l) => { asked = l; }; ground.receive({ t: 'sheets', ground: 'g', sheets, gone: [] });
  const give = (x: number, z: number, mm = 0) => ground.receive({ t: 'square', ground: 'g', x, z, hash: 'h', tiles: Array.from({ length: 16 }, (_, k) => [x * 4 + k % 4, z * 4 + (k >> 2), new Uint8Array(new Int32Array(65 * 65).fill(mm).buffer), new Uint8Array(0)] as Tile) });
  fixTerrain(self.model.terrain, ground); land.landFrom(ground); (self as unknown as { dropFar(): void }).dropFar(); self.rebuildTerrain(); const far = self.far!;
  assert.equal(self.sectors.size, 0, 'no square is drawn from tiles that are not here'); for (let i = 0; i < 5; i++) frame(0, 10, 0); assert.equal(self.sectors.size, 0); assert.ok(asked.length >= 9 && asked.length < 60, `${asked.length} asked for`);
  for (const [x, z] of asked) give(x, z); for (let i = 0; i < 400; i++) frame(0, 10, 0); const near = self.sectors.size; assert.ok(near >= 9); assert.ok(self.sectors.has('0,0') && far.isHidden('0,0') && !far.isHidden('5,5'));
  assert.equal(layer.groundChanges.count, 0, 'full ground that comes is no edit'); give(0, 0, 2000); frame(0, 10, 0); assert.equal(layer.groundChanges.count, 1); assert.deepEqual(layer.groundChangedSince(0), self.model.ground().extent); const y = self.sectors.get('0,0')!.geometry.attributes.position; let high = -Infinity; for (let i = 0; i < y.count; i++) high = Math.max(high, y.getY(i)); assert.equal(high, 2, 'an edited square is drawn anew'); assert.equal(self.sectors.size, near);
  for (let x = 0; x <= 1200; x += 8) frame(x, 10, 0); assert.ok(!ground.held('-1,0') && ground.size < 60, `${ground.size} squares held`); assert.ok([...self.sectors.keys()].every((k) => ground.held(k)));
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture?stream=0'); self.rebuildTerrain(); assert.ok(self.far && self.sectors.size < 60, 'there are no other full tiles to draw the whole from');
  layer.dispose(); assert.equal(land.land, null); assert.equal(ground.on, null);
});

test('a worker that never answers: a square waits a few seconds for its finer colours, then comes with those it has', async () => {
  const host = globalThis as { Worker?: unknown }, was = host.Worker, clock = performance.now.bind(performance); let asked = 0, ahead = 0;
  host.Worker = class { postMessage() { asked++; } terminate() {} }; performance.now = () => clock() + ahead;
  try {
    const { layer, self, frame } = await layerOf(1500, '', { palette: 'playa' }), start = self.sectors.size;
    for (let i = 0; i < 400; i++) frame(1200, 10, 0);
    assert.ok(asked > 0, 'the worker was asked'); assert.ok(!self.sectors.has('4,0') && !self.far!.isHidden('4,0'), 'it waits, and the simple ground is there meanwhile');
    for (let k = 0; k < 60 && !self.sectors.has('4,0'); k++) { ahead += 4100; for (let i = 0; i < 100; i++) frame(1200, 10, 0); }
    assert.ok(self.sectors.has('4,0') && self.far!.isHidden('4,0'), `the ground under the camera is real (${start} at the start)`); layer.dispose();
  } finally { host.Worker = was; performance.now = clock; }
});
