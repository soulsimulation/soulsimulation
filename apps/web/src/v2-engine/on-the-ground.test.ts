// #11275, #11290: a body that sits or lies on the ground by its own posture, in no seat, is drawn so: live, on a page opened later and looking back.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { learnOwn, ownActivity } from '../../../../mars/viewer/app/engine-view/own-drawings.ts';
import { groundPosture } from './asleep-ground.ts';
import { V2Bridge } from './bridge.ts';
import { defaultLookOf, entityWithLook, seededLooksReady } from './take-bodies.ts';
import { activityAt, chunkOf, DT, TICKS, TICK_US, type Body } from './takes.ts';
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
  assert.equal(page(as('souls:lie'), {}).at(.05).activity, 'lie-ground'); assert.equal(page(as('souls:kneel'), {}).at(.05).activity, 'kneel-ground');
});

for (const point of [false, true]) test(`it kneels from when the world says so until it stands: ${point ? 'looking back' : 'live'}`, () => {
  const looks = { body: 'b.7', name: 'souls:look_around', start: T0 + 3_000_000, ends: [T0 + 3_300_000, T0 + 4_200_000] };
  const p = page(body, { 2: { nodes: [as('souls:kneel')] }, 6: { moves: [looks] }, 15: { nodes: [as('souls:stand')] } }, { point }), late = point ? 0 : .5, down = 1 + late, up = 7.5 + late;
  for (const s of [.5, down, 3.5, 5, up - .05, up, up + 1, 3.5]) {
    const e = p.at(s), knelt = s >= down && s < up;
    assert.deepEqual([e.activity, e.state.baseActivity ?? null], s === 3.5 ? ['look-around', 'kneel-ground'] : knelt ? ['kneel-ground', 'kneel-ground'] : ['idle', null], `at ${s}`);
  }
  assert.ok(p.labels.includes('kneeling') && p.labels.at(-1) === 'standing');
});

test('every posture a body can be in on open ground has a drawing, and so has one that a definition draws itself', () => {
  const words: string[] = JSON.parse(readFileSync(new URL('../../../../content/kinds/body/humanoid.json', import.meta.url), 'utf8')).state.posture.values;
  // (who leans does it on a thing, and the world does not say yet on which side of it)
  assert.deepEqual(words.filter((w) => !groundPosture(null, w)), ['stand', 'lean']);
  const draw = (mode: string) => ({ phases: { start_up_us: 500_000, hold_us: 1_000_000 }, draw: { clip: 'Crouch_Idle_Loop', mode, body: 'stand' } });
  learnOwn('mine:mat@12ab', { crouch: draw('loop'), duck: draw('once') });
  const own = ownActivity('mine:mat@12ab/crouch')!; assert.ok(own);
  assert.equal(groundPosture(null, 'mine:mat@12ab/crouch'), own); assert.equal(groundPosture(null, 'crouch', 'mine:mat@12ab'), own, 'or by its own name, of the body\'s own kind');
  assert.deepEqual([groundPosture(null, 'crouch'), groundPosture(null, 'mine:mat@12ab/duck'), groundPosture(null, 'mine:mat@12ab/kneel'), groundPosture(null, 'constructor'), groundPosture(4, 'souls:kneel')], [null, null, null, null, null], 'nobody has drawn it, it is over in a moment, or a place holds the body');
  const p = page(as('mine:mat@12ab/crouch'), { 6: { nodes: [as('souls:stand')] } }); assert.equal(p.at(1).activity, own); assert.equal(p.at(5).activity, 'idle');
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

/** What is drawn of a body that sits down on a see-saw at 2 s + `by` and gets up from it at 5 s + `by`; its record says "sit" for `late` s more after it
 *  has left the seat, as the world writes it. `past`: each part is one moment. */
function rises(by: number, late: number, past: boolean): string[] {
  const kind = 'eden:see_saw@1', at = (s: number) => T0 + Math.round((s + by) * 1e6), sits = 2.6, leaves = 5.5, part = past ? 50_000 : HALF, stand = [0, 0, -1_900_000], seat = [0, 0, -1_600_000];
  const entry = readFileSync(new URL('../../../../content/kinds/play/see_saw.json', import.meta.url));
  const b = new V2Bridge({ rulesVersion: 'test/1' }, undefined, past ? TICKS : undefined), kept = new Map<number, (typeof b.view.takes.chunks)[number]>();
  const sitter = (t: number) => { const on = t >= at(sits) && t < at(leaves); return { ...body, at: on ? at(sits) : t >= at(leaves) ? at(leaves) : T0, parent: on ? 'w.5' : 'w.0', slot: on ? 1 : null, pos: on ? [0, 0, 0] : t >= at(leaves) ? seat : stand, fields: { 28: t >= at(sits + .3) && t < at(leaves + late) ? 'sit' : 'stand' } }; };
  b.receive({ t: 'snapshot', s: { nodes: [world, node('w.k', null, [0, 0, 0], { kind: 'souls:kind', defines: kind, entry }), node('w.5', 'w.0', [0, 0, 0], { kind, origin: 'e_thing' }), sitter(T0)], removed: [] } } as never);
  const steps = (from: number, z0: number, z1: number) => Array.from({ length: 12 }, (_, k) => ['b.7', 'w.0', null, at(from) + (k + 1) * 50_000, 0, 0, Math.round(z0 + (z1 - z0) * (k + 1) / 12)] as const);
  const samples = [...steps(2, stand[2], seat[2]).slice(0, -1), ...steps(leaves, seat[2], stand[2])], moves = [{ body: 'b.7', name: 'souls:sit', target: 'w.5', run: 's', start: at(2), ends: [at(sits), at(sits + .3)] }, { body: 'b.7', name: 'souls:rise', target: 'w.5', run: 'r', start: at(5), ends: [at(leaves), at(leaves + .3)], land: { at: at(leaves + .6), on: 'w.0', position: stand } }];
  for (let n = 0; n < 9e6 / part; n++) {
    const from = T0 + n * part, to = from + part, now = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: samples.filter((x) => now(x[3])), moves: moves.filter((m) => now(m.start)), runEnds: [], nodes: [sits, sits + .3, leaves, leaves + late].some((s) => now(at(s))) ? [sitter(to - 1)] : [] } } as never);
    for (const c of b.view.takes.chunks) if (past || !kept.has(c.fromTick)) kept.set(c.fromTick, c); // (what is drawn stays drawn)
  }
  const drawn: string[] = [];
  for (let s = 1; s < 8; s += .05) { const tick = Math.round((T0 + s * 1e6) / TICK_US), c = [...kept.values()].find((x) => x.fromTick <= tick && tick < x.toTick); const a = c && sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E].activity; if (a && drawn.at(-1) !== a) drawn.push(a); }
  return drawn;
}
test('who gets up from a seat does not sit down on the ground, though the record says "sit" until it stands', () => {
  for (const past of [false, true]) for (const late of [.3, .65]) for (const by of [0, .2, .4]) assert.deepEqual(rises(by, late, past), ['idle', 'sit', 'idle'], `${past ? 'looking back' : 'live'}, ${late} s, ${by} s`);
});
