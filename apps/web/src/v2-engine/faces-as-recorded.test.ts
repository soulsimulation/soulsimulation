// #12039: whoever comes to rest faces as the world's record says, also when that is how it faced before it moved. The world turns whoever
// stops to the way of its last step, unless something turned it since: a record that says the same turn as before the move means just that.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge } from './bridge.ts';
import { defaultLookOf, entityWithLook, seededLooksReady } from './take-bodies.ts';
import { DT, TICK_US } from './takes.ts';
await seededLooksReady();

const E = entityWithLook('v2_b_7', defaultLookOf('b.7')), Q = 2 ** 30, NOW = Date.UTC(2026, 11, 29) * 1000, PART = 500_000, DEG = 180 / Math.PI;
const rot = (heading: number) => [Math.round(Math.cos(heading / 2) * Q), 0, -Math.round(Math.sin(heading / 2) * Q), 0];
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: rot(0), at: null };
const off = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) * DEG;

/** What the page draws of a body that faces `was`, goes `ticks` ticks toward `way` from tick `starts` of the third half second on, and rests
 *  facing `faces` in `posture`: its heading at each tick from there on. The record of a moving body has its turn from before the move. */
function drawn({ was, way, faces, ticks, starts, posture, T0 = NOW }: { was: number; way: number; faces: number; ticks: number; starts: number; posture: string; T0?: number }) {
  const b = new V2Bridge({ rulesVersion: 'test/1' }), first = 2 * 10 + starts, step = 70_000;
  const pos = (k: number) => [Math.round(Math.cos(way) * step * k), 0, Math.round(Math.sin(way) * step * k)];
  const body = (k: number, at: number | null, over = false) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', parent: 'w.0', pos: pos(k), rot: rot(over ? faces : was), at, fields: { 28: over ? posture : 'souls:stand' } });
  b.receive({ t: 'snapshot', s: { nodes: [world, body(0, null)], removed: [] } } as never);
  let done = 0;
  for (let n = 0; n < 12; n++) {
    const from = T0 + n * PART, samples: unknown[] = [];
    if (n * 10 <= first && first < (n + 1) * 10) samples.push(['b.7', 'w.0', null, T0 + first * TICK_US, 0, 0, 0]);
    while (done < ticks && first + done + 1 < (n + 1) * 10) { done++; const [x, y, z] = pos(done); samples.push(['b.7', 'w.0', null, T0 + (first + done) * TICK_US, x, y, z]); }
    // over a tick after its last step: what a part says at its end is that it still goes, or that it rests
    const goes = first < (n + 1) * 10 && first + ticks + 1 > (n + 1) * 10 - 1, rests = !goes && first + ticks + 1 >= n * 10 && first + ticks + 1 < (n + 1) * 10;
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples, nodes: goes ? [body(done, T0 + (first + done) * TICK_US)] : rests ? [body(ticks, null, true)] : [] } } as never);
  }
  const out: number[] = [];
  for (let k = first + ticks; k < 80; k++) { const tick = T0 / TICK_US + k, c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!; out.push(sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E].yaw); }
  return out;
}

for (const posture of ['stand', 'sit', 'kneel', 'lie']) test(`moved a step, it rests (${posture}) facing as before, and turns there as fast as any other turn`, () => {
  // (each start of a part's ten ticks: the move ends early in one, in its last tick, and in the next)
  for (let starts = 0; starts < 10; starts++) for (const ticks of [2, 3, 7]) for (const [was, way] of [[-.27, 1.47], [1, 1 + Math.PI], [2, .5]]) {
    const yaw = drawn({ was, way, faces: was, ticks, starts, posture: `souls:${posture}` }), what = `from tick ${starts}, ${ticks} ticks, facing ${was}, moved toward ${way}`;
    assert.ok(off(yaw.at(-1)!, was) < 1, `${off(yaw.at(-1)!, was).toFixed(0)} degrees from the way the world has it, ${what}`);
    for (let i = 1; i < yaw.length; i++) assert.ok(off(yaw[i], yaw[i - 1]) < 23, `${off(yaw[i], yaw[i - 1]).toFixed(0)} degrees in one tick, ${what}`);
  }
});

test('an ordinary walk ends facing the way it went, and is never turned back and forth', () => {
  for (let starts = 0; starts < 10; starts++) for (const ticks of [3, 7, 16]) for (const [was, way] of [[0, 1.5], [1, 1 + Math.PI], [2, 2]]) {
    const yaw = drawn({ was, way, faces: way, ticks, starts, posture: 'souls:stand' });
    const what = `(from tick ${starts}, ${ticks} ticks, ${was} to ${way})`;
    assert.ok(off(yaw.at(-1)!, way) < 1, `${off(yaw.at(-1)!, way).toFixed(0)} degrees off its way in the end ${what}`);
    // (a short one may end before the body has turned into it: it turns on)
    for (let i = 1; i < yaw.length; i++) assert.ok(off(yaw[i], way) <= off(yaw[i - 1], way) + .01, `${i} ticks after its last step it turns back, from ${off(yaw[i - 1], way).toFixed(1)} to ${off(yaw[i], way).toFixed(1)} degrees off its way ${what}`);
  }
});

test('in what was recorded before Souls 0.199 a body that stopped has the turn from before its walk: it stays facing the way it went', () => {
  for (let starts = 0; starts < 10; starts++) for (const ticks of [7, 16]) for (const [was, way] of [[0, 1.5], [1, 1 + Math.PI]]) {
    const yaw = drawn({ was, way, faces: was, ticks, starts, posture: 'souls:stand', T0: Date.UTC(2026, 11, 10) * 1000 });
    assert.ok(off(yaw.at(-1)!, way) < 1, `${off(yaw.at(-1)!, way).toFixed(0)} degrees off its way in the end (from tick ${starts}, ${ticks} ticks, ${was} to ${way})`);
  }
});
