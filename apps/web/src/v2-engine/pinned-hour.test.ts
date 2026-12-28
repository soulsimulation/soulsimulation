// #11306: a moment looked back to has the hour its creator had pinned then (`god time HH:MM`), read from the records the
// history holds of that moment. So a film of an afternoon pinned at night is a film by day.
//   node --test apps/web/src/v2-engine/pinned-hour.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { nodeRec } from './history-nodes.ts';
import { CarriedParts, bundledEntries } from './take-parts.ts';
import { TICK_US, TICKS } from './takes.ts';
import { nightOf, setClockNight, setSkyPalette } from '../gen-mesh/motion.ts';

const HOUR = 3_600_000_000, S = 1_000_000, T0 = 1_000 * TICKS * TICK_US, BUNDLE = 10 * S;
(globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/x/' };
/** The world's own node as the history gives it, 21:10 local at T0; whole numbers may come as bigints. */
const world = (hour?: unknown, palette?: string) => ({ ...nodeRec(new Map<number, unknown>([[1, [new Uint8Array(16).fill(1), 0]], [2, 'souls:place@1'], [6, new Map<number, unknown>([
  [60, 86_400], [61, BigInt(Date.UTC(2026, 11, 27, 2, 10) * 1000 - T0)], [62, [[0, -5 * HOUR]]], [75, 'souls:clear'], [76, 0], [77, 0], [78, 0], [79, BigInt(T0 + 60 * S)],
  ...(hour === undefined ? [] : [[91, hour] as [number, unknown]]), ...(palette === undefined ? [] : [[89, palette] as [number, unknown]])])]])), id: 'w.0' });
const kind = { ...nodeRec(new Map<number, unknown>([[1, [new Uint8Array(16).fill(1), 9]], [2, 'souls:kind@1'], [6, new Map()]])), id: 'w.9' };

/** The past of ten seconds in which the world's node was changed as `changes` say, from what it was at their start. */
async function past(first: unknown, changes: [number, unknown, string?][], hour?: string) {
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [kind, world(first)], samples: [],
      timeline: { from: T0, transitions: changes.map(([at, h, palette]) => ({ at: T0 + at, nodes: [world(h, palette)], removed: [], samples: [] })) } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, hour, new CarriedParts({ apply: () => {} }, bundledEntries({})));
  const chunks = await h.chunks(T0 / TICK_US, T0 / TICK_US + 10 * TICKS, 10);
  return { h, chunks, at: (s: number) => h.pinnedHour(T0 + s * S) };
}

test('an hour pinned for a while: the moments between are drawn at it, those before and after at the world\'s own', async () => {
  const { h, chunks, at } = await past(undefined, [[3 * S, 14 * HOUR], [6 * S, 'souls:live']]);
  assert.deepEqual([0, 1, 2.9, 3, 4.5, 5.9, 6, 9].map(at), [null, null, null, 840, 840, 840, null, null]);
  assert.match((chunks[4].take as { finalState: { env: { datetime: string } } }).finalState.env.datetime, /^2026-12-26T21:10/, 'the time the page says stays the world\'s');
  h.stop();
});

test('an hour pinned only after the moment shown, or not held, is not that moment\'s; one pinned long before it is', async () => {
  const later = await past(undefined, []);
  assert.deepEqual([0, 5, 9].map(later.at), [null, null, null], 'whatever the live world has pinned by now');
  assert.equal(later.at(-60), null, 'a moment of no window that is held');
  const before = await past(BigInt(6.5 * HOUR), []);
  assert.deepEqual([0, 5, 9].map(before.at), [390, 390, 390]);
  later.h.stop(); before.h.stop();
});

test('a page asked for an hour of its own (`?hour=`) draws the past at that', async () => {
  const { h, chunks, at } = await past(14 * HOUR, [], '18:30');
  assert.equal(at(5), null);
  assert.match((chunks[0].take as { finalState: { env: { datetime: string } } }).finalState.env.datetime, /T18:30/);
  h.stop();
});

test('#11482: the sky has the palette of the moment looked back to; one taken back again is none', async () => {
  const { h } = await past(undefined, [[3 * S, undefined, 'souls:night'], [6 * S, undefined, 'souls:mars-desert'], [9 * S, undefined, '']]);
  assert.deepEqual([0, 2.9, 3, 5.9, 6, 8.9, 9, -60].map((s) => h.skyPalette(T0 + s * S)), ['clear-day', 'clear-day', 'night', 'night', 'mars-desert', 'mars-desert', 'clear-day', null]);
  h.stop();
});

test('#11482: lamps go by that palette, and by the one the world came with when none is known', () => {
  const day = { state: { sky: { palette: 'clear-day' } } } as never, night = { state: { sky: { palette: 'night' } } } as never;
  setClockNight(0);
  try {
    assert.deepEqual([nightOf(day), nightOf(night)], [0, 1]);
    setSkyPalette('night'); assert.equal(nightOf(day), 1);
    setSkyPalette('clear-day'); assert.equal(nightOf(night), 0);
  } finally { setClockNight(null); setSkyPalette(null); }
});
