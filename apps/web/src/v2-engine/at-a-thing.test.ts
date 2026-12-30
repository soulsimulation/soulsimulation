// #11938: from the world's words to the drawn body: who drinks at an outlet has the mouth sent to it, who looks where a thing keeps its books
// reads one until that act ends and has empty hands again, and everything that is done with a thing in the hand stays as it was.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import { propFor } from '../../../../mars/viewer/app/engine-view/activity-poses.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge, entityOf } from './bridge.ts';
import { entrySays, pointsIn, setKindEntries } from './kind-entries.ts';
import { TICK_US } from './takes.ts';

const T0 = 1_000_000_000_000, S = 1_000_000, Q = 2 ** 30;
// Kinds of a creator's own, none of the library's names: the page may go by nothing but what their entries say.
const entry = (o: object) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', geometry: { bounds_mm: [500, 1200, 500] }, ...o }));
setKindEntries(new Map([
  ['own:spring', entry({ kind: 'own:spring', points: { mouth: { role: 'outlet', at_mm: [0, 1100, -50] }, knob: { role: 'contact', at_mm: [0, 1060, -120] } } })],
  ['own:shelf', entry({ kind: 'own:shelf', points: { row: { role: 'grip', at_mm: [0, 1100, 150] } }, stock: { volumes: { kind: 'own:old_book' } } })],
  ['own:rack', entry({ kind: 'own:rack', points: { row: { role: 'grip', at_mm: [0, 1100, 150] } }, stock: { jars: { kind: 'own:jar' } } })],
  ['own:mug', entry({ kind: 'own:mug', points: { mouth: { role: 'outlet', at_mm: [0, 90, 0] } } })],
]));
const node = (id: string, kind: string, parent: string | null, pos = [0, 0, 0], extra: object = {}) => ({ id, kind, parent, slot: null, pos, rot: [Q, 0, 0, 0], at: null, ...extra });
const NODES = [node('world', 'souls:place@1', null), node('one', 'souls:body@1', 'world', [0, 0, 700_000], { soul: 's', at: T0 }), node('spring', 'own:spring@1', 'world'),
  node('shelf', 'own:shelf@1', 'world'), node('rack', 'own:rack@1', 'world')], MUG = node('mug', 'own:mug@1', 'one', [0, 0, 0], { slot: 7 });
type Move = { name: string; target: string; contact?: string; from: number; ends: number[]; ended?: number };
/** What is drawn at second `at` of a world in which the body makes these moves in one act that ends at `over`, a mug in its hand or nothing, or until it is `lost`. */
function drawn(moves: Move[], over: number, holds = false, lost?: number) {
  const bridge = new V2Bridge({ rulesVersion: 'test/1' });
  bridge.receive({ t: 'snapshot', s: { nodes: holds ? [...NODES, MUG] : NODES, removed: [] } } as never);
  const rec = (m: Move, ended?: number) => ({ body: 'one', name: m.name, run: 'act', target: m.target, ...(m.contact ? { contact: m.contact } : {}), limbs: ['souls:hand-right', 'souls:voice'], start: T0 + m.from * S, ends: m.ends.map((s) => T0 + s * S), ...(ended === undefined ? {} : { ended: { at: T0 + ended * S, how: 'interrupted' } }) });
  const chunks = new Map<number, (typeof bridge.view.takes.chunks)[number]>(); // (the page itself keeps only the newest)
  for (let s = 0; s < 20; s += .5) { bridge.receive({ t: 'part', p: { number: s * 2, from: T0 + s * S, to: T0 + (s + .5) * S, nodes: lost !== undefined && lost >= s && lost < s + .5 ? [{ ...MUG, parent: 'world', slot: null, at: T0 + lost * S }] : [], removed: [], samples: [],
    moves: [...moves.filter((m) => m.from >= s && m.from < s + .5).map((m) => rec(m)), ...moves.filter((m) => m.ended !== undefined && m.ended >= s && m.ended < s + .5).map((m) => rec(m, m.ended))],
    ...(over >= s && over < s + .5 ? { runEnds: [{ body: 'one', run: 'act', at: T0 + over * S }] } : {}) } } as never); for (const c of bridge.view.takes.chunks) chunks.set(c.fromTick, c); }
  return (at: number) => {
    const tick = (T0 + at * S) / TICK_US, c = [...chunks.values()].reverse().find((x) => x.fromTick <= tick && tick < x.toTick)!; assert.ok(c, `a take holds ${at} s`);
    const e = Object.entries(sampleTake(c.take as Take, at - (c.fromTick * TICK_US - T0) / S).entities).find(([k]) => k.startsWith(entityOf('one')))![1] as unknown as { activity: string; yaw: number; state: Record<string, unknown> };
    return { activity: e.activity, yaw: e.yaw, prop: propFor(e.activity, (e.state.prop ?? undefined) as string | undefined), sips: !!e.state.consumeMove, broken: (e.state.consumeMove as { ended?: { at: number } } | undefined)?.ended?.at, span: e.state.gestureSpan as { activity: string; meets?: { contact: number; leaves: number; end: number; at?: number[] } } | undefined };
  };
}
const sip = (o: Partial<Move> = {}): Move => ({ name: 'souls:consume@1', target: 'spring', contact: 'mouth', from: 2, ends: [2.8, 4, 4.6], ...o });

test('who drinks at an outlet has the mouth sent to it by the world\'s own times, and no hand to the mouth', () => {
  const at = drawn([sip()], 4.6), there = at(3.4);
  assert.equal(at(1).activity, 'idle'); assert.equal(there.activity, 'drink-at'); assert.equal(there.sips, false); assert.equal(at(6).activity, 'idle');
  assert.deepEqual(there.span?.meets, { contact: T0 + 2.8 * S, leaves: T0 + 4 * S, end: T0 + 4.6 * S, at: [0, 1.1, -.05] });
  const cut = drawn([sip({ ended: 3 })], 3); assert.equal(cut(2.5).activity, 'drink-at'); assert.equal(cut(3.6).activity, 'idle', 'broken off, it stands up');
});

test('a sip from a thing in the hand, and a bite at a point that is no outlet, still go to the mouth by hand', () => {
  for (const o of [{ target: 'mug' }, { contact: 'knob' }, { contact: undefined }]) { const m = drawn([sip(o)], 4.6, o.target === 'mug')(3.4); assert.deepEqual([m.activity, m.sips], ['idle', true], JSON.stringify(o)); }
});

test('a sip that is broken off as its mug leaves the hand ends there, though the mug\'s drinking point is an outlet too', () => {
  const at = drawn([sip({ target: 'mug', ended: 3.2 })], 3.2, true, 3.2);
  assert.deepEqual([at(3).activity, at(3.4).activity, at(3.4).broken], ['idle', 'idle', T0 + 3.2 * S]);
});

test('who looks where a thing keeps its books reads one until the act ends, and then the hands are empty', () => {
  const look: Move = { name: 'souls:look@1', target: 'shelf', contact: 'row', from: 2, ends: [2.4, 3.5] }, at = drawn([look], 13);
  for (const s of [2.5, 6, 12.5]) assert.deepEqual([at(s).activity, at(s).prop], ['read', 'book'], `${s} s`);
  assert.ok(Math.abs(Math.sin(at(6).yaw) + 1) < 1e-3, `it reads before the shelf, which is that way: ${at(6).yaw}`);
  assert.deepEqual([at(1).prop, at(14).activity, at(14).prop], [null, 'idle', null], 'before and after there is none');
  // the hand goes back to the shelf at the end of it, and the book is not in it
  const back = drawn([look, { name: 'souls:slide@1', target: 'shelf', contact: 'row', from: 12, ends: [12.5, 13.5, 14] }], 14);
  assert.equal(back(11).activity, 'read'); assert.equal(back(13).prop, null); assert.equal(back(15).activity, 'idle');
  // a hand that holds something is not empty: no book is put beside its mug
  assert.deepEqual([drawn([look], 13, true)(6).activity, drawn([look], 13, true)(6).prop], ['idle', 'cup']);
});

test('a look at a thing that keeps none, or one that names no place of it, is a look', () => {
  for (const o of [{ target: 'rack', contact: 'row' }, { target: 'shelf' }, { target: 'shelf', contact: '$arg' }]) {
    const at = drawn([{ name: 'souls:look@1', from: 2, ends: [2.4, 3.5], ...o }], 13); assert.deepEqual([at(3).activity, at(3).prop, at(8).activity], ['look', null, 'idle'], JSON.stringify(o));
  }
});

test('#11938: what a kind\'s entry says is read in one place: nothing while the page has none, empty from a malformed one', () => {
  const says = (text: string) => entrySays(new TextEncoder().encode(text));
  assert.equal(entrySays(undefined), undefined);
  for (const text of ['', '{"points":', 'null']) assert.deepEqual(says(text), {}, text);
  assert.deepEqual([...pointsIn(undefined)], []);
  for (const points of [null, 5, 'x', []]) assert.deepEqual([...pointsIn({ points })], [], String(points));
  assert.deepEqual([...pointsIn(says('{"points":{"a":{"role":"grip","at_mm":[1,2,3]},"b":null,"c":{"role":"grip","at_mm":[1,2]},"d":{"at_mm":[1,2,3]},"e":{"role":"grip","at_mm":[1,"2",3]}}}'))], [['a', { role: 'grip', at: [1, 2, 3] }]]);
});
