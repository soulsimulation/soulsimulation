// 0.133 V1: a creator's kind that exists only in the new format becomes the old page's def and entity, drawn by the
// entity layer like any other (creator-kinds.ts).
import { isBoat } from '../gen-mesh/motion.ts';
import { setPreviewed } from './previewed.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldModel } from '@souls/world-compiler';
import { CreatorKinds, entityId, kindDef, lookState } from './creator-kinds.ts';
import { WorldState, type LayerLike } from './world-state.ts';
import { CarriedParts } from './take-parts.ts';

const Q = 2 ** 30;
const bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
/** A birdbath as `souls-god define-kit` writes it: kit parts in mm (one by `from`/`to`), a palette. */
const KIT = { format: 'souls-entry/1', kind: 'atelier:birdbath', owner: 'thing', geometry: { bounds_mm: [600, 900, 600],
  parts: [{ kind: 'cyl', at: [0, 400, 0], r: 80, h: 800, tint: 'stone' }, { kind: 'cyl', from: [0, 800, 0], to: [0, 900, 0], r: 300, tint: 'water' }],
  palette: { stone: '#9a9488', water: '#5b8fb0' } }, motion: { how: 'fixed' }, text: { card: 'A stone birdbath.' } };
/** A lantern whose look is an uploaded model (K3, #3725): the allowed upload's hash. */
const SHA = 'ab'.repeat(32), MODEL = { format: 'souls-entry/1', kind: 'atelier:lantern', owner: 'thing', geometry: { bounds_mm: [300, 500, 300] }, looks: { model: `upload:1220${SHA}` } };
const node = (id: string, kind: string, pos: [number, number, number], extra = {}) => ({ id, kind, parent: 'root', pos, rot: [Q, 0, 0, 0] as [number, number, number, number], slot: null, ...extra });
const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], slot: null };

test('a kind record is the old page\'s def: kit parts in metres and radians, or a mesh by its upload\'s sha', () => {
  const kit = kindDef('atelier:birdbath@1a2b3c4d5e6f7a8b', bytes(KIT))!;
  assert.equal(kit.def.ref, 'v2-atelier-birdbath-3c4d5e6f7a8b@1');
  assert.deepEqual(kit.def.size.box, [0.6, 0.9, 0.6]);
  assert.equal(kit.def.make.kind, 'gen');
  const shapes = (kit.def.make as unknown as { args: { shapes: Record<string, unknown>[] } }).args.shapes;
  assert.deepEqual(shapes[0], { kind: 'cyl', at: [0, 0.4, 0], r: 0.08, h: 0.8, tint: 'stone' });
  assert.deepEqual(shapes[1].at, [0, 0.85, 0], 'a from/to part stands at their middle');
  assert.equal(shapes[1].h, 0.1);
  assert.deepEqual(kit.def.palette, { stone: '#9a9488', water: '#5b8fb0' });
  const mesh = kindDef('atelier:lantern@99', bytes(MODEL))!;
  assert.deepEqual(mesh.def.make, { kind: 'mesh', asset: SHA, collide: 'box' });
  assert.equal(mesh.model, `1220${SHA}`);
  assert.equal(kindDef('atelier:x@1', bytes({ format: 'other' })), null);
  assert.equal(kindDef('atelier:x@1', new TextEncoder().encode('{bad')), null);
  // the old world model takes the def and builds the thing's shape from it, as from any kit def
  const m = new WorldModel({ constants: { ground: 'land' }, seed: 'v1-creator-kinds' });
  m.defs.set(kit.def.ref, kit.def);
  const baked = m.bake(m.resolvedDef(kit.def.ref)!, {}, 0);
  assert.ok(baked.colliders.length > 0, 'its kit parts are solid, as a kit def\'s are');
});

test('#11074: a kind whose look says boat is a boat of the page, by its shape, its parts or an uploaded model; its box alone is not', () => {
  const def = (e: object) => kindDef('atelier:hull@1a2b3c4d5e6f7a8b', bytes({ format: 'souls-entry/1', kind: 'atelier:hull', geometry: { bounds_mm: [1000, 500, 3000] }, ...e }))!.def;
  const shapes = [{ kind: 'box', at: [0, 250, 0], size: [1000, 500, 3000], color: '#995b32' }], tagged = (tags: string[], more = {}) => ({ looks: { ...more, shape: { tags, shapes } } });
  const drawn = { shape: tagged(['boat', 'water']), parts: { ...KIT, looks: { shape: { tags: ['boat'] } } }, model: { ...MODEL, looks: { ...MODEL.looks, shape: { tags: ['transport', 'boat'] } } } };
  for (const [name, e] of Object.entries(drawn)) assert.ok(isBoat(def(e)), name);
  assert.deepEqual([drawn.shape, drawn.parts, drawn.model].map((e) => def(e).tags), [['boat', 'water'], ['boat'], ['boat']]);
  for (const e of [tagged([]), tagged(['water']), KIT, MODEL, { looks: { shape: { tags: ['boat'] } } }]) { const d = def(e); assert.ok(!isBoat(d) && d.anchor === 'base', JSON.stringify(e).slice(0, 90)); }
});

test('things of a defined kind become entities at their world pose, once; a removed thing is removed', () => {
  const models: [string, string][] = [];
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`, (sha, url) => models.push([sha, url]));
  const layer = { seq: 7, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  assert.equal(k.next(layer, 1), null, 'nothing defined yet');
  k.apply([root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: bytes(KIT) }), node('kl', 'souls:kind', [0, 0, 0], { defines: 'atelier:lantern@bb', entry: bytes(MODEL) }),
    node('aa11.3', 'atelier:birdbath@aa', [2_000_000, 0, -1_000_000]), node('aa11.4', 'atelier:lantern@bb', [3_000_000, 0, 0])], []);
  assert.deepEqual(models, [[SHA, `/v2/uploads/1220${SHA}`]], 'the model is fetched where the world serves uploads');
  const d = k.next(layer, 2, 9)!;
  assert.equal(d.seq, 10, 'after the diff already made this turn');
  assert.equal(d.diff.defs.length, 2);
  const up = d.diff.upserts as { id: string; def: string; p: number[]; in: { parent: string } }[];
  assert.deepEqual(up.map((e) => [e.id, e.p, e.in.parent]), [[entityId('aa11.3'), [2, 0, -1], 'world'], [entityId('aa11.4'), [3, 0, 0], 'world']]);
  assert.match(up[0].id, /^e_[a-z0-9]{4,12}$/);
  for (const e of up) layer.model.entities.set(e.id, e);
  for (const d2 of d.diff.defs as { ref: string }[]) layer.model.defs.set(d2.ref, d2);
  assert.equal(k.next(layer, 3), null, 'drawn already: nothing sent again');
  layer.model.defs.clear();
  assert.equal(k.next(layer, 3)!.diff.defs.length, 2, 'a layer that lost the defs (a resync) is sent them again');
  for (const d2 of d.diff.defs as { ref: string }[]) layer.model.defs.set(d2.ref, d2);
  k.apply([], ['aa11.3']);
  const gone = k.next(layer, 4)!;
  assert.deepEqual(gone.diff.removes, [entityId('aa11.3')]);
  assert.deepEqual(gone.diff.defs, []);
});

test('#11801: a thing that is shown as another kind of this world (field 179) is drawn as that one, as itself again without it, and as itself while the page has no such kind', () => {
  const k = new CreatorKinds(), layer = { seq: 7, model: { entities: new Map<string, { id: string; def: string }>(), defs: new Map<string, unknown>() } };
  const wide = { ...KIT, geometry: { ...KIT.geometry, bounds_mm: [900, 900, 600] } }, at: [number, number, number] = [2_000_000, 0, 0];
  const drawn = (at: number) => {
    const d = k.next(layer, at);
    for (const f of (d?.diff.defs ?? []) as { ref: string }[]) layer.model.defs.set(f.ref, f);
    for (const e of (d?.diff.upserts ?? []) as { id: string; def: string }[]) layer.model.entities.set(e.id, e);
    assert.equal(layer.model.entities.size, 1, 'one thing, the same all along');
    return (layer.model.defs.get(layer.model.entities.get(entityId('aa11.3'))!.def) as { size: { box: number[] } }).size.box[0];
  };
  k.apply([root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: bytes(KIT) }), node('aa11.3', 'atelier:birdbath@aa', at)], []);
  assert.equal(drawn(1), 0.6);
  k.apply([node('aa11.3', 'atelier:birdbath@aa', at, { fields: { 179: 'atelier:birdbath_wide' } })], []);
  assert.equal(drawn(2), 0.6, 'the page has not heard of it yet');
  k.apply([node('kw', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath_wide@bb', entry: bytes(wide) })], []);
  assert.equal(drawn(3), 0.9);
  k.apply([node('aa11.3', 'atelier:birdbath@aa', at)], []);
  assert.equal(drawn(4), 0.6, 'and back');
});

test('#11801: a house of the library is drawn by its own numbers, anew when they change, and by its def when it says none', () => {
  const k = new CreatorKinds(), entities = new Map<string, { id: string; def: string }>(), layer = { seq: 7, model: { entities, defs: new Map<string, unknown>() } }, id = 'aa11.6';
  const wide = { openings: [{ of: [-2.665, -2.89], floor: 0, width: 1.7 }] }, shut = { openings: [{ of: [-2.665, -2.89], floor: 0, shut: true }] };
  const drawn = (params?: object) => {
    k.apply([root, node(id, 'eden:cottage@1220ab', [0, 0, 0], params ? { params } : {})], []);
    const diff = k.next(layer, 1)?.diff, e = (diff?.upserts as { id: string; def: string; params?: object }[] | undefined)?.find((x) => x.id === entityId(id));
    if (e) entities.set(e.id, e);
    for (const d of (diff?.defs ?? []) as { ref: string; hash: string }[]) for (const key of [d.ref, d.hash]) layer.model.defs.set(key, d); // as the layer keeps them
    return e;
  };
  assert.match(drawn()!.def, /cottage/); assert.equal(entities.get(entityId(id))!.hasOwnProperty('params'), false);
  assert.deepEqual(drawn(wide)?.params, wide); assert.equal(drawn(wide), undefined, 'nothing new, nothing sent');
  assert.deepEqual(drawn(shut)?.params, shut); assert.equal(drawn({})?.params, undefined, 'as its def has it, after an undo');
});

test('#11801: a window a creator puts into a wall is an opening its house shows, never a block of its own; one that states no sill is a thing', () => {
  const k = new CreatorKinds(), layer = { seq: 7, model: { entities: new Map<string, { id: string; def: string }>(), defs: new Map<string, unknown>() } };
  const pane = { ...KIT, kind: 'atelier:pane' }, at: [number, number, number] = [0, 0, 0];
  k.apply([root, node('entry:p', 'souls:kind', [0, 0, 0], { defines: 'atelier:pane@aa', entry: bytes(pane) }),
    node('aa11.4', 'atelier:pane@aa', at, { fields: { 8: 1600, 9: 1330, 10: 900 } }), node('aa11.5', 'atelier:pane@aa', at)], []);
  assert.deepEqual((k.next(layer, 1)!.diff.upserts as { id: string }[]).map((e) => e.id), [entityId('aa11.5')]);
});

test('a thing its creator has just placed is drawn before its part (source/early-rows.ts); the part that holds it moves nothing, and one from before the edit does not put it back', () => {
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`), parts = new CarriedParts(k), layer = { seq: 7, model: { entities: new Map<string, { id: string; p?: number[] }>(), defs: new Map<string, unknown>() } };
  const page = k.watch(parts.watch(new EventTarget() as unknown as Worker)), says = (data: unknown) => page.dispatchEvent(Object.assign(new Event('message'), { data }));
  const next = () => { const d = k.next(layer, 2); for (const e of (d?.diff.upserts ?? []) as { id: string }[]) layer.model.entities.set(e.id, e); for (const e of (d?.diff.defs ?? []) as { ref: string }[]) layer.model.defs.set(e.ref, e); for (const id of d?.diff.removes ?? []) layer.model.entities.delete(id); if (d) layer.seq = d.seq; return d; };
  const at = (id: string) => layer.model.entities.get(entityId(id))?.p?.[0], bath = (id: string, x: number) => node(id, 'atelier:birdbath@aa', [x * 1e6, 0, 0]);
  says({ t: 'snapshot', s: { nodes: [root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: bytes(KIT) }), bath('aa11.3', 1)], removed: [] } });
  next(); assert.equal(at('aa11.3'), 1);
  says({ t: 'early', e: { nodes: [bath('aa11.3', 4), bath('aa11.4', 6)], removed: [] } });
  next(); assert.deepEqual([at('aa11.3'), at('aa11.4')], [4, 6]);
  says({ t: 'part', p: { number: 0, from: 0, to: 500_000, nodes: [bath('aa11.3', 2)], removed: [], samples: [], early: { nodes: [bath('aa11.3', 4)], removed: [] } } });
  assert.equal(next()?.diff.upserts.length ?? 0, 0, 'a part from before the edit');
  says({ t: 'part', p: { number: 1, from: 500_000, to: 1_000_000, nodes: [bath('aa11.3', 4), bath('aa11.4', 6)], removed: [], samples: [] } });
  assert.equal(next()?.diff.upserts.length ?? 0, 0, 'the part that holds it');
  // the next one is confirmed at another place: it goes there without a jump
  says({ t: 'early', e: { nodes: [bath('aa11.3', 5)], removed: [] } }); assert.equal(next()!.glides, undefined, 'the edit itself: at once');
  says({ t: 'part', p: { number: 2, from: 1_000_000, to: 1_500_000, nodes: [bath('aa11.3', 5.3)], removed: [], samples: [], early: { nodes: [], removed: [], settled: ['aa11.3', 'aa11.4'] } } });
  assert.deepEqual(next()!.glides, [entityId('aa11.3')]); assert.equal(at('aa11.3'), 5.3);
  says({ t: 'early', e: { nodes: [], removed: ['aa11.4'] } });
  next(); assert.equal(at('aa11.4'), undefined);
});

test('#8653: a thing made in a place of a thing the layer already draws says so; one on the ground, or made with its holder, does not', () => {
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`), layer = { seq: 7, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const made = (id: string, extra = {}) => node(id, 'atelier:birdbath@aa', [0, 0, 0], extra), shelf = { slots: [[1, 0, 900, 0, 0, 1]] };
  const next = () => { const d = k.next(layer, 2)! as unknown as { seq: number; inPlace?: string[]; diff: { upserts: { id: string }[] } }; for (const e of d.diff.upserts) layer.model.entities.set(e.id, e); layer.seq = d.seq; return d; };
  k.apply([root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: bytes(KIT) }), made('aa11.3', shelf), made('aa11.4', { parent: 'aa11.3', slot: 1 })], []);
  assert.equal(next().inPlace, undefined, 'the holder came in the same diff: both drop in together');
  k.apply([made('aa11.5', { parent: 'aa11.3', slot: 1 }), made('aa11.6')], []);
  assert.deepEqual(next().inPlace, [entityId('aa11.5')], 'in its place at once; the one on the ground drops in');
  setPreviewed([4, 0, 1]);
  k.apply([node('aa11.7', 'atelier:birdbath@aa', [4e6, 0, 1e6]), node('aa11.8', 'atelier:birdbath@aa', [6e6, 0, 1e6])], []);
  assert.deepEqual(next().inPlace, [entityId('aa11.7')], 'where Build showed its box: at once; another drops in');
  setPreviewed(null);
});

test('what the world carries is named as gliding to its next place; a thing\'s first record, and one a creator moves, is not', () => {
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`), layer = { seq: 7, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const next = () => { const d = k.next(layer, 2)! as unknown as { seq: number; glides?: string[]; diff: { upserts: { id: string }[] } }; for (const e of d.diff.upserts) layer.model.entities.set(e.id, e); layer.seq = d.seq; return d.glides; };
  const crew = (x: number) => node('cc.1', 'mars:crew@aa', [x, 0, 0], { slots: [[1, 0, 900, 0, 0, 1]] }), bath = (pos: [number, number, number], extra = {}) => node('aa11.3', 'atelier:birdbath@aa', pos, extra);
  k.apply([root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: bytes(KIT) }), bath([0, 0, 0])], []);
  k.borne = new Set(['cc.1']);
  assert.equal(next(), undefined);
  k.apply([crew(0), bath([0, 0, 0], { parent: 'cc.1', slot: 1 })], []); next();
  k.apply([crew(1_000_000)], []); assert.deepEqual(next(), [entityId('aa11.3')], 'on the crew');
  k.apply([bath([5_000_000, 0, 0])], []); assert.equal(next(), undefined, 'off it');
});

test('V2: a creator\'s thing of a kind the world has is drawn with that kind\'s old def; one of the world\'s own it removes goes', () => {
  const k = new CreatorKinds();
  const bench = { id: 'e_bench1', def: 'core/bench@1', in: { parent: 'world' }, p: [1, 0, 1] };
  const layer = { seq: 3, model: { entities: new Map<string, { id: string }>([['e_bench1', bench]]), defs: new Map<string, unknown>() } };
  // the world's own bench (its node's origin is its old entity), and a creator's new one beside it
  k.apply([root, node('aa11.5', 'eden:bench@1220aa', [1_000_000, 0, 1_000_000], { origin: 'e_bench1' }), node('cc22.7', 'eden:bench', [4_000_000, 0, 2_000_000])], []);
  const d = k.next(layer, 1)!;
  assert.deepEqual(d.diff.defs, [], 'the world has the def already');
  assert.deepEqual(d.diff.upserts, [{ id: entityId('cc22.7'), def: 'core/bench@1', in: { parent: 'world' }, by: 'v2', p: [4, 0, 2], r: 0 }]);
  for (const e of d.diff.upserts as { id: string }[]) layer.model.entities.set(e.id, e);
  // moved by the creator: sent again at its new place
  k.apply([node('cc22.7', 'eden:bench', [5_000_000, 0, 2_000_000])], []);
  assert.deepEqual((k.next(layer, 2)!.diff.upserts as { p: number[] }[]).map((e) => e.p), [[5, 0, 2]]);
  // the world's own bench removed by the creator: it leaves the layer, and the creator's goes when removed too
  k.apply([], ['aa11.5', 'cc22.7']);
  const gone = k.next(layer, 3)!;
  assert.deepEqual(gone.diff.removes.sort(), [entityId('cc22.7'), 'e_bench1'].sort());
  layer.model.entities.delete('e_bench1'); layer.model.entities.delete(entityId('cc22.7'));
  assert.equal(k.next(layer, 4), null, 'nothing more once the layer dropped them');
});

test('#7496: a creator\'s thing in a raised slot of the world\'s own thing is drawn at the slot point the world publishes, height and turn included', () => {
  const k = new CreatorKinds();
  const bench = { id: 'e_bench1', def: 'core/bench@1', in: { parent: 'world' }, p: [1, 0, 1] };
  const layer = { seq: 3, model: { entities: new Map<string, { id: string }>([['e_bench1', bench]]), defs: new Map<string, unknown>() } };
  // a washing line of the world's own, turned a quarter, its slot 1.5 m up and 0.2 m along it (field 13, mm); a
  // creator hangs a thing on it (a kind the world has, so the page has its def)
  const turn = [Math.round(Math.cos(Math.PI / 4) * Q), 0, Math.round(Math.sin(Math.PI / 4) * Q), 0] as [number, number, number, number];
  const line = node('ll.1', 'eden:laundry_line@1220aa', [33_500_000, 0, 20_600_000], { origin: 'e_line1', rot: turn, slots: [[1, 200, 1500, 0, 0, 2]] });
  k.apply([root, node('aa11.5', 'eden:bench@1220aa', [1_000_000, 0, 1_000_000], { origin: 'e_bench1' }), line,
    node('hh.9', 'eden:bench', [0, 0, 0], { parent: 'll.1', slot: 1 })], []);
  const [hung] = k.next(layer, 1)!.diff.upserts as { p: number[] }[];
  // the line's +x is the world's -z once it is turned a quarter
  assert.ok([33.5, 1.5, 20.4].every((v, i) => Math.abs(hung.p[i] - v) < 1e-6), `at the slot point, 1.5 m up: ${hung.p}`);
  // a world that publishes no point for the slot: the page does not guess one (no offset per kind); the world's fix
  const bare = new CreatorKinds();
  bare.apply([root, node('aa11.5', 'eden:bench@1220aa', [1_000_000, 0, 1_000_000], { origin: 'e_bench1' }), { ...line, slots: undefined },
    node('hh.9', 'eden:bench', [0, 0, 0], { parent: 'll.1', slot: 1 })], []);
  assert.deepEqual((bare.next(layer, 1)!.diff.upserts as { p: number[] }[])[0].p, [33.5, 0, 20.6]);
});

test('W2: a creator\'s thing of a kind nothing in the world shows is drawn by its library def, sent with the diff', () => {
  const k = new CreatorKinds();
  const layer = { seq: 5, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  // a lamp post placed while the world runs (no origin: not of the captured scene), and the world's node (no thing)
  k.apply([root, node('dd33.9', 'eden:lamp_post@1220dd', [2_000_000, 0, 3_000_000])], []);
  const d = k.next(layer, 1)!;
  assert.equal(d.diff.upserts.length, 1, 'the lamp post, not the world node');
  const lamp = d.diff.upserts[0] as { id: string; def: string; p: number[] };
  assert.equal(lamp.id, entityId('dd33.9'));
  assert.match(lamp.def, /^core-lamp-post@\d+$/);
  assert.deepEqual(lamp.p, [2, 0, 3]);
  assert.deepEqual((d.diff.defs as { ref: string }[]).map((x) => x.ref), [lamp.def], 'the layer is sent the def it does not hold');
});

test('W2: a content kind\'s own shape draws only what no old or library def draws', () => {
  const k = new CreatorKinds();
  const stump = { id: 'e_stump1', def: 'mars-stump@2', in: { parent: 'world' }, p: [0, 0, 0] };
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>([['e_stump1', stump]]), defs: new Map<string, unknown>() } };
  const shape = (kind: string) => ({ id: `entry:${kind}`, kind: 'souls:kind', parent: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], slot: null,
    defines: kind, entry: bytes({ format: 'souls-entry/1', kind: kind.split('@')[0], geometry: { bounds_mm: [400, 300, 400] } }) });
  k.apply([root, shape('mars:stump@1220ee'), shape('mars:crate_x@1220ff'),
    node('aa.1', 'mars:stump@1220ee', [0, 0, 0], { origin: 'e_stump1' }), node('bb.2', 'mars:stump@1220ee', [1_000_000, 0, 0]), node('cc.3', 'mars:crate_x@1220ff', [2_000_000, 0, 0])], []);
  const ups = k.next(layer, 1)!.diff.upserts as { id: string; def: string }[];
  assert.equal(ups.find((u) => u.id === entityId('bb.2'))?.def, 'mars-stump@2', 'the world\'s own stumps\' def, not the entry\'s box');
  assert.match(ups.find((u) => u.id === entityId('cc.3'))?.def ?? '', /^v2-mars-crate-x-/, 'a kind nothing else draws: its entry\'s box');
});

test('#7242: a thing of a kind the page has no entry for is drawn as the box its solids give; its shape replaces it', () => {
  const k = new CreatorKinds();
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  // the walk box worldd gives a placed thing (`[cx, cz, hx, hz, yaw, y0, y1]` mm): a tray 360 x 340 x 360
  const solids = [[0, 0, 180, 180, 0, 0, 340]];
  k.apply([root, node('t.1', 'eden:tray_set@1220ab', [1_000_000, 0, 0], { solids }), node('m.2', 'eden:chalk_mark@1220cd', [2_000_000, 0, 0]),
    node('f.3', 'eden:floor@1220ef', [0, 0, 0], { solids: [[0, 0, 4000, 3000, 0, 0, 200]] })], []);
  const first = k.next(layer, 1)!;
  const ups = first.diff.upserts as { id: string; def: string }[];
  assert.deepEqual(ups.map((u) => u.id), [entityId('t.1')], 'the thing with solids only: not a flat one, not a frame');
  assert.match(ups[0].def, /^v2-eden-tray-set-.*-box@1$/, 'its bounds as one box');
  const box = (first.diff.defs as { ref: string; size?: { box?: number[] } }[]).find((d) => d.ref === ups[0].def)!;
  assert.deepEqual(box.size?.box, [0.36, 0.34, 0.36], 'the size its solids give, in metres');
  for (const e of ups) layer.model.entities.set(e.id, e as never);
  layer.model.defs.set(ups[0].def, box);
  // the page's looks file arrives later (take-parts.ts addLooks): the thing is drawn again from its own shape
  const look = { format: 'souls-entry/1', kind: 'eden:tray_set', geometry: { bounds_mm: [360, 340, 360] },
    looks: { shape: { shapes: [{ kind: 'cyl', at: [0, 8, 0], r: 170, h: 16, segments: 24, tint: 'tray' }], palette: { tray: '#b8bcc0' } } } };
  k.apply([node('entry:eden:tray_set@1220ab', 'souls:kind', [0, 0, 0], { defines: 'eden:tray_set@1220ab', entry: bytes(look) })], []);
  const then = (k.next(layer, 2)!.diff.upserts as { def: string }[])[0];
  assert.doesNotMatch(then.def, /-box@/, 'drawn from its shape once the page has it');
});

test('a part moved by a field the kind keeps to some is drawn as built', async () => {
  const { readFileSync } = await import('node:fs');
  const hand = JSON.parse(readFileSync(new URL('../../../../content/kinds/games/card_hand.json', import.meta.url), 'utf8'));
  assert.equal(hand.looks.table.length, 1, 'the entry moves its cards by their count');
  const table = (e: unknown) => (kindDef('eden:card_hand@1220abcdef012345', bytes(e))!.def.make as unknown as { args: { shapes: unknown[]; looks_table?: unknown[] } }).args;
  assert.deepEqual(table(hand).looks_table, [], 'no row reads the count');
  assert.equal(table(hand).shapes.length, 5, 'the fan of five cards');
  const open = structuredClone(hand); open.state.cards.audience = { rule: 'everyone' };
  assert.equal(table(open).looks_table?.length, 1, 'a field for everyone moves its part as before');
});

test('a content kind with its own shape (looks.shape) draws as it, in its state; one arriving later replaces its box', async () => {
  const { readFileSync } = await import('node:fs');
  const zoe = JSON.parse(readFileSync(new URL('../../../../content/kinds/optical_toys/zoetrope.json', import.meta.url), 'utf8'));
  const d = kindDef('eden:zoetrope@1220abcdef012345', bytes(zoe))!;
  const args = (d.def.make as unknown as { args: { shapes: Record<string, unknown>[]; looks_table?: unknown[] } }).args;
  assert.equal(args.shapes.length, zoe.looks.shape.shapes.length, 'every shape of the entry, not one box');
  assert.deepEqual(args.shapes[0], { kind: 'box', at: [0, 0.45, 0], size: [0.1, 0.9, 0.1], tint: 'wood' }, 'in metres, its palette key kept');
  assert.equal(args.shapes[4].yaw, Math.PI / 6, 'millidegrees as radians');
  assert.equal(args.shapes.at(-1)!.role, 'lid', 'a role the looks table moves is kept');
  assert.equal(args.looks_table?.length, 2, 'the looks table rides in the make');
  assert.equal(d.def.palette?.wood, '#79563c');
  assert.deepEqual(Object.keys(d.def.state ?? {}).sort(), ['released', 'strip']);
  assert.doesNotMatch(d.def.ref, /-box@/);
  // its state from its node's fields (by the entry's numbers), as the picture reads it
  const k = new CreatorKinds();
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const plainEntry = bytes({ format: 'souls-entry/1', kind: 'eden:zoetrope', geometry: { bounds_mm: [500, 1400, 400] } });
  k.apply([root, node('entry:eden:zoetrope@1220ab', 'souls:kind', [0, 0, 0], { defines: 'eden:zoetrope@1220ab', entry: plainEntry }),
    node('z.1', 'eden:zoetrope@1220ab', [1_000_000, 0, 0], { fields: { 28: 2, 29: 1 } })], []);
  const first = k.next(layer, 1)!.diff.upserts as { def: string; state?: unknown }[];
  assert.match(first[0].def, /-box@1$/, 'its bounds as one box until its look is here');
  for (const e of first) layer.model.entities.set(entityId('z.1'), e as never);
  k.apply([node('entry:eden:zoetrope@1220ab', 'souls:kind', [0, 0, 0], { defines: 'eden:zoetrope@1220ab', entry: bytes(zoe) })], []);
  const then = k.next(layer, 2)!;
  const up = then.diff.upserts as { def: string; state?: Record<string, unknown> }[];
  assert.doesNotMatch(up[0].def, /-box@/, 'drawn again from its shape');
  assert.deepEqual(up[0].state, { strip: 2, released: true });
  assert.equal(then.diff.defs.length, 1, 'the new def goes with it');
  k.apply([node('z.1', 'eden:zoetrope@1220ab', [1_000_000, 0, 0], { fields: { 28: 0, 29: 0 } })], []);
  assert.deepEqual((k.next(layer, 3)!.diff.upserts as { state?: unknown }[])[0].state, { strip: 0, released: false }, 'a changed state is sent');
});

test('a road a creator lays (place --path) is drawn along its line by its library def; on a world with roads, by theirs', () => {
  const k = new CreatorKinds();
  const layer = { seq: 2, model: { entities: new Map<string, { id: string; def?: string }>(), defs: new Map<string, unknown>() } };
  // as shapes.mjs lays it: at the ground's origin, its line (16), width (17) and ribbon outline (11) in mm
  const road = node('ee44.1', 'eden:footpath@1220ab', [0, 0, 0], { line: [[0, 0], [9000, 0]], lineWidth: 2000, outline: [[0, 1000], [9000, 1000], [9000, -1000], [0, -1000]] });
  k.apply([root, road], []);
  const d = k.next(layer, 1)!;
  const up = d.diff.upserts as { id: string; def: string; shape: unknown; p?: unknown }[];
  assert.equal(up.length, 1);
  assert.match(up[0].def, /^core-footpath@\d+$/);
  assert.deepEqual(up[0].shape, { path: [[0, 0], [9, 0]], width: 2 }, 'its line in metres, world, and its width');
  assert.equal(up[0].p, undefined, 'world-frame geometry: no pose of its own');
  assert.deepEqual((d.diff.defs as { ref: string }[]).map((x) => x.ref), [up[0].def]);
  layer.model.entities.set(up[0].id, up[0]);
  for (const x of d.diff.defs as { ref: string }[]) layer.model.defs.set(x.ref, x);
  assert.equal(k.next(layer, 2), null, 'drawn already');
  // on a world whose own roads the layer draws (Eden's), the creator's road takes their def
  const k2 = new CreatorKinds(), eden = { id: 'e_path01', def: 'core-footpath@1', in: { parent: 'world' }, shape: { path: [[0, 5], [5, 5]] } };
  const layer2 = { seq: 1, model: { entities: new Map<string, { id: string; def?: string }>([['e_path01', eden]]), defs: new Map<string, unknown>() } };
  k2.apply([root, node('ab.1', 'eden:footpath@1220ab', [0, 0, 0], { origin: 'e_path01', line: [[0, 5000], [5000, 5000]] }), road], []);
  const d2 = k2.next(layer2, 1)!;
  assert.deepEqual(d2.diff.defs, []);
  assert.deepEqual((d2.diff.upserts as { def: string }[]).map((u) => u.def), ['core-footpath@1']);
});

test('#11008: in a world whose own scene has a bridge, a creator\'s at a point is drawn by its entry\'s shape; one along a line by the scene\'s def', () => {
  const scenes = { id: 'e_bridge01', def: 'core-bridge@2', in: { parent: 'world' }, shape: { path: [[0, 5], [5, 5]] } };
  const entry = { format: 'souls-entry/1', kind: 'eden:bridge', geometry: { bounds_mm: [10000, 3000, 4000] }, looks: { shape: { round: 4, palette: { deck: '#8a6a48' }, tags: [], shapes: [{ kind: 'box', at: [0, 900, 0], size: [10000, 100, 4000], tint: 'deck' }] } } };
  const drawn = (id: string, extra: object) => {
    const k = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, { id: string; def?: string }>([['e_bridge01', scenes]]), defs: new Map<string, unknown>() } };
    k.apply([root, node('ab.1', 'eden:bridge@1220ab', [0, 0, 0], { origin: 'e_bridge01', line: [[0, 5000], [5000, 5000]] }),
      { ...node('entry:eden:bridge@1220ab', 'souls:kind', [0, 0, 0]), parent: null, defines: 'eden:bridge@1220ab', entry: bytes(entry) }, node(id, 'eden:bridge@1220ab', [30_000_000, 0, 0], extra)] as never, []);
    return (k.next(layer, 1)!.diff.upserts as { id: string; def: string; p?: number[]; shape?: object }[]).find((u) => u.id === entityId(id))!;
  };
  const at = drawn('ee44.1', {});
  assert.match(at.def, /^v2-eden-bridge/); assert.deepEqual(at.p, [30, 0, 0]);
  const along = drawn('ee44.2', { line: [[0, 0], [9000, 0]], lineWidth: 2000 });
  assert.equal(along.def, 'core-bridge@2'); assert.deepEqual(along.shape, { path: [[0, 0], [9, 0]], width: 2 });
});

test('a piece furnish places in a room (named `<room>-<item>` in field 1, as today names it) is drawn, at its world pose; the building\'s rooms and windows are not', () => {
  const k = new CreatorKinds();
  const cottage = { id: 'e_cot1', def: 'core-cottage@3', in: { parent: 'world' }, p: [44, 0, 10] };
  const layer = { seq: 4, model: { entities: new Map<string, { id: string }>([['e_cot1', cottage]]), defs: new Map<string, unknown>() } };
  // as import-eden writes a cottage: the thing (its old entity), its floor, its bedroom and a window, under the bedroom
  // the bunk furnish placed (#5006: `e_…/bedroom-bed`) and a lamp a creator placed there by hand (no name)
  const under = (id: string, kind: string, parent: string, pos: [number, number, number], origin?: string) => ({ ...node(id, kind, pos, origin ? { origin } : {}), parent });
  k.apply([root, under('c.1', 'eden:cottage@1220c1', 'root', [44_000_000, 0, 10_000_000], 'e_cot1'),
    under('c.2', 'eden:floor@1220c2', 'c.1', [0, 0, 0], 'e_cot1/floor-0'), under('c.3', 'eden:room@1220c3', 'c.2', [-2_665_000, 100_000, -1_420_000], 'e_cot1/bedroom'),
    under('c.4', 'eden:window@1220c4', 'c.3', [1_000_000, 900_000, 1_300_000], 'e_cot1/window-1'),
    under('f.82', 'eden:bunk@1220b5', 'c.3', [-228_000, 0, -315_000], 'e_cot1/bedroom-bed'), under('h.1', 'eden:lamp_post@1220dd', 'c.3', [500_000, 0, 500_000])], []);
  const d = k.next(layer, 1)!;
  const up = d.diff.upserts as { id: string; def: string; p: number[] }[];
  assert.deepEqual(up.map((e) => e.id).sort(), [entityId('f.82'), entityId('h.1')].sort(), 'the furnished bunk and the hand-placed lamp; not the cottage, its floor, room or window');
  const bunk = up.find((e) => e.id === entityId('f.82'))!;
  assert.match(bunk.def, /^core-bunk@\d+$/, 'drawn by its library def, as the template\'s own furniture is');
  assert.deepEqual(bunk.p.map((v) => +v.toFixed(3)), [41.107, 0.1, 8.265], 'in the bedroom, through the cottage\'s floor');
  for (const e of up) layer.model.entities.set(e.id, e);
  k.apply([], ['f.82']);
  assert.deepEqual(k.next(layer, 2)!.diff.removes, [entityId('f.82')], 'removed with its node');
});

// A creator's move to another parent is a remove and a new place under the same origin (live Eden, 27 Nov: 35 roof
// planters and the commons podium set on the ground). The removed node's origin is still a held node's: the layer's
// entity is that thing's, and world-state.ts moves it. Removing it here left nothing to draw it again.
test('a thing of the world\'s own removed and placed again under its origin in one part keeps its entity', () => {
  const k = new CreatorKinds();
  const planter = { id: 'e_planter1', def: 'core/planter@1', in: { parent: 'world' }, p: [1, 3, 1] };
  const layer = { seq: 3, model: { entities: new Map<string, { id: string }>([['e_planter1', planter]]), defs: new Map<string, unknown>() } };
  k.apply([root, node('aa11.5', 'eden:planter@1220aa', [1_000_000, 3_000_000, 1_000_000], { origin: 'e_planter1' })], []);
  assert.equal(k.next(layer, 1), null, 'as captured');
  k.apply([node('cc22.9', 'eden:planter@1220aa', [6_000_000, 0, 2_000_000], { origin: 'e_planter1' })], ['aa11.5']);
  assert.equal(k.next(layer, 2), null, 'a held node has the origin: its entity stays in the layer');
  assert.ok(layer.model.entities.has('e_planter1'));
  // removed for good later: it goes, as any of the world's own things a creator removes
  k.apply([], ['cc22.9']);
  assert.deepEqual(k.next(layer, 3)!.diff.removes, ['e_planter1']);
});

// The same, through the page's two readers in the order use-v2-souls.ts runs them (WorldState's diff, then this
// module's after it), against a layer that applies each diff in sequence as WorldEntityLayer's applyDiff does.
test('a thing moved from a roof to the ground in one part is drawn once, on the ground (WorldState and CreatorKinds together)', () => {
  const ws = new WorldState(), k = new CreatorKinds();
  const poses: Record<string, { x: number; y: number; z: number; yaw: number; s: number }> = { e_planter1: { x: 1, y: 3, z: 1, yaw: 0, s: 1 } };
  const l = { seq: 7, model: { entities: new Map<string, { id: string; in?: unknown; p?: number[] }>([['e_planter1', { id: 'e_planter1', in: { parent: 'world' }, p: [1, 3, 1] }]]),
    defs: new Map<string, unknown>(), state: {}, worldPose: (e: { id: string }) => poses[e.id] } };
  const layer = l as unknown as LayerLike;
  const turn = (nodes: unknown[], removed: string[]) => {
    ws.receive({ t: 'part', p: { number: 1, from: 0, to: 500_000, nodes, removed, samples: [] } } as never);
    k.apply(nodes as never, removed);
    const diff = ws.next(layer, 0), made = k.next(layer, 0, diff?.seq);
    for (const d of [diff, made]) {
      if (!d) continue;
      assert.equal(d.seq, l.seq + 1, 'next in the layer\'s sequence');
      l.seq = d.seq;
      for (const id of d.diff.removes) l.model.entities.delete(id);
      for (const e of d.diff.upserts as { id: string }[]) l.model.entities.set(e.id, { ...l.model.entities.get(e.id), ...e });
    }
    return { diff, made };
  };
  const ground = { id: 'g.1', kind: 'souls:ground', parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null };
  const roof = { ...node('r.1', 'eden:house@1220bb', [1_000_000, 0, 1_000_000], { origin: 'e_house' }), parent: 'g.1' };
  const on = (id: string, parent: string, pos: [number, number, number]) => ({ ...node(id, 'eden:planter@1220aa', pos, { origin: 'e_planter1' }), parent });
  assert.deepEqual(turn([root, ground, roof, on('aa11.5', 'r.1', [0, 3_000_000, 0])], []), { diff: null, made: null }, 'as captured: on the roof');
  const moved = turn([on('cc22.9', 'g.1', [6_000_000, 0, 2_000_000])], ['aa11.5']);
  assert.equal(moved.made, null, 'CreatorKinds does not remove an origin a held node has');
  const e = l.model.entities.get('e_planter1');
  assert.ok(e, 'still drawn');
  assert.deepEqual([e.in, e.p!.map((v) => +v.toFixed(3))], [{ parent: 'world' }, [6, 0, 2]], 'on the ground, where v2 placed it');
  assert.deepEqual(turn([], []), { diff: null, made: null }, 'once drawn there, nothing more');
});

test('held pictures resolve the exact loaded bowl revision, canonical grip and changing soup state', async () => {
  const {readFileSync} = await import('node:fs');
  const bowl = JSON.parse(readFileSync(new URL('../../../../content/kinds/food/soup_bowl.json',import.meta.url),'utf8'));
  const k = new CreatorKinds();
  k.apply([node('entry:bowl','souls:kind',[0,0,0],{defines:'eden:soup_bowl@aa',entry:bytes(bowl)})],[]);
  const entry = {id:'bowl',kind:'eden:soup_bowl@aa',parent:'body',slot:7,pos:[0,0,0],rot:[Q,0,0,0]} as const;
  for (const quantity of [2,1,0,2]) {
    const held = k.held({...entry,fields:{28:quantity}})!;
    assert.deepEqual(held.points.grip.at,[.12,.06,0]); assert.equal(held.state.soup,quantity);
    assert.deepEqual(held.points.bite.at,[-.11,.1,0]);
    assert.equal(held.def.make.kind,'gen'); assert.doesNotMatch(held.def.ref,/-box@/);
  }
  // (a value this shape cannot show never takes the bowl out of the hand)
  assert.equal(k.held({...entry,fields:{28:{big:'9007199254740992'}}})!.state.soup,9007199254740992,'a large whole number is read as one, never default full soup');
  assert.equal(k.held({...entry,fields:{28:{value:{big:'9007199254740993'},per_s:-1,set_us:{big:'10000000'}}}})!.state.soup,undefined,'timed state requires its authoritative clock, not a default');
  assert.equal(k.held({...entry,kind:'eden:soup_bowl@bb'}),null);
  assert.equal(k.held({...entry,kind:'eden:soup_bowl'}),null);
  k.apply([],['entry:bowl']); assert.equal(k.held(entry),null);
});

test('#8219: the hand a card table deals is drawn in the hand as its own fan, from its grip and its public count', async () => {
  const {readFileSync} = await import('node:fs');
  const hand = JSON.parse(readFileSync(new URL('../../../../content/kinds/games/table_hand.json',import.meta.url),'utf8'));
  const k = new CreatorKinds();
  k.apply([node('entry:hand','souls:kind',[0,0,0],{defines:'eden:table_hand@aa',entry:bytes(hand)})],[]);
  const held = k.held({id:'hand',kind:'eden:table_hand@aa',parent:'body',slot:7,pos:[0,0,0],rot:[Q,0,0,0],fields:{28:5}})!;
  assert.ok(held, 'its own picture, not the page\'s stand-in prop');
  assert.deepEqual(held.points.grip.at,[0,.008,0]); assert.equal(held.state.cards,5);
  assert.equal(held.def.make.kind,'gen'); assert.doesNotMatch(held.def.ref,/-box@/);
});

test('#5766: a text face (looks.shape.faces) draws through the sign mesh, and a thing\'s text field goes to its faces, not its state', async () => {
  const { readFileSync } = await import('node:fs');
  const board = JSON.parse(readFileSync(new URL('../../../../content/kinds/hall/board.json', import.meta.url), 'utf8'));
  const d = kindDef('eden:hall_board@1220abcdef012345', bytes(board))!;
  assert.ok(d.def.tags.includes('sign-text'), 'drawn by the sign mesh');
  const faces = (d.def.make as unknown as { args: { faces: Record<string, unknown>[] } }).args.faces;
  assert.equal(faces.length, 1);
  assert.deepEqual({ ...faces[0], pitch: Math.round((faces[0].pitch as number) * 1e6) }, { shows: 'page', at: [0, 1.397, -0.118], w: 1.5, h: 1, pitch: Math.round(Math.PI / 30 * 1e6), lit: true, bg: '#f4f1e8', ink: '#1d2a3a', off: '#f2efe6', slide: true });
  assert.deepEqual(d.texts, { page: 28 });
  assert.equal(kindDef('eden:x@1', bytes({ ...board, looks: { shape: { ...board.looks.shape, faces: [{ ...board.looks.shape.faces[0], shows: 'presenter' }] } } }))!.texts, undefined, 'a face naming no text field is left out');
  const heard: [string, string, string | null | undefined][] = [];
  const k = new CreatorKinds(undefined, undefined, (e, f, w) => heard.push([e, f, w]));
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  k.apply([root, node('entry:eden:hall_board@1220ab', 'souls:kind', [0, 0, 0], { defines: 'eden:hall_board@1220ab', entry: bytes(board) }),
    node('w.1', 'eden:hall_board@1220ab', [0, 0, 0], { texts: { 28: 'Tides\nTwice a day' } })], []);
  const up = k.next(layer, 1)!.diff.upserts as { state?: Record<string, unknown> }[];
  assert.equal(up[0].state, undefined, 'the words are not its state: a slide rebuilds nothing');
  assert.deepEqual(heard.at(-1), [entityId('w.1'), 'page', 'Tides\nTwice a day']);
  k.apply([node('w.1', 'eden:hall_board@1220ab', [0, 0, 0])], []);
  k.next(layer, 2);
  assert.deepEqual(heard.at(-1), [entityId('w.1'), 'page', undefined], 'a cleared page: the field is no longer held');
  const { faceShows, showWords, textHeld, forgetAllText } = await import('../gen-mesh/kits/slide.ts');
  forgetAllText();
  let disposed = 0;
  faceShows(entityId('w.1'), 'page', 0, { redraw: () => {}, dispose: () => disposed++ });
  showWords(entityId('w.1'), 'page', 'Tides');
  k.apply([], ['w.1']);
  assert.equal(disposed, 1, 'a removed board lets go of its slide\'s picture');
  assert.deepEqual(textHeld(), { words: 0, faces: 0 }, 'and of its words');
});

test('#7934: a posted notice\'s words, its field 30 (the number a node\'s name has), reach both its faces through the stream\'s texts', async () => {
  const { readFileSync } = await import('node:fs');
  const notice = JSON.parse(readFileSync(new URL('../../../../content/kinds/calendar/entry.json', import.meta.url), 'utf8'));
  const d = kindDef('eden:calendar_entry@1220abcdef012345', bytes(notice))!;
  const faces = (d.def.make as unknown as { args: { faces: { shows: string }[] } }).args.faces;
  assert.deepEqual(faces.map((f) => f.shows), ['words', 'words'], 'an A-frame: a face on each side, both showing its words');
  assert.deepEqual(d.texts, { words: 30 });
  const heard: [string, string, string | null | undefined][] = [];
  const k = new CreatorKinds(undefined, undefined, (e, f, w) => heard.push([e, f, w]));
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const words = 'Party tonight at the Pergola Court pavilion: cake at the party table, music and games.';
  // as the creator's event command places it: start and end set, the words a text by reference the worker resolved
  k.apply([root, node('entry:eden:calendar_entry@1220ab', 'souls:kind', [0, 0, 0], { defines: 'eden:calendar_entry@1220ab', entry: bytes(notice) }),
    node('w.9', 'eden:calendar_entry@1220ab', [1.6, 0, -2.3], { fields: { 28: 1797065100000000, 29: 1797066900000000 }, texts: { 30: words } })], []);
  k.next(layer, 1);
  assert.deepEqual(heard.at(-1), [entityId('w.9'), 'words', words]);
  const { faceShows, showWords, forgetAllText } = await import('../gen-mesh/kits/slide.ts');
  forgetAllText();
  const drawn: (string | null)[][] = [[], []];
  for (const i of [0, 1]) faceShows(entityId('w.9'), 'words', i, { redraw: (s) => drawn[i].push(s ? JSON.stringify(s) : null), dispose: () => {} });
  showWords(entityId('w.9'), 'words', words);
  for (const i of [0, 1]) assert.match(drawn[i].at(-1) ?? '', /Pergola Court/, `face ${i} draws the words`);
  forgetAllText();
});

test('#7092: a live-placed apple and carry weight in the hand are drawn from the entries the world\'s appearance binds to their revisions', async () => {
  const { readFileSync } = await import('node:fs'), { createHash } = await import('node:crypto');
  const { loadCanonicalAppearance } = await import('./canonical-appearance.ts'), { CarriedParts } = await import('./take-parts.ts');
  const { entryLooks } = await import('./source/stream-scene.ts'), { heldKindOf } = await import('./held-kind.ts'), { setHeldKinds } = await import('./creator-kinds.ts');
  const sha = (b: string | Uint8Array) => createHash('sha256').update(b).digest('hex');
  const entry = (f: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${f}.json`, import.meta.url), 'utf8'));
  const apple = entry('food/apple'), weight = entry('exercise/carry_weight');
  // the revisions worldd pins for kinds no template thing uses (its made kinds), as a local Eden names them
  const APPLE = 'eden:apple@1220719d3cb2cac5d634863941cd4a248f3e3d448a33ca336c3cd4aad399467dad6a';
  const WEIGHT = 'eden:carry_weight@1220bc4d04e1c706fb94bf9ae83b3c9c81caaf232e4206ba35a490ed965722f6a829';
  // each row as the launcher projects it (tools/world-launcher/canonical-appearance.mjs): no def, no origins
  const row = (kind: string, e: Record<string, any>) => {
    const projected = { format: 'souls-entry/1', kind: e.kind, owner: 'thing', state: e.state ?? {}, points: e.points, geometry: e.geometry ?? {}, looks: { shape: e.looks.shape, ...(e.looks.table ? { table: e.looks.table } : {}) } };
    return { kind, sourceEntry: { kind: e.kind, sha256: 'a'.repeat(64) }, entry: projected, entrySHA256: sha(JSON.stringify(projected)) };
  };
  const file = JSON.stringify({ format: 'souls-canonical-appearance/1', world: 'eden', stream: '/s/eden/', sources: { facts: 'b'.repeat(64), kinds: 'c'.repeat(64) }, rows: [row(APPLE, apple), row(WEIGHT, weight)] }), digest = sha(file);
  const get = (async () => new Response(file)) as typeof fetch;
  const appearance = await loadCanonicalAppearance({ url: `/w/eden/v2/appearance/${digest}.json`, sha256: digest, world: 'eden', stream: '/s/eden/' }, { world: 'eden', stream: '/s/eden/', origin: 'http://page.test', get });
  const kinds = new CreatorKinds(), release = setHeldKinds(kinds);
  try {
    kinds.appearances(appearance!.rows);
    // the page's own build looks of those names come after: the bounds, then the looks file (no points)
    const parts = new CarriedParts(kinds, entryLooks({ 'eden:apple': apple.geometry.bounds_mm, 'eden:carry_weight': weight.geometry.bounds_mm }));
    const held = (id: string, kind: string) => ({ id, kind, parent: 'b.1', slot: 7, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number] });
    parts.receive({ t: 'snapshot', s: { nodes: [{ id: 'b.1', kind: 'souls:humanoid@1', parent: null, soul: 's' }, held('a.1', APPLE), held('w.1', WEIGHT)], removed: [] } });
    const look = (e: Record<string, any>) => bytes({ format: 'souls-entry/1', kind: e.kind, state: e.state ?? {}, geometry: { bounds_mm: e.geometry.bounds_mm }, looks: { shape: e.looks.shape } });
    parts.addLooks(new Map([['eden:apple', look(apple)], ['eden:carry_weight', look(weight)]]));
    const a = heldKindOf({ ...held('a.1', APPLE), fields: { 28: 0 } }), w = heldKindOf(held('w.1', WEIGHT));
    assert.ok(a && w, 'both resolve, with no template thing of either kind');
    assert.deepEqual(a.points.grip.at, [0, 0.04, 0]); assert.deepEqual(w.points.grip.at, [0, 0.13, 0]);
    for (const [d, e] of [[a, apple], [w, weight]] as const) {
      assert.equal(d.def.make.kind, 'gen'); assert.doesNotMatch(d.def.ref, /-box@/);
      assert.equal((d.def.make.kind === 'gen' ? (d.def.make.args?.shapes as unknown[]) : []).length, e.looks.shape.shapes.length, `${e.kind}: its own entry's shape`);
    }
    assert.equal(a.state.bites, 0);
    // a revision the world's appearance does not bind has no entry of its own: no alias to another revision of the name, but
    // the look the page draws a thing of that name with where it stands
    const other = held('a.2', APPLE.replace(/.$/, '0'));
    assert.equal(kinds.held(other), null); assert.ok(heldKindOf(other));
    assert.equal(heldKindOf(held('a.3', 'eden:apple')), null);
  } finally { release(); }
});

test('#10528: every kind that can be taken by its one grip is drawn in its own shape in the hand, whatever state is recorded of it', async () => {
  const { readFileSync, readdirSync } = await import('node:fs'), at = new URL('../../../../content/kinds/', import.meta.url);
  const all = readdirSync(at, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, at), 'utf8')));
  type Field = { n: number; type: string; default?: unknown; min?: number; values?: string[] };
  const taken = all.filter((e) => e.looks?.shape?.shapes?.length && Object.values(e.points ?? {}).filter((p) => (p as { role: string }).role === 'grip').length === 1
    && Object.values(e.forms ?? {}).some((f) => ((f as { effects?: { into?: string }[] }).effects ?? []).some((x) => x.into === 'actor_hand')));
  const kinds = new CreatorKinds(), hash = 'a'.repeat(64);
  const rows = taken.map((e) => ({ kind: `${e.kind}@1220${hash}`, sourceEntry: { kind: e.kind, sha256: hash }, entry: { format: 'souls-entry/1', kind: e.kind, owner: 'thing', state: e.state ?? {}, points: e.points, geometry: e.geometry ?? {}, looks: { shape: e.looks.shape, ...(e.looks.table ? { table: e.looks.table } : {}) } }, entrySHA256: hash }));
  kinds.appearances(rows);
  const stored = (f: Field) => f.type === 'timed' ? { value: 1, per_s: 500, set_us: 1_798_000_000_000_000 } : f.type === 'enum' ? f.values![0] : f.type === 'text' ? 'words' : f.min ?? 1;
  const held = (kind: string, fields?: Record<string, unknown>) => kinds.held({ id: 'w.1', kind, parent: 'b.1', slot: 7, pos: [0, 0, 0], rot: [Q, 0, 0, 0], ...(fields ? { fields } : {}) } as Parameters<typeof kinds.held>[0]);
  const plain = (e: { state?: Record<string, Field> }) => Object.values(e.state ?? {}).filter((f) => ['int', 'bool', 'enum', 'text', 'timed'].includes(f.type));
  const lost = taken.filter((e, i) => !held(rows[i].kind) || !held(rows[i].kind, Object.fromEntries(plain(e).map((f) => [f.n, stored(f)])))).map((e) => e.kind);
  assert.deepEqual(lost, [], 'drawn as the stand-in');
  assert.ok(taken.length >= 78, `${taken.length} kinds`);
  assert.ok(taken.some((e) => plain(e).some((f) => f.type === 'timed')), 'one of them has a value that changes with time');
  // the plain values are read beside it, a large one too
  const kettle = taken.findIndex((e) => plain(e).some((f) => f.type === 'timed')), n = Object.fromEntries(Object.entries(taken[kettle].state as Record<string, Field>).map(([k, f]) => [k, f.n]));
  assert.equal(held(rows[kettle].kind, { [n.water]: 1700, [n.heat]: { value: 1, per_s: 500, set_us: 1 } })!.state.water, 1700);
  assert.equal(held(rows[kettle].kind, { [n.water]: { big: '9007199254740992' } })!.state.water, 9007199254740992);
});

test('a value that changes with time goes to the picture as its three numbers, and is sent once', () => {
  const entry = { format: 'souls-entry/1', kind: 'mine:clock', owner: 'thing', text: { card: 'A clock.' }, geometry: { bounds_mm: [1000, 1000, 200] }, state: { minute: { n: 28, type: 'timed', unit: 'mdeg', default: { value: 0, per_s: 6000, set_us: 0 } } },
    looks: { shape: { shapes: [{ kind: 'box', at: [0, 500, 0], size: [1000, 1000, 100] }, { kind: 'box', at: [0, 700, 80], size: [40, 400, 20], role: 'needle', pivot: [0, 500, 80] }] }, table: [{ part: 'needle', field: 'minute', do: 'rotate', axis: 'z', range: [0, 360000], to: [0, -360000] }] } };
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`), layer = { seq: 1, model: { entities: new Map<string, Record<string, unknown>>(), defs: new Map<string, unknown>(), resolvedDef: () => undefined } };
  const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null }, held = { value: 5, per_s: 6000, set_us: 1_798_000_000_000_000 };
  k.apply([root, { id: 'kk', kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, defines: 'mine:clock@aa', entry: new TextEncoder().encode(JSON.stringify(entry)) }, { id: 'aa11.1', kind: 'mine:clock@aa', parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, fields: { 28: held } }] as never, []);
  const sent: Record<string, unknown>[] = [], next = () => { const d = k.next(layer as never, 2); for (const e of (d?.diff.upserts ?? []) as unknown as Record<string, unknown>[]) { sent.push(e); layer.model.entities.set(e.id as string, e); } for (const x of (d?.diff.defs ?? []) as { ref: string }[]) layer.model.defs.set(x.ref, x); };
  next(); next(); next();
  assert.equal(sent.length, 1); assert.deepEqual((sent[0].state as Record<string, unknown>).minute, held);
});

test('a thing of the library is drawn as it was, whatever its values that change with time are', () => {
  const minute = { n: 28, type: 'timed', unit: 'permille', min: 0, max: 1000, default: { value: 1000, per_s: -6, set_us: 0 } };
  const entry = (kind: string) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind, text: { card: 'A pot.' }, geometry: { bounds_mm: [300, 300, 300] }, state: { wet: minute }, looks: { shape: { shapes: [{ kind: 'box', at: [0, 100, 0], size: [200, 200, 200], role: 'leaf' }] }, table: [{ part: 'leaf', field: 'wet', do: 'tint', range: [0, 1000], to: ['#806040', '#40a040'] }] } }));
  const ofKind = (ns: string) => { const d = kindDef(`${ns}:pot@${'c'.repeat(16)}`, entry(`${ns}:pot`))!; return [lookState({ 28: { value: 0, per_s: 0, set_us: 5 } }, d.fields!, d.goes), (d.def.state as Record<string, object>).wet]; };
  for (const ns of ['eden', 'mars']) assert.deepEqual(ofKind(ns), [{}, { type: 'number', default: 1000 }]);
  assert.deepEqual(ofKind('mine'), [{ wet: { value: 0, per_s: 0, set_us: 5 } }, { type: 'number', default: 1000, min: 0, max: 1000 }]);
});

test('#9130: a face that follows a thing draws that thing\'s words as the stream holds them: a talk\'s slide on a display, both off once cleared', async () => {
  const { readFileSync } = await import('node:fs');
  const { followedText } = await import('./followed-text.ts');
  const entry = (f: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${f}.json`, import.meta.url), 'utf8'));
  // a display that follows by `follows` and shows a source's `slide`, else its own `slide` (field 28); and a talk, made
  // from it here: a kind with a public text field `slide` (34) on a face of its own
  const wall = entry('signage/wall_display');
  const tv = { ...wall, forms: {}, state: { slide: wall.state.words }, looks: { ...wall.looks, shape: { ...wall.looks.shape, faces: [{ ...wall.looks.shape.faces[0], shows: { link: 'follows', field: 'slide', else: 'slide' } }] } } };
  const lecture = { ...tv, kind: 'eden:talk', links: {}, forms: {}, state: { slide: { n: 34, type: 'text', default: null, audience: { rule: 'everyone' } } },
    looks: { ...tv.looks, shape: { ...tv.looks.shape, faces: [{ ...tv.looks.shape.faces[0], shows: 'slide' }] } } };
  const d = kindDef('eden:wall_display@1220abcdef012345', bytes(tv))!;
  const faces = (d.def.make as unknown as { args: { faces: { shows: string }[] } }).args.faces;
  assert.deepEqual(faces.map((f) => f.shows), ['follows.slide'], 'the face keeps its words under <link>.<field>');
  assert.equal(d.texts, undefined, 'its own field is not fed to that face directly');
  assert.deepEqual(d.follow, { textFields: { slide: 28 }, follows: [{ key: 'follows.slide', link: 'follows', field: 'slide', else: 28 }] });
  const heard = new Map<string, string | null | undefined>();
  const k = new CreatorKinds(undefined, undefined, (e, f, w) => heard.set(`${e} ${f}`, w));
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const defs = [root, node('entry:eden:talk@1220aa', 'souls:kind', [0, 0, 0], { defines: 'eden:talk@1220aa', entry: bytes(lecture) }),
    node('entry:eden:wall_display@1220bb', 'souls:kind', [0, 0, 0], { defines: 'eden:wall_display@1220bb', entry: bytes(tv) })];
  const talk = (texts?: Record<number, string | null>) => node('w.1', 'eden:talk@1220aa', [0, 0, 0], texts ? { texts } : {});
  const set = (id: string, kind: string, extra = {}) => node(id, `eden:${kind}`, [5, 0, 0], extra);
  const to = (id: string) => ({ links: [['eden:follows', id]] as [string, string][] });
  const words = 'Tides | Twice a day | Pulled by the moon';
  let seq = 1;
  const pass = (nodes: unknown[], removed: string[] = []) => { k.apply(nodes as Parameters<typeof k.apply>[0], removed); k.next(layer, seq++); };
  const tvWords = () => heard.get(`${entityId('w.2')} follows.slide`), lectureWords = () => heard.get(`${entityId('w.1')} slide`);

  // the speaker shows a slide: the lecture's own face and the display that follows it draw the same words
  pass([...defs, talk({ 34: words }), set('w.2', 'wall_display@1220bb', to('w.1'))]);
  assert.equal(lectureWords(), words);
  assert.equal(tvWords(), words, 'the display draws the talk\'s slide');
  // drawn as a slide by the same drawing as any face (title, lines)
  const { faceShows, showWords, forgetAllText } = await import('../gen-mesh/kits/slide.ts');
  forgetAllText();
  const drawn: (string | null)[] = [];
  faceShows(entityId('w.2'), 'follows.slide', 0, { redraw: (s) => drawn.push(s ? JSON.stringify(s) : null), dispose: () => {} });
  showWords(entityId('w.2'), 'follows.slide', tvWords() as string);
  assert.deepEqual(JSON.parse(drawn.at(-1)!), { title: 'Tides', lines: ['Twice a day', 'Pulled by the moon'] });
  forgetAllText();
  // the next slide: only the source changed in the stream, and the follower draws it
  pass([talk({ 34: 'Springs and neaps' })]);
  assert.equal(tvWords(), 'Springs and neaps');
  // cleared: both faces are off
  pass([talk()]);
  assert.equal(lectureWords(), undefined);
  assert.equal(tvWords(), undefined, 'both faces off after clear_slide');

  // what each case shows, and why, by name
  const nodes = new Map<string, ReturnType<typeof node> & { links?: [string, string][]; texts?: Record<number, string | null>; gone?: true }>();
  const put = (n: ReturnType<typeof node>) => { nodes.set(n.id, n); return n; };
  const kindOf = (kind: string) => kindDef(kind.replace(/@.*/, '@1220abcdef012345'), bytes(kind.includes('talk') ? lecture : tv))?.follow;
  const read = (n: ReturnType<typeof node>, e = tv) => followedText(n, kindDef('eden:x@1220abcdef012345', bytes(e))!.follow!.follows![0], (id) => nodes.get(id), kindOf);
  put(talk({ 34: words }));
  assert.deepEqual(read(put(set('w.2', 'wall_display@1', to('w.1')))), { words, why: 'shown', source: 'w.1' });
  // it follows nothing: its own words
  assert.deepEqual(read(set('w.3', 'wall_display@1', { texts: { 28: 'Soup at noon' } })), { words: 'Soup at noon', why: 'display.unlinked' });
  // a viewer the source is hidden from is sent no link: the world holds no own words while it follows, so the face is off
  assert.deepEqual(read(set('w.3', 'wall_display@1')), { words: undefined, why: 'display.unlinked' });
  // the source is not in this stream (put away in a closed container, or removed): off
  assert.deepEqual(read(set('w.3', 'wall_display@1', to('w.9'))), { words: undefined, why: 'display.source-not-seen' });
  nodes.set('w.8', { ...talk({ 34: words }), id: 'w.8', gone: true });
  assert.equal(read(set('w.3', 'wall_display@1', to('w.8'))).why, 'display.source-not-seen');
  // the stream lists a link at both ends: the talk holds its followers' links, and the display is still read from it
  const both = (...ids: string[]) => ({ links: ids.map((id) => ['eden:follows', id]) as [string, string][] });
  put({ ...talk({ 34: words }), ...both('w.2', 'w.4') });
  assert.deepEqual(read(nodes.get('w.2')!), { words, why: 'shown', source: 'w.1' });
  // one hop only: a display (w.4) that follows a following display (w.2) shows nothing; w.2 still shows the talk
  put(set('w.2', 'wall_display@1', both('w.1', 'w.4')));
  assert.deepEqual(read(put(set('w.4', 'wall_display@1', to('w.2')))), { words: undefined, why: 'display.source-follows', source: 'w.2' });
  assert.deepEqual(read(nodes.get('w.2')!), { words, why: 'shown', source: 'w.1' });
  // a loop: nothing anywhere
  put(set('w.5', 'wall_display@1', both('w.6', 'w.6'))); put(set('w.6', 'wall_display@1', both('w.5', 'w.5')));
  assert.equal(read(nodes.get('w.5')!).words, undefined);
  // a display with words of its own is a source for one hop, and draws its own though a link is at it
  put(set('w.7', 'wall_display@1', { ...to('w.4'), texts: { 28: 'Soup at noon' } }));
  assert.deepEqual(read(nodes.get('w.7')!), { words: 'Soup at noon', why: 'display.own' });
  assert.deepEqual(read(set('w.4', 'wall_display@1', to('w.7'))), { words: 'Soup at noon', why: 'shown', source: 'w.7' });
  // two linked things with words and none of its own: it cannot tell which it follows, and shows neither
  assert.equal(read(set('w.4', 'wall_display@1', both('w.7', 'w.1'))).why, 'display.link-unclear');
  // the source has no text field of that name for everyone: nothing is read from it
  assert.equal(read(set('w.4', 'wall_display@1', to('w.1')), { ...tv, looks: { shape: { ...tv.looks.shape, faces: [{ ...tv.looks.shape.faces[0], shows: { link: 'follows', field: 'phase' } }] } } }).why, 'display.no-such-field');
  const hidden = { ...lecture, state: { ...lecture.state, slide: { ...lecture.state.slide, audience: { rule: 'linked', link: 'speaker' } } } };
  assert.equal(kindDef('eden:x@1220abcdef012345', bytes(hidden))!.follow?.textFields, undefined, 'a field that is not for everyone is never read for a face');
  // an empty source and the words unknown yet (their text file has not come): off, and what is drawn stays
  put(talk()); assert.equal(read(nodes.get('w.2')!).why, 'display.source-empty');
  put(talk({ 34: null })); assert.equal(read(nodes.get('w.2')!).words, null);

  // things the world's own scene draws send no definition here: their kinds' facts come from the build's looks file,
  // and the words go to the entity the layer drew (the node's origin)
  const heard2 = new Map<string, string | null | undefined>();
  const k2 = new CreatorKinds(undefined, undefined, (e, f, w) => heard2.set(`${e} ${f}`, w));
  k2.addFollows({ 'eden:talk': lecture, 'eden:wall_display': tv });
  k2.apply([root, { ...talk({ 34: words }), origin: 'e_0000a001', ...both('w.2') }, { ...set('w.2', 'wall_display@1220bb', to('w.1')), origin: 'e_0000a002' }] as Parameters<typeof k2.apply>[0], []);
  k2.next(layer, seq++);
  assert.equal(heard2.get('e_0000a002 follows.slide'), words);
});

test('#9129: a deck: the thing shows the slide its count names, and a display that follows it draws the same slide', async () => {
  const { readFileSync } = await import('node:fs');
  const entry = (f: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${f}.json`, import.meta.url), 'utf8'));
  const wall = entry('signage/wall_display');
  const tv = { ...wall, forms: {}, state: { slide: wall.state.words }, looks: { ...wall.looks, shape: { ...wall.looks.shape, faces: [{ ...wall.looks.shape.faces[0], shows: { link: 'follows', field: 'slide', else: 'slide' } }] } } };
  // a talk made here: a public text field `slide` (34) that holds a deck, and an int field `shown` (35) that says which
  const count = { type: 'int', unit: 'count', min: 0, max: 10, default: 0, audience: { rule: 'everyone' } };
  const talkKind = { ...tv, kind: 'eden:talk', links: {}, forms: {}, state: { slide: { n: 34, type: 'text', default: null, audience: { rule: 'everyone' } }, shown: { n: 35, ...count } },
    looks: { ...tv.looks, shape: { ...tv.looks.shape, faces: [{ ...tv.looks.shape.faces[0], shows: { field: 'slide', slide: 'shown' } }] } } };
  const d = kindDef('eden:talk@1220abcdef012345', bytes(talkKind))!;
  assert.deepEqual((d.def.make as unknown as { args: { faces: { shows: string }[] } }).args.faces.map((f) => f.shows), ['slide'], 'the face keeps its words under the deck\'s field');
  assert.deepEqual(d.texts, { slide: 34 });
  assert.deepEqual(d.follow, { textFields: { slide: 34 }, decks: { 34: 35 } });
  const heard = new Map<string, string | null | undefined>();
  const k = new CreatorKinds(undefined, undefined, (e, f, w) => heard.set(`${e} ${f}`, w));
  const layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const defs = [root, node('entry:eden:talk@1220aa', 'souls:kind', [0, 0, 0], { defines: 'eden:talk@1220aa', entry: bytes(talkKind) }),
    node('entry:eden:wall_display@1220bb', 'souls:kind', [0, 0, 0], { defines: 'eden:wall_display@1220bb', entry: bytes(tv) })];
  const deck = 'Tides | Twice a day | --- | Springs | picture: colour_study | The moon and sun in line\n---\nNeaps\n---\nQuestions';
  const talk = (shown?: number, texts: Record<number, string | null> = { 34: deck }) => node('w.1', 'eden:talk@1220aa', [0, 0, 0], { texts, ...(shown === undefined ? {} : { fields: { 35: shown } }) });
  const follower = node('w.2', 'eden:wall_display@1220bb', [5, 0, 0], { links: [['eden:follows', 'w.1']] });
  let seq = 1;
  const pass = (nodes: unknown[]) => { k.apply(nodes as Parameters<typeof k.apply>[0], []); k.next(layer, seq++); };
  const own = () => heard.get(`${entityId('w.1')} slide`), followed = () => heard.get(`${entityId('w.2')} follows.slide`);
  pass([...defs, talk(1), follower]);
  assert.equal(own(), 'Tides \n Twice a day ');
  assert.equal(followed(), own(), 'the display that follows draws the same slide');
  // next: only the count changed in the stream; both draw the second slide, with its picture line
  pass([talk(2)]);
  assert.equal(own(), followed());
  const { slideOf } = await import('../gen-mesh/kits/slide.ts');
  assert.deepEqual(slideOf(followed()), { title: 'Springs', lines: ['The moon and sun in line'], picture: 'colour_study' });
  pass([talk(4)]);
  assert.deepEqual(slideOf(followed()), { title: 'Questions', lines: [] });
  // a count past the deck's end: an empty face on both, never another slide
  pass([talk(5)]);
  assert.equal(own(), undefined); assert.equal(followed(), undefined);
  // no count (a text put up whole by show_slide): the first slide
  pass([talk(0, { 34: 'One slide | a line' })]);
  assert.equal(own(), 'One slide \n a line'); assert.equal(followed(), own());
  // the words not here yet: null, so what is drawn stays
  pass([talk(2, { 34: null })]);
  assert.equal(followed(), null);
  // things the world's own scene draws: the deck fact comes from the build's looks file
  const heard2 = new Map<string, string | null | undefined>();
  const k2 = new CreatorKinds(undefined, undefined, (e, f, w) => heard2.set(`${e} ${f}`, w));
  k2.addFollows({ 'eden:talk': talkKind, 'eden:wall_display': tv });
  k2.apply([root, { ...talk(3), origin: 'e_0000b001', links: [['eden:follows', 'w.2']] }, { ...follower, origin: 'e_0000b002' }] as Parameters<typeof k2.apply>[0], []);
  k2.next(layer, seq++);
  assert.equal(heard2.get('e_0000b002 follows.slide'), 'Neaps');
});
