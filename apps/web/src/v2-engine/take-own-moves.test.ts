// #10933: a world's own movement from its record to its pose: found by its full name alone, drawn over its own length, on
// the hand that the world names, over a seat only when it says so, with the side lean, the feet and the closed hand.
import test from 'node:test';
import assert from 'node:assert/strict';
import { gestureFrom, gestureOf, isConsume, juggleFrom, LOOP_HOLD, LOOPS, seatMoveFrom, SEATED_GESTURES } from './take-gestures.ts';
import { isLadderClimb } from './take-holds.ts';
import { recordedConsumeMove } from '../../../../mars/viewer/app/engine-view/held-entry.ts';
import { ACTIVITY_OVERLAYS, activityFrame, LOOPED, ONE_HAND_GESTURES, onRecordedHand } from '../../../../mars/viewer/app/engine-view/activity-poses.ts';
import { CLIP_BODY, libraryPick } from '../../../../mars/viewer/app/engine-view/clip-library.ts';
import { learnOwn } from '../../../../mars/viewer/app/engine-view/own-drawings.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { gestureSpanRec, TICK_US, TICKS } from './takes.ts';

const T0 = 1_000_000_000_000, UP = [180, 90, 190], DOWN = [60, 20, -600];
const phases = { start_up_us: 500_000, recovery_us: 1_500_000 };
const keys = (left: number[] | null, right: number[] | null, more = {}) => [{ at_permille: 0, hands: [left && DOWN, right && DOWN] }, { at_permille: 500, hands: [left, right], ...more }, { at_permille: 1000, hands: [left && DOWN, right && DOWN] }];
learnOwn('mine:board@12ab', {
  salute: { phases, draw: { keys: keys(null, UP) } }, left: { phases, seated: true, draw: { keys: keys(UP, null, { curl_permille: [800, 0] }) } },
  sway: { phases, draw: { loop: true, keys: keys(UP, UP, { side_mrad: 280, feet_mm: 320, curl_permille: [1000, 500], lean_mrad: 100 }) } },
  fold: { phases, draw: { clip: 'Idle_FoldArms_Loop', mode: 'loop', body: 'stand' } },
});
const own = (name: string) => `mine:board@12ab/${name}`;
const made = (name: string, limbs: string[]) => gestureFrom({ name: own(name), start: T0, ends: [T0 + 500_000, T0 + 2_000_000], limbs })!;
const pose = (name: string, since: number, base = 'idle') => activityFrame(gestureOf(own(name))!, base, 3, 'v2_a', { since })!;

test('a record of it is a gesture over its own length, on the hand the world names', () => {
  const g = made('salute', ['souls:hand-left']);
  assert.deepEqual([g.start, g.end, g.hand, g.activity], [T0, T0 + 2_000_000, 'left', gestureOf(own('salute'))]);
  assert.ok(ACTIVITY_OVERLAYS.has(g.activity!) && ONE_HAND_GESTURES.has(g.activity!) && !LOOPS.has(g.activity!));
  // Its age is kept through its end and the return to rest, as a common one's is (takes.ts).
  assert.deepEqual(gestureSpanRec([g], T0 + 2_100_000), { activity: g.activity, start: g.start, end: g.end });
  const up = pose('salute', 1);
  assert.deepEqual(up.hands, [null, [0.18, 0.09, 0.19]]);
  assert.deepEqual(onRecordedHand(up, 'left')!.hands, [[0.18, 0.09, 0.19], null]);
});

test('one written for the left hand is made with the hand that was free', () => {
  const up = pose('left', 1);
  assert.deepEqual([up.hands, up.curl], [[null, [0.18, 0.09, 0.19]], [0, 0.8]]);
  assert.deepEqual([onRecordedHand(up, 'left')!.hands, onRecordedHand(up, 'left')!.curl], [[[0.18, 0.09, 0.19], null], [0.8, 0]]);
});

test('it leans to the side, stands wide, closes its hands, and goes on in a loop', () => {
  const f = pose('sway', 1), g = made('sway', []);
  assert.deepEqual([f.side, f.feetOut, f.curl, f.lean], [0.28, 0.32, [1, 0.5], 0.1]);
  assert.deepEqual([pose('sway', 3).side, pose('sway', 2).side], [0.28, 0]);
  assert.equal(g.end, T0 + 2_000_000 + LOOP_HOLD);
  assert.ok(LOOPED.has(g.activity!) && LOOPS.has(g.activity!) && gestureSpanRec([g], T0 + 1) === null);
});

test('one that goes to a point of the thing gives its record a press from its keys (#11060)', () => {
  const to = [DOWN, UP, 'point', 'point', DOWN], at = [0, 200, 400, 650, 1000];
  learnOwn('mine:bell@12ab', { ring: { phases: { start_up_us: 800_400, slide_us: 500_000, recovery_us: 699_600 }, draw: { keys: to.map((h, i) => ({ at_permille: at[i], hands: [null, h] })) } } });
  const ring = (limbs: string[]) => gestureFrom({ name: 'mine:bell@12ab/ring', start: T0, ends: [T0 + 800_400, T0 + 1_300_400, T0 + 2_000_000], limbs, target: 'x', contact: 'rim' })!;
  const press = { start: T0 + 400_000, contact: T0 + 800_400, second: T0 + 1_300_000, end: T0 + 2_000_000, rests: true };
  assert.deepEqual(['left', 'right'].map((h) => ring([`souls:hand-${h}`]).press), [{ hand: 'left', ...press }, { hand: 'right', ...press }]);
  assert.equal(made('salute', ['souls:hand-left']).press, undefined);
});

test('over a seat it is drawn only when it may be made seated', () => {
  assert.deepEqual(['salute', 'left'].map((n) => SEATED_GESTURES.has(gestureOf(own(n))!)), [false, true]);
});

test('one drawn by a clip plays that clip, standing', () => {
  const activity = gestureOf(own('fold'))!, at = (seated: boolean) => libraryPick({ activity, base: seated ? 'sit' : 'idle', seated, ground: false, speaking: false, speed: 0 });
  assert.ok(CLIP_BODY.has(activity));
  assert.deepEqual(at(false), { clip: 'Idle_FoldArms_Loop', mode: 'loop', body: 'stand' });
  assert.equal(at(false), at(false));
  assert.equal(at(true)?.body, 'seat');
  assert.equal(pose('fold', 1).hands, null);
});

test('neither its own word nor its kind\'s is read as a common movement', () => {
  for (const word of ['wave', 'sit', 'consume', 'climb', 'juggle', 'hold_hand']) for (const name of [`mine:${word}@12ab/salute`, `mine:board@12ab/${word}`]) {
    const move = { name, start: T0, ends: [T0 + 1, T0 + 2], target: 'x', body: 'b', run: '1' };
    assert.deepEqual([gestureOf(name), gestureFrom(move), seatMoveFrom(move), juggleFrom(move), isConsume(name), isLadderClimb(name)], [null, null, null, null, false, false], name);
    assert.equal(recordedConsumeMove(move), undefined, name);
  }
  assert.ok(recordedConsumeMove({ name: 'souls:consume@1', start: T0, ends: [T0 + 1, T0 + 2], target: 'x', body: 'b', run: '1' }));
});

test('looking back, one whose kind a creator has since removed is drawn: the past brings its definition', async () => {
  const S = 1_000_000, kind = 'mine:gone@77ff', name = `${kind}/salute`, id = (n: number) => `${'07'.repeat(16)}.${n}`;
  const node = (n: number, of: string, more = {}) => ({ id: id(n), kind: of, parent: n ? id(0) : null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, ...more });
  const entry = new TextEncoder().encode(JSON.stringify({ kind: 'mine:gone', moves: { salute: { phases, draw: { keys: keys(null, UP) } } } }));
  const nodes = [node(0, 'souls:place@1'), node(3, 'souls:kind@1', { defines: kind, entry }), node(7, 'souls:body@1', { at: T0 })];
  const start = T0 + 5 * S, move = { name, start, ends: [start + 500_000, start + 2 * S], target: id(7), run: id(9), body: id(7), limbs: ['souls:hand-right'] };
  const worker = { onmessage: null as null | ((e: MessageEvent) => void), terminate() {}, postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: 60 * S, next: null, nodes, samples: [], timeline: { from: T0, transitions: [] }, gestures: [{ at: start, moves: [move], runEnds: [] }] } as unknown as Seeked;
    queueMicrotask(() => worker.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  } };
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  assert.equal(gestureOf(name), null, 'the page has not heard of it');
  const history = new V2History('/history/', () => worker as unknown as Worker, { rulesVersion: 'fixture' }), from = T0 / TICK_US + 4 * TICKS;
  const chunks = await history.chunks(from, from + 4 * TICKS, 4); history.stop();
  const doing = (at: number) => { const c = chunks.find((x) => x.fromTick <= at / TICK_US && at / TICK_US < x.toTick)!;
    return (Object.values(sampleTake(c.take as unknown as Take, (at - c.fromTick * TICK_US) / 1e6).entities)[0] as { activity?: string }).activity; };
  assert.ok(gestureOf(name));
  assert.deepEqual([doing(start - S / 2), doing(start + S)], ['idle', gestureOf(name)]);
});
