// #6028: the page draws a one-hand gesture on the arm the world's record names (`limbs`), as a point already is. A take
// whose records name no hand is the take it always was.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { LOOPED, ONE_HAND_GESTURES, activityFrame, onRecordedHand } from '../../../../mars/viewer/app/engine-view/activity-poses.ts';
import { GESTURES, HAND_RETURN, gestureFrom, gestureHandAt, moveHandAt, loopHandAt, reachAt } from './take-gestures.ts';
import { chunkOf, TICK_US, type Body } from './takes.ts';

const FROM = 2000, t0 = FROM * TICK_US, frame = { rulesVersion: 'test/1', datetime: null };
const wave = (limbs?: string[], start = t0 + 200_000) => gestureFrom({ name: 'souls:wave@1', start, ends: [start + 1_500_000], ...(limbs ? { limbs } : {}) })!;
const body = (gestures: Body['gestures']): Body => ({ entity: 'v2_a', soul: 's-a', name: 'Ada', heading: 0, samples: [{ at: t0 - 1_000_000, p: [0, 0, 0] }], gestures });
const takeOf = (gestures: Body['gestures']) => chunkOf([body(gestures)], FROM, frame).take as unknown as Take;

test('a one-hand gesture keeps the hand its record names; two hands or none name none', () => {
  assert.equal(wave(['souls:hand-left']).hand, 'left');
  assert.equal(wave(['souls:hand-right']).hand, 'right');
  assert.equal(wave(['souls:hand-left', 'souls:hand-right']).hand, undefined);
  assert.equal(wave().hand, undefined);
  assert.equal(gestureFrom({ name: 'souls:touch@1', start: t0, ends: [t0 + 900_000], limbs: ['souls:hand-left'] })!.hand, 'left');
});

test('the recorded hand names the arm while the gesture plays and returns, and the newest gesture decides', () => {
  const left = wave(['souls:hand-left']), end = left.end;
  assert.equal(gestureHandAt([left], left.start - 1), null, 'before it');
  assert.equal(gestureHandAt([left], left.start), 'left');
  assert.equal(gestureHandAt([left], end + HAND_RETURN - 1), 'left', 'while the arm comes back');
  assert.equal(gestureHandAt([left], end + HAND_RETURN), null, 'after its return');
  assert.equal(gestureHandAt([wave(['souls:hand-right'])], t0 + 500_000), 'right');
  assert.equal(gestureHandAt([wave()], t0 + 500_000), null, 'no hand named: as before');
  assert.equal(gestureHandAt([wave(['souls:hand-left', 'souls:hand-right'])], t0 + 500_000), null, 'two hands: as before');
  const next = wave(['souls:hand-right'], end + 100_000);
  assert.equal(gestureHandAt([left, next], end + 200_000), 'right', 'a newer right-hand wave is drawn on the right');
  assert.equal(gestureHandAt([left, wave(undefined, end + 100_000)], end + 200_000), null, 'a newer wave naming no hand: as before');
});

test('#10451: a move has its hand while it goes on, not while the arm comes back; two moves have each their own', () => {
  const left = wave(['souls:hand-left']);
  assert.equal(moveHandAt([left], left.start - 1), null);
  assert.equal(moveHandAt([left], left.start), 'left');
  assert.equal(moveHandAt([left], left.end - 1), 'left');
  assert.equal(moveHandAt([left], left.end), null);
  assert.equal(moveHandAt([wave(['souls:hand-left', 'souls:hand-right'])], left.start), null, 'two hands: none of its own');
  assert.equal(moveHandAt([{ ...left, activity: 'reach' }], left.start), null, 'the page draws a reach, the world names no move for it');
  const nod = gestureFrom({ name: 'souls:nod@1', start: left.start, ends: [left.end] })!;
  // the hand of the move that is drawn: it changes in the frame the activity does, never as an older move ends under a newer one
  assert.equal(moveHandAt([left, nod], left.start), null, 'a nod over it: that hand goes back to what it holds');
  assert.equal(moveHandAt([left, wave(['souls:hand-right'], left.start + 1)], left.start + 1), 'right');
});

test('a look or a nod over a one-hand gesture leaves it on its recorded arm; a point or a handshake has its own hand, then the gesture its own again', () => {
  // A wave over 0-1.2 s with another move over 0.2-0.75 s: at 0.9 s, and while it lowers, the wave keeps its arm.
  const waveOn = (hand: string) => gestureFrom({ name: 'souls:wave@1', start: t0, ends: [t0 + 1_200_000], limbs: [hand] })!;
  const over = (name: string, limbs?: string[]) =>
    gestureFrom({ name, start: t0 + 200_000, ends: [t0 + 750_000], ...(limbs ? { limbs } : {}) }, [0, 1000])!;
  const others = [over('souls:look@1'), over('souls:nod@1'), over('souls:point@1', ['souls:hand-left']), over('souls:handshake@1', ['souls:hand-left'])];
  for (const hand of ['left', 'right'] as const)
    for (const g of others)
      for (const s of [0.5, 0.9, 1.5]) assert.equal(gestureHandAt([waveOn(`souls:hand-${hand}`), g], t0 + s * 1e6), s === 0.5 && g.hand ? 'left' : hand, `${g.activity} at ${s} s`); // #10451: drawn on the hand the world names
  const take = takeOf([waveOn('souls:hand-right'), over('souls:look@1')]);
  for (const s of [0.5, 0.9]) assert.equal(sampleTake(take, s).entities.v2_a.state.gestureHand, 'right', `the take at ${s} s`);
});

test('a take names the recorded hand while a one-hand wave plays and returns; one whose records name none is as it was', () => {
  const left = takeOf([wave(['souls:hand-left'])]);
  const at = (s: number) => sampleTake(left, s).entities.v2_a;
  assert.equal(at(0.1).state.gestureHand ?? null, null);
  assert.equal(at(0.5).activity, 'wave');
  assert.equal(at(0.5).state.gestureHand, 'left');
  assert.equal(at(1.9).state.gestureHand, 'left', 'the wave lowers on the same arm');
  assert.deepEqual(left.changes.filter((c) => c[2] === 'gestureHand').map((c) => c[3]), ['left']);
  const right = takeOf([wave(['souls:hand-right'])]);
  assert.equal(sampleTake(right, 0.5).entities.v2_a.state.gestureHand, 'right');
  // Records naming no hand give the take with no new field, change for change the take of the same wave named right
  // but for that field and #10451's: the hand the move is made with, only while it goes on.
  assert.deepEqual(right.changes.filter((c) => c[2] === 'moveHand').map((c) => c[3]), ['right']);
  const old = takeOf([wave()]);
  assert.ok(!old.changes.some((c) => c[2] === 'gestureHand' || c[2] === 'moveHand'));
  assert.deepEqual({ ...right, changes: right.changes.filter((c) => c[2] !== 'gestureHand' && c[2] !== 'moveHand') }, old);
});

test('each one-hand gesture recorded on the left is posed on the left arm; on the right, or two-handed, as before', () => {
  for (const activity of ONE_HAND_GESTURES) {
    const f = activityFrame(activity, 'idle', 1.2, 'v2_a', { since: 0.6 })!;
    assert.ok(f.hands && !f.hands[0] && f.hands[1], `${activity} is posed on one arm`);
    const moved = onRecordedHand(f, 'left')!;
    assert.deepEqual(moved.hands, [f.hands![1], null], `${activity}: the right arm's goal on the left arm`);
    if (f.handW) assert.deepEqual(moved.handW, [f.handW[1], f.handW[0]]);
    if (f.curl) assert.deepEqual(moved.curl, [f.curl[1], f.curl[0]]);
    assert.equal(onRecordedHand(f, 'right'), f, `${activity} on the right: the same frame`);
    assert.equal(onRecordedHand(f, undefined), f, `${activity} with no hand named: the same frame`);
  }
  const clap = activityFrame('clap', 'idle', 1.2, 'v2_a', { since: 0.6 });
  assert.equal(onRecordedHand(clap, 'left'), clap, 'a two-hand pose is not moved');
  assert.equal(onRecordedHand(null, 'left'), null);
});

// #10451: a handshake, a high five, a fist bump and a point without an aim too: the world names the right hand their content
// touches with, and the left while the right holds something; drawn on the right arm all the same, no hand made them.
test('every gesture the page draws on one arm follows the recorded hand', () => {
  for (const activity of new Set(Object.values(GESTURES).filter((id) => !id.startsWith('own-')))) {
    const f = activityFrame(activity, 'idle', 1.2, 'v2_a', { since: 0.6 });
    const oneArm = !!f?.hands && !f.hands[0] && !!f.hands[1];
    assert.equal(oneArm, ONE_HAND_GESTURES.has(activity), `${activity}: one arm ${oneArm}`);
  }
});

// #10373: a move that goes on (a diner's eating) keeps the hand its record names for as long as it goes on.
const dine = (limbs?: string[], start = t0 + 200_000) => gestureFrom({ name: 'souls:dine@1', start, ends: [start + 400_000, start + 60_000_000], ...(limbs ? { limbs } : {}) })!;
test('eating is posed on the recorded hand while the other rests; on the right, or with no hand named, as before', () => {
  for (const base of ['idle', 'sit', 'sit-ground']) for (const at of [0.2, 1.2, 1.7]) {
    const f = activityFrame('eat', base, at, 'v2_a', { since: at })!, moved = onRecordedHand(f, 'left')!;
    assert.deepEqual([moved.hands, moved.rest], [[f.hands![1], f.hands![0]], [false, true]], `${base} at ${at}`);
    assert.equal(moved.mouth, f.mouth); assert.equal(onRecordedHand(f, 'right'), f); assert.equal(onRecordedHand(f, undefined), f);
  }
  const both = [...LOOPED].filter((a) => { const f = activityFrame(a, 'idle', 1.2, 'v2_a', { since: 0.6 }); return !!f && onRecordedHand(f, 'left') !== f; });
  assert.deepEqual(both.sort(), ['eat', 'handwork'], 'the drawings of a move that goes on that work with one hand today');
});
test('work at a bench is posed on the recorded hand while the other lies by; on the right, or with no hand named, as before', () => {
  for (const base of ['idle', 'sit', 'sit-ground']) for (const at of [0.2, 1.2, 1.7]) {
    const f = activityFrame('handwork', base, at, 'v2_a', { since: at })!, moved = onRecordedHand(f, 'left')!;
    assert.deepEqual([moved.hands, moved.rest], [[f.hands![1], f.hands![0]], [false, true]], `${base} at ${at}`);
    assert.deepEqual(moved.work, { ...f.work!, off: [f.work!.off[1], f.work!.off[0]] }); assert.equal(onRecordedHand(f, 'right'), f); assert.equal(onRecordedHand(f, undefined), f);
  }
});

test('the hand of a move that goes on is named while the other hand takes a thing, and after it; then while the arm comes back', () => {
  const eat = dine(['souls:hand-left']), reach = { ...reachAt(t0 + 5_000_000, [0, 0, 0], 1), hand: 'right' as const }, wave1 = wave(['souls:hand-right'], t0 + 20_000_000);
  for (const s of [0.3, 5, 6, 9, 20.5, 40]) assert.equal(loopHandAt([eat, reach, wave1], t0 + s * 1e6), 'left', `at ${s} s`);
  assert.equal(gestureHandAt([eat, reach], t0 + 5_000_000), 'right', 'the reach has its own');
  assert.equal(loopHandAt([eat], t0), null); assert.equal(loopHandAt([eat], eat.end + HAND_RETURN - 1), 'left'); assert.equal(loopHandAt([eat], eat.end + HAND_RETURN), null);
  for (const limbs of [undefined, ['souls:hand-left', 'souls:hand-right']]) assert.equal(loopHandAt([dine(limbs)], t0 + 1_000_000), null);
  const take = takeOf([eat]); assert.equal(sampleTake(take, 0.5).entities.v2_a.state.loopHand, 'left'); assert.deepEqual(take.changes.filter((c) => c[2] === 'loopHand').map((c) => c[3]), ['left']);
  assert.ok(!takeOf([dine()]).changes.some((c) => c[2] === 'loopHand' || c[2] === 'gestureHand'), 'a record that names none gives the take it always gave');
});
