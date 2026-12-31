// #12168: a moment whose minute the world has not made again yet after a start is never drawn as an older one.
import assert from 'node:assert/strict';
import test from 'node:test';
import { rewindWindow } from '../ground/WorldGeometry.ts';
import { DAY_US, dayIndexOf, walk, type DayIndex } from './history-keys.ts';
import type { Seeked } from './history-worker.ts';
import { V2History } from './history.ts';
import { awaitMoment, awaitedMoment, notYet, onceThere } from './not-yet.ts';
import { TICK_US } from './takes.ts';

const MIN = 60_000_000, day0 = 20_817, T = day0 * DAY_US, TICKS = 20;
const index = (day: number, minutes: number[], unsure?: number[][]): DayIndex => dayIndexOf(new Map<number, unknown>([[1, 1], [2, day],
  [3, minutes.map((m) => [T + m * MIN, new TextEncoder().encode(`b${m}`), new Uint8Array(32)])], ...(unsure ? [[6, unsure.map((t) => t.map((m) => T + m * MIN))] as [number, unknown]] : [])]));
const days = (of: Record<number, DayIndex>) => async (day: number) => of[day] ?? null;
const at = (m: number) => T + m * MIN, now = at(600);

test('#12168: a list that lacks minutes answers what it knows and refuses the rest', async () => {
  // minutes 3 to 5 are not made again yet, nor what came after minute 9; minute 2 was a still one
  const ix = index(day0, [0, 1, 6, 9], [[3, 6], [9]]), ask = (m: number) => walk(at(m), now, T, days({ [day0]: ix }));
  assert.equal((await ask(1.5))!.key, 'b1');
  assert.equal(await (await ask(1.5))!.later(), at(3), 'the stillness is known to last until there');
  assert.equal((await ask(2.9))!.key, 'b1');
  for (const m of [3, 4.5, 5.9, 9, 9.5, 500]) await assert.rejects(ask(m), notYet, `minute ${m}`);
  assert.equal((await ask(6))!.key, 'b6');
  assert.equal(await (await ask(8))!.later(), at(9));
  // whole again
  const whole = await walk(at(4.5), now, T, days({ [day0]: index(day0, [0, 1, 3, 4, 5, 6, 9]) }));
  assert.equal(whole!.key, 'b4');
  assert.equal(await whole!.later(), at(5));
});

test('#12168: a day before its first minute, and the day after, refuse too', async () => {
  const of = days({ [day0 - 1]: index(day0 - 1, [-1000]), [day0]: index(day0, [30], [[10, 30]]), [day0 + 1]: index(day0 + 1, []) });
  assert.equal((await walk(at(5), at(2000), T - DAY_US, of))!.key, 'b-1000', 'still since the day before');
  assert.equal(await (await walk(at(5), at(2000), T - DAY_US, of))!.later(), at(10));
  assert.equal(await (await walk(at(-900), at(2000), T - DAY_US, of))!.later(), at(10), 'seen from the day before too');
  await assert.rejects(walk(at(12), at(2000), T - DAY_US, of), notYet);
  const tail = days({ [day0]: index(day0, [30], [[30]]), [day0 + 1]: index(day0 + 1, []) });
  await assert.rejects(walk(at(1500), at(2000), T, tail), notYet, 'the next day, by the last minute of this one');
});

test('#12168: a list without the mark, as every older world writes it, is read as before', async () => {
  const f = await walk(at(4.5), now, T, days({ [day0]: index(day0, [0, 1, 6]) }));
  assert.equal(f!.key, 'b1');
  assert.equal(await f!.later(), at(6));
});

/** A world whose history says what `list` says now. */
const world = (list: () => DayIndex) => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/x/' };
  const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [0, 0, 0, 1], at: null };
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    void walk(m.at, now, T, async (day) => (day === day0 ? list() : null)).then(async (f) => {
      w.onmessage?.({ data: { t: 'seeked', s: { seq: m.seq, at: m.at, start: f!.start, length: MIN, next: await f!.later(), nodes: [place], samples: [] } as unknown as Seeked } } as MessageEvent);
    }, (e: Error) => w.onmessage?.({ data: { t: 'error', seq: m.seq, message: e.message } } as MessageEvent));
  }, terminate() {} };
  return new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
};
const short = index(day0, [0, 1], [[2]]), unknown = at(2) / TICK_US;

for (const s of [30, 30.4, 37.35]) test(`#12168: a past played from ${s} s before the unknown stops at it, and goes on once it is known`, async () => {
  let ix = short; const h = world(() => ix), from = Math.round(unknown - s * TICKS);
  const got = await h.chunks(from, from + 60 * TICKS, 60), end = got.at(-1)!.toTick;
  assert.ok(end <= unknown && end > unknown - 3 * TICKS, `ends ${(unknown - end) / TICKS} s before it`);
  await assert.rejects(h.chunks(end, end + 60 * TICKS, 60), notYet, 'not an empty window, which would be the end of the recording');
  ix = index(day0, [0, 1, 2, 3]);
  const more = await h.chunks(end, end + 60 * TICKS, 60);
  assert.equal(more[0].fromTick, end); assert.ok(more.length > 50);
});

for (const s of [0, 0.5, 2, 5, 9, 10, 12]) test(`#12168: a jump to ${s} s into the unknown is not yet there, though its window begins before`, async () => {
  const tick = unknown + s * TICKS, { from, to } = rewindWindow(tick, TICKS);
  await assert.rejects(world(() => short).chunks(from, Math.min(to, tick + 30 * TICKS), 60, undefined, undefined, tick), notYet);
});

test('#12168: a jump to 20 s before the unknown shows its moment', async () => {
  const tick = unknown - 20 * TICKS, { from, to } = rewindWindow(tick, TICKS);
  const got = await world(() => short).chunks(from, Math.min(to, tick + 30 * TICKS), 60, undefined, undefined, tick);
  assert.ok(got[0].fromTick <= tick && got.at(-1)!.toTick > tick && got.at(-1)!.toTick <= unknown);
});

test('#12168: the wait ends once the moment is there, and when the viewer goes elsewhere', async () => {
  let asked = 0, went = 0;
  const later = async () => { if (++asked < 3) return walk(at(4), now, T, days({ [day0]: index(day0, [0], [[3]]) })); };
  awaitMoment(later, async () => { went++; return true; }, new AbortController().signal, 1);
  assert.equal(await awaitedMoment(), true);
  assert.deepEqual([asked, went, awaitedMoment()], [3, 1, null]);
  const gone = new AbortController();
  awaitMoment(() => walk(at(4), now, T, days({ [day0]: index(day0, [0], [[3]]) })), async () => { went++; return true; }, gone.signal, 1);
  const wait = awaitedMoment(); gone.abort();
  assert.equal(awaitedMoment(), null, 'given up at once: what fails next is not this');
  assert.equal(await wait, null);
  assert.equal(went, 1, 'nobody is taken along who has gone elsewhere');
  assert.equal(await onceThere(later, gone.signal, 1), false);
});

test('#12168: the wait ends when the world has passed the moment and has nothing there', async () => {
  // the remake is at minute 2, then past minute 4, which it left out: before it there is nothing at all
  const lists = [index(day0, [6], [[0, 6]]), index(day0, [6], [[2, 6]]), index(day0, [6])]; let n = 0;
  const look = () => walk(at(4), now, T, days({ [day0]: lists[Math.min(n++, 2)] })).then((f) => { if (!f) throw new Error('no history in the year before it'); });
  awaitMoment(look, () => look().then(() => true, () => false), new AbortController().signal, 1);
  assert.equal(await awaitedMoment(), false, 'and the panel says that it could not be loaded, as today');
  assert.equal(n, 4);
});

test('#12168: a wait that finds another part missing goes on as one wait', async () => {
  const none = async () => {}, signal = new AbortController().signal;
  awaitMoment(none, async () => { awaitMoment(none, async () => true, signal, 1); return false; }, signal, 1);
  assert.equal(await awaitedMoment(), true);
});
