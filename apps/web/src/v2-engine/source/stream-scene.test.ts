// W2 (0.135): the old page's first picture from the stream's nodes alone (stream-scene.ts).
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { Terrain, TILE_N } from '@souls/ground';
import { WorldModel } from '@souls/world-compiler';
import { entryLooks, laterScene, libraryDef, placedDef, SceneFromStream, solidsDef, streamSnapshot } from './stream-scene.ts';
import { streamed } from '../ground-versions.ts';
import { groundTime, tileHeights } from '../ground-time.ts';
import { fixTerrain, fixedTerrain } from './scene-offer.ts';
import type { NodeRec } from './source.ts';
import { WorldState } from '../world-state.ts';
import { CreatorKinds, entityId, kindDef } from '../creator-kinds.ts';

const Q = 2 ** 30;
const at = (id: string, kind: string, parent: string | null, pos: [number, number, number], extra: Partial<NodeRec> = {}): NodeRec =>
  ({ id, kind, parent, slot: null, pos, rot: [Q, 0, 0, 0], at: null, ...extra });
/** One terrain tile (0, 0): every height `mm`, as import-eden writes it (little-endian i32 mm, TILE_N² of them). */
const tile = (mm: number): [number, number, Uint8Array, Uint8Array] => {
  const b = new Uint8Array(TILE_N * TILE_N * 4), v = new DataView(b.buffer);
  for (let i = 0; i < TILE_N * TILE_N; i++) v.setInt32(i * 4, mm, true);
  return [0, 0, b, new Uint8Array(64 * 64)];
};
const turned = (yaw: number): [number, number, number, number] => [Math.round(Math.cos(yaw / 2) * Q), 0, Math.round(Math.sin(yaw / 2) * Q), 0];

/** A hamlet as import-eden writes it: the world, its open ground, a pond, a hall with its floor, room and a bench in the
 *  room, a door, a kind the library does not have (drawn from its solids), a room's window and a derived place. */
const WORLD: NodeRec[] = [
  at('w', 'souls:place@1', null, [0, 0, 0], { sky: { 60: 86_400, 89: 'souls:dusk' } }),
  at('g', 'eden:ground@1', 'w', [0, 0, 0], { origin: 'ground', tileSize: 64_000, tiles: [tile(1500)] }),
  at('pond', 'eden:pond@1', 'g', [0, 0, 0], { origin: 'e_pond1', def: 'core-pond@1', outline: [[10_000, 10_000], [20_000, 10_000], [20_000, 20_000]], waterLevel: -200 }),
  at('hall', 'eden:hall@1', 'g', [30_000_000, 0, 5_000_000], { origin: 'e_hall1', def: 'core-hall@4', rot: turned(Math.PI / 2) }),
  at('floor', 'eden:floor@1', 'hall', [0, 0, 0], { origin: 'e_hall1/floor-0', surfaces: [[100, [[-4780, -3780], [4780, -3780], [4780, 3780], [-4780, 3780]]]] }),
  at('room', 'eden:room@1', 'floor', [0, 100_000, 0], { origin: 'e_hall1/hall' }),
  at('win', 'eden:window@1', 'room', [0, 0, -3_890_000], { origin: 'e_hall1/window-1' }),
  at('bench', 'eden:bench@1', 'room', [2_000_000, 0, 0], { origin: 'e_bench1', def: 'core-bench@1' }),
  at('door', 'eden:door@1', 'g', [1_000_000, 0, 2_000_000], { origin: 'e_door1', def: 'core-door@2', fields: { 6: 1 } }),
  at('odd', 'eden:lab_thing@1220abcd', 'g', [5_000_000, 0, 5_000_000], { origin: 'e_odd1', def: 'lab-thing@1', solids: [[0, 0, 500, 250, 0, 0, 2000, 0, 0]] }),
  at('water', 'eden:place@1', 'g', [0, 0, 0], { origin: 'e_pond1.water', outline: [[10_000, 10_000], [20_000, 10_000], [20_000, 20_000]], waterLevel: -200 }),
  at('shore', 'eden:place@1', 'g', [0, 0, 0], { origin: 'e_pond1.shore', outline: [[0, 0], [1, 0], [1, 1]] }),
  at('soul', 'souls:humanoid@1', 'g', [0, 0, 0], { soul: 's_1' }),
];

test('a hamlet from its stream: things at their world pose by their library defs, the pond a water, a building sized by its floor', () => {
  const s = streamSnapshot(WORLD, 'hamlet');
  const byId = new Map(s.entities.map((e) => [e.id, e]));
  assert.deepEqual([...byId.keys()].sort(), ['e_bench1', 'e_door1', 'e_hall1', 'e_odd1', 'e_pond1'], 'floors, rooms, windows, places and bodies are not things');
  assert.equal(byId.get('e_hall1')!.def, 'core-hall@4');
  assert.deepEqual(byId.get('e_hall1')!.params, { w: 10, d: 8, floors: 1 }, 'the size of the hall from its floor, inside walls 0.22 m thick');
  assert.ok(Math.abs((byId.get('e_hall1')!.r as number) - Math.PI / 2) < 1e-6);
  // the bench is in the hall's room: drawn at the world root, where the frames put it (the hall turned a quarter)
  const bench = byId.get('e_bench1')!;
  assert.deepEqual(bench.in, { parent: 'world' });
  assert.deepEqual((bench.p as number[]).map((v) => Math.round(v * 1000) / 1000), [30, 0.1, 3]);
  assert.deepEqual(byId.get('e_pond1')!.shape, { area: [[10, 10], [20, 10], [20, 20]] });
  assert.deepEqual(s.ground.waters, [{ id: 'e_pond1', area: [[10, 10], [20, 10], [20, 20]], level: -0.2 }]);
  // the library has no `lab-thing`: its solids, as boxes, and the hatch names it
  assert.match(byId.get('e_odd1')!.def, /^v2-eden-lab-thing-/);
  assert.ok(s.plain.some((p) => p.startsWith('eden:lab_thing: its solids')));
  assert.deepEqual(s.state, { sky: { palette: 'dusk' }, time: { clock: 'real' } });
  assert.equal((s.heights as Map<string, Float32Array>).get('0,0')![0], 1.5);
  // the snapshot is one the old page's model reads
  const m = WorldModel.fromSnapshot({ constants: s.constants, state: s.state, seed: s.seed, seq: 0, editSeq: 0, defs: s.defs, entities: s.entities, ground: s.ground } as never);
  assert.equal(m.entities.size, 5);
});

test('#10179: a thing the world itself moves is not among the things that stand: the page draws it where it goes', () => {
  const s = streamSnapshot(WORLD.map((n) => (n.id === 'bench' ? { ...n, roam: { walk: new Uint8Array(1) } } : n)), 'hamlet');
  assert.deepEqual(s.entities.map((e) => e.id).sort(), ['e_door1', 'e_hall1', 'e_odd1', 'e_pond1']);
});

test('W3: a thing\'s recorded params (field 19) are drawn as the import carried them', () => {
  const params = { w: 12, d: 9, floors: 2, material: 'brick', roof: 'flat' };
  const s = streamSnapshot(WORLD.map((n) => (n.id === 'hall' ? { ...n, params } : n)), 'hamlet');
  assert.deepEqual(s.entities.find((e) => e.id === 'e_hall1')!.params, params, 'not the floor-derived size');
  assert.ok(!s.plain.some((p) => p.startsWith('params')), 'a world whose import carries params names no params hatch');
  assert.ok(streamSnapshot(WORLD, 'hamlet').plain.some((p) => p.startsWith('params')), 'one imported before W3 does');
});

test('the terrain draws the stream\'s heights, flat at the base off its tiles', () => {
  const t = new Terrain({ schema: 'ground/1', base: 0, extent: [-64, -64, 64, 64], landforms: [], waters: [] });
  fixTerrain(t, tileHeights(WORLD[1]));
  assert.ok(fixedTerrain(t));
  assert.equal(t.sample(10, 10), 1.5);
  assert.equal(t.peek(10, 10), 1.5);
  assert.equal(t.sample(-10, -10), 0);
  assert.equal(tileHeights({ ...WORLD[1], tileSize: 32_000 }).size, 0, 'tiles of another size are not the page\'s');
});

test('a kind draws by its imported ref, else by the newest library def of its name', () => {
  assert.equal(libraryDef('eden:bench@1', 'core-bench@1')?.ref, 'core-bench@1');
  assert.match(libraryDef('eden:lamp_post@99')?.ref ?? '', /^core-lamp-post@\d+$/);
  assert.equal(libraryDef('eden:no_such_kind@1'), undefined);
  assert.equal(solidsDef('eden:x@12', []), null);
});

test('the scene is offered once the stream has shown the open ground', () => {
  const scene = new SceneFromStream('hamlet');
  scene.receive({ t: 'snapshot', s: { nodes: [WORLD[0]], removed: [] } });
  assert.equal((globalThis as { __soulsStreamScene?: unknown }).__soulsStreamScene, undefined);
  scene.receive({ t: 'part', p: { nodes: WORLD.slice(1), removed: [] } });
  assert.equal((globalThis as { __soulsStreamScene?: { entities: number } }).__soulsStreamScene?.entities, 5);
  // a creator shapes the ground while the page is open: the layer is given it, with the tiles that changed; two before it took one: any may have
  groundTime.named = null; const again = (mm: number) => scene.receive({ t: 'part', p: { nodes: [{ ...WORLD[1], tiles: [tile(mm)], tilesChanged: ['0,0'] }], removed: [] } });
  assert.equal(groundTime.now!.get('0,0')![0], 1.5); again(7500); assert.deepEqual([tileHeights(groundTime.named!).get('0,0')![0], groundTime.named!.tilesChanged], [7.5, ['0,0']]);
  again(8500); assert.deepEqual([tileHeights(groundTime.named!).get('0,0')![0], groundTime.named!.tilesChanged], [8.5, undefined]); groundTime.named = null;
  // the connection is renewed: a ground that waited is older than the new copy, and equal tiles stay the ones that are drawn
  again(9500); const was = groundTime.now!; new SceneFromStream('w').receive({ t: 'snapshot', s: { nodes: WORLD, removed: [] } });
  assert.equal(tileHeights(groundTime.named!).get('0,0')![0], 1.5, 'the new copy, not the 9.5 m that waited'); assert.equal(streamed(groundTime.named!), false); assert.equal(groundTime.now, was, 'nothing is made again'); groundTime.named = null;
  // K1: flat ground with no terrain tiles (N2's test world) is the open ground too
  delete (globalThis as { __soulsStreamScene?: unknown }).__soulsStreamScene;
  const flat = new SceneFromStream('flat');
  flat.receive({ t: 'snapshot', s: { nodes: [WORLD[0], { ...WORLD[1], tiles: undefined, tileSize: undefined }], removed: [] } });
  assert.deepEqual((globalThis as { __soulsStreamScene?: { tiles: number } }).__soulsStreamScene?.tiles, 0);
});

test('a placed kind with no library def draws its entry\'s bounds; one with a library def is left to the library', () => {
  const looks = entryLooks({ 'eden:planter': [1200, 600, 500], 'eden:lamp_post': [400, 4330, 400] });
  const planter = JSON.parse(new TextDecoder().decode(looks.get('eden:planter')));
  assert.deepEqual(planter, { format: 'souls-entry/1', kind: 'eden:planter', geometry: { bounds_mm: [1200, 600, 500] } });
  assert.equal(looks.get('eden:lamp_post'), undefined, 'the library draws a lamp post');
});

test('#11612: a thing put down live whose library def is only a set of other things is drawn by its entry\'s shape', () => {
  const kind = 'eden:cafe_terrace', now = `${kind}@1220ab`, entry = readFileSync(new URL('../../../../../content/kinds/scenery/cafe_terrace.json', import.meta.url));
  assert.equal(libraryDef(kind)?.make.kind, 'parts');
  assert.equal(placedDef(kind), undefined);
  assert.equal(placedDef('eden:lamp_post')?.name, 'core-lamp-post', 'a def that draws goes on drawing');
  assert.equal(placedDef('eden:meadow', { outline: [[0, 0], [1, 0], [1, 1]] })?.name, 'core-meadow', 'and an area laid along an outline is the ground\'s, as before');
  const looks = entryLooks({ [kind]: [4800, 2490, 2300] }); looks.set(kind, new Uint8Array(entry)); assert.ok(looks.get(kind));
  const at = (id: string, kind: string, more = {}) => ({ id, kind, parent: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], slot: null, ...more }), kinds = new CreatorKinds();
  kinds.apply([at('root', 'souls:world'), at('entry', 'souls:kind', { defines: now, entry: looks.get(kind) }), at('aa.5', now, { parent: 'root' })] as never, []);
  const d = kinds.next({ seq: 1, model: new WorldModel({ constants: { extent: 100, ground: 'land' }, seed: 't' }) as never }, 1)!.diff as { upserts: { def: string }[]; defs: { ref: string; make: { args: { shapes: unknown[] } } }[] };
  assert.equal(d.upserts[0].def, d.defs[0].ref); assert.equal(d.defs[0].make.args.shapes.length, JSON.parse(entry.toString()).looks.shape.shapes.length);
});

test('a def the world defines itself is drawn by the body the open ground keeps (field 102), not its solids; a punt is the takes\'', () => {
  // hello-hamlet's reading room: `lab-closeable-hall@1`, defined by the template, a building/1 with a roof
  const template = JSON.parse(readFileSync(new URL('../../../../../worlds/templates/hello-hamlet.json', import.meta.url), 'utf8')) as { batches: { ops: { op: string; def?: object }[] }[] };
  const define = template.batches.flatMap((b) => b.ops).find((o) => o.op === 'define')!.def!;
  const body = JSON.stringify({ ...define, ref: 'lab-closeable-hall@1', hash: 'ab'.repeat(32), by: 'god', born: 3 });
  const ground = (bodies: [string, string][]) => ({ ...WORLD[1], defBodies: bodies });
  const hall = (id: string, origin: string, x: number) =>
    at(id, 'eden:lab_closeable_hall@1220c7b7', 'g', [x, 0, 0], { origin, def: 'lab-closeable-hall@1', solids: [[0, 0, 4000, 3000, 0, 0, 4000, 0, 0]], params: { w: 8, d: 6, floors: 1, front: 's' } });
  const punt = at('punt', 'core:rowing_punt@1220ab', 'g', [-19_569_000, 0, 36_157_000], { origin: 'e_punt0', def: 'core-rowing-punt@1', course: new Uint8Array([1]) });
  const s = streamSnapshot([WORLD[0], ground([['lab-closeable-hall@1', body]]), hall('h1', 'e_read1', -18_000_000), hall('h2', 'e_read2', 18_000_000), punt], 'hamlet');
  const byId = new Map(s.entities.map((e) => [e.id, e]));
  assert.equal(byId.get('e_read1')!.def, 'lab-closeable-hall@1');
  assert.equal(byId.get('e_read2')!.def, 'lab-closeable-hall@1');
  // the first reading room removed (Op::Remove: its node gone from the stream): the second keeps its def and roof
  const after = streamSnapshot([WORLD[0], ground([['lab-closeable-hall@1', body]]), hall('h2', 'e_read2', 18_000_000)], 'hamlet');
  assert.deepEqual(after.entities.map((e) => [e.id, e.def]), [['e_read2', 'lab-closeable-hall@1']]);
  assert.deepEqual(after.plain, []);
  const def = s.defs.find((d) => d.ref === 'lab-closeable-hall@1')!;
  assert.deepEqual(def.make, { kind: 'gen', gen: 'building/1', args: { style: 'hall' } });
  assert.equal((def.params.roof as { default?: unknown }).default, 'hip', 'its roof, as the old page draws it');
  assert.deepEqual(byId.get('e_read1')!.params, { w: 8, d: 6, floors: 1, front: 's' });
  assert.ok(!byId.has('e_punt0') && !s.plain.some((p) => /rowing_punt|its solids/.test(p)), `${s.plain}`);
  // the old page's model takes it and bakes the hall, its roof above its one 4 m storey
  const m = WorldModel.fromSnapshot({ constants: s.constants, state: s.state, seed: s.seed, seq: 0, editSeq: 0, defs: s.defs, entities: s.entities, ground: s.ground } as never);
  assert.equal(m.entities.size, 2);
  const box = m.bake(def, byId.get('e_read1')!.params ?? {}, 0).box;
  assert.ok(box[1] > 4.5, `${box}`);
  // a body that is not a def is left out, and the thing falls back to its solids
  assert.match(streamSnapshot([WORLD[0], ground([['lab-closeable-hall@1', '{"schema":"def/1"}']]), hall('h1', 'e_read1', 0)], 'hamlet').entities[0].def, /^v2-eden-lab-closeable-hall-/);
});

test('the ground is drawn of the palette the open ground keeps (field 103): a Mars camp is desert, not the default grass', () => {
  const withPalette = (p: string) => [WORLD[0], { ...WORLD[1], groundPalette: p }];
  assert.deepEqual(streamSnapshot(withPalette('souls:desert'), 'mars-camp').state.ground, { palette: 'desert' });
  assert.deepEqual(streamSnapshot(withPalette('souls:playa'), 'mars-two').state.ground, { palette: 'playa' });
  assert.equal(streamSnapshot(WORLD, 'hamlet').state.ground, undefined, 'none kept: the page\'s default');
  assert.equal(streamSnapshot(withPalette('souls:lava'), 'odd').state.ground, undefined, 'a palette the page does not draw: its default');
});

test('a scatter\'s species named by def (a Mars camp\'s rock-field) come with the snapshot, so they are not drawn as oaks', () => {
  const params = { palette: [{ def: 'core/grass-tuft@1', weight: 3 }, { def: 'core/cactus@1', weight: 0.6 }, { kind: 'rock', weight: 2 }], density: 0.008 };
  const field = at('rf', 'eden:rock_field@1', 'g', [0, 0, 0], { origin: 'e_rocks1', def: 'core-rock-field@1', params,
    outline: [[-20_000, -20_000], [20_000, -20_000], [20_000, 20_000], [-20_000, 20_000]] });
  const s = streamSnapshot([WORLD[0], WORLD[1], field], 'mars-camp');
  assert.deepEqual(s.entities[0].params, params);
  const refs = s.defs.map((d) => d.ref);
  for (const r of ['core-rock-field@1', 'core-grass-tuft@1', 'core-cactus@1']) assert.ok(refs.includes(r), `${r} in ${refs}`);
});

// #10185: what is in a hand when the page opens was left out of the first picture and never drawn again, not even once it was set down.
test('what is in a hand in the first picture, or on something in a hand, is known, drawn nowhere, and drawn where it is set down', () => {
  const tray = (parent: string, pos: [number, number, number], slot: number | null = null) => at('tray', 'eden:tray@1', parent, pos, { origin: 'e_tray1', def: 'core-tray@1', slot, solids: [[0, 0, 200, 150, 0, 0, 40]] });
  const cup = at('cup', 'eden:cup@1', 'tray', [100_000, 40_000, 0], { origin: 'e_cup1', def: 'core-cup@2', scale: 1_200_000 });
  const nodes = [...WORLD.map((n) => (n.id === 'soul' ? { ...n, slots: [[5, 0, 1000, 300]] } : n)), tray('soul', [0, 0, 0], 5), cup] as NodeRec[];
  const s = streamSnapshot(nodes, 'hamlet'), without = streamSnapshot(WORLD, 'hamlet');
  assert.deepEqual(s.entities, without.entities, 'the picture has neither');
  assert.deepEqual(s.held.map((e) => [e.id, e.p, e.s]), [['e_tray1', undefined, undefined], ['e_cup1', undefined, 1.2]]);
  assert.ok(s.held.every((e) => s.defs.some((d) => d.ref === e.def)), 'and what they are drawn by');
  assert.deepEqual(without.held, []);
  const model = WorldModel.fromSnapshot({ constants: s.constants, state: s.state, seed: s.seed, seq: 0, editSeq: 0, defs: s.defs, entities: s.entities, ground: s.ground } as never);
  const world = new WorldState(), layer = { seq: 0, fromStream: true, model } as never;
  world.receive({ t: 'snapshot', s: { nodes, removed: [] } } as never);
  world.knows(s.held);
  const held = () => (world.diff(layer, 0)?.diff.upserts ?? []).map((e) => (e as { id: string }).id).filter((id) => /tray|cup/.test(id));
  assert.deepEqual(held(), [], 'nothing of them while the tray is in the hand');
  // the stream names the tray alone: the cup on it has no new record
  world.receive({ t: 'part', p: { nodes: [tray('g', [4_000_000, 0, 3_000_000])], removed: [], from: 0, to: 500_000 } } as never);
  const put = (world.diff(layer, 0)!.diff.upserts as { id: string; p: number[]; s?: number }[]).filter((e) => /tray|cup/.test(e.id));
  assert.deepEqual(put.map((e) => [e.id, e.p.map((v) => Math.round(v * 1000) / 1000), e.s]).sort(), [['e_cup1', [4.1, 0.04, 3], 1.2], ['e_tray1', [4, 0, 3], undefined]]);
});

/** A page that has opened on these nodes: the layer's records, and one look after another (WorldEntityLayer.applyEdge). */
function opened(nodes: readonly NodeRec[]) {
  const s = streamSnapshot(nodes, 'hamlet'), model = WorldModel.fromSnapshot({ constants: s.constants, state: s.state, seed: s.seed, seq: 0, editSeq: 0, defs: s.defs, entities: s.entities, ground: s.ground } as never);
  const world = new WorldState(), layer = { seq: 0, fromStream: true, model };
  SceneFromStream.of('hamlet', world); // as the page has it (use-v2-souls.ts)
  const part = (nodes: unknown[], removed: string[] = []) => world.receive({ t: 'part', p: { nodes, removed, from: 0, to: 500_000 } } as never);
  const step = () => {
    const d = world.next(layer as never, 0);
    if (d) { // as the layer takes it (WorldEntityLayer.applyEdge)
      for (const def of d.diff.defs as { ref: string }[]) model.defs.set(def.ref, def as never);
      for (const e of d.diff.upserts as { id: string }[]) { if (model.entities.has(e.id)) model.delete(e.id); model.insert(e as never); }
      layer.seq = d.seq;
    }
    return (d?.diff.upserts ?? []).map((e) => (e as { id: string }).id).sort();
  };
  world.receive({ t: 'snapshot', s: { nodes, removed: [] } } as never);
  while (step().length); // whatever the first scene has to say of its own things
  return { world, layer, model, part, step };
}

// A creator lays a street on new land, or takes back the removal of a tree that was gone when the page opened: things of the
// world's own, which the first picture had not. They were drawn by nothing until the page was opened again.
test('things of the world\'s own that come after the first picture are drawn as the first scene would have them, once', () => {
  const { world, layer, model, part, step } = opened(WORLD);
  const street = [
    at('kerb', 'eden:frame@1', 'g', [100_000_000, 0, 0]), at('seat', 'eden:bench@1', 'kerb', [2_000_000, 0, 0], { origin: 'e_town0001', def: 'core-bench@1' }),
    at('book', 'eden:book@1', 'soul', [0, 0, 0], { origin: 'e_town0002', def: 'core-book@1', slot: 5 }),
    at('thing', 'eden:nothing_draws_it@1', 'g', [0, 0, 0], { origin: 'e_town0003' }),
  ] as NodeRec[];
  part([...street, { ...WORLD.find((n) => n.id === 'soul')!, slots: [[5, 0, 1000, 300]] }]);
  assert.deepEqual(step(), ['e_town0001'], 'the bench, not the book in a hand, nor what nothing draws');
  const bench = model.entities.get('e_town0001')!, whole = streamSnapshot([...WORLD, ...street], 'hamlet').entities.find((e) => e.id === 'e_town0001')!;
  assert.deepEqual([bench.p, bench.r, bench.def, bench.in], [whole.p, whole.r, whole.def, whole.in], 'as a page opened now has it');
  assert.ok(model.resolvedDef(bench.def), 'with what it is drawn by');
  assert.deepEqual([step(), step()], [[], []], 'once');
  part([at('book', 'eden:book@1', 'g', [3_000_000, 0, 1_000_000], { origin: 'e_town0002', def: 'core-book@1' })]);
  assert.deepEqual(step(), ['e_town0002'], 'the book once it is set down');
  part([], ['seat']);
  world.next(layer as never, 0);
  assert.deepEqual((world as unknown as { later: Set<string> }).later.size, 0);
});

// A town that is added changes what the world's far land is made from: the open page went on drawing the old one over the town.
test('a thing of the world\'s own that is made from something else since is drawn anew, where it is and as it is', () => {
  const far = (params: unknown) => at('far', 'eden:far_land@1', 'g', [0, 0, 0], { origin: 'e_farland1', def: 'core-far-land@1', params } as never), lamp = (params: unknown, x: number) => at('lamp', 'eden:lamp_post@1', 'g', [x, 0, 0], { origin: 'e_lamp0001', def: 'core-lamp-post@1', params, fields: { 28: true } } as never);
  const { model, part, step } = opened([...WORLD, far({ radius: 2300 }), lamp({ h: 3 }, 0)]);
  part([lamp({ h: 3 }, 5_000_000)]); step(); while (step().length); const stood = { ...model.entities.get('e_lamp0001')! };
  part([far({ radius: 2300 })]); assert.deepEqual(step(), [], 'the same record again: nothing');
  part([far({ radius: 4000 }), lamp({ h: 4 }, 5_000_000)]);
  assert.deepEqual(step(), ['e_farland1', 'e_lamp0001']); assert.deepEqual(model.entities.get('e_farland1')!.params, { radius: 4000 });
  assert.deepEqual(model.entities.get('e_lamp0001'), { ...stood, params: { h: 4 } }, 'nothing else of it changes');
  assert.deepEqual([step(), step()], [[], []], 'once');
});

test('the bounds a world says it has once a creator has added land are its land\'s, on the page that is open and on one opened then; undone, it is as large as its tiles', () => {
  const row = (tx: number) => { const [, , h, c] = tile(1500); return [tx, 0, h, c] as [number, number, Uint8Array, Uint8Array]; };
  // ±128 m, taken as made of 100 m a side; one tile more to the east, and the place that says the bounds
  const ground = (n: number) => at('g', 'eden:ground@1', 'w', [0, 0, 0], { origin: 'ground', tileSize: 64_000, tiles: [-2, -1, 0, 1, 2].slice(0, n).flatMap((x) => [-2, -1, 0, 1].map((z) => { const t = row(x); t[1] = z; return t; })) });
  const place = at('ext', 'eden:place@1', 'g', [0, 0, 0], { bounds: true, outline: [[-128_000, -128_000], [192_000, -128_000], [192_000, 128_000], [-128_000, 128_000]] });
  assert.deepEqual(streamSnapshot([WORLD[0], ground(4)], 'w').ground.extent, [-100, -100, 100, 100]);
  assert.deepEqual(streamSnapshot([WORLD[0], ground(5), place], 'w').ground.extent, [-128, -128, 192, 128]);
  Object.assign(groundTime, { sheets: undefined, box: null, bounds: null, now: null, named: null });
  try {
    const s = new SceneFromStream('w', () => {}); s.receive({ t: 'snapshot', s: { nodes: [WORLD[0], ground(4)], removed: [] } }); assert.equal(groundTime.bounds, null);
    s.receive({ t: 'part', p: { nodes: [ground(5), place], removed: [] } }); assert.deepEqual(groundTime.bounds, [-128, -128, 192, 128]);
    s.receive({ t: 'part', p: { nodes: [ground(4)], removed: ['ext'] } }); assert.equal(groundTime.bounds, null);
    s.receive({ t: 'part', p: { nodes: [ground(5), place], removed: [] } }); s.receive({ t: 'snapshot', s: { nodes: [WORLD[0], ground(4)], removed: [] } }); assert.equal(groundTime.bounds, null, 'undone while the page was not connected');
  } finally { Object.assign(groundTime, { bounds: null, now: null, named: null }); }
});

test('a thing of a creator\'s own kind with a size of its own is drawn from that kind\'s definition, at its size', () => {
  const bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v)), sha = 'ab'.repeat(32);
  const bath = 'mine:birdbath@1220aaaabbbbcccc', lantern = 'mine:lantern@1220ddddeeeeffff', solids = [[0, 0, 500, 500, 0, 0, 1200, 0, 0]];
  const kit = bytes({ format: 'souls-entry/1', kind: 'mine:birdbath', geometry: { bounds_mm: [1000, 1200, 1000], parts: [{ kind: 'cyl', at: [0, 400, 0], r: 180, h: 800, tint: 'stone' }], palette: { stone: '#aa3322' } } });
  const model = bytes({ format: 'souls-entry/1', kind: 'mine:lantern', geometry: { bounds_mm: [300, 500, 300] }, looks: { model: `upload:${sha}` } });
  assert.ok(libraryDef(lantern), 'the library has a lantern too: the case this is about');
  const big = { scale: 1_500_000 }, sized = [at('b1', bath, 'g', [40_000_000, 0, 0], { origin: 'e_00000b01', solids, ...big }), at('b2', bath, 'g', [42_000_000, 0, 0], { origin: 'e_00000b02', ...big }),
    at('l1', lantern, 'g', [44_000_000, 0, 0], { origin: 'e_00000c01', solids, ...big }), at('lib', 'eden:bench@1', 'g', [46_000_000, 0, 0], { origin: 'e_00000d01', ...big })];
  const kinds = [at('k1', 'souls:kind', null, [0, 0, 0], { defines: bath, entry: kit }), at('k2', 'souls:kind', null, [0, 0, 0], { defines: lantern, entry: model })], plain = at('b3', bath, 'g', [48_000_000, 0, 0], { solids });
  const nodes = [...WORLD, ...kinds, ...sized, plain], own = kindDef(bath, kit)!.def, lamp = kindDef(lantern, model)!.def;
  const right = (s: { entities: readonly { id: string; def?: string; s?: number }[]; defs: readonly { ref: string }[] }, how: string) => {
    const of = (id: string) => { const e = s.entities.find((x) => x.id === id); return e && [e.def, e.s]; };
    assert.deepEqual(['e_00000b01', 'e_00000b02', 'e_00000c01', 'e_00000d01'].map(of), [[own.ref, 1.5], [own.ref, 1.5], [lamp.ref, 1.5], [libraryDef('eden:bench@1')!.ref, 1.5]], how);
    assert.deepEqual(s.defs.find((d) => d.ref === own.ref), own, `${how}: its own shapes`);
  };
  const first = streamSnapshot(nodes, 'hamlet'); right(first, 'a page opened afterwards');
  right(laterScene(new Set(sized.map((n) => n.id)), new Map(nodes.map((n) => [n.id, n]))), 'a page open while it is placed');
  // the one of the kind's own size beside them, drawn by CreatorKinds, goes by the same def: what the layer holds is it
  const held = new Map<string, unknown>(first.defs.map((d) => [d.ref, d])), layer = { seq: 1, model: { entities: new Map<string, { id: string; def?: string }>(first.entities.map((e) => [e.id, e as { id: string; def?: string }])), defs: held, resolvedDef: (r: string) => held.get(r) } };
  const k = new CreatorKinds(); k.apply(nodes, []);
  const d = k.next(layer as never, 2)!.diff as unknown as { upserts: { id: string; def?: string }[]; defs: { ref: string }[] };
  assert.deepEqual(d.upserts.map((e) => [e.id, e.def]), [[entityId('b3'), own.ref]], 'and nothing of the first picture is drawn anew');
  // solids stand in under a name of their own: the definition, when it comes, is not taken for held
  assert.notEqual(solidsDef(bath, solids)!.ref, own.ref);
});

test('#8120: a page that draws the published snapshot has only what is in a hand made from the stream: no second scene, the same ground', () => {
  const whole = streamSnapshot(WORLD, 'x'), held = streamSnapshot(WORLD, 'x', undefined, undefined, null, true);
  assert.equal(whole.entities.length, 5); assert.deepEqual([held.entities.length, held.defs.length], [0, 0]);
  assert.deepEqual([held.held, held.ground, held.state, held.heights.size], [whole.held, whole.ground, whole.state, whole.heights.size]);
});
