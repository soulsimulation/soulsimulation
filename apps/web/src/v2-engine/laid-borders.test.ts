import { test } from 'node:test';
import assert from 'node:assert/strict';
import { borderOf, borderParams } from './laid-borders.ts';
import { CreatorKinds } from './creator-kinds.ts';
import { shapeFields } from './source/shape-fields.ts';
import type { NodeRec } from './source/source.ts';
import { picturesOf, thingsThen } from './things-then.ts';

test('#11141: a kind says how thick and how high its things stand along a line, and in which colour', () => {
  assert.deepEqual(borderOf({ border: { thick_mm: 800, high_mm: 1200 } }), { thick: 0.8, high: 1.2 });
  assert.deepEqual(borderOf({ border: { thick_mm: 100, high_mm: 900 }, parts: [{ color: 'red' }, { color: '#3f6b35' }], palette: { a: '#ffffff' } }), { thick: 0.1, high: 0.9, colour: '#3f6b35' });
  for (const border of [undefined, [800, 1200], { thick_mm: 800 }, { thick_mm: '800', high_mm: 1200 }, { thick_mm: 0, high_mm: 1200 }]) assert.equal(borderOf({ border }), undefined);
  assert.deepEqual(borderParams({ openings: [[4000, 2000], [1]] }), { gates: [{ at: 4, width: 2, leaf: false }] });
  assert.equal(borderParams({}), undefined);
});

type Up = { id: string; def: string; shape?: unknown; params?: Record<string, unknown> };
const S = 2 ** 30, still = { pos: [0, 0, 0] as [number, number, number], rot: [S, 0, 0, 0] as [number, number, number, number] };
const root = { id: 'r.1', kind: 'eden:world@1220ab', parent: null, ...still };
/** A thing laid along a line, its shape read as the page's reader and the history's read it from the world's record. */
const row = (kind: string, fields?: Record<number, unknown>) => { const rec: Pick<NodeRec, 'id' | 'kind' | 'parent' | 'pos' | 'rot' | 'openings'> = { id: 'ee.1', kind, parent: 'r.1', ...still }; shapeFields(rec, new Map<number, unknown>([[16, [[0, 0], [8000, 0]]], [17, 2000], ...Object.entries(fields ?? {}).map(([k, v]) => [Number(k), v] as [number, unknown])])); return rec; };
function page() {
  const k = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, Up>(), defs: new Map<string, unknown>() } };
  let at = 0;
  return { k, draw: () => {
    const d = k.next(layer as never, ++at) as { diff: { upserts: Up[]; defs: { ref: string }[] } } | null;
    for (const x of d?.diff.defs ?? []) layer.model.defs.set(x.ref, x);
    for (const u of d?.diff.upserts ?? []) layer.model.entities.set(u.id, u);
    return (d?.diff.upserts ?? []).filter((u) => u.id.endsWith('ee.1') || u.shape);
  } };
}

test('#11141: a creator\'s own hedge is drawn along its line, as thick and high as its kind says; without the word as before', () => {
  const entry = (border?: object) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'way:box_hedge', owner: 'thing', geometry: { bounds_mm: [2000, 900, 600], ...(border ? { border } : {}) } }));
  const own = (border?: object, fields?: Record<number, unknown>) => { const p = page(); p.k.apply([root, { id: 'k.1', kind: 'souls:kind@1220ab', parent: 'r.1', ...still, defines: 'way:box_hedge@1220cd', entry: entry(border) }, row('way:box_hedge@1220cd', fields)] as never, []); return p; };
  const p = own({ thick_mm: 600, high_mm: 900 }), [up] = p.draw();
  assert.match(up.def, /^core-garden-wall@/);
  assert.deepEqual(up.shape, { path: [[0, 0], [8, 0]], width: 2 }); assert.deepEqual(up.params, { height: 0.9, thickness: 0.6 });
  assert.deepEqual(p.draw(), [], 'drawn already');
  p.k.apply([row('way:box_hedge@1220cd', { 172: [[4000, 2000]] })] as never, []);
  assert.deepEqual(p.draw()[0].params, { gates: [{ at: 4, width: 2, leaf: false }], height: 0.9, thickness: 0.6 });
  assert.equal(own().draw()[0]?.shape, undefined, 'at its place, as every other kind of a creator\'s');
});

test('#11141: a hedge of the library is sent as it always was, and with its openings once it has some', () => {
  const p = page();
  p.k.apply([root, row('eden:hedge@1220ab')] as never, []);
  const [up] = p.draw();
  assert.match(up.def, /^core-hedge@/); assert.equal(up.params, undefined);
  p.k.apply([row('eden:hedge@1220ab', { 172: [[4000, 2000]] })] as never, []);
  assert.deepEqual(p.draw()[0].params, { gates: [{ at: 4, width: 2, leaf: false }] });
});

test('#11141: looking back, a hedge has the openings it had then, and one that was not touched is the same thing', () => {
  const world = (fields?: Record<number, unknown>) => new Map([root, row('eden:hedge@1220ab', fields)].map((n) => [n.id, n as unknown as NodeRec])), open = { 172: [[4000, 2000]] };
  const past = (then: Map<string, NodeRec>, now: Map<string, NodeRec>) => { const g = thingsThen(then, now); for (;;) { const r = g.next(); if (r.done) return [...r.value.values()].map((d) => d.same); } };
  const drawn = (then: Map<string, NodeRec>, now: Map<string, NodeRec>) => [...picturesOf(new Set(['ee.1']), then, now, { entities: new Map(), defs: { has: () => false }, resolvedDef: () => undefined } as never).values()].map((p) => p.e.params?.gates);
  assert.deepEqual([past(world(), world()), past(world(open), world(open))], [[], []]);
  assert.deepEqual([past(world(), world(open)), drawn(world(), world(open))], [[false], [undefined]], 'opened since: whole then');
  assert.deepEqual([past(world(open), world()), drawn(world(open), world())], [[false], [[{ at: 4, width: 2, leaf: false }]]], 'shut since: open then');
});
