// #11366: whoever lies down turns to the way they will lie as they go down, in the live page too. The world says which place it is
// only as it hands the body in, about a second after the start; the page has drawn part of the way by then. #11539: whoever sits down too.
import { globSync, readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { PLAY_DELAY, V2Bridge } from './bridge.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, DEG = 180 / Math.PI, rot = [Q, 0, 0, 0], us = (s: number) => T0 + Math.round(s * 1e6);
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null };
const ROOT = new URL('../../../../', import.meta.url);
const turnBy = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) * DEG;

/** How long the world takes somebody onto a seat from `off` m away, s: at walking pace, 0.6 at least (v2/crates/sim/src/slots `line_glide`). */
const sitIn = (off: number) => Math.max(.6, Math.ceil(1.5 * off / 1.4 * 20) / 20);
/** The way to a place from `a` rad round it, as a take has it: 0 along +x. */
const towards = (a: number) => Math.atan2(-Math.cos(a), -Math.sin(a));
/** What the page plays, tick by tick, of somebody who stands `from` (rad, 0: at the foot end) round a lying place, `off` m from it,
 *  looks `looks` rad away from it and lies down at `starts` s: each tick from the recording as it is when that tick is played.
 *  `into`: the world hands them into this place of the thing instead, which lies the other way round; `cut`: it is broken off then, s after its start;
 *  `steps`: it walks a step first; `beside`: somebody sits in the first place, and they are handed into this one, which lies as it does. */
function played(kind: string, from: number, looks: number, starts: number, { off = .9, into, cut, steps, beside }: { off?: number; into?: number; cut?: number; steps?: boolean; beside?: number } = {}) {
  const [file] = globSync(`content/kinds/*/${kind}.json`, { cwd: ROOT }), entry = JSON.parse(readFileSync(new URL(file, ROOT), 'utf8')), slots = Object.values(entry.slots) as any[], slot = slots[0]; if (into) slots[into - 1].yaw_mdeg = (slot.yaw_mdeg ?? 0) + 180_000;
  const turn = (a: number) => [Math.round(Math.cos(a / 2) * Q), 0, Math.round(Math.sin(a / 2) * Q), 0], yaw = (slot.yaw_mdeg ?? 0) / 1000 / DEG, [px, , pz] = slot.at_mm.map((v: number) => v * 1000);
  const stand = [Math.round(px + Math.sin(yaw + from) * off * 1e6), 0, Math.round(pz + Math.cos(yaw + from) * off * 1e6)], there = -towards(yaw + from), facing = turn(there + looks), by = steps ? 1.14 : 1, rests = [Math.round(px + (stand[0] - px) * by), 0, Math.round(pz + (stand[2] - pz) * by)];
  const body = (in_: boolean, at: number | null) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, ...(in_ ? { parent: 'w.5', slot: into ?? beside ?? 1, rot: turn(yaw + (into ? Math.PI : 0)) } : { parent: 'w.0', pos: rests, rot: facing }) });
  // and on the way there, as the part that has it says it at its end: it faces the place, not the way one lies there; whoever sits down faces as the seat does from its start
  const goes = (was: number[]) => ({ ...body(false, was[3]), pos: was.slice(4), rot: turn(slot.posture === 'sit' && was[3] >= S ? yaw - Math.PI / 2 : there) });
  const b = new V2Bridge({ rulesVersion: 'lying/1' }), S = us(starts), C = S + (slot.posture === 'sit' ? sitIn(off) : 1.1) * 1e6, ease = (u: number) => u * u * (3 - 2 * u), samples: unknown[] = [];
  const X = cut === undefined ? Infinity : S + cut * 1e6;
  // as a running world records it (27 Dec): from rest a sample at the start, or two of a step walked before it; then one after 1 to 4 ticks each, and a tick after the
  // contact the body in its place; broken off, back the way it came
  const put = (u: number, step = 0) => { const k = 1 + step - ease(Math.max(0, S + u <= X ? u : 2 * (X - S) - u) / (C - S)); samples.push(['b.7', 'w.0', null, S + u, Math.round(px + (stand[0] - px) * k), 0, Math.round(pz + (stand[2] - pz) * k)]); }, last = Math.min(C - S, 2 * (X - S)) / TICK_US;
  if (steps) { put(-2 * TICK_US, .14); put(-TICK_US, .06); } if (!steps || slot.posture === 'sit') put(0); // (whoever sits down is turned in that tick, and a body is sampled as it is turned)
  for (let k = 1, i = 0; k <= last; k += k + 4 > last ? 1 : [1, 1, 2, 4, 4, 2][i++ % 6]) put(k * TICK_US);
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${entry.kind}@1`, entry: Buffer.from(JSON.stringify(entry)) }, { ...world, id: 'w.5', kind: `${entry.kind}@1`, parent: 'w.0', origin: 'e_thing' }, ...(beside ? [{ ...body(true, null), id: 'b.8', soul: 'soul-8', name: 'Bo', slot: 1 }] : []), body(false, null)], removed: [] } } as never);
  const out: { s: number; yaw: number; p: readonly number[]; does: unknown; to?: number[] }[] = [];
  for (let n = 0; n < 14; n++) {
    const a = T0 + n * PART, z = a + PART, here = (t: number) => t >= a && t < z;
    const way = [...samples.filter((x) => here((x as number[])[3])), ...(cut === undefined && here(C + TICK_US) ? [['b.7', 'w.5', into ?? beside ?? 1, C + TICK_US, 0, 0, 0]] : [])], at = way.at(-1) as number[] | undefined;
    b.receive({ t: 'part', p: { number: n, from: a, to: z, removed: [], samples: way, moves: [S, X].filter(here).map((t) => ({ body: 'b.7', name: `souls:${slot.posture}`, target: 'w.5', start: S, ends: [C, C + 600_000], run: 'r.1', ...(t === X ? { ended: { at: X } } : {}) })), nodes: !at ? [] : at[2] === null ? [goes(at)] : [body(true, null)] } } as never);
    for (let t = a - PLAY_DELAY * TICK_US; t < z - PLAY_DELAY * TICK_US; t += TICK_US) {
      const tick = t / TICK_US, c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick); if (!c) continue;
      const [, e] = Object.entries(sampleTake(c.take as unknown as Take, (tick - c.fromTick) * TICK_US / 1e6).entities).find(([id, x]) => x.activity !== undefined && !id.includes('b_8')) ?? []; if (e) out.push({ s: (t - T0) / 1e6, yaw: e.yaw, p: e.p, does: e.activity, to: (e.state?.seatMove as { at?: number[] } | null | undefined)?.at });
    }
  }
  return out;
}

/** The most the body turns in one tick, over every way of coming to `kind` and four moments of a part, and where; `after` looks at each. */
function most(kind: string, how: Parameters<typeof played>[4], after: (all: ReturnType<typeof played>, starts: number, what: string, from: number) => void): { by: number; what: string } {
  let by = 0, at = '';
  for (const from of [0, 1.6, Math.PI, -1.6]) for (const looks of [0, 1.5, Math.PI]) for (const starts of [2, 2.15, 2.3, 2.45]) for (const steps of [false, true]) {
    const all = played(kind, from, looks, starts, { ...how, steps }), what = `from ${from}, looking ${looks}, begun at ${starts}${steps ? ' after a step' : ''}`; assert.ok(all.length > 100);
    for (let i = 1; i < all.length; i++) { const d = turnBy(all[i].yaw, all[i - 1].yaw); if (d > by) [by, at] = [d, `${d.toFixed(0)} degrees in one tick at ${(all[i].s - starts).toFixed(2)} s of lying down, ${what}`]; }
    after(all, starts, what, from);
  }
  return { by, what: at };
}
const then = (all: ReturnType<typeof played>, s: number) => all.find((x) => x.s >= s - 1e-6)!.yaw;
// 300 degrees a second on the mean and half as much again at its quickest: 22.5 a tick, so 7.5 in a picture of 1/60 s
const TICK_MOST = 23;

for (const kind of ['sleeping_mat', 'bed']) test(`${kind}: the body turns to the way it will lie as it goes down, from whichever side it came`, () => {
  const { by, what } = most(kind, {}, (all, starts, w) => { const left = turnBy(then(all, starts + .6), all.at(-1)!.yaw); assert.ok(left < 1, `${left.toFixed(0)} degrees still to turn 0.6 s after it began, ${w}`); });
  assert.ok(by < TICK_MOST, what);
});
test('handed into another place than the page thought, which lies the other way round: it turns on into that one, without a jump', () => {
  let turned = 0;
  const { by, what } = most('bed', { into: 2 }, (all, starts, w) => {
    const thought = then(all, starts + .65), lies = all.at(-1)!.yaw; if (turnBy(thought, lies) > 170) turned++;
    assert.ok(turnBy(then(all, starts + 1.15 + .65), lies) < 1, `not turned into its place 0.65 s after it was handed in, ${w}`);
  });
  assert.ok(turned > 10, `the page thought of the other place only ${turned} times: nothing was tried`); assert.ok(by < TICK_MOST, what);
});
test('broken off before the world hands it in: it turns to the way the world has it, without a jump', () => {
  for (const kind of ['sleeping_mat', 'bed']) for (const cut of [.1, .35, .8, 1.1]) { // (1.1: at the contact itself, as the world ends one it refuses into the place)
    const { by, what } = most(kind, { cut }, (all, starts, w, from) => {
      const faces = towards(from); // (both places lie along +z)
      assert.ok(turnBy(all.at(-1)!.yaw, faces) < 1, `${kind}, broken off at ${cut} s: it ends ${turnBy(all.at(-1)!.yaw, faces).toFixed(0)} degrees from the way the world has it, ${w}`);
      assert.ok(turnBy(then(all, starts + cut + 1.4), faces) < 1, `${kind}, broken off at ${cut} s: still turning 1.4 s later, ${w}`);
    });
    assert.ok(by < TICK_MOST, `${kind}, broken off at ${cut} s: ${what}`);
  }
});

/** When a sit begins to be drawn, s after the world's start of it: 0.6 s before its contact (`SITS`); before that the body goes there on foot. */
const sitsAt = (off: number) => sitIn(off) - .6;
// a sofa's seats all face one way, a chess table's two face each other; from close by, and from more than a metre away (RP, 28 Dec: it went back to a swing half seated)
for (const kind of ['sofa', 'chess_table']) for (const off of [.4, 1.7]) test(`${kind}, from ${off} m: the body turns to the way it will sit as it sits down, and sits down in the last stretch only`, () => {
  const { by, what } = most(kind, { off }, (all, starts, w) => {
    const left = turnBy(then(all, starts + sitsAt(off) + .6), all.at(-1)!.yaw); assert.ok(left < 1, `${left.toFixed(0)} degrees still to turn at the contact, ${w}`);
    assert.equal(all.find((x) => x.s >= starts + sitsAt(off) + .05)!.does, 'sit', `it stands on after it began, ${w}`);
    assert.ok(all.every((x) => x.s >= starts + sitsAt(off) - .051 || x.does !== 'sit'), `half seated on the way there, ${w}`);
  });
  assert.ok(by < TICK_MOST, what);
});
test('handed into another seat than the page thought, which faces the other way: it turns on into that one, without a jump', () => {
  let turned = 0;
  const { by, what } = most('sofa', { into: 2 }, (all, starts, w) => {
    const sits = all.at(-1)!.yaw; if (turnBy(then(all, starts + sitIn(.9)), sits) > 170) turned++;
    assert.ok(turnBy(then(all, starts + sitIn(.9) + .7), sits) < 1, `not turned into its seat 0.65 s after it was handed in, ${w}`);
  });
  assert.ok(turned > 10, `the page thought of the other seat only ${turned} times: nothing was tried`); assert.ok(by < TICK_MOST, what);
});
test('with somebody in the nearest seat, it sits down onto the free one beside it from the start, not onto them', () => {
  most('bench', { beside: 2 }, (all, starts, w) => {
    const on = all.filter((x) => x.to), before = on.filter((x) => x.s < starts + sitIn(.9)); assert.ok(before.length > 3, `no seat is known before the contact, ${w}`);
    for (const x of before) assert.deepEqual(x.to, on.at(-1)!.to, `${(x.s - starts).toFixed(2)} s after its start it goes to another seat than it is handed into, ${w}`);
  });
});
test('a sit broken off before the world hands it in: it gets up again and stands where it came from, without a jump', () => {
  for (const cut of [.5, .7, .95]) {
    const { by, what } = most('sofa', { cut }, (all, starts, w) => { const late = all.filter((x) => x.s >= starts + 2 * cut + .1); assert.ok(late.length > 20 && late.every((x) => x.does === 'idle'), `broken off at ${cut} s: it does ${late.find((x) => x.does !== 'idle')?.does} after that, ${w}`); });
    assert.ok(by < TICK_MOST, `broken off at ${cut} s: ${what}`);
  }
});
