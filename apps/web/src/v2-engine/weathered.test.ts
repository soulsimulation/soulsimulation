// #11553: how worn and how overgrown a thing looks goes from its field to the look's `state.weathered`: a creator's own
// kind and one of the world's own things, beside its colour and its kind's state, and away again with the undo.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { shapeFields } from './source/shape-fields.ts';
import { drawnState, WorldState, type LayerLike, type WorldDiff } from './world-state.ts';

const Q = 2 ** 30, ID: [number, number, number, number] = [Q, 0, 0, 0];
type Up = { id: string; state?: Record<string, unknown> };
const node = (id: string, kind: string, extra = {}) => ({ id, kind, parent: 'root', pos: [1_000_000, 0, 2_000_000], rot: ID, slot: null, ...extra });
const root = { ...node('root', 'souls:world'), parent: null, pos: [0, 0, 0] };
const apply = (l: { seq: number; model: { entities: Map<string, unknown>; defs?: Map<string, unknown> } }, d: WorldDiff | null) => {
  if (!d) return;
  l.seq = d.seq;
  for (const def of (d.diff as { defs?: { ref: string }[] }).defs ?? []) l.model.defs?.set(def.ref, def);
  for (const e of d.diff.upserts as Up[]) l.model.entities.set(e.id, e);
};

test('the field is read as it is written, and none for a thing without it', () => {
  const read = (f: [number, unknown][]) => { const rec: { weathered?: number[] } = {}; shapeFields(rec, new Map(f)); return rec.weathered; };
  assert.deepEqual([read([[175, [60n, 20]]]), read([[175, []]]), read([])], [[60, 20], [], undefined]);
});

test('a thing of a creator\'s own kind is drawn worn and overgrown, with its colour, and new again once undone', () => {
  const KIT = { format: 'souls-entry/1', kind: 'atelier:bath', owner: 'thing', geometry: { bounds_mm: [600, 900, 600], parts: [{ kind: 'cyl', at: [0, 400, 0], r: 80, h: 800, tint: 'stone' }], palette: { stone: '#9a9488' } } };
  const k = new CreatorKinds((h) => h, () => {}), layer = { seq: 1, model: { entities: new Map<string, unknown>(), defs: new Map<string, unknown>() } };
  const step = (...nodes: unknown[]) => { k.apply(nodes as never, []); const d = k.next(layer as never, 1) as WorldDiff | null; apply(layer, d); return d; };
  const bath = (extra = {}) => node('aa.3', 'atelier:bath@aa', extra), state = () => (layer.model.entities.get(entityId('aa.3')) as Up).state;
  step(root, node('kb', 'souls:kind', { defines: 'atelier:bath@aa', entry: new TextEncoder().encode(JSON.stringify(KIT)) }), bath());
  assert.equal(state()?.weathered, undefined, 'one nobody weathered is sent as before');
  step(bath({ weathered: [60, 20], tint: [['tint:whole', 0xff0000]] }));
  assert.deepEqual(state(), { tint: '#ff0000', weathered: '60 20' });
  assert.equal(step(bath({ weathered: [60, 20], tint: [['tint:whole', 0xff0000]] })), null, 'drawn so: nothing more');
  step(bath({ weathered: [], tint: [['tint:whole', 0xff0000]] }));
  assert.equal(state()?.weathered, '');
});

test('one of the world\'s own too, beside what its kind shows', () => {
  const l = { seq: 1, model: { entities: new Map<string, unknown>([['e_cup', { id: 'e_cup', in: { parent: 'world' }, p: [1, 0, 2], r: 0 }]]), state: {} } };
  const ws = new WorldState(), see = (...nodes: unknown[]) => { ws.receive({ t: 'part', p: { number: 1, from: 0, to: 500_000, nodes, removed: [], samples: [] } } as never); const d = ws.diff(l as unknown as LayerLike, 0); apply(l, d); return d; };
  assert.equal(see(root, node('c.1', 'eden:cup', { origin: 'e_cup' })), null);
  assert.ok(see(node('c.1', 'eden:cup', { origin: 'e_cup', weathered: [100, 70] })));
  assert.equal((l.model.entities.get('e_cup') as Up).state?.weathered, '100 70');
  assert.deepEqual(drawnState({ open: true, weathered: '100 70' }, { state: { open: { type: 'bool' } } }), { weathered: '100 70', open: true });
});
