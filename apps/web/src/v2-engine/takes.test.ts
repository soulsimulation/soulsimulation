// #4153: the v2 bodies' samples become the take chunks the old page already draws (takes.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { recordedTakeChunkSchema } from '@souls/protocol';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { cutSeatMoves, glideOf, type SeatMove } from './take-gestures.ts';
import { activityAt, chunkEnd, chunkOf, motionAt, positionAt, facingHandoffs, DT, TICKS, TICK_US, TURN_RATE, type Body } from './takes.ts';

const FROM = 1000; // a chunk's first tick (aligned to TICKS)
const t0 = FROM * TICK_US;
/** Walks +x at 1 m/s for 2 s from (10 m, 0, 5 m), sampled every 0.2 s as v2's parts carry them; then stands. */
const walker: Body = { entity: 'v2_a_1', soul: 'soul-a-1', name: 'Ada', heading: 1, samples: Array.from({ length: 11 }, (_, i) => ({ at: t0 + i * 200_000, p: [10_000 + i * 200, 0, 5_000] as [number, number, number] })) };
const stander: Body = { entity: 'v2_a_2', soul: 'soul-a-2', name: 'Bo', heading: 0.5, samples: [{ at: t0 - 5_000_000, p: [0, 0, 0] }] };
const frame = { rulesVersion: 'test/1', datetime: '2026-06-01T12:00:00.000Z' };

test('a chunk is a recorded take chunk the page accepts', () => {
  const c = chunkOf([walker, stander], FROM, frame);
  assert.equal(c.toTick - c.fromTick, TICKS);
  assert.ok(recordedTakeChunkSchema.safeParse(c).success);
});

test('the replay draws each body where its samples have it, facing the way it walks, walking', () => {
  const take = chunkOf([walker, stander], FROM, frame).take as unknown as Take;
  for (const k of [0, 5, 13, 20]) {
    const at = sampleTake(take, k * take.dt).entities.v2_a_1, want = positionAt(walker.samples, (FROM + k) * TICK_US)!;
    assert.ok(Math.abs(at.p[0] - want[0] / 1000) < 0.002 && Math.abs(at.p[2] - want[2] / 1000) < 0.002, `tick ${k}: ${at.p} vs ${want}`);
    assert.ok(Math.abs(at.yaw) < 0.002, 'walking +x is heading 0 (atan2(dz, dx))');
    assert.equal(at.activity, 'walk');
    assert.ok(Math.abs((at.speed ?? 0) - 1) < 0.03, `speed ${at.speed}`);
  }
  const bo = sampleTake(take, 0.5).entities.v2_a_2;
  assert.deepEqual(bo.p, [0, 0, 0]);
  assert.equal(bo.activity, 'idle');
  assert.ok(Math.abs(bo.yaw - 0.5) < 0.002, 'a body that has not moved keeps its placed heading');
  assert.equal((take.tracks.v2_a_2 as unknown[]).length, 2, 'a still body is two samples');
});

test('never past the newest sample: a body stops where its samples stop, and stands', () => {
  const take = chunkOf([walker], FROM + TICKS * 2, frame).take as unknown as Take; // 2 s on: after the last sample
  const at = sampleTake(take, 0.5).entities.v2_a_1;
  assert.ok(Math.abs(at.p[0] - 12) < 0.001);
  assert.equal(at.activity, 'idle');
  assert.ok(Math.abs(at.yaw) < 0.002, 'it keeps facing the way it last walked');
});

test('a body with no sample by the chunk end is not in it; chunks end on whole chunks', () => {
  const late: Body = { ...walker, entity: 'v2_late', samples: [{ at: (FROM + TICKS + 1) * TICK_US, p: [0, 0, 0] }] };
  assert.equal(Object.keys((chunkOf([late], FROM, frame).take as { tracks: object }).tracks).length, 0);
  assert.equal(chunkEnd((FROM + TICKS + 7) * TICK_US), FROM + TICKS);
});

/** #5585: the `leaving` changes of a chunk, as [tick, entity]. */
const leavingIn = (c: ReturnType<typeof chunkOf>) => ((c.take as unknown as { changes: [number, string, string, unknown][] }).changes ?? []).filter((x) => x[2] === 'leaving').map((x) => [x[0], x[1], x[3]]);

test('#5585 A1: the last chunk of a body with `until` marks it leaving at its first tick; the next does not draw it', () => {
  const gone: Body = { ...stander, until: (FROM + TICKS / 2) * TICK_US };
  const before = chunkOf([gone], FROM - TICKS, frame), last = chunkOf([gone], FROM, frame), after = chunkOf([gone], FROM + TICKS, frame);
  assert.deepEqual(leavingIn(before), [], 'not before its last chunk');
  assert.deepEqual(leavingIn(last), [[0, 'v2_a_2', true]]);
  assert.ok(recordedTakeChunkSchema.safeParse(last).success);
  assert.ok(!('v2_a_2' in (after.take as { tracks: object }).tracks), 'absent from the next');
  // `until` on the chunk's end is still this chunk's
  assert.deepEqual(leavingIn(chunkOf([{ ...stander, until: (FROM + TICKS) * TICK_US }], FROM, frame)), [[0, 'v2_a_2', true]]);
});

test('#5585 A4: a body that only walks away, sits or stands has no `until`, and no chunk marks it leaving', () => {
  for (const from of [FROM - TICKS, FROM, FROM + TICKS, FROM + TICKS * 3]) assert.deepEqual(leavingIn(chunkOf([walker, stander], from, frame)), []);
});

test('posture base changes preserve one-shot age and seated wave release in actual take history',()=>{
  const take=chunkOf([stander],FROM,frame).take as unknown as Take,id=stander.entity;
  const history=(changes:Take['changes'],tick:number,activity:string)=>{const people=new TakePeople({...take,changes});return (people as unknown as {activityHistory(id:string,tick:number,act:string,walk:number):{activityAge?:number;postureChange?:unknown;waveSamples?:unknown[]}}).activityHistory(id,tick,activity,0);};
  const base:Take['changes']=[[0,id,'activity','idle'],[2,id,'activity','nod'],[2,id,'baseActivity','sit'],[8,id,'baseActivity',null]];
  const nod=history(base,10,'nod');assert.equal(nod.activityAge,.4);assert.ok(nod.postureChange,'base-only seat exit is retained without restarting nod');
  assert.ok(history([[0,id,'activity','nod'],[0,id,'baseActivity','sit'],[8,id,'baseActivity',null]],10,'nod').postureChange,'first retained activity still carries a base-only posture change');
  const wave=history([[0,id,'activity','sit'],[0,id,'baseActivity','sit'],[2,id,'activity','wave'],[8,id,'activity','sit']],9,'sit');
  assert.equal(wave.waveSamples?.length,1,'seated return keeps the original wave release sample');
});


test('standing retargets begin at the previous drawn heading, including immediate turns and fresh seeks', () => {
  const samples = [{ at: t0, p: [0, 0, 0] as [number, number, number] }];
  const turns = [{ at: t0 + 1e6, from: 0, to: Math.PI / 2 }, { at: t0 + 1.1e6, from: Math.PI / 2, to: -Math.PI / 2 },
    { at: t0 + 1.1e6, from: -Math.PI / 2, to: Math.PI }];
  const at = (t: number) => motionAt(samples, t0 + t * 1e6, 0, turns).heading;
  assert.ok(Math.abs(at(1.1) - at(1.1 - .00001)) < .001, 'unfinished and same-time targets cannot replace the drawn origin');
  assert.ok(at(1.1) > .4 && at(1.1) < .42, 'the first quarter turn was only partly drawn');
  assert.ok(Math.abs(at(2) - Math.PI) < 1e-9, 'the final target is reached');
  const chronological = [1, 1.1, 1.2, 1.4, 2].map(at);
  for (const i of [4, 1, 3, 0, 2]) assert.equal(at([1, 1.1, 1.2, 1.4, 2][i]), chronological[i], 'seeks do not depend on previous draws');
  assert.equal(motionAt([{ at: t0, p: [0, 0, 0] }, { at: t0 + 3e6, p: [3000, 0, 0] }], t0 + 2e6, 0, turns).heading, 0, 'ordinary walking owns its heading');
  assert.equal(motionAt([{ at: t0, p: [0, 0, 0], seat: { height: 1, lie: false, heading: .7 } }], t0 + 2e6, 0, turns).heading, .7, 'a seat owns its heading');
});


test('#12088: two who speak to one one after the other: it is never drawn turning faster than a body turns', () => {
  const samples = [{ at: t0, p: [0, 0, 0] as [number, number, number] }];
  for (const gap of [.05, .1, .2, .3, .45]) {
    const turns = [{ at: t0 + 1e6, from: 0, to: Math.PI * .95 }, { at: t0 + (1 + gap) * 1e6, from: Math.PI * .95, to: -.4 }];
    const at = (t: number) => motionAt(samples, t0 + t * 1e6, 0, turns).heading;
    for (let t = .9; t < 2.2; t += 1 / 60) {
      const by = Math.abs(Math.atan2(Math.sin(at(t + 1 / 60) - at(t)), Math.cos(at(t + 1 / 60) - at(t)))) * 60;
      assert.ok(by <= TURN_RATE * 1.5 + 1e-6, `${gap} s apart: ${by.toFixed(1)} rad/s at ${t.toFixed(2)} s`);
    }
    assert.ok(Math.abs(Math.atan2(Math.sin(at(2.2) + .4), Math.cos(at(2.2) + .4))) < 1e-9, 'it ends turned to the second');
  }
});


test('an unfinished turn keeps its origin through movement, retargets at the stop and samples without mutable history', () => {
  const samples = [{ at: t0, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 950_000, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 1_450_000, p: [70, 0, 0] as [number, number, number] }];
  const turns = [{ at: t0 + 950_000, from: Math.PI, to: 0 }, { at: t0 + 1_450_000, from: 0, to: Math.PI / 2 }];
  const at = facingHandoffs(samples, Math.PI, turns);
  const angle = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
  assert.equal(at(t0 + 950_000), Math.PI, 'the new segment starts from the prior drawn facing');
  assert(angle(at(t0 + 1_450_000 - 1)!, at(t0 + 1_450_000 + 1)!) < .001, 'the final native turn starts at the attained moving heading');
  assert(angle(at(t0 + 2_000_000)!, Math.PI / 2) < .001, 'the final native facing is not hidden by the earlier handoff');
  const expected = [900_000, 950_000, 1_000_000, 1_450_000, 2_000_000].map(t => at(t0 + t));
  const cold = facingHandoffs(structuredClone(samples), Math.PI, structuredClone(turns));
  for (const i of [4, 1, 3, 0, 2]) assert.equal(cold(t0 + [900_000, 950_000, 1_000_000, 1_450_000, 2_000_000][i]), expected[i]);
});


test('walking starts from the actual slot owner even when an older completed turn has the same travel target', () => {
  const samples = [{ at: t0, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 1_000_000, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 1_500_000, p: [70, 0, 0] as [number, number, number] }];
  const at = facingHandoffs(samples, 0, [{ at: t0, from: 0, to: 0 }], [{ at: t0 + 500_000, heading: Math.PI / 2, from: Math.PI / 2 }]);
  assert.equal(at(t0 + 1_000_000), Math.PI / 2);
  assert.ok(at(t0 + 1_000_001)! > Math.PI / 2 - .001);
  assert.ok(Math.abs(at(t0 + 1_500_000)!) < .001);
});


test('a seat takes ownership at its recorded arrival without cancelling the preceding turn early', () => {
  const samples = [{ at: t0, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 950_000, p: [0, 0, 0] as [number, number, number] },
    { at: t0 + 1_450_000, p: [70, 0, 0] as [number, number, number], seat: { height: 450, lie: false, heading: .7 } }];
  const at = facingHandoffs(samples, Math.PI, [{ at: t0 + 950_000, from: Math.PI, to: 0 }]);
  assert.ok(at(t0 + 1_000_000)! > 3 && at(t0 + 1_000_000)! < Math.PI, 'the preceding free turn remains in flight');
  // P5d D2 (no sit record): the seat's facing is eased in from its recorded instant, from the heading attained then
  const attained = at(t0 + 1_449_999)!;
  assert.ok(Math.abs(at(t0 + 1_450_000)! - attained) < .002, 'the seat starts its turn at its recorded instant, from the attained heading');
  assert.ok(Math.abs(at(t0 + 1_450_000 + 1_000_000)! - .7) < 1e-9, 'and ends facing out of the seat');
  assert.equal(motionAt(samples, t0 + 1_450_000, Math.PI).heading, .7);
});

// P5d: a sit and a rise as P4d's world records them, on Eden's bench (stand point S0, seat point Q on the floor).
const B = 100_000_000, S0: [number, number, number] = [-400, 0, 574], Q: [number, number, number] = [-400, 0, 20];
const ease = (u: number) => u * u * (3 - 2 * u), us = (s: number) => B + Math.round(s * 1e6);
const lerp = (a: readonly number[], b: readonly number[], u: number) => a.map((x, i) => x + (b[i] - x) * u) as [number, number, number];
function seatBody({ turn = true, records = true, lie = false } = {}): Body {
  const seat = { height: 465, lie, heading: Math.PI / 2 };
  const samples: Body['samples'] = [{ at: us(0), p: [1100, 0, 574] }, { at: us(0.5), p: [1100, 0, 574] }];
  for (let k = 1; k <= 15; k++) samples.push({ at: us(0.5 + k * 0.1), p: lerp([1100, 0, 574], S0, k / 15) });
  for (let k = 1; k <= 11; k++) samples.push({ at: us(2 + k * 0.05), p: lerp(S0, Q, ease(k / 12)) });
  samples.push({ at: us(2.6), p: Q, seat }, { at: us(4), p: Q, seat }, { at: us(6.45), p: Q, seat }, { at: us(6.5), p: Q });
  for (let k = 1; k <= 12; k++) samples.push({ at: us(6.5 + k * 0.05), p: lerp(Q, S0, ease(k / 12)) });
  samples.push({ at: us(7.2), p: S0 });
  for (let k = 1; k <= 13; k++) samples.push({ at: us(7.2 + k * 0.1), p: lerp(S0, [-1700, 0, 574], k / 13) });
  return { entity: 'v2_s_1', soul: 'soul-s-1', name: 'Sol', heading: Math.PI, samples,
    ...(turn ? { turns: [{ at: us(2), from: Math.PI, to: Math.PI / 2 }] } : {}),
    ...(records ? { seatMoves: [{ kind: lie ? 'lie' as const : 'sit' as const, start: us(2), contact: us(2.6), end: us(3) }, { kind: 'rise' as const, start: us(6), contact: us(6.5), end: us(6.8) }] } : {}) };
}
function seatTake(b: Body) {
  const chunks = Array.from({ length: 10 }, (_, i) => chunkOf([b], B / TICK_US + i * TICKS, frame).take as unknown as Take);
  return (s: number) => { const i = Math.min(9, Math.floor(s + 1e-9)); return sampleTake(chunks[i], s - i).entities[b.entity]; };
}
const turnBy = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const ticksIn = (from: number, to: number) => Array.from({ length: Math.round((to - from) / 0.05) + 1 }, (_, i) => +(from + i * 0.05).toFixed(2));

test('P5d D1a: the world gliding a body onto and off its seat is never drawn as a walk', () => {
  const b = seatBody(), at = seatTake(b);
  for (const s of [...ticksIn(2, 3), ...ticksIn(6, 7.15)]) {
    assert.notEqual(at(s).activity, 'walk', `take activity at ${s}`);
    assert.notEqual(activityAt(b, us(s)), 'walk', `activityAt at ${s}`);
  }
  assert.equal(at(1.5).activity, 'walk'); assert.equal(at(7.6).activity, 'walk');
});

test('P5d D2/D3: the drawn heading eases into the seat from the sit\'s start, holds through the rise, and turns into the walk', () => {
  // #10253: and into a bed from the start of lying down
  for (const [turn, lie] of [[true, false], [false, false], [false, true]]) {
    const at = seatTake(seatBody({ turn, lie }));
    for (const s of ticksIn(1.9, 7.65))
      assert.ok(turnBy(at(s + 0.05).yaw, at(s).yaw) <= 1.5 * TURN_RATE * DT + 0.002, `turn ${turn}: ${s} -> ${s + 0.05}: ${at(s).yaw} -> ${at(s + 0.05).yaw}`);
    for (const s of ticksIn(2.6, 7.15)) assert.ok(turnBy(at(s).yaw, Math.PI / 2) < 0.002, `turn ${turn}: facing out of the seat at ${s}: ${at(s).yaw}`);
    assert.ok(turnBy(at(7.6).yaw, Math.PI) < 0.002, `turn ${turn}: walking -x by 7.6 s: ${at(7.6).yaw}`);
    assert.ok(turnBy(at(2).yaw, Math.PI) < 0.002, `turn ${turn}: still facing its walk at the sit's start`);
    assert.ok(turnBy(at(2.05).yaw, Math.PI) > 0.01 && turnBy(at(2.05).yaw, Math.PI / 2) > 0.5, `turn ${turn}: turning from the sit's start: ${at(2.05).yaw}`);
  }
});

test('P5d: the glides move no position; every track position is the samples\'', () => {
  const b = seatBody(), at = seatTake(b);
  for (const s of ticksIn(0, 9.5)) {
    const p = at(s).p, want = positionAt(b.samples, us(s))!;
    assert.ok(Math.hypot(p[0] * 1000 - want[0], p[1] * 1000 - want[1], p[2] * 1000 - want[2]) <= 1, `${s}: ${p} vs ${want}`);
  }
});

test('P5d review: a run\'s end cuts only its own seat moves', () => {
  const moves: SeatMove[] = [{ kind: 'sit', start: us(2), contact: us(2.6), end: us(3), run: 'mine' }];
  cutSeatMoves(moves, us(2.2), 'another'); assert.equal(moves[0].cut, undefined, 'another run ending leaves the sit whole');
  cutSeatMoves(moves, us(2.2), 'mine'); assert.equal(moves[0].cut, us(2.2), 'its own run ending cuts it');
});

test('P5d review: a sit cut before its contact glides back for as long as it had run, and is not drawn as a walk', () => {
  const m: SeatMove = { kind: 'sit', start: us(2), contact: us(2.6), end: us(3), cut: us(2.3) };
  assert.deepEqual(glideOf(m), [us(2), us(2.6)]);
  const samples: Body['samples'] = [{ at: us(0), p: [1100, 0, 574] }, { at: us(0.5), p: [1100, 0, 574] }];
  for (let k = 1; k <= 15; k++) samples.push({ at: us(0.5 + k * 0.1), p: lerp([1100, 0, 574], S0, k / 15) });
  const mid = lerp(S0, Q, ease(.5));
  for (let k = 1; k <= 6; k++) samples.push({ at: us(2 + k * 0.05), p: lerp(S0, mid, k / 6) });
  for (let k = 1; k <= 6; k++) samples.push({ at: us(2.3 + k * 0.05), p: lerp(mid, S0, k / 6) });
  samples.push({ at: us(4), p: S0 });
  const b: Body = { entity: 'v2_s_1', soul: 'soul-s-1', name: 'Sol', heading: Math.PI, samples, seatMoves: [m] };
  for (const s of ticksIn(2, 2.55)) assert.notEqual(activityAt(b, us(s)), 'walk', `activityAt at ${s}`);
});

test('P5d review: a seat sample a tick after the record\'s contact does not flicker to standing; a rise from a bed keeps its timing', () => {
  const late = seatBody(), seat = late.samples.find(x => x.seat)!;
  late.samples.splice(late.samples.indexOf(seat), 1, { ...seat, at: us(2.65) });
  for (const s of ticksIn(2.05, 2.8)) assert.equal(activityAt(late, us(s)), 'sit', `sit at ${s}`);
  // and a floor sample a tick after a rise's contact (as the world stamps it on the page, 29 Nov film) does not flicker to sitting
  const rise = seatBody(), floor = rise.samples.find(x => x.at === us(6.5))!;
  rise.samples.splice(rise.samples.indexOf(floor), 1, { ...floor, seat: rise.samples.find(x => x.seat)!.seat }, { at: us(6.55), p: lerp(Q, S0, ease(1 / 12)) });
  rise.samples.splice(rise.samples.findIndex(x => x.at === us(6.55)) + 1, 1);
  for (const s of ticksIn(6.0, 7.0)) assert.notEqual(activityAt(rise, us(s)), 'sit', `risen at ${s}`);
  const bed = { height: 400, lie: true }, lying: Body = { entity: 'v2_s_1', soul: 'soul-s-1', name: 'Sol', heading: 0,
    samples: [{ at: us(0), p: Q, seat: bed }, { at: us(2.45), p: Q, seat: bed }, { at: us(2.5), p: Q }, { at: us(3.1), p: S0 }],
    seatMoves: [{ kind: 'rise', start: us(2), contact: us(2.5), end: us(2.8) }] };
  for (const s of ticksIn(2, 2.45)) assert.equal(activityAt(lying, us(s)), 'lie', `lying until its contact at ${s}`);
});

test('#9194: a body whose catalogue row gives a size class carries it in the take; a standard one has no word of it', () => {
  const take = chunkOf([{ ...walker, size: 'medium' }, stander], FROM, frame).take as unknown as Take, at = sampleTake(take, 0.5).entities;
  assert.deepEqual([at.v2_a_1.state.bodySize, at.v2_a_2.state.bodySize], ['medium', undefined]);
});

test('#11367: whoever has lain down lies there until the world says anything else of them, however late it tells the place', () => {
  const s = 1_000_000, seat = { height: 1430, lie: true }, goes = { at: 2 * s, p: [0, 1430, 0], seat } as Body['samples'][number], edge = { at: 2 * s, p: [490, 1100, 600] } as Body['samples'][number];
  const b = (more: Body['samples'], cut?: number): Body => ({ entity: 'e', soul: 's', name: 'Ada', heading: 0, samples: [{ ...edge, at: 0 }, edge, ...more], seatMoves: [{ kind: 'lie', start: s, contact: 2 * s, end: 2.6 * s, goes, ...(cut === undefined ? {} : { cut }) }] });
  for (const t of [1.5, 2, 2.1, 2.5, 3.4]) assert.equal(activityAt(b([]), t * s), 'lie', `at ${t}`);
  assert.equal(activityAt(b([{ ...goes, at: 3 * s }]), 3.4 * s), 'lie', 'and in the place once it is told');
  assert.equal(activityAt(b([{ ...edge, at: 3 * s }]), 3.4 * s), 'idle', 'elsewhere, when the world has them there');
  assert.equal(activityAt(b([], 1.5 * s), 2.5 * s), 'idle', 'not when it was given up');
  // up again soon after (the record has the end already when one looks back): lying from the contact until then, the place told late or not
  for (const more of [[], [{ ...goes, at: 2.35 * s }]]) assert.equal(activityAt(b(more, 2.4 * s), 2.2 * s), 'lie', 'a later end takes nothing back');
  assert.equal(activityAt(b([], 2.4 * s), 2.5 * s), 'idle', 'and not after it');
  assert.equal(activityAt(b([], 2 * s), 2.1 * s), 'idle', 'refused at the contact');
});

test('who lies on a thing is drawn at a move that is made lying, on a bench or in a hammock, and at no other; who sits there is not', () => {
  const drawn = (height: number, lie: boolean, activity: string, t: number) => {
    const b: Body = { entity: 'e', soul: 's', name: 'Ada', heading: 0, samples: [{ at: us(0), p: [0, 0, 0], seat: { height, lie } }], gestures: [{ start: us(2), end: us(4), activity }] };
    return seatTake(b)(t).activity;
  };
  for (const [height, move] of [[460, 'situps'], [800, 'stargaze']] as const) {
    assert.deepEqual([1, 3, 4.8].map((t) => drawn(height, true, move, t)), ['lie', move, 'lie'], `${move}: before, at and after it`);
    assert.equal(drawn(height, false, move, 3), 'sit');
  }
  for (const other of ['pushups', 'yoga', 'dance']) assert.equal(drawn(460, true, other, 3), 'lie', other);
});

test('sit-ups in a run that gets up next end as the rise begins: never drawn on the ground beside the bench', () => {
  // the record runs to the latest the move can end, past the rise (6 to 6.5 s) and the step off (7.1 s)
  const b: Body = { ...seatBody({ lie: true }), gestures: [{ start: us(3), end: us(9.5), activity: 'situps', run: 'r1' }] };
  b.seatMoves = b.seatMoves!.map((m) => ({ ...m, run: 'r1' }));
  const at = seatTake(b);
  assert.equal(at(4).activity, 'situps'); assert.equal(at(5.9).activity, 'situps');
  for (const t of ticksIn(6.05, 9.4)) {
    assert.notEqual(at(t).activity, 'situps', `take at ${t}`);
    assert.notEqual(activityAt(b, us(t)), 'situps', `activityAt at ${t}`);
  }
  assert.equal(at(6.3).activity, 'lie', 'it lies while the rise begins');
  // and whoever opens the page just then is told the same end
  assert.equal((at(6.3).state.gestureSpan as { end: number } | undefined)?.end, us(6));
  // another run's act goes on
  const other: Body = { ...b, gestures: [{ start: us(3), end: us(6.4), activity: 'situps', run: 'r2' }] };
  assert.equal(seatTake(other)(6.2).activity, 'situps');
});
