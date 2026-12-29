// #11544: a thing that stands is made larger or smaller, and the page draws it so: one a creator placed (creator-kinds.ts),
// and one of the world's own (world-state.ts), as the stream changes it, and back.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { WorldState, type LayerLike, type WorldDiff } from './world-state.ts';

const Q = 2 ** 30, ID: [number, number, number, number] = [Q, 0, 0, 0];
type Up = { id: string; p: number[]; r?: unknown; s?: number };
const node = (id: string, kind: string, pos: [number, number, number], extra = {}) => ({ id, kind, parent: 'root', pos, rot: ID, slot: null, ...extra });
const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0] as [number, number, number], rot: ID, slot: null };
const KIT = { format: 'souls-entry/1', kind: 'atelier:birdbath', owner: 'thing', geometry: { bounds_mm: [600, 900, 600], parts: [{ kind: 'cyl', at: [0, 400, 0], r: 80, h: 800, tint: 'stone' }], palette: { stone: '#9a9488' } } };

/** Applies a world diff as the layer does: state replaced whole. */
const apply = (l: { seq: number; model: { entities: Map<string, unknown>; defs?: Map<string, unknown> } }, d: WorldDiff | null) => {
  if (!d) return;
  l.seq = d.seq;
  for (const id of d.diff.removes) l.model.entities.delete(id);
  for (const def of (d.diff as { defs?: { ref: string }[] }).defs ?? []) l.model.defs?.set(def.ref, def);
  for (const e of d.diff.upserts as Up[]) l.model.entities.set(e.id, e);
};

test('a thing a creator placed is drawn at its own size, once for each change, and as large as its kind again without one', () => {
  const k = new CreatorKinds((h) => h, () => {}), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const bath = (extra = {}) => node('aa.3', 'atelier:birdbath@aa', [2_000_000, 0, 0], extra), drawn = () => layer.model.entities.get(entityId('aa.3')) as unknown as Up;
  const step = (...nodes: unknown[]) => { k.apply(nodes as never, []); const d = k.next(layer, 1) as WorldDiff | null; apply(layer, d); return d; };
  step(root, node('kb', 'souls:kind', [0, 0, 0], { defines: 'atelier:birdbath@aa', entry: new TextEncoder().encode(JSON.stringify(KIT)) }), bath());
  assert.ok(!('s' in drawn()), 'one with no size of its own is sent as before');
  assert.ok(step(bath({ scale: 700_000 })), 'made smaller');
  assert.equal(drawn().s, 0.7); assert.deepEqual(drawn().p, [2, 0, 0]);
  assert.equal(step(bath({ scale: 700_000 })), null, 'drawn so: nothing more');
  assert.ok(step(bath())); // undone: the field is gone
  assert.equal(drawn().s ?? 1, 1);
});

/** The world's own cup, `s` as its scene has it, in a layer that measures it. */
function own(s?: number) {
  const e = { id: 'e_cup', in: { parent: 'world' }, p: [1, 0, 2], r: 0, ...(s ? { s } : {}) };
  const entities = new Map<string, unknown>([['e_cup', e]]);
  const l = { seq: 1, model: { entities, state: {}, worldPose: (x: Up) => ({ x: x.p[0], y: x.p[1], z: x.p[2], yaw: 0, s: x.s ?? 1 }) } };
  const ws = new WorldState(), cup = (extra = {}) => node('c.1', 'eden:cup', [1_000_000, 0, 2_000_000], { origin: 'e_cup', ...extra });
  const see = (...nodes: unknown[]) => { ws.receive({ t: 'part', p: { number: 1, from: 0, to: 500_000, nodes, removed: [], samples: [] } } as never); const d = ws.diff(l as unknown as LayerLike, 0); apply(l, d); return d; };
  return { see, cup, drawn: () => entities.get('e_cup') as Up };
}

test('one of the world\'s own changes size where it stands, keeps it when it is moved, and is undone', () => {
  const { see, cup, drawn } = own();
  assert.equal(see(root, cup()), null, 'as the scene has it');
  assert.ok(see(cup({ scale: 1_400_000 })));
  assert.equal(drawn().s, 1.4); assert.deepEqual(drawn().p, [1, 0, 2]);
  assert.equal(see(cup({ scale: 1_400_000 })), null);
  assert.ok(see(cup({ scale: 1_400_000, pos: [3_000_000, 0, 2_000_000] })));
  assert.deepEqual([drawn().s, drawn().p], [1.4, [3, 0, 2]]);
  assert.ok(see(cup({ pos: [3_000_000, 0, 2_000_000] })));
  assert.equal(drawn().s, 1);
});

test('one the scene has at a size of its own stays so when it is only moved; one resized before the page opened is drawn resized', () => {
  const kept = own(1.2);
  assert.equal(kept.see(root, kept.cup({ scale: 1_200_000 })), null);
  assert.ok(kept.see(kept.cup({ scale: 1_200_000, pos: [2_000_000, 0, 2_000_000] })));
  assert.equal(kept.drawn().s, 1.2);
  const before = own(1.2);
  assert.ok(before.see(root, before.cup({ scale: 600_000 })));
  assert.equal(before.drawn().s, 0.6);
});

test('one of a kind the page has no entry for is drawn as its boxes, once as small as it is, not twice', () => {
  const k = new CreatorKinds((h) => h, () => {}), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  k.apply([root, node('aa.4', 'atelier:plinth@aa', [0, 0, 0], { scale: 500_000, solids: [[0, 0, 250, 250, 0, 0, 500, 3, 0]] })] as never, []); // 1 m at its kind's own size
  const d = k.next(layer, 1) as WorldDiff | null; apply(layer, d);
  const drawn = layer.model.entities.get(entityId('aa.4')) as unknown as Up & { def: string };
  assert.equal(drawn.s, 0.5);
  assert.match(JSON.stringify(layer.model.defs.get(drawn.def)), /"size":\[1,1,1\]|1000,1000,1000/);
});
