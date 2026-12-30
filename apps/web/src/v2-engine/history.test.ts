// R2: the old page's rewind of a moved world: a window of past chunks made from history bundles (history.ts), each
// bundle's state and motion played through a bridge of its own, every chunk on the way and none past the window.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { historyBase, V2History } from './history.ts';
import { dayIndexKey, dayIndexOf, headerKey, walk, yearCountsKey, type DayIndex } from './history-keys.ts';
import { ROW } from './source/moving.ts';
import { TICK_US, TICKS } from './takes.ts';
import { defaultLookOf, entityWithLook, type CatalogueBody } from './take-bodies.ts';
import { V2Bridge } from './bridge.ts';
import type { Seeked } from './history-worker.ts';
import { solarPosition } from '../../../../mars/viewer/engine/env/sun.ts';
import { setEquatorSun, sunSite } from '../sun-site.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, BUNDLE = 60_000_000; // world µs; bundles of a minute
const E = entityWithLook('v2_b_7', defaultLookOf('b.7'));
const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], at: null };
const body = (x: number) => ({ id: 'b.7', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [x, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], at: T0 });
/** A body that walks 1 m a second along +x for three minutes: each bundle's state at its moment, and its samples. */
function fakeWorker() {
  const asked: number[] = [];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    asked.push(m.at);
    const start = T0 + Math.floor((m.at - T0) / BUNDLE) * BUNDLE, x = (t: number) => (t - T0); // µs walked = µm
    const samples: Seeked['samples'] = [];
    for (let t = start; t < start + BUNDLE; t += 1_000_000) samples.push(['b.7', 'w.0', null, t, x(t), 0, 0]);
    const s: Seeked = { seq: m.seq, at: m.at, start, length: BUNDLE, next: start + BUNDLE < T0 + 3 * BUNDLE ? start + BUNDLE : null, nodes: [place, body(x(m.at))], samples };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  return { w, asked };
}

test('a past window is every chunk of it, made from the bundles that hold it, the body where it walked', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const { w, asked } = fakeWorker();
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  const from = (T0 + 30_000_000) / TICK_US, to = (T0 + 120_000_000) / TICK_US; // 0:30 to 2:00, across a bundle's edge
  const got = await h.chunks(from, to, 120);
  assert.equal(got.length, (to - from) / TICKS, 'every chunk from 0:30 to 2:00');
  got.forEach((c, i) => assert.equal(c.fromTick, from + i * TICKS));
  assert.deepEqual(asked, [T0 + 30_000_000, T0 + BUNDLE, T0 + 2 * BUNDLE], 'the moment, the next bundle, and the one after the window (the bridge makes a chunk once past it)');
  const at = (c: (typeof got)[number]) => sampleTake(c.take as unknown as Take, 0).entities[E].p[0];
  assert.ok(Math.abs(at(got[0]) - 30) < 0.01 && Math.abs(at(got.at(-1)!) - 119) < 0.01, `${at(got[0])} m at 0:30, ${at(got.at(-1)!)} m at 1:59`);
  assert.equal((await h.chunks(from, from + 10 * TICKS, 4)).length, 4, 'no more than asked');
});

test('a past window is made in the world\'s body catalogue, as the live page is (#5780: it was drawn in default people)', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const given: unknown[] = [], real = V2Bridge.prototype.looks;
  V2Bridge.prototype.looks = function (b) { given.push(b); return real.call(this, b); };
  try {
    const h = new V2History('/s/x/history/', () => fakeWorker().w as unknown as Worker, { rulesVersion: 'test/1' });
    const from = (T0 + 30_000_000) / TICK_US;
    await h.chunks(from, from + 4 * TICKS, 4);
    assert.deepEqual(given, [], 'no catalogue yet: nothing given');
    const rows = [{ hash: 'a'.repeat(64) }] as unknown as CatalogueBody[];
    h.looks(rows);
    await h.chunks(from, from + 4 * TICKS, 4);
    assert.deepEqual(given, [rows], 'the replay\'s bridge is given the catalogue');
  } finally { V2Bridge.prototype.looks = real; }
});

test('a past window asked for before the body catalogue is in waits for it (a link to a moment, opened cold, drew default people: #10637)', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const given: unknown[] = [], real = V2Bridge.prototype.looks;
  V2Bridge.prototype.looks = function (b) { given.push(b); return real.call(this, b); };
  try {
    const h = new V2History('/s/x/history/', () => fakeWorker().w as unknown as Worker, { rulesVersion: 'test/1' });
    const rows = [{ hash: 'a'.repeat(64) }] as unknown as CatalogueBody[], from = (T0 + 30_000_000) / TICK_US;
    let arrive!: () => void;
    h.looksComing(new Promise<void>((ok) => { arrive = () => { h.looks(rows); ok(); }; }));
    const window = h.chunks(from, from + 4 * TICKS, 4);
    setTimeout(arrive, 20);
    assert.equal((await window).length, 4);
    assert.deepEqual(given, [rows], 'the first window is made in the catalogue\'s bodies');
    h.looksComing(Promise.reject(new Error('no bodies.json')));
    assert.equal((await h.chunks(from, from + 4 * TICKS, 4)).length, 4, 'a catalogue that fails holds no replay back');
    h.looksComing(new Promise(() => {}), 10);
    assert.equal((await h.chunks(from, from + 4 * TICKS, 4)).length, 4, 'nor one that never answers');
  } finally { V2Bridge.prototype.looks = real; }
});

test('a window past the newest bundle (a quiet minute writes none) is played from where that bundle left the world', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // one bundle, 0:00 to 1:00, nothing after it yet: "Back 1 min" at 2:30 asks for 1:30 on
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const samples: Seeked['samples'] = [];
    for (let t = T0; t < T0 + BUNDLE; t += 1_000_000) samples.push(['b.7', 'w.0', null, t, Math.min(t - T0, 20_000_000), 0, 0]);
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [place, body(20_000_000)], samples };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  const from = (T0 + 90_000_000) / TICK_US, to = (T0 + 100_000_000) / TICK_US;
  const got = await h.chunks(from, to, 120);
  assert.equal(got.length, (to - from) / TICKS, 'every chunk of the quiet window');
  const at = (c: (typeof got)[number]) => sampleTake(c.take as unknown as Take, 0).entities[E].p[0];
  assert.ok(Math.abs(at(got[0]) - 20) < 0.01 && Math.abs(at(got.at(-1)!) - 20) < 0.01, `${at(got[0])} m: where it stopped`);
});

test('a moment long after the last kept minute makes its own seconds, not the hour before them, and they are the same', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // the minute 0:00 to 1:00 and the next one two hours later: an hour kept as its first minute, or a still stretch
  const sky = { 60: 86_400, 61: Date.UTC(2026, 5, 21, 10, 30) * 1000 }, NEXT = T0 + 120 * BUNDLE;
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const start = m.at < NEXT ? T0 : NEXT, samples: Seeked['samples'] = [];
    for (let t = start; t <= start + 31_000_000; t += 1_000_000) samples.push(['b.7', 'w.0', null, t, t - start, 0, 0]);
    const s = { seq: m.seq, at: m.at, start, length: BUNDLE, next: start === T0 ? NEXT : null, nodes: [{ ...place, sky }, body(0)], samples: [], timeline: { from: start, transitions: samples.map((x) => ({ at: x[3], nodes: [], removed: [], samples: [x] })) } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const made = new Set<number>(), real = V2Bridge.prototype.receive;
  V2Bridge.prototype.receive = function (m) { real.call(this, m); for (const c of this.view.takes.chunks) made.add(c.fromTick); };
  try {
    for (const minutes of [1.5, 20, 59, 100, 119.7]) { // the last goes on into the next kept minute
      const read = (from: number, limit: number) => new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }).chunks(from, to, limit, undefined, (NEXT + 10 * BUNDLE) / TICK_US);
      const from = (T0 + minutes * BUNDLE) / TICK_US, to = from + 40 * TICKS;
      made.clear();
      const got = await read(from, 120), count = made.size;
      assert.equal(got.length, 40, `${minutes} min: every second of the window`);
      assert.ok(count <= 40 + 120, `${minutes} min after the kept minute began: ${count} seconds made for 40`);
      // the same seconds of one window that is read from the kept minute on, which makes all of them on the way
      const all = await read(T0 / TICK_US, Infinity);
      assert.deepEqual(got, all.filter((c) => c.fromTick >= from), `${minutes} min: the seconds themselves`);
    }
  } finally { V2Bridge.prototype.receive = real; }
});

test('the history export: the route\'s, else beside the stream\'s views', () => {
  assert.equal(historyBase('/s/w/eden/views/a/b/', { v2History: '/s/w/eden/history/' }), '/s/w/eden/history/');
  assert.equal(historyBase('/s/v2w/views/a/b/', {}), '/s/v2w/history/');
  assert.equal(historyBase('/s/eden/', {}), null);
  assert.equal(historyBase('/s/eden/', { v2History: 'https://elsewhere/h/' }), null);
});

test('K3: the first moment is the first bundle of the first day with public events, back through the years; none is null', async () => {
  const { encode } = await import('cborg');
  const DAY = 86_400_000_000, now = 20780 * DAY + 5_000_000; // a world day in year 56
  // year 55 holds days 55*365+300 (the world's first) and later; year 56 its newer days, from its day 0 (the world ran
  // across the new year); nothing before year 55
  const files: Record<string, unknown> = {
    'history/everyone/counts/year/0056': new Map<number, unknown>([[1, 1], [2, 2], [3, 56], [5, [[0, 0, 2], [340, 0, 12]]]]),
    'history/everyone/counts/year/0055': new Map<number, unknown>([[1, 1], [2, 2], [3, 55], [5, [[310, 1, 4], [300, 0, 0], [301, 0, 7]]]]),
    [`bundles/${String(55 * 365 + 301).padStart(8, '0')}/index`]: new Map<number, unknown>([[1, 1], [2, 55 * 365 + 301], [3, [[(55 * 365 + 301) * DAY + 120_000_000, 'k', new Uint8Array(32)], [(55 * 365 + 301) * DAY + 60_000_000, 'k', new Uint8Array(32)]]]]),
  };
  const asked: string[] = [];
  const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
  globalThis.fetch = (async (u: URL) => {
    const path = String(u).replace('http://example.invalid/s/x/history/', ''); asked.push(path);
    return files[path] ? new Response(encode(files[path])) : new Response(null, { status: 404 });
  }) as typeof fetch;
  try {
    const h = new V2History('/s/x/history/', () => ({}) as Worker, { rulesVersion: 'test/1' });
    assert.equal(await h.first(now), (55 * 365 + 301) * DAY + 60_000_000, 'the first day with events (a slot with none is skipped), its first bundle');
    assert.deepEqual(asked.filter((p) => p.includes('/counts/')), ['history/everyone/counts/year/0056', 'history/everyone/counts/year/0055'],
      'year 55 began the record (its first day with events is not its day 0), so year 54, which the origin has not, is never asked');
    files['history/everyone/counts/year/0056'] = new Map<number, unknown>([[1, 1], [5, []]]);
    delete files['history/everyone/counts/year/0055'];
    assert.equal(await new V2History('/s/x/history/', () => ({}) as Worker, { rulesVersion: 'test/1' }).first(now), null, 'no events: no first moment');
  } finally {
    globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation;
  }
});

test('a young world: every seek names the world\'s first moment as its floor, so its walk asks no day before it', async () => {
  const { encode } = await import('cborg');
  const DAY = 86_400_000_000, day = 20781, first = day * DAY + 50_000_000_000; // the world began this day
  const files: Record<string, unknown> = {
    'history/everyone/counts/year/0056': new Map<number, unknown>([[1, 1], [5, [[day - 56 * 365, 0, 3]]]]),
    [`bundles/000${day}/index`]: new Map<number, unknown>([[1, 1], [2, day], [3, [[first, 'k', new Uint8Array(32)]]]]),
  };
  const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
  globalThis.fetch = (async (u: URL) => {
    const path = String(u).replace('http://example.invalid/s/x/history/', '');
    return files[path] ? new Response(encode(files[path])) : new Response(null, { status: 404 });
  }) as typeof fetch;
  const posted: { at: number; floor?: number }[] = [];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; floor?: number }) {
    posted.push(m);
    const s: Seeked = { seq: m.seq, at: m.at, start: first, length: BUNDLE, next: null, nodes: [place, body(0)], samples: [] };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  try {
    const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
    // "Back 1 min" a minute after the world began asks for a moment before its first bundle
    const from = Math.floor((first - 30_000_000) / TICK_US);
    await h.chunks(from, from + 60 * TICKS, 10);
    assert.ok(posted.length > 0 && posted.every((m) => m.floor === first && m.at >= first), JSON.stringify(posted));
  } finally {
    globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation;
  }
});

test('the history export\'s paths are the ones the origin serves: the counts under a second history/, the bundles not', () => {
  // the shapes soul.game answered 200 on 24 Nov (read-only curl of a moved world's export)
  const base = 'https://soul.game/s/w/a-a-0/history/', at = (k: string) => new URL(k, base).href;
  assert.equal(at(headerKey()), 'https://soul.game/s/w/a-a-0/history/header');
  assert.equal(at(dayIndexKey(20781)), 'https://soul.game/s/w/a-a-0/history/bundles/00020781/index');
  assert.equal(at(dayIndexKey(0)), 'https://soul.game/s/w/a-a-0/history/bundles/00000000/index');
  assert.equal(at(yearCountsKey(56)), 'https://soul.game/s/w/a-a-0/history/history/everyone/counts/year/0056');
  assert.equal(historyBase('/s/w/a-a-0/views/a/a-0/0/a-0/1/everyone/', {}), '/s/w/a-a-0/history/', 'the export beside the stream\'s views');
});

test('a world made through New world (its clock from 0): every history file the page asks of it is one its export serves', async () => {
  // my-mars-lab-2 on soul.game, 26 Nov (read-only curl): its export in bundles/00000000/ (200), the wall's day 20783
  // (bundles/00020783/index: 404), the page's live head 6 h 38 min of world time in, its newest bundle 8 min back
  const DAY = 86_400_000_000, nowUs = 23_916_000_000, first = 4_115_192_082, newest = 23_435_192_082;
  const served = (indexes: Map<number, DayIndex>) => {
    const asked: string[] = [];
    return { asked, get: async (day: number) => { asked.push(dayIndexKey(day)); return indexes.get(day) ?? null; } };
  };
  const created = new Map<number, DayIndex>([[0, [[first, 'bundles/00000000/a', new Uint8Array(32)], [newest, 'bundles/00000000/b', new Uint8Array(32)]]]]);
  for (const at of [nowUs - 60_000_000, nowUs, first]) { // Back 1 min, Pause, From the start
    const o = served(created), got = await walk(at, nowUs, first, o.get);
    assert.equal(got?.key, at === first ? 'bundles/00000000/a' : 'bundles/00000000/b');
    assert.equal(await got!.later(), at === first ? newest : null);
    assert.deepEqual(o.asked, [dayIndexKey(0)], `at ${at} µs: day 0's index only, never day 1's, which the world has not reached`);
  }
  // an imported world (Eden: its clock reads as the wall's): yesterday's newest bundle is followed into today's index
  const today = 20783, eden = new Map<number, DayIndex>([[today - 1, [[(today - 1) * DAY + 5e9, 'y', new Uint8Array(32)]]], [today, [[today * DAY + 7e9, 't', new Uint8Array(32)]]]]);
  const o = served(eden), y = await walk(today * DAY - 60_000_000, today * DAY + 60e9, undefined, o.get);
  assert.equal(await y!.later(), today * DAY + 7e9);
  assert.deepEqual(o.asked, [dayIndexKey(today - 1), dayIndexKey(today)]);
  const t = served(eden); await (await walk(today * DAY + 30e9, today * DAY + 60e9, undefined, t.get))!.later();
  assert.deepEqual(t.asked, [dayIndexKey(today)], 'today\'s newest bundle: no index of tomorrow');
  // the page's live head reaches the worker as the world's now; unknown (the first motion fetch), the window's end
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const { w } = fakeWorker(), posts: { seq: number; at: number; now?: number }[] = [], post = w.postMessage.bind(w);
  w.postMessage = (m) => { posts.push(m); post(m); };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  const from = (T0 + 30_000_000) / TICK_US, to = from + 4 * TICKS;
  await h.chunks(from, to, 4, undefined, to + 100);
  assert.ok(posts.length && posts.every((m) => m.now === (to + 100) * TICK_US), JSON.stringify(posts.map((m) => m.now)));
  posts.length = 0; await h.chunks(from, to, 4);
  assert.ok(posts.length && posts.every((m) => m.now === to * TICK_US), JSON.stringify(posts.map((m) => m.now)));
});

test('a world busy on day 0 and still for three days: Back 1 min and Pause in day 3 walk back over the days with no index', async () => {
  // the archiver wrote day 0's index and day 1's, empty, ahead of it (v2/docs/archive.md); days 2 and 3 have none
  const DAY = 86_400_000_000, first = 60_000_000, last = 660_000_000;
  const indexes = new Map<number, DayIndex>([[0, [[first, 'a', new Uint8Array(32)], [last, 'b', new Uint8Array(32)]]], [1, []]]);
  const served = () => {
    const asked = new Set<number>();
    return { asked, get: async (day: number) => { asked.add(day); return indexes.get(day) ?? null; } };
  };
  let now = 3 * DAY + 30_000_000;
  for (const at of [now - 60_000_000, now]) { // Back 1 min (day 2) and Pause (day 3), 30 s into day 3
    const o = served(), got = await walk(at, now, first, o.get);
    assert.equal(got?.key, 'b', `at ${at} µs: day 0's last bundle`);
    assert.equal(await got!.later(), null, 'nothing written since');
    assert.deepEqual([...o.asked].sort(), [0, 1, 2, 3], 'from now\'s day back to the world\'s first, none after or before');
  }
  // the world wakes on day 4: a replay from day 3 goes on to day 4's first bundle, over the days with no index
  indexes.set(4, [[4 * DAY + 10_000_000, 'c', new Uint8Array(32)]]);
  now = 4 * DAY + 30_000_000;
  const back = await walk(now - 60_000_000, now, first, served().get);
  assert.equal(back?.key, 'b');
  assert.equal(await back!.later(), 4 * DAY + 10_000_000);
  // the world's first moment not known: no day before day 0
  const o = served();
  indexes.clear();
  assert.equal(await walk(2 * DAY, 2 * DAY, undefined, o.get), null);
  assert.deepEqual([...o.asked].sort(), [0, 1, 2]);
});

test('K3: the first moment asks only for years that can hold it: back past a year that has its day 0, at most two when there are none', async () => {
  const { encode } = await import('cborg');
  const DAY = 86_400_000_000, now = 56 * 365 * DAY + 20 * DAY;
  const counts = (y: number, days: number[]) => new Map<number, unknown>([[1, 1], [2, 2], [3, y], [5, days.map((d) => [d, 0, 3])]]);
  const run = async (files: Record<string, unknown>) => {
    const asked: string[] = [];
    const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
    (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
    globalThis.fetch = (async (u: URL) => {
      const path = String(u).replace('http://example.invalid/s/x/history/', ''); asked.push(path);
      return files[path] ? new Response(encode(files[path])) : new Response(null, { status: 404 });
    }) as typeof fetch;
    try { return { first: await new V2History('/s/x/history/', () => ({}) as Worker, { rulesVersion: 'test/1' }).first(now), asked }; }
    finally { globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation; }
  };
  const day = 55 * 365 + 360, idx = new Map<number, unknown>([[1, 1], [2, day], [3, [[day * DAY + 5, 'k', new Uint8Array(32)]]]]);
  // the world ran across the new year: year 56 has its day 0, so year 55 is read, and it began the record
  const across = await run({ [yearCountsKey(56)]: counts(56, [0, 1]), [yearCountsKey(55)]: counts(55, [360, 364]), [dayIndexKey(day)]: idx });
  assert.equal(across.first, day * DAY + 5);
  assert.deepEqual(across.asked, [yearCountsKey(56), yearCountsKey(55), dayIndexKey(day)]);
  // no events yet this year: last year's counts, and nothing before it
  const quiet = await run({ [yearCountsKey(55)]: counts(55, [360]), [dayIndexKey(day)]: idx });
  assert.equal(quiet.first, day * DAY + 5);
  assert.deepEqual(quiet.asked, [yearCountsKey(56), yearCountsKey(55), dayIndexKey(day)]);
  // none at all: two asks, not fifty
  const none = await run({});
  assert.equal(none.first, null);
  assert.deepEqual(none.asked, [yearCountsKey(56), yearCountsKey(55)]);
});

test('V6: hour=HH:MM draws the past in that light, as live: the chunks\' clock at that hour, its day the world\'s', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // the world's calendar (its own node's sky: a 24 h day from 2026-06-21 10:30 UTC), so its chunks carry a clock
  const origin = Date.UTC(2026, 5, 21, 10, 30) * 1000, sky = { 60: 86_400, 61: origin };
  const sun = (hour?: string) => {
    const { w } = fakeWorker(), post = w.postMessage.bind(w);
    w.postMessage = (m) => { post(m); const on = w.onmessage!; w.onmessage = (e) => { (e.data.s.nodes[0] as { sky?: unknown }).sky = sky; on(e); w.onmessage = on; }; };
    return new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, hour);
  };
  const from = (T0 + 30_000_000) / TICK_US, to = from + 4 * TICKS;
  const at = (c: { take: unknown }) => (c.take as { finalState: { env: { datetime: string | null } } }).finalState.env.datetime;
  const recorded = (await sun().chunks(from, to, 4)).map(at), lit = (await sun('21:30').chunks(from, to, 4)).map(at);
  assert.ok(recorded.every((d) => d && !d.includes('T21:30')), `the recorded clock without hour=: ${recorded[0]}`);
  assert.ok(lit.every((d, i) => d === `${recorded[i]!.slice(0, 11)}21:30${recorded[i]!.slice(16)}`), `with hour=21:30: ${lit[0]}`);
});

test('Eden daylight: a world at 15:25 in New York in late November draws daylight, its clock local (the zone\'s offset, field 62)', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // Eden's calendar as worldd serves it (serve.rs eden_sky): a 24 h day, America/New_York's offset in force (EST, -5 h),
  // its origin set so the window opens at 2026-11-25 20:25 UTC, 15:25 in New York
  const EST = -5 * 3_600_000_000, origin = Date.UTC(2026, 10, 25, 20, 25) * 1000 - (T0 + 30_000_000);
  const sky = { 60: 86_400, 61: origin, 62: [[0, EST]] };
  const { w } = fakeWorker(), post = w.postMessage.bind(w);
  w.postMessage = (m) => { post(m); const on = w.onmessage!; w.onmessage = (e) => { (e.data.s.nodes[0] as { sky?: unknown }).sky = sky; on(e); w.onmessage = on; }; };
  const from = (T0 + 30_000_000) / TICK_US, got = await new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }).chunks(from, from + TICKS, 1);
  const clock = (got[0].take as { finalState: { env: { datetime: string | null } } }).finalState.env.datetime!;
  assert.match(clock, /^2026-11-25T15:25:\d\d\.\d{3}$/, `the chunk's clock is New York's, naive local: ${clock}`);
  // as LiveWorld lights it (a naive local clock, as shiftIso reads it), with a real-time world's equator sun (sun-site.ts)
  setEquatorSun(true);
  try {
    const { elevationDeg } = solarPosition(clock, ...sunSite(clock));
    assert.ok(elevationDeg > 10, `the sun is up at 15:25 local: ${elevationDeg.toFixed(1)}°`);
  } finally { setEquatorSun(false); }
});

test('#10225: the past has the world\'s zone and the weather of its moment, read from the records the history holds', async () => {
  const { nodeRec } = await import('./history-nodes.ts'), { CarriedParts, bundledEntries } = await import('./take-parts.ts');
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/x/' };
  const EST = -5 * 3_600_000_000, origin = Date.UTC(2026, 10, 25, 20, 25) * 1000 - T0, rains = T0 + 5_000_000;
  // the world's own node as `historyTimeline` gives it: whole numbers may come as bigints
  const world = (weather: string, rain: number) => ({ ...nodeRec(new Map<number, unknown>([[1, [new Uint8Array(16).fill(1), 0]], [2, 'souls:place@1'],
    [6, new Map<number, unknown>([[60, 86_400], [61, BigInt(origin)], [62, [[0, EST]]], [75, `souls:${weather}`], [76, 90], [77, rain], [78, 20], [79, BigInt(T0 + BUNDLE)]])]])), id: 'w.0' });
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [world('cloudy', 0), body(0)], samples: [], timeline: { from: T0, transitions: [{ at: rains, nodes: [world('rain', 80)], removed: [], samples: [] }] } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, undefined, new CarriedParts({ apply: () => {} }, bundledEntries({})));
  const from = T0 / TICK_US, got = await h.chunks(from, from + 10 * TICKS, 10);
  assert.match((got[0].take as { finalState: { env: { datetime: string } } }).finalState.env.datetime, /^2026-11-25T15:25/, 'lit at New York\'s hour, not at UTC\'s');
  assert.deepEqual([h.weather(T0 + 1_000_000)?.kind, h.weather(rains - 1)?.rain, h.weather(rains)?.kind, h.weather(T0 + 9_000_000)?.rain], ['cloudy', 0, 'rain', 0.8]);
  assert.equal(h.weather(T0 - 60_000_000), null, 'a moment of no window that is held');
  h.stop();
});

test('#3358: a read ahead asks the worker for the window\'s first bundle, from the world\'s first moment on, and waits for no answer', async () => {
  const { encode } = await import('cborg');
  const DAY = 86_400_000_000, day = 20781, first = day * DAY + 50_000_000_000;
  const files: Record<string, unknown> = {
    'history/everyone/counts/year/0056': new Map<number, unknown>([[1, 1], [5, [[day - 56 * 365, 0, 3]]]]),
    [`bundles/000${day}/index`]: new Map<number, unknown>([[1, 1], [2, day], [3, [[first, 'k', new Uint8Array(32)]]]]),
  };
  const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
  globalThis.fetch = (async (u: URL) => {
    const path = String(u).replace('http://example.invalid/s/x/history/', '');
    asked.push(path);
    return files[path] ? new Response(encode(files[path])) : new Response(null, { status: 404 });
  }) as typeof fetch;
  const asked: string[] = [];
  const posted: { seq: number; at: number; now: number; floor?: number; ahead?: true; base: string }[] = [];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: (typeof posted)[number]) { posted.push(m); }, terminate() {} };
  try {
    const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
    const now = first + 3_600_000_000, back = (now - 60_000_000) / TICK_US; // Back 1 min, an hour after the world began
    await h.prepare(back, now / TICK_US);
    assert.deepEqual(posted, [{ base: 'http://example.invalid/s/x/history/', seq: 0, at: back * TICK_US - 10_000_000, now, ahead: true, floor: first }],
      'the window\'s start (10 s before the moment, as LiveWorld asks), the world\'s now and first moment');
    await h.prepare(first / TICK_US, now / TICK_US); // From the start: no earlier than the world's first moment
    assert.equal(posted[1].at, first);
    await h.prepare(back); // a moment link, now not known yet: the moment is taken as now
    assert.equal(posted[2].now, back * TICK_US);
    assert.ok(posted.every((m) => m.ahead && m.seq === 0), 'a read ahead is never a seek the page waits on');
    assert.equal(asked.filter((x) => x === 'header').length, 1, 'the immutable header is asked for once, ahead of the worker\'s first seek');
    // a link's moment, as the page starts: the worker is asked at once, for the moment's own day only, and not again
    // unless the world's first moment moves the window
    const link = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }), n = posted.length, wanted = back * TICK_US - 10_000_000;
    asked.length = 0;
    const reading = link.prepare(back, null, true);
    assert.deepEqual(posted.slice(n), [{ base: 'http://example.invalid/s/x/history/', seq: 0, at: wanted, now: back * TICK_US, ahead: true, floor: day * DAY }],
      'asked before any of the world\'s first moment is read');
    await reading;
    assert.equal(posted.length, n + 1, 'the same window is not asked for twice');
    await link.prepare(first / TICK_US - 100, null, true); // a link to before the world began: its day at once, then from the first moment
    assert.deepEqual(posted.slice(n + 1).map((m) => [m.at, m.floor]), [[first - 100 * TICK_US - 10_000_000, day * DAY], [first, first]]);
    // a browser that asks to save data: a link's moment is read, nothing on a guess
    const before = Object.getOwnPropertyDescriptor(globalThis, 'navigator'), m = posted.length;
    Object.defineProperty(globalThis, 'navigator', { value: { connection: { saveData: true } }, configurable: true });
    try {
      await h.prepare(back, now / TICK_US); await h.foresee(now - 60_000_000, now); assert.equal(posted.length, m);
      await link.prepare(back, null, true); assert.equal(posted.length, m + 1);
    } finally { if (before) Object.defineProperty(globalThis, 'navigator', before); else delete (globalThis as { navigator?: unknown }).navigator; }
    await h.foresee(now - 60_000_000, now); assert.deepEqual([posted.length, posted.at(-1)!.ahead], [m + 2, 'newest']);
  } finally {
    globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation;
  }
});

test('recorded carry windows retain full pose, independent membership and exact contact phases for seek playback',async()=>{
 const [{CarriedParts,bundledEntries},{carryPageAt}]=await Promise.all([import('./take-parts.ts'),import('./carry-page.ts')]);
 (globalThis as{location?:unknown}).location??={href:'http://fixture.invalid/w/history/'};
 const crew={...place,id:'crew',kind:'mars:carry',parent:'w.0',slots:[[1,0,0,0]]},load={...place,id:'load',kind:'fixture:load',parent:'crew',slot:1},member={body:'b.7',role:'souls:front',soul:'s',link:'l',intent:'i'},grips={crew:'crew',load:'load',phase:'souls:carry',sinceUs:T0,holds:[{body:'b.7',grip:'point:g',gripUm:[0,0,0]as[number,number,number],handsUm:[[0,0,-200000],[0,0,200000]]as[[number,number,number],[number,number,number]]}]};
 const w={onmessage:null as null|((e:MessageEvent)=>void),postMessage(m:{seq:number;at:number}){const s:Seeked={seq:m.seq,at:m.at,start:T0,length:BUNDLE,next:null,nodes:[place,body(0),crew,load],samples:[['crew','w.0',null,T0,0,0,0,[Q,0,0,0]],['crew','w.0',null,T0+2e6,0,0,0,[0,0,Q,0]]],carryChanges:[{at:T0,node:'crew',members:[member]},{at:T0,node:'crew',grips}],timeline:{from:T0,transitions:[{at:T0+2e6,nodes:[{...crew,at:T0+2e6,rot:[0,0,Q,0]}],removed:[],samples:[['crew','w.0',null,T0+2e6,0,0,0,[0,0,Q,0]]]}]}};queueMicrotask(()=>w.onmessage?.({data:{t:'seeked',s}}as MessageEvent));},terminate(){}};
 const parts=new CarriedParts({apply:()=>{}},bundledEntries({load:{kind:'fixture:load',points:{g:{at_mm:[0,0,0]}},geometry:{bounds_mm:[1000,1000,3000]}}})),h=new V2History('/history/',()=>w as unknown as Worker,{rulesVersion:'fixture'},undefined,parts),from=T0/TICK_US;await h.chunks(from,from+2*TICKS,2);const recorded=h.carry(T0+1e6)!;assert(recorded);const f=carryPageAt(T0+1e6,recorded.bodies,recorded.parts)!;assert.deepEqual(f.errors,[]);assert.equal(Object.keys(f.bodies).length,1);assert.equal(f.observations[0].members?.[0].body,'b.7');assert(Math.abs(f.observations[0].pose!.q[2]-Math.SQRT1_2)<1e-8);h.stop();
});

test('looking back, whoever carries with others is turned as the world has them, whatever way they step, and turns there before the hold, not in it', async () => {
  const [{ CarriedParts, bundledEntries }] = await Promise.all([import('./take-parts.ts')]);
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // stands facing +x, is turned to its hold a tenth of a second after it took it (as the world does it), steps 0.3 m one way and back with the thing, is turned
  // about between two ticks as it passes over its head, and lets go
  const YAW = 2.5, OVER = -.9, HOLD = T0 + 5_000_000, ROUND = HOLD + 1_600_000, OFF = T0 + 7_000_000, step = TICK_US, turned = (yaw: number): [number, number, number, number] => [Math.round(Math.cos(yaw / 2) * Q), 0, Math.round(-Math.sin(yaw / 2) * Q), 0], rot = (t: number) => turned(t < ROUND ? YAW : OVER);
  const x = (t: number) => { const s = (t - HOLD) / 1e6; return Math.round(1e6 * (s < .5 ? 0 : s < .8 ? s - .5 : s < 1 ? .3 : s < 1.3 ? 1.3 - s : 0)); };
  const table = { ...place, id: 'table', kind: 'fixture:table', parent: 'w.0' }, crew = { ...place, id: 'crew', kind: 'mars:carry', parent: 'w.0' }, member = { body: 'b.7', role: 'souls:front', soul: 's', link: 'l', intent: 'i' };
  const grips = (sinceUs: number, phase: string) => ({ crew: 'crew', load: 'table', phase, sinceUs, holds: [{ body: 'b.7', grip: 'point:g', gripUm: [0, 0, 0] as [number, number, number], handsUm: [[0, 0, -200000], [0, 0, 200000]] as [[number, number, number], [number, number, number]] }] });
  const transitions = Array.from({ length: (OFF - HOLD) / step + 1 }, (_, i) => HOLD + i * step).map((at) => ({ at, removed: [], nodes: at === HOLD + 2 * step || at === ROUND ? [{ ...body(0), rot: rot(at), at }] : [], samples: at < HOLD + 2 * step ? [] : [['b.7', 'w.0', null, at, x(at), 0, 0, rot(at)]] as Seeked['samples'] }));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [place, body(0), table, crew], samples: [], carryChanges: [{ at: HOLD, node: 'crew', members: [member] }, { at: HOLD, node: 'crew', grips: grips(HOLD, 'souls:carry') }, { at: OFF, node: 'crew', grips: grips(OFF, 'souls:released') }], timeline: { from: T0, transitions } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }, undefined, new CarriedParts({ apply: () => {} }, bundledEntries({ table: { kind: 'fixture:table', points: { g: { at_mm: [0, 0, 0] } }, geometry: { bounds_mm: [2000, 40, 900] } } })));
  const from = T0 / TICK_US, got = await h.chunks(from, from + 9 * TICKS, 9), apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
  assert.equal(got.length, 9);
  const yaws = got.flatMap((c) => Array.from({ length: TICKS }, (_, k) => [(c.fromTick + k) * TICK_US, sampleTake(c.take as unknown as Take, k * .05).entities[E].yaw] as const)), most = yaws.slice(1).map(([t, y], i) => [apart(y, yaws[i][1]), (t - HOLD) / 1e6]).reduce((a, b) => b[0] > a[0] ? b : a);
  for (const [t, y] of yaws) { const way = t < HOLD || t > ROUND - 600_000 && t < ROUND ? null : t < ROUND ? YAW : OVER; if (way !== null) assert.ok(apart(y, way) < .002, `${(t - HOLD) / 1e6} s into its hold it faces ${y.toFixed(2)}, the world says ${way}`); }
  assert.ok(apart(yaws[0][1], 0) < .002, 'and before it the way it stood');
  assert.ok(most[0] < 24 * Math.PI / 180, `${(most[0] * 180 / Math.PI).toFixed(0)} degrees in one tick, ${most[1]} s from the hold`);
  h.stop();
});
test('looking back, who stood sets off when it did, walks on from one piece of a floor to the next, and goes round where it walks back', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  // where it is, m: 1.4 m/s from 3.7 s, over the edge at 4.3 s, where it stands; back from 5 s; and from 6 s there and back, turning about at 7 s, as a second of the drawing begins
  const EDGE = .84, FLOOR = 1e6, um = (m: number) => Math.round(m * 1e6), stands = (x: number, parent: string) => ({ ...body(um(x) - (parent === 'w.1' ? FLOOR : 0)), parent, at: null });
  const at = (s: number, nodes: Seeked['nodes'], removed: string[] = []) => ({ at: T0 + um(s), removed, nodes, samples: nodes.filter((n) => n.at !== null).map((n) => [n.id, n.parent, null, n.at, ...n.pos]) as Seeked['samples'] });
  const steps = (s: number, x: number, parent: string) => [{ ...stands(x, parent), at: T0 + um(s) }];
  // the world keeps the first step a tick into it, and the others a second apart; who comes onto the other piece leaves the first
  const transitions = [at(3.75, steps(3.75, .07, 'w.0')), at(4.3, [stands(EDGE, 'w.1')], ['b.7']), at(5.05, steps(5.05, EDGE - .07, 'w.1')), at(5.55, [stands(.07, 'w.1')]), at(6.05, steps(6.05, .14, 'w.1')), at(7, steps(7, 1.4, 'w.1')), at(8, [stands(0, 'w.1')])];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [place, { ...place, id: 'w.1', pos: [FLOOR, 0, 0] }, stands(0, 'w.0')], samples: [], timeline: { from: T0, transitions } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }), from = T0 / TICK_US, got = await h.chunks(from, from + 9 * TICKS, 9);
  assert.equal(got.length, 9);
  const drawn = got.flatMap((c) => Array.from({ length: TICKS }, (_, k) => ({ s: (c.fromTick + k - from) * TICK_US / 1e6, e: sampleTake(c.take as unknown as Take, k * .05).entities[E] })));
  for (const { s, e } of drawn) if (s < 3.7 || s > 4.3 && s < 5) assert.ok(Math.abs(e.p[0] - (s < 4 ? 0 : EDGE)) < .001, `at ${s} s it still stands: ${e.p[0].toFixed(2)} m`);
  drawn.slice(1).forEach(({ s, e }, i) => {
    const was = drawn[i].e, turn = Math.abs(Math.atan2(Math.sin(e.yaw - was.yaw), Math.cos(e.yaw - was.yaw))) * 180 / Math.PI, far = Math.hypot(e.p[0] - was.p[0], e.p[2] - was.p[2]);
    assert.ok(turn < 50 && far < .1, `at ${s} s it turns ${turn.toFixed(0)} degrees and goes ${far.toFixed(2)} m in one tick`);
  });
  h.stop();
});
test('validated timeline preserves within-bundle birth, reparent/full rotation and removal at native times',async()=>{
 const {CarriedParts,bundledEntries}=await import('./take-parts.ts');
 (globalThis as{location?:unknown}).location??={href:'http://fixture.invalid/w/history/'};
 const born=T0+10e6,moved=T0+12e6,gone=T0+15e6;
 const actor={...body(0),at:born},frame={...place,id:'frame',parent:'w.0',slot:null,pos:[2e6,0,0]as[number,number,number],rot:[0,0,Q,0]as[number,number,number,number]},load={...place,id:'load',kind:'fixture:load',parent:'w.0',pos:[1e6,0,0]as[number,number,number]};
 const w={onmessage:null as null|((e:MessageEvent)=>void),postMessage(m:{seq:number;at:number}){const s:Seeked={seq:m.seq,at:m.at,start:T0,length:BUNDLE,next:null,nodes:[place,load],samples:[],timeline:{from:T0,transitions:[{at:born,nodes:[actor,frame],removed:[],samples:[]},{at:moved,nodes:[{...load,parent:'frame',pos:[0,0,1e6],rot:[0,0,0,Q]}],removed:[],samples:[]},{at:gone,nodes:[],removed:['b.7','load','frame'],samples:[]}]}};queueMicrotask(()=>w.onmessage?.({data:{t:'seeked',s}}as MessageEvent));},terminate(){}};
 const parts=new CarriedParts({apply:()=>{}},bundledEntries({load:{kind:'fixture:load',points:{g:{at_mm:[0,0,0]}},geometry:{bounds_mm:[1000,1000,3000]}}}));
 const h=new V2History('/history/',()=>w as unknown as Worker,{rulesVersion:'fixture'},undefined,parts),from=T0/TICK_US;
 const chunks=await h.chunks(from,from+100*TICKS,100);assert.equal(chunks.length,100);
 const sample=(age:number)=>sampleTake(chunks.find(c=>c.fromTick===from+age*TICKS)!.take as unknown as Take,0);
 assert.equal(sample(8).entities[E],undefined,'later body must not leak backward into the baseline');
 assert(sample(11).entities[E],'actual birth becomes visible');assert.equal(sample(17).entities[E],undefined,'actual removal stops depiction');
 const window=h.carry(T0+13e6)!;assert(window);assert(window.bodies.has('b.7'),'early binding survives final bridge pruning over a long window');assert.equal(window.parts.recorded.pose('frame',T0+9e6),null);
 assert.deepEqual(window.parts.recorded.pose('load',T0+11e6)?.p,[1,0,0]);
 const transformed=window.parts.recorded.pose('load',T0+13e6)!;assert.deepEqual(transformed.p,[2,0,-1]);assert(Math.abs(transformed.q[1])===1);
 assert.equal(window.parts.recorded.pose('load',T0+16e6),null);h.stop();
});

test('#9849: looking back, a thing taken and laid down elsewhere is where it was then, and nowhere else while it is in the hand', async () => {
  const { CarriedParts } = await import('./take-parts.ts');
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  // between two ticks, so the tick the picture changes on is not the moment of the record
  const taken = T0 + 4e6 + 20_000, down = T0 + 8e6 + 30_000, turned = [0, 0, Q, 0] as [number, number, number, number];
  const lies = { ...place, id: 'thing', kind: 'fixture:thing', parent: 'w.0', pos: [2e6, 5e5, 0] as [number, number, number] }, still = { ...lies, id: 'other', pos: [9e6, 0, 0] as [number, number, number] };
  const inHand = { ...lies, at: taken, parent: 'b.7', slot: 1, pos: [0, 0, 0] as [number, number, number] }, laid = { ...lies, at: down, pos: [3e6, 0, 1e6] as [number, number, number], rot: turned };
  const change = (at: number, n: Pick<typeof lies, 'id' | 'parent' | 'pos' | 'rot'> & { slot: number | null }) => ({ at, node: n.id, pose: { parent: n.parent, slot: n.slot, pos: n.pos, rot: n.rot } });
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes: [place, { ...body(0), slots: [[1, 0, 0, 0]] }, lies, still], samples: [], carryChanges: [change(taken, inHand), change(down, laid)],
      timeline: { from: T0, transitions: [{ at: taken, nodes: [inHand], removed: [], samples: [] }, { at: down, nodes: [laid], removed: [], samples: [] }] } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }, undefined, new CarriedParts({ apply: () => {} })), from = T0 / TICK_US;
  const chunks = await h.chunks(from, from + 12 * TICKS, 12);
  const seen = { before: 0, hand: 0, after: 0 };
  for (let us = 0; us < 12e6; us += 7_000) {
    const at = T0 + us, tick = at / TICK_US, c = chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!, now = sampleTake(c.take as unknown as Take, (at - c.fromTick * TICK_US) / 1e6).entities;
    const things = h.carry(at)!.things(now as never, at), hand = Object.values(now).some((e) => (e.state?.heldEntries as { entries: { id: string }[] } | undefined)?.entries.some((x) => x.id === 'thing'));
    const said = Object.entries(things); assert.equal(said.length, 1, 'only what is in a hand at some time in the window is told');
    const { entry, pose } = said[0][1]; assert.equal(entry!.id, 'thing');
    if (hand) { seen.hand++; assert.equal(pose, null, 'in the hand, so nowhere else'); continue; }
    if (at < down) { seen.before++; assert.deepEqual(pose!.p, [2, .5, 0]); } else { seen.after++; assert.deepEqual(pose!.p, [3, 0, 1]); assert.equal(Math.abs(pose!.q[2]), 1, 'turned as it was laid'); }
  }
  assert(seen.before > 500 && seen.hand > 500 && seen.after > 500, JSON.stringify(seen)); h.stop();
});

test('#11563: a gate that began to rise in the bundle before the window is known to be on its way; with no slow kind that bundle is not read', async () => {
  const { CarriedParts } = await import('./take-parts.ts'); (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const opened = T0 + 58e6, gate = (open: number) => ({ ...place, id: 'gate', kind: 'x:gate@a', parent: 'w.0', fields: { 40: open } });
  for (const slow of [true, false]) {
    const kind = { ...place, id: 'k', kind: 'souls:kind@1', parent: 'w.0', fields: {}, defines: 'x:gate@a', entry: new TextEncoder().encode(JSON.stringify({ looks: { table: [{ part: 'bars', field: 'open', ...(slow && { over_us: 4_000_000 }) }] } })) }, asked: number[] = [];
    const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
      const start = T0 + Math.floor((m.at - T0) / BUNDLE) * BUNDLE, first = start === T0; asked.push(start);
      const s = { seq: m.seq, at: m.at, start, length: BUNDLE, next: start + BUNDLE < T0 + 3 * BUNDLE ? start + BUNDLE : null, nodes: [place, body(0), kind, gate(first ? 0 : 1)], samples: [], carryChanges: [],
        timeline: { from: start, transitions: first ? [{ at: opened, nodes: [gate(1)], removed: [], samples: [] }] : [] } } as unknown as Seeked;
      queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
    }, terminate() {} };
    const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }, undefined, new CarriedParts({ apply: () => {} })), from = (T0 + BUNDLE + 1e6) / TICK_US;
    await h.chunks(from, from + 3 * TICKS, 3);
    const sets = h.carry(T0 + BUNDLE + 2e6)!.sets.filter((x) => x.id === 'gate');
    assert.deepEqual([asked.includes(T0), sets.map((x) => [x.at, x.was.fields?.[40]])], slow ? [true, [[opened, 0]]] : [false, []], slow ? 'slow' : 'at once'); h.stop();
  }
});

test('#6357: a worker that fails (its script would not load) rejects the waiting seek, and the next seek makes a new worker', async () => {
  const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
  globalThis.fetch = (async () => new Response(null, { status: 404 })) as typeof fetch; // no first moment: none known
  let made = 0;
  const broken = { onmessage: null, onerror: null as null | ((e: Event) => void), onmessageerror: null, terminated: false,
    postMessage() { queueMicrotask(() => broken.onerror?.(new Event('error'))); }, terminate() { broken.terminated = true; } };
  try {
    const h = new V2History('/s/x/history/', () => (++made === 1 ? broken : fakeWorker().w) as unknown as Worker, { rulesVersion: 'test/1' });
    const from = (T0 + 30_000_000) / TICK_US;
    await assert.rejects(h.chunks(from, from + 4 * TICKS, 4), /history: the reader stopped/, 'the waiting seek is rejected, not left for ever');
    assert.ok(broken.terminated, 'the failed worker is ended');
    assert.equal((await h.chunks(from, from + 4 * TICKS, 4)).length, 4, 'the next seek is answered');
    assert.equal(made, 2, 'by a fresh worker');
  } finally {
    globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation;
  }
});

test('#6357: a first moment that fails to read (a 503, a dropped connection) is read again on the next ask', async () => {
  const { encode } = await import('cborg');
  const DAY = 86_400_000_000, day = 20781, first = day * DAY + 50_000_000_000, now = first + 3_600_000_000;
  const files: Record<string, unknown> = {
    'history/everyone/counts/year/0056': new Map<number, unknown>([[1, 1], [5, [[day - 56 * 365, 0, 3]]]]),
    [`bundles/000${day}/index`]: new Map<number, unknown>([[1, 1], [2, day], [3, [[first, 'k', new Uint8Array(32)]]]]),
  };
  const realFetch = globalThis.fetch, realLocation = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { href: 'http://example.invalid/w/a/' };
  let fail: 'status' | 'network' | null = 'status';
  globalThis.fetch = (async (u: URL) => {
    const path = String(u).replace('http://example.invalid/s/x/history/', '');
    if (fail === 'network') throw new TypeError('fetch failed');
    if (fail === 'status') return new Response(null, { status: 503 });
    return files[path] ? new Response(encode(files[path])) : new Response(null, { status: 404 });
  }) as typeof fetch;
  try {
    const h = new V2History('/s/x/history/', () => ({}) as Worker, { rulesVersion: 'test/1' });
    await assert.rejects(h.first(now), /503/, 'a 503 is a failure, not "no history"');
    fail = 'network';
    await assert.rejects(h.first(now), /fetch failed/, 'asked again, and the network error is a failure too');
    fail = null;
    assert.equal(await h.first(now), first, 'the next ask reads it');
    fail = 'status';
    assert.equal(await h.first(now), first, 'and that answer is kept');
  } finally {
    globalThis.fetch = realFetch; (globalThis as { location?: unknown }).location = realLocation;
  }
});

test('#10378: in a day whose oldest hours keep only their first minute, a moment after it is shown, and said, as that minute left the world', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const HOUR = 3_600_000_000, day0 = Math.floor(T0 / (24 * HOUR)), three = day0 * 24 * HOUR + 15 * HOUR, key = (n: number) => new TextEncoder().encode(`b${n}`);
  // 3:00 and 4:00 stay of their hours, thinned up to 5:00; from there every minute is kept
  const starts = [three, three + HOUR, three + 2 * HOUR, three + 2 * HOUR + BUNDLE], rows = starts.map((t, n) => [t, key(n), new Uint8Array(32)]);
  const index = dayIndexOf(new Map<number, unknown>([[1, 1], [2, day0], [3, rows], [4, three + 2 * HOUR]]));
  assert.equal(index.thinned, three + 2 * HOUR);
  assert.equal(dayIndexOf(new Map<number, unknown>([[1, 1], [2, day0], [3, rows]])).thinned, undefined, 'a day kept whole says nothing');
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    void walk(m.at, three + 3 * HOUR, three, async (d) => (d === day0 ? index : null)).then(async (f) => {
      const start = starts[Number(f!.key.slice(1))];
      const s: Seeked = { seq: m.seq, at: m.at, start, length: BUNDLE, next: await f!.later(), nodes: [place, body(0)], samples: [], ...(f!.thinned ? { thinned: true } : {}) };
      w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent);
    });
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  const look = async (at: number) => { const from = Math.floor(at / TICK_US); return (await h.chunks(from, from + 4 * TICKS, 4)).length; };
  const min = (n: number) => three + n * BUNDLE;
  assert.equal(await look(min(24)), 4, 'a picture, not a hole');
  assert.equal(h.asItWasAt(min(24)), three);
  assert.equal(h.asItWasAt(three + 30_000_000), null, 'within the minute that stayed the picture is the moment\'s own');
  assert.equal(h.asItWasAt(min(60)), null, 'and at the next one');
  await look(min(59.5));
  assert.equal(h.asItWasAt(min(59.5)), three);
  await look(min(121.5));
  assert.equal(h.asItWasAt(min(121.5)), null, 'a quiet time in an hour kept whole is as nothing happened');
});

test('#10378: who left while the world kept nothing is gone from the next kept minute on, and a thing the world itself moves too', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/gap/' };
  const HOUR = 3_600_000_000, S = 1_000_000, roams = { id: 'a.1', kind: 'yard:small@1', parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot: place.rot, at: null, roam: { walk: Uint8Array.of(1) } };
  // b.8 and a.1 are there in the first hour's minute and not in the next hour's; b.9 goes in that minute itself, b.6 comes in it and leaves later
  const others = (...ids: string[]) => ids.map((id) => ({ ...body(0), id }));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const second = m.at >= T0 + HOUR, start = second ? T0 + HOUR : T0;
    const nodes = second ? [place, body(0)] : [place, body(0), roams, ...others('b.8', 'b.9')];
    const transitions = second ? [] : [{ at: T0 + 20 * S, nodes: others('b.6'), removed: ['b.9'], samples: [] }];
    const rows = new Float64Array((HOUR / 100_000 + 1) * ROW).fill(1);
    const s = { seq: m.seq, at: m.at, start, length: BUNDLE, next: second ? null : T0 + HOUR, nodes, samples: [], timeline: { from: start, transitions }, ...(second ? {} : { thinned: true, moved: { 'a.1': { from: T0, rows } } }) } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }), from = (T0 + HOUR - 5 * S) / TICK_US;
  const got = await h.chunks(from, from + 12 * TICKS, 12);
  const there = got.map((c) => [(c.fromTick * TICK_US - T0 - HOUR) / S, Object.keys(sampleTake(c.take as unknown as Take, 0).entities).length]);
  assert.deepEqual(there, [-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6].map((t) => [t, t < 0 ? 3 : 1]));
  const moved = (t: number) => h.moved((T0 + HOUR + t * S) / 1000).map((b) => b.id);
  assert.deepEqual([moved(-2), moved(-0.1), moved(0.1), moved(3)], [['a.1'], ['a.1'], [], []]);
});

// #11025: a wheel or a merry-go-round moves on by one seat every three minutes. The past read the way of a thing, not of its seats: its
// riders sat where the seats were built and the ring under them stood as the live copy last had it.
test('#11025: looking back over a step of a ring, its riders and the ring go round together, a ring nobody rides too', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://127.0.0.1/w/x/' };
  const { nodeRec } = await import('./history-nodes.ts'), { coursesOver } = await import('./course-samples.ts'), { decode, encode } = await import('cborg');
  const { seatTurnAt, setSeatTurns } = await import('./seat-turns.ts'), { setV2History } = await import('./history.ts'), { layerId } = await import('./entity-id.ts');
  const R = 3_000_000, STEP = Math.PI / 3, HALF = STEP / 2, six = [0, 1, 2, 3, 4, 5], id = (n: number) => [new Uint8Array(16).fill(7), n] as [Uint8Array, number];
  const on = (k: number, a: number) => [Math.round(R * Math.sin(k * STEP + a)), 1_000_000, Math.round(R * Math.cos(k * STEP + a))];
  const turned = (t: number) => HALF + STEP * Math.min(1, Math.max(0, (t - T0 - 30_000_000) / 2_500_000)); // stands half a step on, and from 0:30 goes one on
  const courseAt = ((f: Uint8Array, t: bigint) => [...on(decode(f) as number, turned(Number(t))).map(BigInt), 0n, 0n, 0n]) as never;
  const ring = (n: number, x: number) => ({ ...nodeRec(new Map<number, unknown>([[1, id(n)], [2, 'test:ring@1'], [3, id(0)], [6, new Map([[88, new Map(six.map((k) => [k + 1, k]))]])],
    [7, new Map<number, unknown>([[2, [x, 0, 0]], [3, [Q, 0, 0, 0]]])]])), slots: six.map((k) => { const p = on(k, 0); return [k + 1, p[0] / 1000, p[1] / 1000, p[2] / 1000, 0, 1]; }) });
  const floor = nodeRec(new Map<number, unknown>([[1, id(0)], [2, 'souls:place@1'], [7, new Map<number, unknown>([[2, [0, 0, 0]], [3, [Q, 0, 0, 0]]])]]));
  const ridden = ring(1, 0), empty = ring(2, 20_000_000), rider = { ...body(0), parent: ridden.id, slot: 2 }, nodes = [floor, ridden, empty, rider];
  assert.deepEqual(Object.values(ridden.seats!), six.map((k) => encode(k)), 'the past reads the way of each seat');
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: BUNDLE, next: null, nodes, samples: [], courses: coursesOver(courseAt, nodes as never, [], T0, T0 + BUNDLE) } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent)); }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  setV2History(h); setSeatTurns({ at: () => ({ axis: 'y', angle: 2 }), entities: () => [] }); // the live copy knows only the last minutes
  try {
    const from = (T0 + 26_000_000) / TICK_US, got = await h.chunks(from, from + 12 * TICKS, 12); assert.equal(got.length, 12);
    for (const s of [27, 30.5, 31.5, 33, 36]) {
      const tick = T0 / TICK_US + Math.round(s / 0.05), c = got.find((x) => x.fromTick <= tick && tick < x.toTick)!, a = turned(tick * TICK_US);
      const p = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * 0.05).entities[E].p, seat = on(1, a);
      assert.ok(Math.hypot(p[0] - seat[0] / 1e6, p[2] - seat[2] / 1e6) < 0.03, `the rider on its seat at ${s} s`);
      for (const n of [ridden, empty]) { const t = seatTurnAt(layerId(n), tick * TICK_US); assert.equal(t?.axis, 'y'); assert.ok(Math.abs(t!.angle - a) < 0.01, `the ring at ${s} s: ${t!.angle}, not ${a}`); }
    }
    assert.equal(seatTurnAt(layerId(ridden), T0 + 600_000_000)?.angle, 2, 'outside the past window the live copy answers');
  } finally { setV2History(null); setSeatTurns(null); }
});
