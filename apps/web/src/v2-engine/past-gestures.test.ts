// #10286: what a Soul did with itself is drawn when looking back: the gestures of a past window are the live page's of the same seconds.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2History } from './history.ts';
import { gesturesOf } from './history-nodes.ts';
import { gestureEvent, type Gestures } from './source/move-record.ts';
import { TICK_US, TICKS, type RecordedChunk } from './takes.ts';
import { V2Bridge } from './bridge.ts';
import type { Seeked } from './history-worker.ts';
import type { NodeRec } from './source/source.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, scope = new Uint8Array(16).fill(7), id = (n: number) => [scope, n], key = (n: number) => `${'07'.repeat(16)}.${n}`;
const text = (s: string) => new TextEncoder().encode(s);
const place = { id: key(0), kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null } as unknown as NodeRec;
const bench = { ...place, id: key(9), kind: 'fixture:bench@1', parent: key(0), pos: [1 * S, 0, 0], slots: [[0, 0, 450, 0]] } as unknown as NodeRec;
const body = { ...place, id: key(7), kind: 'souls:body@1', parent: key(0), at: T0 } as NodeRec;

/** The record's events of a move and of a run that ends early, at `at` seconds. */
type Ev = [at: number, type: string, fields: Map<number, unknown>];
const move = (at: number, name: string, seconds: number, run: number): Ev => [at, 'souls:form-move', new Map<number, unknown>([[1, id(run)], [3, new Map<number, unknown>([[1, id(7)], [2, text(name)], [7, T0 + at * S], [8, [T0 + (at + seconds) * S]]])]])];
const cut = (at: number, run: number): Ev => [at, 'souls:form-ended', new Map<number, unknown>([[1, id(run)], [2, id(7)], [3, text('cancelled')]])];
const EVENTS: Ev[] = [move(5, 'souls:cheer', 4, 101), move(20, 'souls:wave', 8, 102), cut(22, 102), move(40.3, 'souls:nod', 1, 103), move(58, 'souls:cheer', 6, 104), move(59, 'souls:wave', 1, 105), move(68, 'souls:sit', 1, 106), [41, 'souls:said', new Map()], [42, 'souls:form-move', new Map()]];
/** A decoded history bundle: its view's records, each with its time and its events. */
const bundle = (events: Ev[]) => new Map<number, unknown>([[6, new Map<number, unknown>([[8, events.map(([at, type, fields]) => new Map<number, unknown>([[2, T0 + at * S], [8, [new Map<number, unknown>([[1, type], [2, fields]])]]]))]])]]);

/** The body in the bench's seat from half way through its sit. */
const SEATED = 68.5, seated = { ...body, parent: bench.id, slot: 0, pos: [0, 0, 0], at: T0 + SEATED * S } as unknown as NodeRec;
/** What the body does (`where`: and all that is drawn of it, but not when its records were read) at each 50 ms of `from` to `to` seconds. */
function doing(chunks: Iterable<RecordedChunk>, from: number, to: number, where = false): string[] {
  const all = [...chunks], out: string[] = [];
  for (let i = 0; i < (to - from) * 20; i++) { const t = T0 + (from + i / 20) * S, tick = t / TICK_US, c = all.find((x) => x.fromTick <= tick && tick < x.toTick);
    const es = c && sampleTake(c.take as unknown as Take, (t - c.fromTick * TICK_US) / 1e6).entities; out.push(String(es ? (Object.values(es)[0] as { activity?: string; p: number[] } | undefined)?.activity ?? null : 'no chunk') + (where && es ? ` ${JSON.stringify(Object.values(es)[0], (k, v) => k === 'observedAt' ? undefined : v)}` : '')); }
  return out;
}
/** The live page: a part each half second. */
function live(): RecordedChunk[] {
  const b = new V2Bridge({ rulesVersion: 'fixture' }, undefined, TICKS), got = new Map<number, RecordedChunk>();
  b.receive({ t: 'snapshot', s: { nodes: [place, bench, body], removed: [] } } as never);
  for (let at = 0; at < 80; at += .5) { const did: Gestures = { moves: [], runEnds: [] }; for (const [t, type, f] of EVENTS) if (at < t && t <= at + .5) gestureEvent(did, type, f, T0 + t * S);
    b.receive({ t: 'part', p: { number: at * 2, from: T0 + at * S, to: T0 + (at + .5) * S, nodes: at ? at < SEATED && SEATED <= at + .5 ? [seated] : [] : [place, bench, body], removed: [], samples: [], ...did } }); for (const c of b.view.takes.chunks) got.set(c.fromTick, c); }
  return [...got.values()];
}
const reader = () => {
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const n = Math.min(2, Math.floor((m.at - T0) / (60 * S))), start = T0 + n * 60 * S; // bundles of a minute
    const s: Seeked = { seq: m.seq, at: m.at, start, length: 60 * S, next: n < 2 ? start + 60 * S : null, nodes: [place, bench, n < 2 ? body : seated], samples: [], timeline: { from: start, transitions: n === 1 ? [{ at: T0 + SEATED * S, nodes: [seated], removed: [], samples: [] }] : [] }, gestures: gesturesOf(bundle(EVENTS.filter(([at]) => Math.floor(at / 60) === n))) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent)); }, terminate() {} };
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }), at = T0 / TICK_US;
  return { stop: () => h.stop(), past: (from: number, to: number) => h.chunks(at + from * TICKS, at + to * TICKS, to - from) };
};

test('a cheer, a wave cut short and a nod are drawn in the past as they were live', async () => {
  const h = reader(), then = doing(live(), 0, 70), now = doing(await h.past(0, 70), 0, 70); h.stop();
  const change = then.findIndex((x, i) => x !== now[i]); assert.equal(change, -1, `at ${change / 20} s: live ${then[change]}, past ${now[change]}`);
  assert.deepEqual([6, 10, 21, 23, 40.5, 42, 61].map((at) => now[at * 20]), ['cheer', 'idle', 'wave', 'idle', 'nod', 'idle', 'cheer']);
});

test('a sit glides onto the seat in the past as it did live', async () => {
  const h = reader(), then = doing(live(), 66, 75, true), now = doing(await h.past(66, 75), 66, 75, true); h.stop();
  assert.deepEqual(now, then); assert(now.filter((x) => x.startsWith('sit') && x.includes('"seatMove"')).length > 20, 'on the glide of its sit');
});

test('looking into the middle of a gesture draws it from there, looking past it draws none', async () => {
  const h = reader(), at = async (from: number) => doing(await h.past(from, from + 2), from, from + .1)[0];
  assert.deepEqual([await at(7), await at(12), await at(24)], ['cheer', 'idle', 'idle']);
  await h.past(50, 56); assert.equal(await at(62), 'cheer', 'one that began in the minute before, which was read'); assert.equal(await at(66), 'idle'); h.stop();
});

test('an event that is none of these, or that cannot be read, says nothing', () => {
  assert.deepEqual(gesturesOf(bundle(EVENTS)).map((g) => [(g.at - T0) / S, g.moves.length, g.runEnds.length]), [[5, 1, 0], [20, 1, 0], [22, 0, 1], [40.3, 1, 0], [58, 1, 0], [59, 1, 0], [68, 1, 0]]);
  assert.deepEqual([gesturesOf(new Map()), gesturesOf(null)], [[], []]);
});
