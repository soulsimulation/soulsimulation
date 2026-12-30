// Looking back, whoever goes to a seat or a lying place gets there as they did: the history keeps one step a second of the way, so the last one before
// the contact may be most of a metre short, and the body sat down there in the air and jumped (a swing on 28 Dec: 0.62 m, 0.8 s before the contact).
import { globSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2History } from './history.ts';
import type { HistoryNode, HistorySample, HistoryTransition, Seeked } from './history-worker.ts';
import { waysIn, withWays } from './past-way-in.ts';
import { bodySlotsOf } from './take-bodies.ts';
import { DT, TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, ROOT = new URL('../../../../', import.meta.url), us = (s: number) => T0 + Math.round(s * 20) * TICK_US;
const node = (id: string, parent: string | null, pos: number[], at: number | null = null, more: Partial<HistoryNode> = {}): HistoryNode => ({ id, kind: parent === null ? 'souls:place@1' : 'souls:body@1', parent, slot: null, pos: pos as HistoryNode['pos'], rot: [Q, 0, 0, 0], at, ...more });
const eased = (u: number) => u * u * (3 - 2 * u);
type Way = { kind: string; off: number; side: number; starts: number; bend?: number; early?: true; seat?: number; atOnce?: true; cut?: number; walks?: true; moves?: 'goes' | 'put' | 'seats'; size?: number };
/** Somebody who goes from `off` m away, `side` rad round from the front of it, to the first place of a thing of Eden's `kind`, `starts` s on: the world's own way at
 *  any time (m), and what the history keeps of it, in bundles that start at `bundles` s and are `long` s long. `bend`: m off the line half way (`early`: only in the first half, a quarter in); `seat`: the
 *  thing stands so far from where the way ends; `atOnce`: the world moved them in with no way; `cut`: broken off then, s after the start;
 *  `walks`: they come walking, and go on into it without a stop; `moves`: the thing is on a course, or is put 3 cm on, while they go, or its place is on a course of its own;
 *  `size`: the thing is so many times as large as its kind, and has rows of its own that say its places, as the world gives them. */
function told({ kind, off, side, starts, bend = 0, early, seat = 0, atOnce, cut, walks, moves, size = 1 }: Way, bundles = [0], long?: number) {
  const [file] = globSync(`content/kinds/*/${kind}.json`, { cwd: ROOT }), bytes = readFileSync(new URL(file!, ROOT)), entry = JSON.parse(bytes.toString()), [slot] = Object.values(entry.slots) as { at_mm: number[]; posture: string; yaw_mdeg?: number }[];
  const yaw = (slot!.yaw_mdeg ?? 0) / 180_000 * Math.PI + side, to = [slot!.at_mm[0]! * size / 1000, 0, slot!.at_mm[2]! * size / 1000], from = [to[0]! + Math.sin(yaw) * off, 0, to[2]! + Math.cos(yaw) * off], takes = Math.max(.6, Math.ceil(1.5 * off / 1.4 * 20) / 20), contact = starts + takes;
  const at = (s: number) => { if (walks && s < starts) { const back = Math.min(1.5, starts - s) * 1.4 / off; return from.map((v, i) => v + (v - to[i]!) * back); } const u = Math.min(1, Math.max(0, (s - starts) / takes)), k = eased(u), b = bend * (early ? Math.max(0, Math.sin(2 * Math.PI * k)) : Math.sin(Math.PI * k)); return from.map((v, i) => v + (to[i]! - v) * k + (i ? 0 : b)); }, um = (p: number[]) => p.map((v) => Math.round(v * S));
  const rows: HistoryTransition[] = [], step = (s: number) => { const p = um(at(s)), t = us(s), was = um(at(s - .05)), speed = p.map((v, i) => (v - was[i]!) * 20) as [number, number, number]; rows.push({ at: t, nodes: [node('b.1', 'w.0', p, t, { speed })], removed: [], samples: [['b.1', 'w.0', null, t, p[0]!, 0, p[2]!, [Q, 0, 0, 0]] as HistorySample] }); };
  if (!atOnce) for (let s = starts + (walks ? -1.45 : .05), kept = -9; s < contact - .001; s += .05) if (kept < 0 || s - kept > .999) { step(s); kept = s; }
  rows.push({ at: us(contact + .05), nodes: [node('b.1', 't.1', [0, 0, 0], us(contact + .05), { slot: 1 })], removed: [], samples: [] });
  // somebody else turns on the spot every 0.3 s: the seconds are made whatever comes next
  for (let k = 1; k < 45; k++) rows.push({ at: us(k * .3 + .1), nodes: [node('b.2', 'w.0', [50 * S, 0, 0], null, { rot: [Q - k, 0, k, 0] })], removed: [], samples: [] });
  const thing = (x: number) => node('t.1', 'w.0', [x * S, 0, 0], null, { kind: `${entry.kind}@1`, ...(size !== 1 ? { scale: size * 1e6, slots: bodySlotsOf(entry).map(({ row }) => row.map((v, i) => (i > 0 && i < 4 ? v * size : v))) } : {}), ...(moves === 'goes' ? { course: new Uint8Array([160]) } : moves === 'seats' ? { seats: { 1: new Uint8Array([160]) } } : {}) }); if (moves === 'put') rows.push({ at: us(starts + .5), nodes: [thing(.03)], removed: [], samples: [] });
  rows.sort((a, b) => a.at - b.at);
  const move = { body: 'b.1', name: `souls:${slot!.posture}`, target: 't.1', start: us(starts), ends: [us(contact), us(contact + .4)], run: 'r.1' }, did = [{ at: us(starts), moves: [move], runEnds: [] }, ...(cut ? [{ at: us(starts + cut), moves: [{ ...move, ended: { at: us(starts + cut), how: 'stopped' } }], runEnds: [] }] : [])];
  const seeked = (seq: number, m: number): Seeked => {
    const k = bundles.filter((b) => us(b) <= m).length - 1, start = us(bundles[k]!), next = k + 1 < bundles.length ? us(bundles[k + 1]!) : null, end = long ? start + long * S : next ?? us(40);
    const nodes = new Map([node('w.0', null, [0, 0, 0], null, { seats: {} }), /* as the root of a real world says it: no place of it is on a course */ node('k.1', 'w.0', [0, 0, 0], null, { kind: 'souls:kind@1', defines: `${entry.kind}@1`, entry: new Uint8Array(bytes) }), thing(seat), node('b.1', 'w.0', um(at(0))), node('b.2', 'w.0', [50 * S, 0, 0])].map((n) => [n.id, n]));
    for (const t of rows) if (t.at <= start) for (const n of t.nodes) nodes.set(n.id, n);
    return { seq, at: m, start, length: end - start, next, nodes: [...nodes.values()], samples: [], gestures: did.filter((g) => g.at >= start && g.at < end), timeline: { from: start, transitions: rows.filter((t) => t.at > start && t.at < end) } } as Seeked;
  };
  return { at, contact, to, seeked };
}
/** What the page draws of them from `from` to `to` s, tick by tick; each window of `windows` read by the same page, one after the other. */
async function drawn(w: ReturnType<typeof told>, windows: [number, number][]) {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const worker = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) { queueMicrotask(() => worker.onmessage?.({ data: { t: 'seeked', s: structuredClone(w.seeked(m.seq, m.at)) } } as MessageEvent)); }, terminate() {} };
  const page = new V2History('/s/x/history/', () => worker as unknown as Worker, { rulesVersion: 'test/1' }), out: { s: number; p: readonly number[]; does: unknown }[] = [];
  for (const [from, to] of windows) for (const c of await page.chunks((T0 + from * S) / TICK_US, (T0 + to * S) / TICK_US, 200)) for (let k = 0; k < 20; k++) {
    const e = Object.entries(sampleTake(c.take as unknown as Take, k * DT).entities).find(([id]) => id.startsWith('v2_b_1'))![1]; out.push({ s: (c.fromTick * TICK_US - T0) / S + k * DT, p: e.p, does: e.activity });
  }
  return out;
}
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0]! - b[0]!, a[2]! - b[2]!);
const PLACES = [['a swing, from its front', 'swings', 1.66, 0], ['a chess table, walked to', 'chess_table', .8, .2, true], ['a bench, from its side', 'bench', 1.2, 1.3], ['a bed, to lie down', 'bed', .9, 0], ['a bench made larger, from its side', 'bench', 1.2, 1.3, undefined, 1.5]] as [string, string, number, number, true?, number?][];

for (const [what, kind, off, side, walks, size] of PLACES) test(`${what}: looking back, the body is on the world's own way at every tick, and in its place at the contact`, async () => {
  for (let k = 0; k < 20; k++) {
    const starts = 4 + k * .05, w = told({ kind, off, side, starts, walks, size }), all = await drawn(w, [[2, 9]]); assert.equal(all.length, 140);
    // (between two steps given back, three ticks apart, the page goes straight on: that much it may be off the eased way)
    for (const x of all) if (x.s <= w.contact + .001) assert.ok(apart(x.p, w.at(x.s)) < .015, `begun at ${starts.toFixed(2)} s, ${(x.s - w.contact).toFixed(2)} s from the contact: ${apart(x.p, w.at(x.s)).toFixed(3)} m from where it was`);
  }
});

test('the same moment is the same picture, played into or jumped into, also in the middle of the way and where a minute ends on it', async () => {
  for (const [what, kind, off, side, walks, size] of PLACES) for (const bundles of [[0], [0, 4.2], [0, 4.6], [0, 5], [0, 5.05], [0, 5.5]]) {
    const w = told({ kind, off, side, starts: 4.1, walks, size }, bundles), whole = await drawn(w, [[2, 9]]), at = `${what}, minutes from ${bundles} s`;
    // on in windows of a second, as a replay is read; and into 5 s from a page that has read nothing
    const on = await drawn(w, [[2, 3], [3, 4], [4, 5], [5, 6], [6, 7], [7, 8], [8, 9]]), into = await drawn(w, [[4, 9]]);
    assert.deepEqual(on, whole, `${at}: played`); assert.deepEqual(into, whole.slice(40), `${at}: jumped into`);
  }
});

test('what the history does not say is not made up: it is drawn as it was kept', () => {
  const way: Way = { kind: 'swings', off: 1.66, side: 0, starts: 4.1 }, ways = (w: ReturnType<typeof told>, at = 0, before?: number) => waysIn(w.seeked(1, us(at)), w.seeked(1, us(at)).next === null ? null : w.seeked(2, w.seeked(1, us(at)).next!), before === undefined ? null : w.seeked(0, us(before))).length;
  assert.equal(ways(told(way)), 1);
  assert.equal(ways(told({ ...way, bend: .1 })), 0, 'a way that bends');
  // two steps kept: the last one's line ends at the seat, the first is not on it
  const long = { ...way, off: 2.6 }; assert.equal(ways(told(long)), 1); assert.equal(ways(told({ ...long, bend: .4, early: true })), 0, 'a way that goes round something first');
  assert.equal(ways(told({ ...way, seat: .05 })), 0, 'the place is elsewhere');
  assert.equal(ways(told({ ...way, atOnce: true })), 0, 'the world put them there at once');
  assert.equal(ways(told({ ...way, cut: .9 })), 0, 'broken off on the way');
  assert.equal(ways(told({ ...way, moves: 'goes' })), 0, 'a boat, a carriage: its place moves');
  assert.equal(ways(told({ ...way, moves: 'seats' })), 0, 'its place is on a course of its own');
  assert.equal(ways(told({ ...way, moves: 'put' })), 0, 'the thing is put a little on meanwhile');
  // the world is kept again only an hour, or two seconds, after the way began: nothing of it goes on into that time
  for (const again of [3600, 7]) { const w = told(way, [0, again], 5); assert.equal(ways(w), 0, `a pause until ${again} s`); assert.equal(ways(w, again, 0), 0); }
  const w = told(way, [0, 5]); assert.equal(ways(w), 1, 'a minute that ends on the way, the next one after it'); assert.equal(ways(w, 5), 0, 'only its second half');
  // an older minute, without its moves, without speeds or without a timeline, is played as it is
  const s = told(way).seeked(1, us(0)), slow = { ...s, timeline: { ...s.timeline!, transitions: s.timeline!.transitions.map((t) => ({ ...t, nodes: t.nodes.map(({ speed: _, ...n }) => n) })) } };
  for (const old of [{ ...s, gestures: undefined }, slow, { ...s, timeline: undefined }] as Seeked[]) assert.equal(withWays(old, waysIn(old, null, null)), old);
});
