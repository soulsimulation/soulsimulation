// #11275, #11290: a body that sits or lies on the ground by its own posture, in no seat, is drawn so: live, on a page opened later and looking back.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge } from './bridge.ts';
import { defaultLookOf, entityWithLook, seededLooksReady } from './take-bodies.ts';
import { activityAt, chunkOf, DT, TICK_US, type Body } from './takes.ts';
await seededLooksReady();

const E = entityWithLook('v2_b_7', defaultLookOf('b.7')), Q = 2 ** 30, T0 = 1_000_000_000_000, HALF = 500_000;
const node = (id: string, parent: string | null, pos: [number, number, number], extra: object = {}) => ({ id, kind: 'eden:floor@1', parent, slot: null, pos, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
const world = node('w.0', null, [0, 0, 0], { kind: 'souls:place@1' }), floor = node('w.2', 'w.0', [0, 3_000_000, 0]);
const body = node('b.7', 'w.2', [1_000_000, 0, 0], { kind: 'souls:body@1', soul: 'soul-abc-7', name: 'Ada', at: T0 });
const as = (posture: string, extra: object = {}) => ({ ...body, fields: { 28: posture }, ...extra });
/** A page that is told `says[n]` in its n-th half second; `point`: each part is one moment, as looking back plays them. */
function page(first: object, says: Record<number, object>, { point = false, parts = 20 } = {}) {
  const b = new V2Bridge({ rulesVersion: 'test/1' }), labels: (string | undefined)[] = [];
  b.receive({ t: 'snapshot', s: { nodes: [world, floor, first], removed: [] } } as never);
  for (let n = 0; n < parts; n++) {
    const from = T0 + n * HALF;
    b.receive({ t: 'part', p: { number: n, from, to: point ? from : from + HALF, nodes: [], removed: [], samples: [], ...says[n] } } as never);
    labels.push(b.view.souls.get('s_abc-7')?.doing);
  }
  const at = (s: number) => { const tick = T0 / TICK_US + s / DT, c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!; return sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E]; };
  return { at, labels };
}

for (const point of [false, true]) test(`it sits from when the world says so until it stands, and gets up: ${point ? 'looking back' : 'live'}`, () => {
  const looks = { body: 'b.7', name: 'souls:look_around', start: T0 + 3_000_000, ends: [T0 + 3_300_000, T0 + 4_200_000] };
  const p = page(body, { 2: { nodes: [as('souls:sit')] }, 6: { moves: [looks] }, 11: { nodes: [as('souls:stand')] } }, { point }), late = point ? 0 : .5, down = 1 + late, up = 5.5 + late, root = p.at(.5).p;
  // to and fro, as one who drags the time
  for (const s of [down + .5, 3.5, up - .05, .5, down, up, up + 1.6, up + 1.75, 3.5]) {
    const e = p.at(s), sat = s >= down && s < up, sits = s < down + 2 - 1e-6;
    assert.equal(e.activity, s === 3.5 ? 'look-around' : sat ? sits ? 'get-down' : 'sit-ground' : s >= up && s < up + 1.7 ? 'get-up' : 'idle', `at ${s}`);
    assert.equal(e.state.baseActivity ?? null, sat && !sits ? 'sit-ground' : null, `at ${s}: over which a gesture plays`);
    assert.deepEqual([e.p, e.state.seatHeight, e.state.inSlot], [root, undefined, 0], `at ${s}: where it stood, in no seat`);
  }
  assert.ok(p.labels.includes('sitting') && p.labels.at(-1) === 'standing');
  assert.deepEqual(new Set(p.labels.slice(4, 10)), new Set(['sitting']), 'also while it looks around there, which has no word of its own');
});

test('a page opened while it sits there shows it so at once', () => {
  const p = page(as('souls:sit'), {});
  assert.equal(p.at(.05).activity, 'sit-ground', 'and never sitting down'); assert.equal(p.at(6).activity, 'sit-ground'); assert.equal(p.labels.at(-1), 'sitting');
  assert.equal(page(as('souls:lie'), {}).at(.05).activity, 'lie-ground'); assert.equal(page(as('souls:kneel'), {}).at(3).activity, 'idle', 'kneeling has no drawing yet');
});

test('a walk, a seat, a ride and a standing place win over it', () => {
  const b: Body = { entity: E, soul: 's', name: 'Ada', heading: 0, onGround: [{ at: T0, as: 'sit-ground' }], samples: [] }, from = { at: T0, p: [0, 0, 0] as [number, number, number] };
  for (const [samples, activity] of [[[from, { at: T0 + 1_000_000, p: [1000, 0, 0] }], 'walk'], [[{ ...from, atSlot: true }], 'idle'], [[{ ...from, seat: { height: 470, lie: false } }], 'sit'], [[{ ...from, seat: { height: 0, lie: false, ride: true } }], 'ride'], [[from], 'sit-ground']] as [Body['samples'], string][]) {
    assert.equal(activityAt({ ...b, samples }, T0 + HALF), activity);
    assert.equal(sampleTake(chunkOf([{ ...b, samples }], T0 / TICK_US, { rulesVersion: 'test/1', datetime: null }).take as unknown as Take, .5).entities[E].activity, activity);
  }
});

test('one that falls asleep from sitting stays down, and wakes sitting', () => {
  const says = (word: string, at: number) => ({ windDown: { at, word } });
  const p = page(as('souls:sit'), { 4: { nodes: [as('souls:sit', says('asleep', T0 + 2_000_000))] }, 12: { nodes: [as('souls:sit', says('awake', T0 + 6_000_000))] } });
  assert.deepEqual([1, 2.5, 5.5, 6.5, 8].map((s) => p.at(s).activity), ['sit-ground', 'sleep', 'sleep', 'sit-ground', 'sit-ground']);
  const yaw = p.at(1).yaw; for (const s of [2.5, 5, 6.5]) assert.equal(p.at(s).yaw, yaw, `at ${s} it faces as it sat`);
});

for (const point of [false, true]) test(`#11290: it lies when the world says so, sits up, and gets up from either: ${point ? 'looking back' : 'live'}`, () => {
  const p = page(body, { 2: { nodes: [as('souls:lie')] }, 8: { nodes: [as('souls:sit')] }, 11: { nodes: [as('souls:lie')] }, 14: { nodes: [as('souls:stand')] } }, { point }), late = point ? 0 : .5;
  const when: [number, string][] = [[.5, 'idle'], [1, 'lay-down'], [2.9, 'lay-down'], [3.1, 'lie-ground'], [4, 'sit-ground'], [5.5, 'lie-ground'], [7, 'lay-up'], [8.6, 'lay-up'], [8.8, 'idle']];
  for (const [s, does] of [...when, ...[...when].reverse()]) assert.equal(p.at(s + (s === .5 ? 0 : late)).activity, does, `at ${s}`);
  assert.ok(p.labels.includes('lying down') && p.labels.at(-1) === 'standing');
});

test('#11290: one that falls asleep as it lies stays as it lies', () => {
  const says = (word: string, at: number) => ({ windDown: { at, word } });
  const p = page(as('souls:lie'), { 4: { nodes: [as('souls:lie', says('asleep', T0 + 2_000_000))] }, 12: { nodes: [as('souls:lie', says('awake', T0 + 6_000_000))] } }), yaw = p.at(1).yaw;
  for (const s of [1, 2.5, 5.5, 6.5, 8]) assert.deepEqual([p.at(s).activity, p.at(s).yaw], ['lie-ground', yaw], `at ${s}`);
});
