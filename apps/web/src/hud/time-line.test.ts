import assert from 'node:assert/strict';
import test from 'node:test';
import { encode } from 'cborg';
import { comeTo, barsOf, marksOf, pressed, rangesFor, spanAt, stepped, zoneOffset } from './time-line.ts';
import { HistoryActivity, SLOT_US, busyOf, stretches } from '../v2-engine/history-activity.ts';
import { DAY_US, dayCountsKey, dayIndexKey, yearCountsKey } from '../v2-engine/history-keys.ts';

const MIN = 60e6, HOUR = 60 * MIN, day = 20_812, now = day * DAY_US + 6 * HOUR, first = now - 31 * DAY_US;

test('a range shows the newest span while the moment is in it, else one around the moment', () => {
  assert.deepEqual(spanAt('hours', now, first, now), { from: now - 3 * HOUR, to: now });
  assert.deepEqual(spanAt('hours', now - 2 * HOUR, first, now), { from: now - 3 * HOUR, to: now });
  const old = now - 17 * DAY_US, there = spanAt('hours', old, first, now);
  assert.deepEqual(there, { from: old - 1.5 * HOUR, to: old + 1.5 * HOUR }, 'an evening of weeks ago is three hours wide too');
  assert.equal(spanAt('hours', old + HOUR, first, now, there), there, 'it does not slide while the moment is inside it');
  assert.notDeepEqual(spanAt('hours', old + 2 * HOUR, first, now, there), there, 'and goes along once it is not');
  assert.deepEqual(spanAt('all', old, first, now), { from: first, to: now });
  assert.equal(spanAt('day', first + MIN, first, now).from, first, 'nothing before the first moment');
  assert.deepEqual(rangesFor(first, now).map((r) => r.id), ['hours', 'day', 'week', 'all']);
  assert.deepEqual(rangesFor(now - 5 * HOUR, now).map((r) => r.id), ['hours', 'all'], 'a young world has no week');
  assert.deepEqual(rangesFor(now - HOUR, now).map((r) => r.id), ['hours']);
});

test('a press at the end is live; steps add up, stop at the first moment and end at live', () => {
  const s = spanAt('hours', now, first, now);
  assert.equal(pressed(1, s, now), null);
  assert.equal(pressed(0.5, s, now), now - 1.5 * HOUR);
  assert.equal(pressed(1, spanAt('hours', now - 9 * DAY_US, first, now), now), now - 9 * DAY_US + 1.5 * HOUR, 'the end of an old span is no more live than its middle');
  let at: number | null = now - 10 * MIN;
  for (let i = 0; i < 5; i++) at = stepped(at!, -MIN, first, now);
  assert.equal(at, now - 15 * MIN);
  assert.equal(stepped(first + MIN / 2, -MIN, first, now), first);
  assert.equal(stepped(now - MIN, MIN, first, now), null);
});

test('bars: what happened, and nothing of what the sky does by itself', () => {
  const counts = new Map<number, unknown>([[4, ['souls:light-changed', 'souls:said', 'souls:weather-changed', 'souls:made']], [5, [[3, 0, 1], [6, 2, 1], [23, 1, 90], [23, 3, 10], [24, 1, 25]]]]);
  const busy = busyOf(counts, day * DAY_US, SLOT_US);
  assert.deepEqual(busy, [{ at: day * DAY_US + 23 * SLOT_US, n: 100 }, { at: day * DAY_US + 24 * SLOT_US, n: 25 }]);
  const bars = barsOf(busy, { from: now - 3 * HOUR, to: now }, SLOT_US);
  assert.deepEqual(bars.map((b) => b.h), [1, 0.5]);
  assert.ok(barsOf(Array.from({ length: 1008 }, (_, i) => ({ at: now - 7 * DAY_US + i * SLOT_US, n: 1 })), { from: now - 7 * DAY_US, to: now }, SLOT_US).length <= 73);
});

test('marks stand on whole hours of the clock shown', () => {
  assert.equal(zoneOffset(now, 'America/New_York'), -5 * HOUR);
  assert.equal(zoneOffset(now, 'Asia/Kolkata'), 5.5 * HOUR);
  const { at, days } = marksOf({ from: now - 3 * HOUR + MIN, to: now + MIN }, 'Asia/Kolkata');
  assert.equal(days, false); assert.equal(at.length, 3);
  for (const t of at) assert.equal((t + 5.5 * HOUR) % HOUR, 0);
  assert.equal(marksOf({ from: first, to: now }, 'UTC').days, true);
});

test('steps go from one busy stretch to the one before or after, over quiet days, to its first recorded minute', async () => {
  assert.deepEqual(stretches([10, 11, 13, 20].map((i) => ({ at: i * SLOT_US, n: 1 }))), [10 * SLOT_US, 20 * SLOT_US]);
  const old = day - 17, asked: string[] = [], one = (rows: number[][]) => encode(new Map<number, unknown>([[4, ['souls:light-changed', 'souls:said']], [5, rows]]));
  const files: Record<string, Uint8Array> = {
    [yearCountsKey(57)]: one([[old - 57 * 365, 1, 9], [old + 5 - 57 * 365, 0, 9], [day - 57 * 365, 1, 9]]),
    [dayCountsKey(old)]: one([[18, 1, 4], [19, 1, 4]]), [dayCountsKey(day)]: one([[3, 0, 1], [23, 1, 9], [24, 1, 9]]),
    [dayIndexKey(day)]: encode(new Map<number, unknown>([[1, 1], [2, day], [3, [[day * DAY_US + 3 * SLOT_US, new Uint8Array(1), new Uint8Array(32)], [day * DAY_US + 23 * SLOT_US + 3 * MIN, new Uint8Array(1), new Uint8Array(32)]]]])),
  };
  const h = new HistoryActivity('https://x.test/', async (k) => { asked.push(k); return files[k] ?? null; }, () => 0);
  const tonight = day * DAY_US + 23 * SLOT_US + 3 * MIN, then = old * DAY_US + 18 * SLOT_US;
  assert.equal(await h.step(-1, now, first, now), tonight, 'the last thing that happened');
  assert.equal(await h.step(-1, tonight + 5 * MIN, first, now), tonight, 'back to the beginning of the stretch it is in');
  assert.equal(await h.step(-1, tonight, first, now), then, 'then to the one before, days back');
  assert.equal(await h.step(-1, then, first, now), null, 'and there is none before it');
  assert.equal(await h.step(1, then + MIN, first, now), tonight);
  assert.equal(await h.step(1, tonight, first, now), null);
  assert.equal(asked.length, new Set(asked).size, 'nothing is read twice');
  // a world on its own clock is in its day 0: no day before that is asked for
  const own: string[] = [], young = new HistoryActivity('https://x.test/', async (k) => { own.push(k); return ({ [yearCountsKey(0)]: one([[0, 1, 9]]), [dayCountsKey(0)]: one([[2, 1, 9]]) } as Record<string, Uint8Array>)[k] ?? null; }, () => 0);
  assert.equal(await young.step(-1, HOUR, 0, HOUR), 2 * SLOT_US);
  assert.deepEqual(own, [yearCountsKey(0), dayCountsKey(0), dayIndexKey(0)]);
  // #11274: nor is a day of which the year counts nothing, as the one before a world began; one it counts is read, for a stretch goes on over midnight
  const midnight = day * DAY_US, early: Record<string, Uint8Array> = { [yearCountsKey(57)]: one([[day - 57 * 365, 1, 9]]), [dayCountsKey(day)]: one([[0, 1, 9], [1, 1, 9]]) }, read: string[] = [];
  const of = () => new HistoryActivity('https://x.test/', async (k) => { read.push(k); return early[k] ?? null; }, () => 0);
  assert.equal(await of().step(-1, now, midnight, now), midnight);
  assert.ok(!read.includes(dayCountsKey(day - 1)), 'the day before the world began is not asked for');
  early[yearCountsKey(57)] = one([[day - 1 - 57 * 365, 1, 9], [day - 57 * 365, 1, 9]]); early[dayCountsKey(day - 1)] = one([[142, 1, 3], [143, 1, 3]]);
  assert.equal(await of().step(-1, now, first, now), midnight - 2 * SLOT_US, 'a stretch over midnight begins where it began');
});

test('a jump has come when its moment is on the screen, not when the present has gone on a little', () => {
  const live = 35_965_821_007, past = 35_965_749_229, slack = 110;
  assert.equal(comeTo(past, live, live, true, slack), false, 'being read');
  assert.equal(comeTo(past, live + 100, live, false, slack), false, 'read, and the page still shows the present, five seconds on');
  assert.equal(comeTo(past, past + 16, live, false, slack), true, 'there');
  assert.equal(comeTo(past, past - 90_000, live, false, slack), true, 'nothing was recorded then: the nearest moment');
  assert.equal(comeTo(live - 20, live, live - 1, false, slack), true, 'a step so small that both are near');
  assert.equal(comeTo(past, null, live, false, slack), false);
});
