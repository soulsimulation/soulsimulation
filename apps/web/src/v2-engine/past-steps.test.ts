// #10161: looking back, a walker goes on evenly whatever else happens beside it. The history keeps about one step a second of a body
// under way, some of them 1.15 s apart, and a second of the past is made a moment after its end: each step is handed on with the next.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2History } from './history.ts';
import type { HistoryNode, HistoryTransition, Seeked } from './history-worker.ts';
import { DT, TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, SPEED = 1.2; // m/s
const node = (id: string, parent: string | null, x = 0, at: number | null = null, slot: number | null = null): HistoryNode => ({ id, kind: parent === null ? 'souls:place@1' : 'souls:body@1', parent, slot, pos: [x, 0, 0], rot: [Q, 0, 0, 0], at });
/** What the history says of the walker at `s` seconds: a step, or where it stopped (`stop`: a walk that ended has no time of its own). */
type Said = { s: number; x: number; stop?: true };
/** Steps `apart` seconds from each other, from `from` to `to` at SPEED, `x` metres on at `from`. */
const walk = (from: number, to: number, apart: number, x = 0): Said[] => Array.from({ length: Math.floor((to - from) / apart + 1e-6) + 1 }, (_, k) => ({ s: from + k * apart, x: x + k * apart * SPEED }));

/** The walker's place at every tick of a look back at the first `seconds`, and how many bodies are there, in bundles that start at `bundles` (s). `beside`: when somebody else
 *  turns on the spot; `also`: other changes. `goes`: its place at any time: a bundle begins with where it was 0.15 s before, a step that no bundle tells. */
async function past(said: Said[], beside: number[], seconds: number, bundles = [0], also: HistoryTransition[] = [], goes?: (s: number) => number) {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const asked: number[] = [], us = (s: number) => T0 + Math.round(s * S), step = (w: Said) => node('b.1', 'w.0', Math.round(w.x * S), w.stop ? null : us(w.s));
  const changes: HistoryTransition[] = [
    ...beside.map((s, k) => ({ at: us(s), nodes: [{ ...node('b.2', 'w.0', 50 * S), rot: [Q - k, 0, k, 0] as HistoryNode['rot'] }], removed: [], samples: [] })),
    ...said.map((w) => ({ at: us(w.s), nodes: [step(w)], removed: [], samples: w.stop ? [] : [['b.1', 'w.0', null, us(w.s), Math.round(w.x * S), 0, 0]] as Seeked['samples'] })), ...also].sort((a, b) => a.at - b.at);
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    asked.push((m.at - T0) / S);
    const k = bundles.filter((b) => us(b) <= m.at).length - 1, start = us(bundles[k]), next = k + 1 < bundles.length ? us(bundles[k + 1]) : null, end = next ?? us(seconds + 20);
    const nodes = new Map([node('w.0', null), node('b.1', 'w.0'), node('b.2', 'w.0', 50 * S)].map((n) => [n.id, n]));
    for (const t of changes) if (t.at <= m.at) for (const n of t.nodes) nodes.set(n.id, n);
    if (goes && k) nodes.set('b.1', step({ s: bundles[k] - 0.15, x: goes(bundles[k] - 0.15) }));
    const s: Seeked = { seq: m.seq, at: m.at, start, length: end - start, next, nodes: [...nodes.values()], samples: [], timeline: { from: m.at, transitions: changes.filter((t) => t.at > m.at && t.at < end) } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const chunks = await new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }).chunks(T0 / TICK_US, (T0 + seconds * S) / TICK_US, 200);
  assert.equal(chunks.length, seconds, 'every second');
  const x: number[] = [], there: number[] = [];
  for (const c of chunks) for (let k = 0; k < 20; k++) {
    const all = Object.entries(sampleTake(c.take as unknown as Take, k * DT).entities);
    x.push(all.find(([id]) => id.startsWith('v2_b_1'))![1].p[0]); there.push(all.length);
  }
  return { x, there, asked };
}
/** The furthest it goes in one tick, and the furthest it is from where it walked. */
const most = (x: number[]) => Math.max(...x.slice(1).map((v, i) => Math.abs(v - x[i]))), off = (x: number[], at: (s: number) => number) => Math.max(...x.map((v, i) => Math.abs(v - at(i / 20))));
const TICK_M = SPEED / 20 + 0.01;

for (const [what, beside] of [
  ['another Soul turns just before each step', walk(1.08, 20, 1.1).map((w) => w.s)],
  ['another Soul does something every tick', Array.from({ length: 400 }, (_, k) => k / 20 + 0.01)],
  ['it is alone', []],
] as const) test(`a walker with a step every 1.1 s goes on evenly while ${what}`, async () => {
  const { x } = await past(walk(0, 20, 1.1), [...beside], 12);
  assert.ok(most(x) <= TICK_M, `at ${SPEED} m/s: ${most(x).toFixed(2)} m in one tick`);
  assert.ok(off(x, (s) => s * SPEED) <= TICK_M, `${off(x, (s) => s * SPEED).toFixed(2)} m from where it walked`);
});

test('and on into the next bundle, which is read as often as before', async () => {
  // its last step in the first bundle is at 5.5 s, its next at 6.6 s: the second from 5 to 6 is made before that, by what happens beside it
  for (const edge of [6, 5.95, 6.35, 6.55]) for (const goes of [undefined, (s: number) => s * SPEED]) {
    const { x, asked } = await past(walk(0, 20, 1.1), walk(0.33, 20, 0.33).map((w) => w.s), 10, [0, edge], [], goes);
    assert.ok(most(x) <= TICK_M && off(x, (s) => s * SPEED) <= TICK_M, `bundles that meet at ${edge} s${goes ? ', the second with a step of its own' : ''}: ${most(x).toFixed(2)} m in one tick`);
    assert.deepEqual(asked, [0, edge]);
  }
});

test('it stops where it stopped and stands until it walks again', async () => {
  // it stops at 6.4 s, 0.9 s after its last step
  const there = 6.4 * SPEED, { x } = await past([...walk(0, 5.5, 1.1), { s: 6.4, x: there, stop: true }, ...walk(9.3, 20, 1.15, there)], walk(0.2, 20, 0.2).map((w) => w.s), 12);
  assert.ok(most(x) <= TICK_M, `${most(x).toFixed(2)} m in one tick`);
  assert.ok(off(x, (s) => (Math.min(s, 6.4) + Math.max(0, s - 9.3)) * SPEED) <= TICK_M);
});

test('it walks through a door as it walks in the open: there its place is told in the frame of the room', async () => {
  const room: HistoryTransition = { at: T0 + S / 2, nodes: [{ ...node('w.9', 'w.0', 4 * S), kind: 'souls:place@1' }], removed: [], samples: [] }, us = (s: number) => T0 + Math.round(s * S);
  const inside = (s: number, at = s): HistoryTransition => { const p = Math.round((s * SPEED - 4) * S); return { at: us(s), nodes: [{ ...node('b.1', 'w.9', 0, us(at)), pos: [p, 0, 0] }], removed: [], samples: at === s ? [['b.1', 'w.9', null, us(s), p, 0, 0]] : [] }; };
  // its first record inside is a step (5.5 s), or comes between two (4.9 s: the time in it is still its last step's)
  for (const first of [inside(5.5), inside(4.9, 4.4)]) {
    const { x } = await past(walk(0, 4.4, 1.1), walk(0.2, 20, 0.2).map((w) => w.s), 10, [0], [room, first, ...walk(first.at === us(5.5) ? 6.6 : 5.5, 20, 1.1).map((w) => inside(w.s))]);
    assert.ok(most(x) <= TICK_M && off(x, (s) => s * SPEED) <= TICK_M, `in at ${(first.at - T0) / S} s: ${most(x).toFixed(2)} m in one tick, ${off(x, (s) => s * SPEED).toFixed(2)} m off`);
  }
});

test('who comes in the very moment of a step is not there a second early', async () => {
  const comes: HistoryTransition = { at: T0 + 5.5 * S, nodes: [node('b.3', 'w.0', 60 * S), node('b.1', 'w.0', Math.round(5.5 * SPEED * S), T0 + 5.5 * S)], removed: [], samples: [['b.1', 'w.0', null, T0 + 5.5 * S, Math.round(5.5 * SPEED * S), 0, 0]] };
  const { x, there } = await past(walk(0, 20, 1.1).filter((w) => Math.abs(w.s - 5.5) > 0.01), [], 9, [0], [comes]);
  assert.ok(most(x) <= TICK_M, `${most(x).toFixed(2)} m in one tick`);
  assert.deepEqual([there[4.95 * 20], there[6 * 20]], [2, 3]);
});

test('no step is made up: one whose next step the history does not have stands at its last', async () => {
  // under way at 4.4 s, then nothing for 5 s: too long for a walk
  const { x } = await past([...walk(0, 4.4, 1.1), ...walk(9.4, 20, 1.1, 9)], walk(0.2, 20, 0.2).map((w) => w.s), 9);
  assert.ok(x.slice(4.4 * 20).every((v) => Math.abs(v - 4.4 * SPEED) < 0.001), 'it stands until then');
});

/** A chair `x` metres on, and the walker's record on it (or beside it again) at `s` seconds: its time is that of its last step, at `last`. */
const chair = (x: number): HistoryTransition => ({ at: T0 + S / 2, nodes: [{ ...node('t.1', 'w.0', Math.round(x * S)), kind: 'souls:chair@1', slots: [[1, 0, 460, 0, 0, 1]] }], removed: [], samples: [] });
const sits = (s: number, last: number): HistoryTransition => ({ at: T0 + Math.round(s * S), nodes: [node('b.1', 't.1', 0, T0 + Math.round(last * S), 1)], removed: [], samples: [] });
const rises = (s: number, last: number, x: number): HistoryTransition => ({ at: T0 + Math.round(s * S), nodes: [node('b.1', 'w.0', Math.round(x * S), T0 + Math.round(last * S))], removed: [], samples: [] });

test('who sits down or gets up in the very moment a bundle begins does it then, not at its last step before', async () => {
  const beside = walk(0.2, 20, 0.2).map((w) => w.s), at = 6 * SPEED;
  for (const [what, said, also] of [
    ['sits down', walk(0, 5.5, 1.1), [chair(at), sits(6, 5.5)]],
    ['gets up', walk(0, 3.3, 1.1), [chair(4 * SPEED), sits(4, 3.3), rises(6, 3.3, at)]],
  ] as const) {
    const [cut, whole] = [await past(said, beside, 10, [0, 6], [...also]), await past(said, beside, 10, [0], [...also])];
    assert.deepEqual(cut.x, whole.x, `it ${what}: the same as inside a bundle`);
    assert.ok(cut.x.slice(0, 6 * 20).every((v) => Math.abs(v - at) > 0.5) && cut.x.slice(6 * 20 + 1).every((v) => Math.abs(v - at) < 0.001), `it ${what} at 6 s`);
  }
});

test('a place somebody takes is no next step: nobody is on the way to it before the second it is taken in', async () => {
  // a place to stand in: into a seat the page draws no way at all
  const entry = new TextEncoder().encode(JSON.stringify({ owner: 'thing', slots: { place: { admits: 'body', posture: 'stand', at_mm: [0, 0, 0], yaw_mdeg: 0 } } })), stand = chair(6 * SPEED);
  stand.nodes = [{ ...node('k.1', null), kind: 'souls:kind@1', defines: 'fixture:step@1', entry }, { ...stand.nodes[0], kind: 'fixture:step@1', slots: [[1, 0, 0, 0, 0, 1]] }];
  const { x } = await past(walk(0, 5.5, 1.1), walk(0.2, 20, 0.2).map((w) => w.s), 10, [0], [stand, sits(6.5, 5.5)]), said = x.slice(5.5 * 20, 7 * 20).map((v) => v.toFixed(2)).join(' ');
  assert.ok(x.slice(5.5 * 20, 6 * 20).every((v) => Math.abs(v - 5.5 * SPEED) < 0.001) && x.slice(6.5 * 20 + 1).every((v) => Math.abs(v - 6 * SPEED) < 0.001), said);
});
