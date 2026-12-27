// #11366: whoever lies down turns to the way they will lie as they go down, in the live page too. The world says which place it is
// only as it hands the body in, about a second after the start; the page has drawn part of the way by then.
import { readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { PLAY_DELAY, V2Bridge } from './bridge.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, DEG = 180 / Math.PI, rot = [Q, 0, 0, 0], us = (s: number) => T0 + Math.round(s * 1e6);
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null };
const turnBy = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) * DEG;

/** What the page plays, tick by tick, of somebody who stands `from` (rad, 0: at the foot end) round a lying place, `off` m from it,
 *  looks `looks` rad away from it and lies down at `starts` s: each tick from the recording as it is when that tick is played.
 *  `into`: the world hands them into this place of the thing instead, which lies the other way round; `cut`: it is broken off then, s after its start. */
function played(kind: string, from: number, looks: number, starts: number, { off = .9, into, cut }: { off?: number; into?: number; cut?: number } = {}) {
  const entry = JSON.parse(readFileSync(new URL(`../../../../content/kinds/rest/${kind}.json`, import.meta.url), 'utf8')), slots = Object.values(entry.slots) as any[], slot = slots[0]; if (into) slots[into - 1].yaw_mdeg = (slot.yaw_mdeg ?? 0) + 180_000;
  const turn = (a: number) => [Math.round(Math.cos(a / 2) * Q), 0, Math.round(Math.sin(a / 2) * Q), 0], yaw = (slot.yaw_mdeg ?? 0) / 1000 / DEG, [px, , pz] = slot.at_mm.map((v: number) => v * 1000);
  const stand = [Math.round(px + Math.sin(yaw + from) * off * 1e6), 0, Math.round(pz + Math.cos(yaw + from) * off * 1e6)], facing = turn(yaw + from + Math.PI + looks);
  const body = (in_: boolean, at: number | null) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, ...(in_ ? { parent: 'w.5', slot: into ?? 1, rot: turn(yaw + (into ? Math.PI : 0)) } : { parent: 'w.0', pos: stand, rot: facing }) });
  const b = new V2Bridge({ rulesVersion: 'lying/1' }), S = us(starts), C = S + 1_100_000, ease = (u: number) => u * u * (3 - 2 * u), samples: unknown[] = [];
  const X = cut === undefined ? Infinity : S + cut * 1e6;
  // as the world records it: a sample at the start and one each tick until it hands the body in; broken off, back the way it came
  for (let u = 0; u < C - S && S + u <= 2 * X - S; u += TICK_US) { const k = 1 - ease((S + u <= X ? u : 2 * (X - S) - u) / (C - S)); samples.push(['b.7', 'w.0', null, S + u, Math.round(px + (stand[0] - px) * k), 0, Math.round(pz + (stand[2] - pz) * k)]); }
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${entry.kind}@1`, entry: Buffer.from(JSON.stringify(entry)) }, { ...world, id: 'w.5', kind: `${entry.kind}@1`, parent: 'w.0', origin: 'e_thing' }, body(false, null)], removed: [] } } as never);
  const out: { s: number; yaw: number; p: readonly number[]; does: unknown }[] = [];
  for (let n = 0; n < 14; n++) {
    const a = T0 + n * PART, z = a + PART, here = (t: number) => t >= a && t < z;
    b.receive({ t: 'part', p: { number: n, from: a, to: z, removed: [], samples: samples.filter((x) => here((x as number[])[3])), moves: [S, X].filter(here).map((t) => ({ body: 'b.7', name: 'souls:lie', target: 'w.5', start: S, ends: [C, C + 600_000], run: 'r.1', ...(t === X ? { ended: { at: X } } : {}) })), nodes: cut === undefined && here(C) ? [body(true, C)] : [] } } as never);
    for (let t = a - PLAY_DELAY * TICK_US; t < z - PLAY_DELAY * TICK_US; t += TICK_US) {
      const tick = t / TICK_US, c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick); if (!c) continue;
      const e = Object.values(sampleTake(c.take as unknown as Take, (tick - c.fromTick) * TICK_US / 1e6).entities).find((x) => x.activity !== undefined); if (e) out.push({ s: (t - T0) / 1e6, yaw: e.yaw, p: e.p, does: e.activity });
    }
  }
  return out;
}

/** The most the body turns in one tick, over every way of coming to `kind` and four moments of a part, and where; `after` looks at each. */
function most(kind: string, how: Parameters<typeof played>[4], after: (all: ReturnType<typeof played>, starts: number, what: string) => void): { by: number; what: string } {
  let by = 0, at = '';
  for (const from of [0, 1.6, Math.PI, -1.6]) for (const looks of [0, 1.5, Math.PI]) for (const starts of [2, 2.15, 2.3, 2.45]) {
    const all = played(kind, from, looks, starts, how), what = `from ${from}, looking ${looks}, begun at ${starts}`; assert.ok(all.length > 100);
    for (let i = 1; i < all.length; i++) { const d = turnBy(all[i].yaw, all[i - 1].yaw); if (d > by) [by, at] = [d, `${d.toFixed(0)} degrees in one tick at ${(all[i].s - starts).toFixed(2)} s of lying down, ${what}`]; }
    after(all, starts, what);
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
    assert.ok(turnBy(then(all, starts + 1.1 + .65), lies) < 1, `not turned into its place 0.65 s after it was handed in, ${w}`);
  });
  assert.ok(turned > 10, `the page thought of the other place only ${turned} times: nothing was tried`); assert.ok(by < TICK_MOST, what);
});
test('broken off before the world hands it in: it stays as far as it had turned, without a jump', () => {
  for (const kind of ['sleeping_mat', 'bed']) for (const cut of [.1, .35, .8]) {
    const { by, what } = most(kind, { cut }, (all, starts, w) => assert.ok(turnBy(then(all, starts + cut), all.at(-1)!.yaw) < 1, `${kind}: turned on after it was broken off at ${cut} s, ${w}`));
    assert.ok(by < TICK_MOST, `${kind}, broken off at ${cut} s: ${what}`);
  }
});
