// #8371: the page's ground cover reads what a kind says it is as ground cover (its entry's `ground`, published with the
// kind), and its library def's tags only for a kind that says nothing.
//   node --test apps/web/src/gen-mesh/ground-cover-fact.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CORE_KIT, WorldModel, applyBatch, coreLibrary, type DefInput, type Entity } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { inPoly } from './block-test.ts';
import { blockCellsOf, BLOCK_CELL } from './ecology.mesh.ts';
import { COVER_CELL, KINDS, REC, areaKind, cellKind, cellSites, coverIndex, type CoverFact } from './ground-cover-recipe.ts';
import { libraryDef } from '../v2-engine/source/stream-scene.ts';
import { CreatorKinds } from '../v2-engine/creator-kinds.ts';

const kinds = fileURLToPath(new URL('../../../../content/kinds', import.meta.url));
/** What each content kind says it is as ground cover, as the build's KIND_COVER has it (vite.config.ts `kindBounds`). */
const KIND_COVER: Record<string, CoverFact> = {};
for (const family of readdirSync(kinds)) for (const f of readdirSync(join(kinds, family))) {
  if (!f.endsWith('.json')) continue;
  const e = JSON.parse(readFileSync(join(kinds, family, f), 'utf8')) as { kind: string; ground?: CoverFact };
  if (e.ground) KIND_COVER[e.kind] = e.ground;
}

const sq = (x0: number, z0: number, x1: number, z1: number) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]] as [number, number][];
/** A meadow world with the library's defs, and a world's own plants def by another name, tagged as no cover. */
function model() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'cover' });
  const have = new Set(CORE_KIT.map((d) => d.name)), terrain = terrainKit as unknown as DefInput[];
  for (const d of [...CORE_KIT, ...terrain.filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  const wild = terrain.find((d) => d.name === 'core-wildflowers')!;
  w.defineDef({ ...wild, name: 'prairie-grass', tags: ['plant'], synonyms: [] } as DefInput, 'world', 0);
  const r = applyBatch(w, { ops: [{ op: 'world', state: { ground: { palette: 'grass' } } }] } as never, 'god', 0) as { result: { accepted: boolean } };
  assert.equal(r.result.accepted, true);
  return w;
}
const flowers = (w: WorldModel, [x0, z0, x1, z1]: number[]) => {
  const ix = coverIndex(w, blockCellsOf(w), BLOCK_CELL);
  let n = 0;
  for (let cj = Math.floor(z0 / COVER_CELL); cj < Math.ceil(z1 / COVER_CELL); cj++) for (let ci = Math.floor(x0 / COVER_CELL); ci < Math.ceil(x1 / COVER_CELL); ci++) {
    const rec = cellKind(ix, ci, cj, 2, cellSites(ix, ci, cj));
    for (let o = 0; o < rec.length; o += REC) if (rec[o] >= x0 && rec[o] < x1 && rec[o + 2] >= z0 && rec[o + 2] < z1) n++;
  }
  return n;
};

test('a world\'s own plants by another name grow as a meadow once their kind says so, and not before', () => {
  const w = model(), def = w.defs.get('prairie-grass@1')!;
  assert.ok(def, 'the world\'s own def');
  const e: Entity & { cover?: CoverFact } = { id: 'e_prairie1', def: def.ref, in: { parent: 'world' }, shape: { area: sq(100, 0, 148, 48) }, by: 'v2', born: 0, v: 1 };
  w.insert(e);
  const before = flowers(w, [100, 0, 148, 48]), open = flowers(w, [0, 0, 48, 48]);
  assert.equal(areaKind(e, w.resolvedDef(def.ref)!), null, 'its tags say no cover');
  e.cover = { cover: 'plants', palettes: ['meadow'] };
  assert.equal(areaKind(e, w.resolvedDef(def.ref)!, e.cover), 'meadow');
  const after = flowers(w, [100, 0, 148, 48]);
  assert.ok(Math.abs(before - open) < open, `before: as open ground (${before} vs ${open})`);
  assert.ok(after > before * 2, `flowers: ${after} once its kind says it is a meadow, ${before} before`);
  // ground laid on an outline by a world's own plain area def: bare unless a palette it lays grows grass
  w.defineDef({ schema: 'def/1', name: 'dune-floor', version: 1, tags: [], form: 'area', make: { kind: 'none' }, size: { box: [20, 0.1, 20] } } as unknown as DefInput, 'world', 0);
  const dune = w.resolvedDef('dune-floor@1')!, floor = { ...e, def: dune.ref };
  assert.equal(areaKind(floor, dune), null, 'its tags say no cover');
  assert.equal(areaKind(floor, dune, { cover: 'ground', palettes: ['desert'] }), 'bare');
  assert.equal(areaKind(floor, dune, { cover: 'ground', palettes: ['grass'] }), 'lawn');
  // strewn over the floor (a scatter, as a rock field is), the floor's grass keeps growing
  assert.equal(areaKind(e, w.resolvedDef(def.ref)!, { cover: 'ground' }), null);
});

test('Eden\'s cover kinds draw as they did: each with its fact as by its library def\'s tags, for every material and stripe', () => {
  const w = model(), lib = coreLibrary();
  assert.ok(Object.keys(KIND_COVER).length >= 12);
  let compared = 0;
  for (const [kind, fact] of Object.entries(KIND_COVER)) {
    const d = libraryDef(kind, undefined, lib);
    if (!d) continue;
    const def = w.resolvedDef(d.ref) ?? d;
    for (const params of [undefined, ...['grass', 'sand', 'gravel', 'moss', 'mud', 'rock', 'snow', 'dirt'].flatMap((material) => [{ material }, { material, stripes: true }]),
      { palette: [{ kind: 'grass' }, { kind: 'flower' }] }, { palette: [{ kind: 'oak' }] }]) {
      const e = { id: 'e_cover01', def: d.ref, in: { parent: 'world' }, shape: { area: sq(0, 0, 10, 10) }, by: 'v2', born: 0, v: 1, ...(params ? { params } : {}) } as Entity;
      assert.equal(areaKind(e, def, fact), areaKind(e, def), `${kind} ${JSON.stringify(params)}`);
      compared++;
    }
  }
  assert.ok(compared >= 7 * 19, `${compared} compared`);
});

test('a creator\'s own plants (mars:prairie_grass) placed on an outline are drawn as a meadow once their entry says so', () => {
  const Q = 2 ** 30, rot = [Q, 0, 0, 0] as [number, number, number, number];
  const entry = (ground?: unknown) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mars:prairie_grass', owner: 'thing',
    geometry: { bounds_mm: [10000, 600, 10000], parts: [{ kind: 'box', at: [0, 300, 0], size: [10000, 600, 10000], tint: 'grass' }], palette: { grass: '#7a9a4a' } }, ...(ground ? { ground } : {}) }));
  // its outline (field 11, mm, its own frame) laid at its pose: 48 m square at x 100..148, z 0..48
  const outline = [[-24000, -24000], [24000, -24000], [24000, 24000], [-24000, 24000]];
  const drawn = (bytes: Uint8Array, hash: string) => {
    const k = new CreatorKinds(), w = model();
    k.apply([{ id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot, slot: null },
      { id: 'kp', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot, slot: null, defines: `mars:prairie_grass@${hash}`, entry: bytes },
      { id: 'pp11.1', kind: `mars:prairie_grass@${hash}`, parent: 'root', pos: [124_000_000, 0, 24_000_000], rot, slot: null, outline }], []);
    const d = k.next({ seq: 1, model: w as never }, 1)!;
    for (const def of d.diff.defs as never[]) w.defs.set((def as { ref: string }).ref, def);
    for (const e of d.diff.upserts as Entity[]) w.insert(e);
    return w;
  };
  const open = flowers(model(), [100, 0, 148, 48]);
  const before = flowers(drawn(entry(), 'aa'), [100, 0, 148, 48]), after = flowers(drawn(entry({ cover: 'plants', palettes: ['meadow'] }), 'bb'), [100, 0, 148, 48]);
  assert.ok(before <= open && before > open * 0.9, `saying nothing, it is not cover: ${before} flowers, ${open} on open ground`);
  assert.ok(after > before * 2, `flowers: ${after} once its entry says it is a meadow, ${before} before`);
  // an entry the world would refuse says nothing here either
  assert.equal(flowers(drawn(entry({ cover: 'plants', palettes: ['Meadow'] }), 'cc'), [100, 0, 148, 48]), before);
});

// ---- nothing grows through a floor, a building or water
const Q30 = 2 ** 30, still = [Q30, 0, 0, 0] as [number, number, number, number];
const about = (deg: number) => [Math.round(Q30 * Math.cos(deg * Math.PI / 360)), 0, Math.round(Q30 * Math.sin(deg * Math.PI / 360)), 0] as [number, number, number, number];
/** What a creator placed, as the stream says it and the page takes it in. */
function put(w: WorldModel, k: CreatorKinds, nodes: unknown[]) {
  k.apply(nodes as never, []);
  const d = k.next({ seq: 1, model: w as never }, 1)!;
  for (const def of d.diff.defs as never[]) w.defs.set((def as { ref: string }).ref, def);
  for (const e of d.diff.upserts as Entity[]) w.insert(e);
}
const ROOT = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: still, slot: null };
type Plant = { kind: string; x: number; y: number; z: number; top: number };
/** Every plant in a rectangle `w` by `d` about (x, z), turned by `deg`. */
function plantsIn(m: WorldModel, x: number, z: number, w: number, d: number, deg = 0): Plant[] {
  const ix = coverIndex(m, blockCellsOf(m), BLOCK_CELL), r = Math.hypot(w, d) / 2, a = deg * Math.PI / 180, c = Math.cos(a), s = Math.sin(a), out: Plant[] = [];
  for (let cj = Math.floor((z - r) / COVER_CELL); cj <= (z + r) / COVER_CELL; cj++) for (let ci = Math.floor((x - r) / COVER_CELL); ci <= (x + r) / COVER_CELL; ci++) KINDS.forEach((kind, k) => {
    const rec = cellKind(ix, ci, cj, k, cellSites(ix, ci, cj));
    for (let o = 0; o < rec.length; o += REC) {
      const dx = rec[o] - x, dz = rec[o + 2] - z;
      if (Math.abs(dx * c - dz * s) < w / 2 && Math.abs(dx * s + dz * c) < d / 2) out.push({ kind, x: rec[o], y: rec[o + 1], z: rec[o + 2], top: rec[o + 5] * { tall: 1.14, tuft: 0.28, flower: 0.48 }[kind] });
    }
  });
  return out;
}

test('nothing grows on a floor of a building a creator places: every kind of building, at its own size, however it is turned', () => {
  type Building = { floors?: { level: number; polygon: [number, number][] }[] };
  const entries = readdirSync(kinds).flatMap((family) => readdirSync(join(kinds, family)).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(join(kinds, family, f), 'utf8')) as { kind: string; building?: Building })).filter((e) => e.building?.floors?.length);
  assert.ok(entries.length >= 10, `${entries.length} buildings`);
  for (const { kind, building } of entries) for (const deg of kind === 'eden:hall' ? [0, 30, 90] : [30]) {
    // the floors on the ground, as the world has them
    const floors = building!.floors!.filter((f) => f.level === 0).map((f) => f.polygon.map(([x, z]): [number, number] => [x / 1000, z / 1000]));
    const a = deg * Math.PI / 180, c = Math.cos(a), s = Math.sin(a);
    const onFloor = (p: Plant) => { const dx = p.x - 38, dz = p.z - 17; return floors.some((f) => inPoly(dx * c - dz * s, dx * s + dz * c, f)); };
    const w = model(), open = plantsIn(w, 38, 17, 40, 40).filter(onFloor).length;
    put(w, new CreatorKinds(), [ROOT, { id: 'pp11.1', kind, parent: 'root', pos: [38_000_000, 0, 17_000_000], rot: about(deg), slot: null }]);
    const on = plantsIn(w, 38, 17, 40, 40).filter(onFloor).length;
    assert.ok(open > 5, `${kind}: ${open} on open ground`);
    assert.equal(on, 0, `${kind} turned ${deg}: ${on} of ${open} plants on its floors`);
  }
});

test('a creator\'s own low deck covers the grass under it; under a high one what is shorter than it grows', () => {
  const deck = (under: number) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:boards', owner: 'thing',
    geometry: { bounds_mm: [3000, under + 100, 24000], parts: [{ kind: 'box', at: [0, under + 50, 0], size: [3000, 100, 24000], tint: 'wood' }], palette: { wood: '#a05a2c' } } }));
  const under = (mm: number) => {
    const w = model();
    put(w, new CreatorKinds(), [ROOT, { id: 'kp', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: still, slot: null, defines: 'mine:boards@aa', entry: deck(mm) },
      { id: 'pp11.1', kind: 'mine:boards@aa', parent: 'root', pos: [38_000_000, 0, 17_000_000], rot: about(30), slot: null }]);
    return plantsIn(w, 38, 17, 3, 24, 30);
  };
  const open = plantsIn(model(), 38, 17, 3, 24, 30).length;
  assert.equal(under(0).length, 0);
  assert.equal(under(100).length, 0, 'boards 10 cm up');
  const high = under(900);
  assert.ok(high.length > open * 0.8, `${high.length} of ${open} under boards 90 cm up`);
  assert.ok(high.every((p) => p.y + p.top <= 0.9), 'none of them through the boards');
});

// #11831: a building of a creator's own shapes has its floor as a plate cut to the plan; tufts grew through a shed's
test('a creator\'s own floor cut to an outline covers the grass under it, turned and moved as it is drawn, and no more than its outline', () => {
  const L = [[-3000, -2000], [3000, -2000], [3000, 0], [0, 0], [0, 2000], [-3000, 2000]];
  const floor = (yaw: number) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:shed', owner: 'thing',
    geometry: { bounds_mm: [6000, 100, 4000], parts: [{ kind: 'extrude', at: [0, 0, 0], polygon: L, h: 100, round: 0, yaw, tint: 'wood' }], palette: { wood: '#a05a2c' } } }));
  for (const [thing, plate] of [[0, 0], [30, 0], [30, 90]]) {
    const inL = (p: Plant) => { const a = (thing + plate) * Math.PI / 180, dx = p.x - 38, dz = p.z - 17; return inPoly(dx * Math.cos(a) - dz * Math.sin(a), dx * Math.sin(a) + dz * Math.cos(a), L.map(([x, z]): [number, number] => [x / 1000, z / 1000])); };
    const w = model(), all = plantsIn(w, 38, 17, 16, 16), open = all.filter(inL).length;
    put(w, new CreatorKinds(), [ROOT, { id: 'kp', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: still, slot: null, defines: 'mine:shed@aa', entry: floor(plate * 1000) },
      { id: 'pp11.1', kind: 'mine:shed@aa', parent: 'root', pos: [38_000_000, 0, 17_000_000], rot: about(thing), slot: null }]);
    const left = plantsIn(w, 38, 17, 16, 16);
    assert.ok(open > 5, `${open} on open ground`);
    assert.equal(left.filter(inL).length, 0, `turned ${thing}, plate ${plate}: through its floor`);
    // the corner cut out of it is ground, and as green as before
    const corner = (p: Plant) => { const a = (thing + plate) * Math.PI / 180, dx = p.x - 38, dz = p.z - 17, x = dx * Math.cos(a) - dz * Math.sin(a), z = dx * Math.sin(a) + dz * Math.cos(a); return x > 0 && x < 3 && z > 0 && z < 2; };
    assert.ok(all.filter(corner).length > 5 && left.filter(corner).length >= all.filter(corner).length * 0.8, `turned ${thing}, plate ${plate}: ${left.filter(corner).length} of ${all.filter(corner).length} beside it`);
  }
});

test('in the hole of a creator\'s flat ring the grass grows on, and none through the ring', () => {
  const round = (r: number) => Array.from({ length: 24 }, (_, i) => [Math.round(r * Math.cos(i * Math.PI / 12)), Math.round(r * Math.sin(i * Math.PI / 12))]);
  const ring = new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:ring', owner: 'thing',
    geometry: { bounds_mm: [8000, 80, 8000], parts: [{ kind: 'extrude', at: [0, 0, 0], polygon: round(4000), holes: [round(2500)], h: 80, round: 0, tint: 'wood' }], palette: { wood: '#a05a2c' } } }));
  const w = model(), far = (p: Plant) => Math.hypot(p.x - 38, p.z - 17), open = plantsIn(w, 38, 17, 8, 8).filter((p) => far(p) < 2.4).length;
  put(w, new CreatorKinds(), [ROOT, { id: 'kp', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: still, slot: null, defines: 'mine:ring@aa', entry: ring },
    { id: 'pp11.1', kind: 'mine:ring@aa', parent: 'root', pos: [38_000_000, 0, 17_000_000], rot: about(30), slot: null }]);
  const left = plantsIn(w, 38, 17, 8, 8);
  assert.ok(open > 5 && left.filter((p) => far(p) < 2.4).length >= open * 0.8, `${left.filter((p) => far(p) < 2.4).length} of ${open} within it`);
  assert.equal(left.filter((p) => far(p) > 2.55 && far(p) < 3.9).length, 0, 'through the ring');
});

test('no plant stands up through a pier or a bridge a creator lays along a line; they are back when it goes, and grow under a high one', () => {
  // 9 m wide along 24 m, as the world lays it (#11070): the thing, and its floor of planks 1.5 m deep
  const lay = (w: WorldModel, k: CreatorKinds, kind: string, up: number) => put(w, k, [ROOT,
    { id: 'ee.1', kind, parent: 'root', pos: [0, 0, 0], rot: still, slot: null, line: [[38_000, 5_000], [38_000, 29_000]] },
    { id: 'ee.2', kind: 'eden:floor', parent: 'ee.1', pos: [38_000_000, up * 1000, 5_000_000], rot: still, slot: null, fields: { 173: 1 },
      surfaces: Array.from({ length: 16 }, (_, i) => [0, [[4500, i * 1500], [-4500, i * 1500], [-4500, i * 1500 + 1500], [4500, i * 1500 + 1500]]]) }]);
  const on = (w: WorldModel) => plantsIn(w, 38, 17, 9, 24), open = on(model()).length;
  assert.ok(open > 50, `${open} on open ground`);
  for (const kind of ['eden:pier', 'eden:bridge']) {
    const w = model(), k = new CreatorKinds(); lay(w, k, kind, 150);
    assert.equal(on(w).length, 0, `${kind}: ${on(w).length} of ${open} through its boards`);
    assert.ok(plantsIn(w, 38, 17, 30, 24).length > 50, 'beside it they grow');
    k.apply([], ['ee.2', 'ee.1']); for (const id of k.next({ seq: 2, model: w as never }, 2)!.diff.removes as string[]) w.delete(id);
    assert.equal(on(w).length, open, `${kind} taken away`);
    const high = model(); lay(high, new CreatorKinds(), kind, 1100);
    const under = on(high); assert.ok(under.length > open * 0.6, `${under.length} of ${open} under one 1.1 m up`);
    assert.ok(under.every((p) => p.y + p.top <= 1.1), 'none of them through its boards');
  }
});

test('no tuft stands in the water at its edge, however the water lies across the page\'s squares', () => {
  const w = model(), river = { id: 'river', path: [[10, 5], [60, 27]], w: 3, level: 0.4 };
  const inRiver = (p: Plant) => { const [ax, az] = river.path[0], vx = 50, vz = 22, t = ((p.x - ax) * vx + (p.z - az) * vz) / (vx * vx + vz * vz); return t > 0.05 && t < 0.95 && Math.hypot(p.x - ax - vx * t, p.z - az - vz * t) < river.w - 0.05; };
  assert.ok(plantsIn(w, 35, 16, 50, 30).filter(inRiver).length > 20, 'dry ground there grows');
  w.ground().waters = [river] as never;
  const all = plantsIn(w, 35, 16, 50, 30);
  assert.ok(all.length > 100, 'its banks grow');
  assert.equal(all.filter(inRiver).length, 0);
});
