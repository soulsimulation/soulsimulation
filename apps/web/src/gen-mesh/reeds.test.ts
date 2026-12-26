// #11096: a reed of a placed river does not stand up through a board, a bridge or a building; it is there again when that goes.
//   node --test apps/web/src/gen-mesh/reeds.test.ts
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import type * as THREE from 'three';
import { prepareFor, queryOf } from '@souls/generators';
import { CORE_KIT, WorldModel, applyBatch, type DefInput, type Entity } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { CreatorKinds } from '../v2-engine/creator-kinds.ts';
import { inPoly } from './block-test.ts';
import { MaterialLib } from './materials.ts';
import { meshFor, type MeshCtx } from './registry.ts';
import './water.mesh.ts';

const lib = new MaterialLib(), still = [2 ** 30, 0, 0, 0], ROOT = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: still, slot: null };
function world(banks: string) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'reeds' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  const shape = { path: [[-40, 0], [40, 0]] as [number, number][] }, p = prepareFor('river/1', queryOf(w), shape, { width: 6, banks } as never);
  assert.equal(applyBatch(w, { ops: [{ op: 'place', def: 'core/river@1', name: 'river', shape: p?.path ? { ...shape, path: p.path } : shape, params: { width: 6, banks, ...(p?.params ?? {}) } as never }] }, 'god', 1).result.accepted, true);
  return w;
}
function river(w: WorldModel, preview = false): THREE.Object3D {
  const e = w.get('river')!, def = w.resolvedDef(e.def)!, own = Object.fromEntries(Object.entries(def.params).map(([k, f]) => [k, (f as { default?: unknown }).default]).filter(([, v]) => v !== undefined));
  return meshFor(def)!.build({ def, entity: e, params: { ...own, ...e.params }, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: lib, tint: (_k: unknown, f: string) => f, preview } as unknown as MeshCtx)!;
}
/** What a creator placed or took away, as the stream says it and the page takes it in. */
const kinds = (w: WorldModel) => { const k = new CreatorKinds(); return (nodes: unknown[], gone: string[] = []) => {
  k.apply(nodes as never, gone); const d = k.next({ seq: 1, model: w as never }, 1)!;
  for (const def of d.diff.defs as never[]) w.defs.set((def as { ref: string }).ref, def);
  for (const id of d.diff.removes as string[]) w.delete(id);
  for (const e of d.diff.upserts as Entity[]) w.insert(e);
}; };
/** The page draws its next pictures, for two seconds. */
let clock = 1e6;
function drawn(o: THREE.Object3D) { mock.method(performance, 'now', () => clock); const m = o.getObjectByName('river-reeds') as THREE.Mesh; for (let i = 0; i < 120; i++) { clock += 17; m.onBeforeRender(...([] as unknown as Parameters<THREE.Mesh['onBeforeRender']>)); } mock.restoreAll(); }
/** The corners of the reeds that are drawn: those of a reed left out all lie in one point. */
function corners(o: THREE.Object3D) { const a = (o.getObjectByName('river-reeds') as THREE.Mesh).geometry.getAttribute('position').array, out: [number, number, number][] = []; for (let i = 0; i < a.length; i += 9) if (a[i] !== a[i + 3] || a[i + 1] !== a[i + 4] || a[i + 2] !== a[i + 5]) for (let k = 0; k < 9; k += 3) out.push([a[i + k], a[i + k + 1], a[i + k + 2]]); return out; }
const board = (under: number) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:boards', owner: 'thing',
  geometry: { bounds_mm: [20000, under + 100, 12000], parts: [{ kind: 'box', at: [0, under + 50, 0], size: [20000, 100, 12000], tint: 'wood' }], palette: { wood: '#a05a2c' } } }));
const laid = (mm: number) => [ROOT, { id: 'kp', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: still, slot: null, defines: 'mine:boards@aa', entry: board(mm) },
  { id: 'pp11.1', kind: 'mine:boards@aa', parent: 'root', pos: [5_000_000, 0, 0], rot: still, slot: null }];
const over = ([x, , z]: number[]) => Math.abs(x - 5) < 10 && Math.abs(z) < 6;

for (const [banks, mm] of [['reeds', 100], ['reeds', 900], ['grass', 100]] as const) test(`${banks}: no reed stands through a board ${mm / 10} cm up, put down on an open page; they are back when it goes`, () => {
  const w = world(banks), o = river(w), put = kinds(w), before = corners(o), pokes = (c: number[][]) => c.filter((p) => over(p) && p[1] > mm / 1000).length;
  assert.ok(pokes(before) > 0, 'without the board some are taller than it lies');
  drawn(o); assert.deepEqual(corners(o), before, 'nothing across it: as built');
  put(laid(mm)); drawn(o);
  assert.equal(pokes(corners(o)), 0);
  const side = before.filter((p) => Math.abs(p[0] - 5) > 12); assert.deepEqual(corners(o).filter((p) => Math.abs(p[0] - 5) > 12), side, 'the others stand');
  put([], ['pp11.1']); drawn(o); assert.deepEqual(corners(o), before);
});
test('reeds shorter than a board lies high grow under it', () => { const w = world('grass'), o = river(w), before = corners(o); kinds(w)(laid(1500)); drawn(o); assert.deepEqual(corners(o), before); });
test('a page opened afterwards draws the same; a preview draws them all and looks at nothing', () => {
  const w = world('reeds'); kinds(w)(laid(900)); const o = river(w), p = river(w, true), all = corners(o).length;
  drawn(o); assert.ok(corners(o).length < all); drawn(p); assert.equal(corners(p).length, all);
});
test('the library\'s bridge, pier, deck and hall over a bank: no reed through their boards or on their floor', () => {
  const across = { path: [[5, -7], [5, 7]] };
  for (const [def, at] of [['core/bridge@2', { shape: across, params: { deck: 0.4, arch: 0.1 } }], ['core/footbridge@1', { shape: across, params: { width: 4, deck: 0.4, arch: 0.1 } }], ['core/pier@1', { shape: { path: [[5, -8], [5, 0]] } }], ['core/deck@1', { shape: { area: [[0, -6], [9, -6], [9, 6], [0, 6]] } }], ['core/hall@5', { p: [5, 0] }]] as const) {
    const w = world('reeds'), o = river(w), before = corners(o), d = w.resolvedDef(def)!, shape = 'shape' in at ? at.shape : undefined, params = 'params' in at ? at.params : {}, ready = shape && prepareFor((d.make as { gen: string }).gen, queryOf(w), shape as never, params as never);
    assert.equal(applyBatch(w, { ops: [{ op: 'place', def, name: 'over', ...(shape ? { shape: ready?.path ? { path: ready.path } : shape } : at), params: { ...params, ...(ready?.params ?? {}) } as never }] } as never, 'god', 1).result.accepted, true, def);
    const e = w.get('over')!, floors = shape ? w.bake(d, e.params ?? {}, e.seed ?? 0, e.shape).surfaces! : [{ y: 0.05, polygon: [[-1, -5.5], [11, -5.5], [11, 5.5], [-1, 5.5]] as [number, number][] }];
    const through = (c: number[][]) => c.filter((p) => floors.some((f) => p[1] > f.y && inPoly(p[0], p[2], f.polygon as [number, number][]))).length;
    assert.ok(through(before) > 0, `${def}: built without looking, some do`);
    drawn(o); const left = corners(o);
    assert.equal(through(left), 0, def); assert.ok(left.length > before.length * 0.7, `${def}: the others stand`);
  }
});
