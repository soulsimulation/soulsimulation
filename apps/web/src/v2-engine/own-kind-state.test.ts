// #10974: a creator's own kind that shares its short name with a library kind, as a thing of the first picture (it has a size of
// its own): its state is the creator's definition's, and the page's two readers of state settle on it.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WorldModel } from '@souls/world-compiler';
import { CreatorKinds } from './creator-kinds.ts';
import { streamSnapshot } from './source/stream-scene.ts';
import { setKindFields, WorldState } from './world-state.ts';

const Q = 2 ** 30, bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const at = (id: string, kind: string, parent: string | null, extra: object = {}) => ({ id, kind, parent, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, at: null, ...extra });
type Said = { seq: number; diff: { upserts: { id: string }[]; defs: { ref: string }[] } } | null;
type Model = { defs: Map<string, unknown>; entities: Map<string, { id: string; def?: string; state?: Record<string, unknown> }> };

/** A page opened on one candle at 1.5 times its size; what each of eight passes says, and the state it is drawn in. */
function page(field: { n: number; default: boolean }, more: object = {}, change: object = {}) {
  setKindFields({ 'eden:candle': { lit: [28, 'bool', 0] } } as never);
  const kind = 'mine:candle@1220aaaabbbbcccc', shapes = [{ kind: 'box', at: [0, 200, 0], size: [200, 400, 200], color: '#aa3322' }, { kind: 'box', at: [0, 450, 0], size: [100, 100, 100], color: '#ffee88', when: 'state.lit' }];
  const entry = bytes({ format: 'souls-entry/1', kind: 'mine:candle', state: { lit: { type: 'bool', ...field } }, geometry: { bounds_mm: [300, 500, 300] }, looks: { shape: { gen: 'kit/2', shapes } } });
  const thing = at('b1', kind, 'w', { origin: 'e_00000b01', scale: 1_500_000, solids: [[0, 0, 150, 150, 0, 0, 500, 0, 0]], ...more });
  // the thing's record comes before its kind's: the order of a picture says nothing
  const nodes = [at('w', 'souls:world', null), thing, at('k1', 'souls:kind', 'w', { defines: kind, entry })] as never[];
  const scene = streamSnapshot(nodes, 'w'), model = new WorldModel({ constants: { ground: 'land' }, seed: 'own' }) as unknown as Model;
  for (const d of scene.defs) model.defs.set(d.ref, d);
  for (const e of scene.entities) model.entities.set(e.id, e as never);
  const layer = { seq: 1, fromStream: true, model }, world = new WorldState(), kinds = new CreatorKinds(), reader = new EventTarget();
  kinds.watch(world.watch(reader as never) as never);
  const tell = (m: object) => reader.dispatchEvent(Object.assign(new Event('message'), { data: m }));
  const put = (d: Said) => {
    if (!d) return 0;
    for (const x of d.diff.defs) model.defs.set(x.ref, x);
    for (const x of d.diff.upserts) model.entities.set(x.id, x);
    layer.seq = d.seq;
    return d.diff.upserts.length;
  };
  const passes = (from: number) => Array.from({ length: 8 }, (_, k) => put(world.next(layer as never, from + k) as Said) + put(kinds.next(layer as never, from + k) as unknown as Said));
  tell({ t: 'snapshot', s: { nodes, removed: [] } });
  const first = passes(0), state = () => model.entities.get('e_00000b01')!.state, then = { ...state() };
  tell({ t: 'part', p: { number: 0, from: 0, to: 1e6, nodes: [{ ...thing, ...change }], removed: [], samples: [] } });
  return { first, then, second: passes(20), now: state() };
}

for (const [what, field, more, change] of [
  ['lit from the start, where the library\'s is out', { n: 28, default: true }, {}, { fields: { 28: 0 } }],
  ['its field under another number', { n: 29, default: false }, { fields: { 29: 1 } }, { fields: { 29: 0 } }],
] as const) test(`an own candle with the library's name, ${what}: lit as its creator made it, told once`, () => {
  const p = page(field, more, change);
  assert.equal(p.then.lit, true);
  assert.deepEqual(p.first.slice(2), [0, 0, 0, 0, 0, 0], 'the two readers are quiet');
  assert.equal(p.now!.lit, false, 'put out');
  assert.deepEqual(p.second.slice(2), [0, 0, 0, 0, 0, 0]);
});

test('its colour is still told, and stays beside its state', () => {
  const p = page({ n: 28, default: true }, { tint: [['tint:whole', 0x8b0000]] }, { fields: { 28: 0 }, tint: [['tint:whole', 0x00008b]] });
  assert.deepEqual([p.then.lit, p.then.tint, p.now!.lit, p.now!.tint], [true, '#8b0000', false, '#00008b']);
  assert.deepEqual([...p.first.slice(2), ...p.second.slice(2)], Array(12).fill(0));
});
