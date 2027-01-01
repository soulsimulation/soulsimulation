// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.far-ground.test.ts
// #10191: a large world's ground in the layer: every square is drawn once, simple or real, on every frame of a drive; a world
// up to 1.5 km is drawn whole, as it was, and none of this runs there.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, applyBatch, coreLibrary } from '@souls/world-compiler';
import { REAL_WITHIN_M, type FarGround } from '../ground/FarGround.ts';
import { BLOCK_M } from '../ground/ground-size.ts';
import { NO_GROUND, type Sheet, type Tile } from '../v2-engine/source/far-ground.ts';
import { LAND_ORDER } from '../ground/ground-order.ts';
import { layerOf as paintLayer } from '../gen-mesh/soup.ts';
import type { Ground } from '@souls/ground';
import { fixTerrain } from '../v2-engine/source/scene-offer.ts';
import { SheetGround } from '../v2-engine/source/sheet-ground.ts';
import { groundTime } from '../v2-engine/ground-time.ts';

type Inner = { model: WorldModel; seq: number; now: number; far: FarGround | null; sectors: Map<string, THREE.Mesh>; terrainGroup: THREE.Group; rebuildTerrain(only?: Set<string>): void; perM: number };
async function layerOf(half: number, search = '', { palette, loaded = true }: { palette?: string; loaded?: boolean } = {}) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture' + search);
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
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

test('the land is painted after what stands and lies on it, and gives way to that at the same depth', async () => {
  for (const [half, palette] of [[600, undefined], [600, 'meadow'], [1500, undefined]] as const) {
    const { layer, self } = await layerOf(half, '', { palette }); assert.ok(self.terrainGroup.children.length > 0);
    for (const m of self.terrainGroup.children as THREE.Mesh[]) {
      assert.equal(m.renderOrder, LAND_ORDER, m.name); assert.equal((m.material as THREE.Material).depthFunc, THREE.LessDepth, m.name); assert.equal((m.material as THREE.Material).transparent, false);
    }
    layer.dispose();
  }
  const square: [number, number][] = [[0, 0], [9, 0], [9, 9], [0, 9]]; for (const born of [0, 1e12]) assert.ok(paintLayer(square, born) > 0 && paintLayer(square, born) < LAND_ORDER, 'also after the grounds laid on it');
});

test('`?stream=0` draws a large ground whole, to compare with', async () => {
  const { layer, self } = await layerOf(900, '?stream=0'); assert.equal(self.far, null); assert.equal(self.sectors.size, 64); layer.dispose();
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
});

/** A 3 km world's ground as it comes in pieces: flat sheets, and squares given by hand. */
function pieces() {
  // flat sheets over 3 km, with a hill 300 m east that a 32 m step misses
  const sheets = [[-1, -1], [0, -1], [-1, 0], [0, 0]].map(([x, z]): Sheet & { changed: [number, number][] } => {
    const n = 65 * 65, heights = new Int32Array(n), squares = []; for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) if (Math.abs(x * 2048 + i * 32) > 1536 || Math.abs(z * 2048 + j * 32) > 1536) heights[j * 65 + i] = NO_GROUND;
    for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) { const q = [x * 8 + i, z * 8 + j]; if (q.every((v) => v >= -6 && v < 6)) squares.push({ x: q[0], z: q[1], hash: `h${q}`, bytes: 1, miss: q[0] === 1 && q[1] === 0 ? 900 : 0 }); }
    return { x, z, hash: 's', bytes: 1, heights, slopeX: new Int16Array(n), slopeZ: new Int16Array(n), steepest: new Uint8Array(n), lowest: new Int32Array(4096), highest: new Int32Array(4096), classes: new Uint8Array(4096), squares, changed: [] };
  });
  const ground = new SheetGround(); let asked: [number, number][] = []; ground.ask = (l) => { asked = l; }; ground.receive({ t: 'sheets', ground: 'g', sheets, gone: [] });
  const give = (x: number, z: number, mm = 0) => ground.receive({ t: 'square', ground: 'g', x, z, hash: 'h', tiles: Array.from({ length: 16 }, (_, k) => [x * 4 + k % 4, z * 4 + (k >> 2), new Uint8Array(new Int32Array(65 * 65).fill(mm).buffer), new Uint8Array(0)] as Tile) });
  return { ground, give, asked: () => asked };
}

test('a ground that comes in pieces: real only where its tiles are here, simple meanwhile, and what is left behind is given back', async () => {
  const { layer, self, frame } = await layerOf(1500); const land = self as unknown as { land: SheetGround | null; landFrom(l: SheetGround | null): void };
  const { ground, give, asked: wanted } = pieces();
  fixTerrain(self.model.terrain, ground); land.landFrom(ground); (self as unknown as { dropFar(): void }).dropFar(); self.rebuildTerrain(); const far = self.far!;
  assert.equal(self.sectors.size, 0, 'no square is drawn from tiles that are not here'); for (let i = 0; i < 5; i++) frame(0, 10, 0); assert.equal(self.sectors.size, 0); assert.ok(wanted().length >= 9 && wanted().length < 60, `${wanted().length} asked for`);
  for (const [x, z] of wanted()) give(x, z); for (let i = 0; i < 400; i++) frame(0, 10, 0); const near = self.sectors.size; assert.ok(near >= 9); assert.ok(self.sectors.has('0,0') && far.isHidden('0,0') && !far.isHidden('5,5'));
  assert.equal(layer.groundChanges.count, 0, 'full ground that comes is no edit'); give(0, 0, 2000); frame(0, 10, 0); assert.equal(layer.groundChanges.count, 1); assert.deepEqual(layer.groundChangedSince(0), self.model.ground().extent); const y = self.sectors.get('0,0')!.geometry.attributes.position; let high = -Infinity; for (let i = 0; i < y.count; i++) high = Math.max(high, y.getY(i)); assert.equal(high, 2, 'an edited square is drawn anew'); assert.equal(self.sectors.size, near);
  // a square that is edited while it is half made: made anew, not finished from the old ground and the new
  const work = () => (self as unknown as { groundWork: { key: string; mesh: unknown } | null }).groundWork, clock = performance.now; let now = clock.call(performance), half = '';
  performance.now = () => (now += 1.5); try { for (let x = 0; x <= 600 && !half; x += 4) { for (const [i, j] of wanted()) if (!ground.held(`${i},${j}`)) give(i, j); frame(x, 10, 0); const w = work(); if (w && !w.mesh) half = w.key; } } finally { performance.now = clock; }
  assert.ok(half, 'one was half made'); const [hx, hz] = half.split(',').map(Number); give(hx, hz, 3000); for (let i = 0; i < 400; i++) frame(hx * 256 + 128, 10, hz * 256 + 128);
  const made = self.sectors.get(half)!, top = made.geometry.attributes.position, sizes = new Set<number>(); for (let i = 0; i < top.count; i++) if (top.getY(i) > -0.5) sizes.add(top.getY(i)); assert.deepEqual([...sizes], [3], 'one ground');
  for (let x = 0; x <= 1200; x += 8) frame(x, 10, 0); assert.ok(!ground.held('-1,0') && ground.size < 60, `${ground.size} squares held`); assert.ok([...self.sectors.keys()].every((k) => ground.held(k)));
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture?stream=0'); self.rebuildTerrain(); assert.ok(self.far && self.sectors.size < 60, 'there are no other full tiles to draw the whole from');
  layer.dispose(); assert.equal(land.land, null); assert.equal(ground.on, null);
});

test('a large world\'s land grows while the page is open: its bounds and its simple ground follow, and the bounds it already has change nothing', async () => {
  const { layer, self, frame } = await layerOf(1500), l = self as unknown as { landFrom(g: SheetGround): void; dropFar(): void; fromStream: boolean }, { ground } = pieces();
  l.fromStream = true; fixTerrain(self.model.terrain, ground); l.landFrom(ground); l.dropFar(); self.rebuildTerrain(); const far = self.far!; assert.equal(far.blocks.nx, 12);
  groundTime.box = [-1536, -1536, 1536, 1536]; layer.followGround(null); assert.equal(self.far, far); assert.equal(layer.groundChanges.count, 0);
  groundTime.box = [-1536, -1536, 2048, 1536]; layer.followGround(null);
  assert.deepEqual(layer.groundExtent(), [-1500, -1500, 2000, 1500]); assert.equal(self.far!.blocks.nx, 14); assert.equal(layer.groundChanges.count, 1); layer.followGround(null); assert.equal(layer.groundChanges.count, 1, 'once');
  const n = 65 * 65, squares = []; for (let j = 0; j < 6; j++) for (let i = 0; i < 8; i++) squares.push({ x: i, z: j, hash: 'n', bytes: 1, miss: 0 });
  const heights = new Int32Array(n).fill(4000); for (let j = 49; j < 65; j++) heights.fill(NO_GROUND, j * 65, (j + 1) * 65);
  ground.receive({ t: 'sheets', ground: 'g', gone: [], sheets: [{ x: 0, z: 0, hash: 't', bytes: 1, heights, slopeX: new Int16Array(n), slopeZ: new Int16Array(n), steepest: new Uint8Array(n), lowest: new Int32Array(4096).fill(4000), highest: new Int32Array(4096).fill(4000), classes: new Uint8Array(4096), squares, changed: [[7, 0]] }] });
  for (let i = 0; i < 5; i++) frame(0, 10, 0); assert.equal(layer.groundAt(1900, 100), 4); const { blocks, high } = self.far!; assert.equal(high[(0 - blocks.z) * blocks.nx + 7 - blocks.x], 4);
  groundTime.box = null; layer.dispose();
});

test('a world that grows large while the page is open is taken over from its sheets, once what lies round the camera is here; made small again, from its tiles', async () => {
  const { layer, self, frame } = await layerOf(500), l = self as unknown as { fromStream: boolean; land: SheetGround | null; groundShown: unknown }, { ground, give, asked } = pieces();
  const small = new Map<string, Float32Array>(); for (let z = -8; z < 8; z++) for (let x = -8; x < 8; x++) small.set(`${x},${z}`, new Float32Array(65 * 65).fill(1));
  l.fromStream = true; l.groundShown = groundTime.now = small; fixTerrain(self.model.terrain, small); self.rebuildTerrain(); assert.equal(self.far, null); assert.equal(self.sectors.size, 16);
  const settled = () => new Promise((r) => setTimeout(r));
  try {
    groundTime.sheets = ground; groundTime.box = [-1536, -1536, 1536, 1536];
    layer.followGround(null); await settled(); layer.followGround(null);
    assert.ok(asked().length >= 9, 'the squares near the camera are asked for'); assert.deepEqual(layer.groundExtent(), [-500, -500, 500, 500], 'and nothing changes before they are here'); assert.equal(self.sectors.size, 16);
    // looked back to an earlier moment meanwhile: the ground of then stays
    layer.followGround(5); for (const [x, z] of asked()) give(x, z, 2000); for (let i = 0; i < 4; i++) { await settled(); layer.followGround(5); }
    assert.deepEqual(layer.groundExtent(), [-500, -500, 500, 500]); assert.equal(l.land, null);
    // small again before its turn came: not taken either
    layer.followGround(null); groundTime.sheets = null; await settled(); await settled(); assert.equal(l.land, null); groundTime.sheets = ground;
    layer.followGround(null); await settled(); await settled();
    assert.deepEqual(layer.groundExtent(), [-1500, -1500, 1500, 1500]); assert.equal(l.land, ground); assert.ok(self.far); assert.ok(self.sectors.has('0,0'), 'the ground under the camera is real at once');
    assert.equal(layer.groundAt(10, 10), 2); assert.equal(layer.groundAt(1400, 1400), 0, 'the new land is there'); assert.equal(layer.groundChanges.count, 1);
    for (let i = 0; i < 5; i++) { layer.followGround(null); frame(0, 10, 0); } await settled(); assert.equal(layer.groundChanges.count, 1, 'once');
    groundTime.sheets = null; groundTime.now = new Map(small); layer.followGround(5); assert.equal(l.land, ground, 'nor while it looks back'); layer.followGround(null);
    assert.deepEqual(layer.groundExtent(), [-500, -500, 500, 500]); assert.equal(self.far, null); assert.equal(self.sectors.size, 16); assert.equal(layer.groundAt(10, 10), 1); assert.equal(ground.on, null);
  } finally { groundTime.sheets = undefined; groundTime.box = null; groundTime.now = null; layer.dispose(); }
});

test('a field of plants that is laid again on new ground is never empty: the old one stands until the worker has answered', async () => {
  const asks: { id: number }[] = []; let worker: { onmessage: (e: { data: unknown }) => void } | null = null; const had = (globalThis as { Worker?: unknown }).Worker;
  (globalThis as { Worker?: unknown }).Worker = class { onmessage = () => {}; constructor() { worker = this as never; } postMessage(m: { id: number }) { asks.push(m); } terminate() {} };
  try {
    const { layer, self, frame } = await layerOf(300); await import('../gen-mesh/desert.mesh.ts'); layer.freezeSettled = true;
    const l = self as unknown as { draw(e: unknown, ease: boolean, force?: boolean): void; undraw(id: string): void; thingsGroup: THREE.Group };
    const r = applyBatch(self.model, { ops: [{ op: 'place', def: 'core/desert-scrub@1', name: 'scrub', shape: { area: [[-60, -60], [60, -60], [60, 60], [-60, 60]] } }] } as never, 'god', 0) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true);
    const e = self.model.get('scrub')!, answer = async () => { worker!.onmessage({ data: { id: asks.at(-1)!.id, pts: null } }); await new Promise((ok) => setTimeout(ok)); };
    const plants = () => { let n = 0; const m = new THREE.Matrix4(); layer.group.traverseVisible((o) => { const im = o as THREE.InstancedMesh; if (im.isInstancedMesh) for (let i = 0; i < im.count; i++) { im.getMatrixAt(i, m); if (m.elements[5]) n++; } }); return n; };
    let x = 0; const frames = (n: number) => { for (let i = 0; i < n; i++) frame(x += 0.1, 10, 0); };
    l.draw(e, false); frames(2); assert.equal(plants(), 0, 'the first time there is nothing to keep'); await answer(); frames(5); const all = plants(); assert.ok(all > 20, `${all} plants`);
    l.draw(e, false, true); for (let i = 0; i < 5; i++) { frames(1); assert.equal(plants(), all, `frame ${i} after the ground came`); }
    l.draw(e, false, true); frames(1); assert.equal(plants(), all, 'and again, before the worker has answered'); await answer(); for (let i = 0; i < 4; i++) { assert.equal(plants(), all, 'the new one instead, not both'); frames(1); }
    assert.equal(l.thingsGroup.children.length, 1); l.draw(e, false, true); l.undraw(e.id); frames(120); assert.equal(plants(), 0, 'gone from the world: none stays'); assert.equal(l.thingsGroup.children.length, 0); layer.dispose();
  } finally { (globalThis as { Worker?: unknown }).Worker = had; }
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

test('the horizon is built again only for the ground it is made from: the far land for the world\'s edge, the mountains for none', async () => {
  const { MARS_FAR_LAND, MARS_PANORAMA } = await import('../fixtures/marsland-far-data.mjs'); await import('../gen-mesh/scenery.mesh.ts');
  const { createHash } = await import('node:crypto'), { meshFor } = await import('../gen-mesh/registry.ts');
  type L = { draw(e: unknown, ease: boolean, force?: boolean): void; build(e: unknown, def: unknown): THREE.Object3D; drawn: Map<string, { obj: THREE.Object3D }>; land: SheetGround | null; landFrom(l: SheetGround): void; dropFar(): void };
  const numbers = (o: THREE.Object3D) => { const out: string[] = []; o.traverse((c) => { const g = (c as THREE.Mesh).geometry; if (g) for (const [k, a] of Object.entries({ ...g.attributes, index: g.index })) if (a) { const n = (a as THREE.BufferAttribute).array; out.push(`${k} ${n.length} ${createHash('sha256').update(new Uint8Array(n.buffer, n.byteOffset, n.byteLength)).digest('hex')}`); } }); return out.join('\n'); };
  const place = (self: Inner) => {
    const l = self as unknown as L, done = { far: 0, mountains: 0 }, had: (() => void)[] = [];
    const r = applyBatch(self.model, { ops: [{ op: 'place', def: 'core/far-land@1', name: 'far', p: [0, 0], params: MARS_FAR_LAND }, { op: 'place', def: 'core/panorama@1', name: 'mountains', p: [0, 0], params: MARS_PANORAMA }] } as never, 'god', 1) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true);
    for (const name of ['far', 'mountains'] as const) { const b = meshFor(self.model.resolvedDef(self.model.get(name)!.def)!)!, was = b.build; b.build = (c) => { done[name]++; return was(c); }; had.push(() => { b.build = was; }); l.draw(self.model.get(name)!, false); }
    // the picture that stands is the one that would be built now, number for number
    const same = (what: string) => { const n = { ...done }; for (const name of ['far', 'mountains']) { const e = self.model.get(name)!, now = numbers(l.build(e, self.model.resolvedDef(e.def)!)); assert.ok(now.length > 200); assert.ok(now === numbers(l.drawn.get(e.id)!.obj), `${name}: ${what}`); } Object.assign(done, n); };
    return { l, done, same, end: () => had.forEach((f) => f()) };
  };
  { // a small world: a hill in the middle, one at the edge, and a world that grows
    const { layer, self } = await layerOf(600), { done, same, end } = place(self);
    const change = (next: Partial<Ground>, tiles: string[]) => { self.model.terrain = self.model.terrain.retile({ ...self.model.ground(), ...next }, tiles); self.rebuildTerrain(new Set(tiles)); };
    const hill = (x: number, z: number) => { change({ landforms: [...self.model.ground().landforms, { id: `h${x}`, kind: 'bump', c: [x, z], r: 20, h: 6, peak: 1 } as never] }, [`${Math.floor(x / 64)},${Math.floor(z / 64)}`]); assert.ok(self.model.terrain.sample(x, z) > 5); };
    assert.deepEqual(done, { far: 1, mountains: 1 }); hill(96, 32); assert.deepEqual(done, { far: 1, mountains: 1 }, 'the middle'); same('after a hill in the middle');
    hill(608, 224); assert.deepEqual(done, { far: 2, mountains: 1 }, 'the edge'); same('after a hill at the edge');
    change({ extent: [-600, -600, 856, 600] }, []); assert.deepEqual(done, { far: 3, mountains: 2 }, 'another land'); same('after the world has grown'); end(); layer.dispose();
  }
  { // a large world: a square of full ground that lands in the middle
    const { layer, self, frame } = await layerOf(1500), { ground, give, asked } = pieces(), { l, done, same, end } = place(self);
    fixTerrain(self.model.terrain, ground); l.landFrom(ground); l.dropFar(); self.rebuildTerrain(); for (let i = 0; i < 5; i++) frame(300, 10, 0); const before = { ...done };
    assert.ok(asked().some(([x, z]) => x === 1 && z === 0) && ground.rough('1,0'), 'a square that differs from its simple form'); for (const [x, z] of asked()) give(x, z); for (let i = 0; i < 400; i++) frame(300, 10, 0);
    assert.ok(self.sectors.has('1,0')); assert.deepEqual(done, before, 'not for a square that lands'); same('after a square has landed'); end(); layer.dispose();
  }
  { // a small world that is made large while the page is open, and larger again
    const { layer, self, frame } = await layerOf(500), { ground, give, asked } = pieces(), { done, same, end } = place(self), l = self as unknown as { fromStream: boolean; groundShown: unknown }, settled = () => new Promise((r) => setTimeout(r));
    const small = new Map<string, Float32Array>(); for (let z = -8; z < 8; z++) for (let x = -8; x < 8; x++) small.set(`${x},${z}`, new Float32Array(65 * 65).fill(0));
    l.fromStream = true; l.groundShown = groundTime.now = small; fixTerrain(self.model.terrain, small); self.rebuildTerrain();
    try {
      groundTime.sheets = ground; groundTime.box = [-1536, -1536, 1536, 1536]; layer.followGround(null); await settled(); for (const [x, z] of asked()) give(x, z); await settled(); await settled();
      for (let i = 0; i < 5; i++) { layer.followGround(null); frame(0, 10, 0); } assert.deepEqual(layer.groundExtent(), [-1500, -1500, 1500, 1500]); same('after the world has been made large');
      groundTime.box = [-1536, -1536, 2048, 1536]; layer.followGround(null); for (let i = 0; i < 5; i++) { layer.followGround(null); frame(0, 10, 0); } assert.deepEqual(layer.groundExtent(), [-1500, -1500, 2000, 1500]); same('and larger again');
    } finally { groundTime.sheets = undefined; groundTime.box = null; groundTime.now = null; end(); layer.dispose(); }
  }
});
