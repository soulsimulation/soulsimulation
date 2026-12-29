// #10478: the page's grids (the plants' blocked ground, the ground cover's areas, the camera's space map, the model's index)
// take a thing only as far as the world reaches and 500 m round it, and its own box 1 km across at most.
//   node --test apps/web/src/gen-mesh/grid-reach.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { EDGE_M, OWN_REACH } from '@souls/ground/cells';
import { WorldModel, type Entity } from '@souls/world-compiler';
import { BLOCK_CELL, blockCellsOf } from './ecology.mesh.ts';
import { blockTest, shapeBox } from './block-test.ts';
import { AREA_CELL, coverIndex } from './ground-cover-recipe.ts';
import { kindDef } from '../v2-engine/creator-kinds.ts';
import { SpaceWorkerState } from '../camera/space-map/space-map.worker.ts';
import type { MapNode } from '../camera/space-map/inputs.ts';

type Kind = { kind: string; looks?: { shape?: { shapes?: unknown[] } }; geometry?: { bounds_mm?: number[] } };
const defOf = (e: object) => kindDef(`${(e as Kind).kind}@1220abcdef012345`, new TextEncoder().encode(JSON.stringify(e)))!.def;
/** A world of `extent` m with one thing of a kind in it. */
function worldWith(e: object, extent = 1000, more: Partial<Entity> = {}) {
  const w = new WorldModel({ constants: { extent, ground: 'land' }, seed: 'grids' }), def = defOf(e);
  w.defs.set(def.ref, def);
  const thing = { id: 'e_large', def: def.ref, in: { parent: 'world' }, by: 'v2', born: 0, v: 1, p: [0, 0], r: 0, ...more } as unknown as Entity;
  w.insert(thing);
  return { w, thing, def };
}
const kindOf = (shapes: object[]) => ({ format: 'souls-entry/1', kind: 'test:large', owner: 'thing', geometry: { bounds_mm: [1000, 1000, 1000] }, looks: { shape: { shapes } } });
const KM = 1_000_000;

test('a drawn shape 100 km long is entered into the cells of 1 km at most, wherever it lies and whatever its scale', () => {
  for (const [what, shapes, more] of [
    ['a floor', [{ kind: 'box', at: [0, 50, 0], size: [100 * KM, 100, 100 * KM] }], {}],
    ['a solid', [{ kind: 'box', at: [0, 1000, 0], size: [100 * KM, 2000, 100 * KM] }], {}],
    ['a solid far off', [{ kind: 'box', at: [90 * KM, 1000, 0], size: [100 * KM, 2000, 100 * KM] }], {}],
    ['ten times its size', [{ kind: 'box', at: [0, 50, 0], size: [9 * KM, 100, 9 * KM] }], { s: 10 }],
  ] as [string, object[], Partial<Entity>][]) for (const extent of [1000, 16000]) {
    const { w } = worldWith(kindOf(shapes), extent, more), cells = blockCellsOf(w), most = (Math.ceil(Math.min(extent + 2 * EDGE_M, 2 * OWN_REACH) / BLOCK_CELL) + 3) ** 2;
    assert.ok(cells.size <= most, `${what}, a world of ${extent} m: ${cells.size} cells, at most ${most}`);
    if (what !== 'a solid far off') assert.equal(blockTest(cells, BLOCK_CELL, '')(3, 3), true, `${what}: nothing grows through it`);
  }
});
test('its solids are entered into the model\'s index the same way', () => {
  const { w, thing, def } = worldWith(kindOf([{ kind: 'box', at: [0, 1000, 0], size: [100 * KM, 2000, 100 * KM] }]), 16000);
  w.index(thing.id, w.footprint(thing, def));
  assert.ok(w.solidRegionCounts().size <= 64 * 64);
  assert.deepEqual([...w.near([{ c: [3, 3], half: [1, 1], yaw: 0, y0: 0, y1: 1 }])], [thing.id]);
  w.unindex(thing.id); assert.equal(w.solidRegionCounts().size, 0);
});
test('an outline that goes beyond the world covers the world\'s cells and those round it', () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'grids' }), far = 50_000;
  w.defs.set('lawn@1', { ...defOf(kindOf([{ kind: 'box', at: [0, 0, 0], size: [1000, 1000, 1000] }])), ref: 'lawn@1', name: 'lawn', form: 'area', make: { kind: 'gen', gen: 'lawn/1' } } as never);
  w.insert({ id: 'e_lawn', def: 'lawn@1', in: { parent: 'world' }, by: 'v2', born: 0, v: 1, shape: { area: [[-far, -far], [far, -far], [far, far], [-far, far]] } } as unknown as Entity);
  const { areas } = coverIndex(w, blockCellsOf(w), BLOCK_CELL);
  assert.ok(areas.size > 3600 && areas.size <= (Math.ceil((1000 + 2 * EDGE_M) / AREA_CELL) + 3) ** 2, `${areas.size} cells`);
});

const Q = 2 ** 30;
const node = (id: string, kind: string, extra: Partial<MapNode>): MapNode => ({ id, kind, parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], ...extra });
const ground = (half: number) => node('g', 'eden:ground', { farBox: [-half, -half, half, half] });
const large = (half: number) => node('t', 'test:large', { solids: [[0, 0, half, half, 0, 0, 3000, 1, 0]] });
const lake = (half: number) => node('l', 'test:lake', { waterLevel: 0, outline: [[-half, -half], [half, -half], [half, half], [-half, half]] });
const receive = (st: SpaceWorkerState, ...nodes: MapNode[]) => st.receive({ t: 'part', p: { nodes, removed: [] } })!;
test('the camera\'s map has a large thing\'s tiles, and a lake\'s within the world and 500 m round it, also when it grows or the ground comes after it', () => {
  const st = new SpaceWorkerState();
  assert.equal(receive(st, large(50 * KM)).tiles.length, 32 * 32, 'no ground yet: 1 km across');
  receive(st, ground(128)); assert.equal(st.builder.allTiles().size, 32 * 32);
  receive(st, large(1000)); assert.equal(st.builder.allTiles().size, 4);
  receive(st, large(50 * KM)); assert.equal(st.builder.allTiles().size, 32 * 32);
  receive(st, large(1000), lake(50 * KM)); assert.equal(st.builder.allTiles().size, 40 * 40, 'the lake: 128 m and 500 m each way');
  receive(st, ground(256)); assert.equal(st.builder.allTiles().size, 48 * 48, 'the world has grown');
});

test('every kind we ship has the cells it had: none reaches as far as the cut', () => {
  const dir = fileURLToPath(new URL('../../../../content/kinds', import.meta.url));
  let drawn = 0;
  for (const family of readdirSync(dir)) for (const f of readdirSync(join(dir, family))) {
    if (!f.endsWith('.json')) continue;
    const e = JSON.parse(readFileSync(join(dir, family, f), 'utf8')) as Kind; if (!e.looks?.shape?.shapes?.length) continue;
    const cells = blockCellsOf(worldWith(e).w); drawn++;
    for (const l of cells.values()) for (const s of l) { const b = shapeBox(s); assert.ok(Math.max(b[2] - b[0], b[3] - b[1]) / 2 < OWN_REACH, `${e.kind}: ${b}`); }
    assert.deepEqual(cells, blockCellsOf(worldWith(e, 16_000).w), e.kind);
  }
  assert.ok(drawn > 50, `${drawn} kinds`);
});
