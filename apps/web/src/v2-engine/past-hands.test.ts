// #10151: looking back, the hands of those who hold a load together are where the page had them live, on every frame of the hold.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { carryPageAt } from './carry-page.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { CarriedParts } from './take-parts.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, PART = 500_000, END = 12 * S;
type V3 = [number, number, number];
type R4 = [number, number, number, number];
const node = (id: string, parent: string | null, extra: object = {}) =>
  ({ id, kind: 'souls:place@1', parent, slot: null, pos: [0, 0, 0] as V3, rot: [Q, 0, 0, 0] as R4, at: null, ...extra });
/** Two take a sheet at 2.13 s, walk with it while it turns until 7 s, hold it, and one lets go at 9.27 s: between two ticks each time. */
const HOLD = 2 * S + 130_000, WALK = 4 * S, STOP = 7 * S, GO = 9 * S + 270_000;
const x = (t: number) => Math.min(Math.max(t - WALK, 0), STOP - WALK);
const turned = (t: number): R4 => { const a = x(t) / (STOP - WALK) * Math.PI / 4; return [Math.round(Math.cos(a) * Q), 0, Math.round(Math.sin(a) * Q), 0]; };
const members = ['b.1', 'b.2'].map((body, i) => ({ role: `souls:${i}`, body, soul: 's', link: 'l', intent: 'i' }));
const holds = ['b.1', 'b.2'].map((body, i) => ({ body, grip: `point:${i}`, gripUm: [0, 0, 0] as V3, handsUm: [[i * S, S, -200_000], [i * S, S, 200_000]] as [V3, V3] }));
const grips = (phase: string, sinceUs: number, who = holds) => ({ crew: 'c.1', load: 'sheet.1', phase, sinceUs, holds: who });
const nodes = [node('w.0', null), node('c.1', 'w.0', { kind: 'fixture:carry@1', crewMembers: members, carryField: 'valid' }), node('sheet.1', 'c.1', { kind: 'fixture:sheet@1' }),
  ...['b.1', 'b.2'].map((id, i) => node(id, 'w.0', { kind: 'souls:body@1', soul: `soul-${id}`, name: id, pos: [i * S, 0, S], at: T0 }))];
const changes = [{ at: T0 + HOLD, node: 'c.1', grips: grips('souls:carry', T0 + HOLD) }, { at: T0 + STOP, node: 'c.1', grips: grips('souls:held', T0 + STOP) },
  { at: T0 + GO, node: 'c.1', members: [members[0]], grips: grips('souls:held', T0 + GO, [holds[0]]) }];
type Sample = [string, string, number | null, number, number, number, number, R4?];
const samples = (from: number, to: number) => { const out: Sample[] = [];
  for (let t = Math.max(from, WALK); t < Math.min(to, STOP + 1); t += 100_000) { out.push(['c.1', 'w.0', null, T0 + t, x(t), 0, 0, turned(t)]); for (const [i, id] of ['b.1', 'b.2'].entries()) out.push([id, 'w.0', null, T0 + t, x(t) + i * S, 0, S, turned(t)]); }
  return out; };

function live() {
  const parts = new CarriedParts({ apply: () => {} }), bridge = new V2Bridge({ rulesVersion: 'test/1' });
  const give = (m: object) => { parts.receive(m as never); bridge.receive(m as never); };
  give({ t: 'snapshot', s: { nodes, removed: [] } });
  for (let n = 0; n * PART < END; n++) { const from = n * PART, to = from + PART;
    give({ t: 'part', p: { number: n, from: T0 + from, to: T0 + to, nodes: [], removed: [], samples: samples(from, to), carryChanges: changes.filter((c) => c.at > T0 + from && c.at <= T0 + to) } }); }
  return (at: number) => carryPageAt(at, bridge.nativeBodies, parts)!;
}
/** The same twelve seconds as a world's history tells them: a baseline, then each change at its own moment. */
async function past(from = 0) {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const all = samples(0, END), at = [...new Set([...all.map((s) => s[3]), ...changes.map((c) => c.at)])].sort((a, b) => a - b);
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes, samples: [], carryChanges: changes,
      timeline: { from: T0, transitions: at.map((t) => ({ at: t, nodes: [], removed: [], samples: all.filter((x) => x[3] === t) })) } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, undefined, new CarriedParts({ apply: () => {} }));
  const first = (T0 + from) / TICK_US; await h.chunks(first, first + (END - from - S) / TICK_US, 20);
  return { h, page: (us: number) => { const c = h.carry(us)!; return carryPageAt(us, c.bodies, c.parts)!; } };
}

test('looking back at two who carry a sheet: their hands are on it as they were live, on every frame', async () => {
  const now = live(), { h, page } = await past(), seen = { two: 0, one: 0 };
  for (let us = HOLD; us < 10.8 * S; us += 7_000) {
    const a = now(T0 + us), b = page(T0 + us), who = Object.keys(a.bodies).sort();
    assert.deepEqual(b.errors, [], `at ${us / S} s`);
    assert.deepEqual(Object.keys(b.bodies).sort(), who, `the same hands at ${us / S} s`);
    for (const id of who) assert.deepEqual([b.bodies[id].hands, b.bodies[id].weight], [a.bodies[id].hands, a.bodies[id].weight], `${id} at ${us / S} s`);
    seen[us < GO ? 'two' : 'one'] += who.length === (us < GO + 300_000 ? 2 : 1) ? 1 : 0;
  }
  assert.ok(seen.two > 1000 && seen.one > 200, JSON.stringify(seen));
  h.stop();
});

test('a look back that starts in the middle of the hold has the hands on it from its first frame, and going back in it too', async () => {
  const { h, page } = await past(5 * S);
  for (const us of [5.01, 8, 5.02, 6.503, 5.0137].map((s) => Math.round(s * S))) assert.equal(Object.keys(page(T0 + us).bodies).length, 2, `at ${us / S} s`);
  h.stop();
});
