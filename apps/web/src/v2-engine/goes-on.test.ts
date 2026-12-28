// #9657: a world that says it is still is drawn on past its word, by the page's own bridge, clock and rule for the target.
// Model time: `performance.now` is the test's.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { FurtherBack } from '../further-back.ts';
import { LiveClock } from '../live-clock.ts';
import { pictureLag, stepLive } from '../live-target.ts';
import { chunkAt, recordingTick, validChunks } from '../WorldGeometry.ts';
import { V2Bridge } from './bridge.ts';
import { setCarryHeading } from './carry-heading.ts';
import { coursePlaces, type CourseAt } from './course-samples.ts';
import { GO_ON_US, stands, STILL_US } from './still-time.ts';
import { STREAM_CATCHING, STREAM_NOTICE, STREAM_SILENCE_MS, STREAM_WAITING, STREAM_WAITS_MS, StreamLife, streamNotice } from './stream-health.ts';
import { DT, TICK_US, type RecordedChunk } from './takes.ts';

const Q = 2 ** 30, S = 1_000_000, T0 = 1_000 * S, V = 1.4;
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
const walker = { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: T0, soul: 'soul-abc-1', name: 'Ada' };
type M = Parameters<V2Bridge['receive']>[0];
type Frame = { now: number; tick: number; est: number; newest: number | null; x: number | null; z: number | null; yaw: number | null };

/** A world whose walker walks until `stops` and again from `wakes` (world s from T0), and its page. A part ends each half
 *  second and is there `trip` ms later; from `first` ms after it stops come the pointer's words, `every` ms, each `old` ms
 *  old. */
function page(o: { stops: number; wakes?: number; seconds: number; trip?: number; every?: number; old?: number | ((at: number) => number); first?: number; until?: number; more?: { at: number; m: M }[]; joins?: number; nodes?: object[]; late?: (end: number) => number; calls?: { at: number; run: (b: V2Bridge) => void }[]; places?: (from: number, to: number) => Record<string, number[]>; back?: FurtherBack | false; spot?: number }) {
  const trip = o.trip ?? 200, every = o.every ?? 1000, old = (at: number) => (typeof o.old === 'function' ? o.old(at) : o.old ?? 500), wakes = o.wakes ?? Infinity, out: { at: number; m: M }[] = [], T = (s: number) => T0 + Math.round(s * S);
  const pos = (s: number) => Math.round((s <= o.stops ? s : s <= wakes ? o.stops : o.stops + s - wakes) * V * S);
  const wrote = (end: number) => end - 0.5 < o.stops || end > wakes, first = o.joins ?? 0;
  const steps: number[] = []; for (let s = 0; s < o.seconds; s = +(s + 0.2).toFixed(3)) if (s <= o.stops || s >= wakes) steps.push(s);
  steps.push(o.stops); if (wakes < Infinity) steps.push(wakes); steps.sort((a, b) => a - b);
  out.push({ at: first * 1000, m: { t: 'snapshot', s: { nodes: [world, { ...walker, pos: [pos(first), 0, 0] }, ...(o.nodes ?? [])], removed: [] } } as unknown as M });
  let partTo = first ? null : 0, moved = -Infinity, n = 0, coursed = first;
  for (let end = 0.5; end <= o.seconds; end += 0.5) if (wrote(end) && end > first) {
    const s = steps.filter((x, i) => x >= end - 0.5 && x < end && x !== steps[i - 1]);
    out.push({ at: end * 1000 + trip + (o.late?.(end) ?? 0), m: { t: 'part', p: { number: n++, from: T(end - 0.5), to: T(end), nodes: [], removed: [], samples: s.map((x) => ['b.1', 'w.0', x >= (o.spot ?? Infinity) && x < o.spot! + 0.2 ? 'spot' : null, T(x), pos(x), 0, 0]), ...(o.places ? { courses: o.places(T(end - 0.5), T(end)) } : {}) } } as unknown as M });
  }
  const parts = out.filter((x) => x.m.t === 'part').map((x) => (x.m as unknown as { p: { to: number; samples: [string, string, null, number][] } }).p);
  for (let at = Math.max(o.stops, first) * 1000 + (o.first ?? 830); at < Math.min(o.until ?? Infinity, wakes, o.seconds) * 1000; at += every) {
    const q = T(Math.floor((at - old(at)) / 100) / 10), had = parts.filter((p, i) => out.filter((x) => x.m.t === 'part')[i]!.at <= at);
    partTo = had.length ? had.at(-1)!.to : null; moved = had.length ? Math.max(...had.flatMap((p) => p.samples.map((x) => x[3]))) : -Infinity;
    if (partTo !== null && q <= partTo) continue;
    const still = stands(q, partTo, moved), to = still ? q + GO_ON_US : q, from = Math.max(coursed, partTo ?? first);
    out.push({ at, m: { t: 'pointer', p: { newest: null, newestTo: partTo, period: 500_000, anchorWorld: q, anchorWallMs: 0, quietUntil: q, ...(still ? { stands: true } : {}), ...(o.places ? { courses: o.places(from, to) } : {}) } } as unknown as M });
    coursed = to;
  }
  out.push(...(o.more ?? []));
  out.sort((a, b) => a.at - b.at);
  // a part says the rides' places as far as they were posted ahead of the still world (source/worker.ts)
  let ahead = -Infinity;
  for (const { m } of out) {
    const p = (m as unknown as { p?: { from: number; to: number; quietUntil?: number; stands?: boolean; courses?: object } }).p;
    if (m.t === 'pointer' && p!.courses) ahead = Math.max(ahead, p!.stands ? p!.quietUntil! + GO_ON_US : p!.quietUntil!);
    if (m.t === 'part' && p!.courses) { ahead = Math.max(p!.to, Math.min(ahead, p!.to + GO_ON_US)); p!.courses = o.places!(p!.from, ahead); }
  }
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), clock = new LiveClock(), life = new StreamLife(), frames: Frame[] = [], notices: { at: number; says: string | null }[] = [], words: number[] = [];
  if (o.back !== false) bridge.view.back = o.back ?? new FurtherBack();
  const real = performance.now;
  let now = 0, next = 0, looked = 0, last = 0, errorAt: number | null = null;
  performance.now = () => now;
  try {
    for (now = first * 1000; now < o.seconds * 1000; now += 20) {
      while (next < out.length && out[next]!.at <= now) { if (out[next]!.m.t === 'pointer') words.push(now); bridge.receive(out[next++]!.m); }
      for (const c of o.calls ?? []) if (c.at === now) c.run(bridge);
      if (now - looked >= 200) {
        looked = now; bridge.goOn(); life.see(bridge.view, now);
        if (bridge.view.error && errorAt === null) errorAt = now;
        const says = streamNotice({ failed: false, error: bridge.view.error, errorAtParts: life.parts, errorAt, parts: life.parts, startedAt: 0, lastPartAt: life.lastPartAt, now, wait: life.wait(now, pictureLag) });
        if (says !== (notices.at(-1)?.says ?? null)) notices.push({ at: now, says });
      }
      const t = bridge.view.takes, chunks = validChunks(t.chunks).filter((c) => c.fromTick <= t.serverTick);
      const at = stepLive(clock, (now - last) / 1000, t, chunks, 1 / DT, now), pick = chunkAt(chunks, at.tick);
      last = now;
      const drawn = pick && sampleTake(pick.chunk.take, (recordingTick(pick.chunk, at.tick) - pick.chunk.fromTick) * DT).entities;
      frames.push({ now, tick: at.tick, est: t.serverTick + (now - t.receivedAt) / 50, newest: at.newest, x: Object.entries(drawn ?? {}).find(([id]) => id.startsWith('v2_b_1'))?.[1].p[0] ?? null, z: drawn?.['alpine-cable-car#cabin-1']?.p[2] ?? null, yaw: Object.entries(drawn ?? {}).find(([id]) => id.startsWith('v2_b_1'))?.[1].yaw ?? null });
    }
  } finally { performance.now = real; }
  /** World s from T0 a frame draws; whether it stands at the end of what the page has. */
  const sec = (f: Frame) => (f.tick * TICK_US - T0) / S, held = (f: Frame) => f.newest !== null && f.tick >= f.newest;
  return { bridge, frames, notices, words, sec, held, pos: (s: number) => pos(s) / S };
}
const back = (F: Frame[]) => F.filter((f, i) => i && f.tick < F[i - 1]!.tick - 1e-9).length;
/** The walker's longest step in a frame past the walk itself, m. */
const jump = (F: Frame[], from: number) => Math.max(...F.map((f, i) => (i && f.now > from && f.x !== null && F[i - 1]!.x !== null ? Math.abs(f.x - F[i - 1]!.x!) - V * (f.tick - F[i - 1]!.tick) * DT : 0)));

test('#9657 a world stands once nobody is between two steps, and not before', () => {
  assert.ok(stands(10 * S, null, -Infinity), 'the page came to a world already still');
  assert.ok(!stands(10 * S, 10 * S, 0), 'nothing is said past the newest part');
  assert.ok(stands(10.1 * S, 10 * S, 9.8 * S), 'the last step was 0.3 s before the word');
  assert.ok(!stands(10.1 * S, 10 * S, 9.9 * S), 'a walker says nothing for 0.2 s between two steps');
  assert.ok(!stands(10.1 * S, 10 * S, 10.1 * S - STILL_US + 1));
});

test('#9657 the picture of a world that goes still goes on, and what wakes it is seen from its first step', () => {
  for (const [old, trip] of [[100, 200], [500, 200], [500, 260]] as const) for (const wakes of [13.25, 14.05, 17.3]) {
    const r = page({ stops: 11.9, wakes, seconds: 25, old, trip }), what = `words ${old} ms old, parts ${trip} ms on the way, awake at ${wakes} s`;
    const F = r.frames.filter((f) => f.now > 5000);
    assert.equal(F.filter(r.held).length, 0, `${what}: the picture never stands`);
    assert.equal(back(F), 0, `${what}: nor goes back`);
    assert.ok(jump(F, 5000) < 0.02, `${what}: the walker jumps ${jump(F, 5000).toFixed(2)} m`);
    // it is drawn where it was at each moment, the first steps too, though the chunk they are in was made without them
    for (const f of F) if (r.sec(f) > 5) assert.ok(Math.abs(f.x! - r.pos(r.sec(f))) < 0.15, `${what}: at ${r.sec(f).toFixed(2)} s it is drawn at ${f.x!.toFixed(2)} m, and was at ${r.pos(r.sec(f)).toFixed(2)}`);
  }
});

test('#9657 the first part of the waking world makes the chunk that plays again: its motion is not swallowed', () => {
  // the page hears of the waking late: the playhead has passed the first step by then. It is not kept from view for the rest
  // of a chunk already made, and from then on the walker is where it was
  for (const by of [600, 1000, 1400]) {
    const r = page({ stops: 11.9, wakes: 16.05, seconds: 26, late: (end) => (end > 16 && end < 18 ? Math.max(0, by - (end - 16.5) * 1000) : 0) }), F = r.frames.filter((f) => f.now > 5000);
    assert.equal(back(F), 0, 'never back');
    assert.equal(r.bridge.view.lateSamples, 0, 'what was made ahead is not a chunk that missed something');
    const heard = 16_500 + 200 + by, seen = F.find((f) => f.now >= heard && f.x! > r.pos(16) + 0.01)!;
    const passed = r.sec(F.find((f) => f.now >= heard)!) - 16.05;
    assert.ok(seen.now - heard <= Math.max(40, -passed * 1000 / 0.88 + 40), `${by} ms late: heard at ${heard}, seen at ${seen.now}, the picture ${passed.toFixed(2)} s past the first step`);
  }
});

test('#9792 a first step that comes when the picture is past it is taken from where the walker stands, a little faster, until she is level', () => {
  let late = 0;
  // also a page that has not yet gone further back
  class Near extends FurtherBack { override aim(): void {} }
  for (const near of [false, true]) for (const by of [300, 450, 600, 1000, 1400]) for (const wakes of [15.05, 16.05, 16.2, 16.45]) {
    const r = page({ stops: 11.9, wakes, seconds: 26, ...(near ? { back: new Near() } : {}), late: (end) => (end > wakes && end < wakes + 2 ? Math.max(0, by - (end - Math.floor(wakes * 2 + 1) / 2) * 1000) : 0) }), what = `${by} ms late, awake at ${wakes} s${near ? ', no further back' : ''}`;
    const F = r.frames.filter((f) => f.now > 5000), behind = F.map((f) => r.pos(r.sec(f)) - f.x!), most = Math.max(...behind);
    const steps = F.map((f, i) => (i ? f.x! - F[i - 1]!.x! : 0));
    // 3 m/s: 5 cm in a frame at 60 a second (the frames here are 20 ms)
    assert.ok(Math.max(...steps) <= 0.06, `${what}: ${(Math.max(...steps) * 100).toFixed(1)} cm in one frame of 20 ms`);
    assert.ok(Math.min(...steps) > -1e-3, `${what}: she never goes back`);
    assert.ok(Math.min(...behind) > -0.03, `${what}: nor is she ahead of the world`);
    if (most < 0.05) continue;
    late++;
    // for a second she is late: that second stood, then level within 2 s
    const from = F[behind.findIndex((d) => d > 0.05)]!, level = F.filter((_, i) => behind[i]! > 0.03).at(-1)!;
    assert.ok(r.sec(level) - r.sec(from) < (most / V) * 3 + 0.2, `${what}: ${most.toFixed(2)} m behind, level after ${(r.sec(level) - r.sec(from)).toFixed(2)} s`);
  }
  assert.ok(late >= 10, `${late} of 40 were late`);
});

test('#9792 a place she comes to while she is late is told only then: she is in it when the world says, and nothing jumps on the way', () => {
  class Near extends FurtherBack { override aim(): void {} }
  const lateBy = (end: number, wakes: number, by: number) => (end > wakes && end < wakes + 2 ? Math.max(0, by - (end - Math.floor(wakes * 2 + 1) / 2) * 1000) : 0);
  let late = 0, told = 0;
  for (const by of [1000, 1200, 1400]) for (const wakes of [15.05, 15.2, 16.05]) for (const on of [0.6, 0.8, 1, 1.2, 1.4]) {
    const spot = Math.ceil((wakes + on) * 5 - 1e-6) / 5, r = page({ stops: 11.9, wakes, seconds: 26, spot, back: new Near(), late: (end) => lateBy(end, wakes, by) }), what = `${by} ms late, awake at ${wakes} s, there at ${spot.toFixed(1)} s`;
    const F = r.frames.filter((f) => f.now > 5000), behind = (f: Frame) => r.pos(r.sec(f)) - f.x!;
    if (Math.max(...F.map(behind)) > 0.05) late++;
    // told when the picture is past it already, she is there at once; that is as before
    const there = F.find((f) => r.sec(f) >= spot)!, end = Math.floor(spot * 2 + 1 + 1e-6) / 2, heard = end * 1000 + 200 + lateBy(end, wakes, by);
    if (there.now <= heard) continue;
    told++;
    assert.ok(Math.abs(there.x! - r.pos(spot)) < 1e-3, `${what}: ${((r.pos(spot) - there.x!) * 100).toFixed(1)} cm off when she is there`);
    // from one frame to the next she goes at one pace, until she is level or there
    // (the last 0.2 s before a place are the page's own way into it, takes.ts)
    const way = F.filter((f) => r.sec(f) < spot - 0.2 && r.sec(f) > wakes), pace = way.map((f, i) => (i ? (f.x! - way[i - 1]!.x!) / (f.tick - way[i - 1]!.tick) / DT : 0));
    for (const [i, v] of pace.entries()) if (i > 1 && pace[i - 1]! > 1) assert.ok(v < 1.1 * pace[i - 1]! || v < 1.1 * (pace[i + 1] ?? 0), `${what}: ${v.toFixed(1)} m/s for one frame, ${pace[i - 1]!.toFixed(1)} before it`);
  }
  assert.ok(late >= 10 && told >= 10, `${late} of 45 were late, ${told} told in time`);
});

test('#9792 a walker whose parts only come late is where the world has her in every frame: the picture waited', () => {
  for (const by of [700, 1400, 2200]) {
    const r = page({ stops: 40, seconds: 26, late: (end) => (end > 15 && end < 17 ? Math.max(0, by - (end - 15.5) * 1000) : 0) }), F = r.frames.filter((f) => f.now > 5000);
    assert.ok(by < 1400 || F.some(r.held), `${by} ms late: the picture stood`);
    for (const f of F) assert.ok(Math.abs(f.x! - r.pos(r.sec(f))) < 0.02, `${by} ms late: at ${r.sec(f).toFixed(2)} s she is drawn at ${f.x!.toFixed(2)} m, and was at ${r.pos(r.sec(f)).toFixed(2)}`);
  }
});

test('#11507 with parts two or three seconds late nobody steps back, on a page opened for a recording too', () => {
  for (const recorded of [true, false]) for (const by of [2000, 3000]) for (const wakes of [11.95, 14.1]) {
    const r = page({ stops: 7.9, wakes, seconds: 20, late: () => by, ...(recorded ? { back: false } : {}) }), F = r.frames.filter((f) => f.now > 5000);
    const what = `${recorded ? 'recorded' : 'watched'}, ${by} ms late, awake at ${wakes} s`;
    assert.equal(back(F), 0, `${what}: the picture's time never goes back`);
    for (const [i, f] of F.entries()) if (i) assert.ok(f.x! > F[i - 1]!.x! - 1e-3, `${what}: the walker is ${(F[i - 1]!.x! - f.x!).toFixed(2)} m back at ${r.sec(f).toFixed(1)} s`);
  }
});

test('#9657 the world read anew while it stands is drawn at once: the chunks drawn ahead are made again from it', () => {
  // at each tenth of the half second a chunk is; the new state has her elsewhere, and she leaves where she stood
  for (let k = 0; k < 5; k++) {
    const at = 15_000 + k * 100, r = page({ stops: 11.9, seconds: 20, more: [{ at, m: { t: 'snapshot', s: { nodes: [world, { ...walker, pos: [30 * S, 0, 0] }], removed: [] } } as unknown as M }] });
    const seen = r.frames.find((f) => f.now > 14_000 && Math.abs(f.x! - r.pos(20)) > 0.5)!;
    assert.ok(seen.now >= at && seen.now - at <= 40, `read at ${at}, seen ${seen.now - at} ms later`);
    assert.equal(r.frames.filter((f) => f.now > 5000 && r.held(f)).length, 0, 'and the picture never stands');
  }
});

test('#9657 a ride never steps back, however late what wakes the world comes', () => {
  // every part from the waking on is late: until they come the picture has the ride's places ahead from the pointer alone
  for (const by of [0, 1200, 1700, 2000, 2300, 2600]) for (const wakes of [15.3, 16.05, 17.3]) {
    const r = page({ stops: 11.9, wakes, seconds: 30, late: (end) => (end > wakes ? by : 0), nodes: [cableCar], places: (from, to) => coursePlaces(seatAt, [cableCar] as never, from, to) });
    const F = r.frames.filter((f) => f.now > 5000), steps = F.map((f, i) => (i ? f.z! - F[i - 1]!.z! : 0)), what = `${by} ms late, awake at ${wakes} s`;
    assert.ok(Math.min(...steps) > -1e-3, `${what}: ${(-Math.min(...steps)).toFixed(2)} s of its way back`);
    // (1 m a second, frames of 20 ms.) Later than that the picture comes to where the ride has no places yet: it stands,
    // and catches up when the next part is there
    if (by <= 2000) assert.ok(Math.max(...steps) < 0.05, `${what}: ${Math.max(...steps).toFixed(2)} s of its way in one frame`);
  }
});

test('#9657 a world truly gone: the picture stops 2.5 s past its last word, and the notice comes when it did', () => {
  const r = page({ stops: 11.9, until: 16, seconds: 40 }), F = r.frames.filter((f) => f.now > 5000), word = r.words.at(-1)!;
  const to = r.bridge.view.newestTo!;
  assert.ok(to < T0 + 16 * S, 'the page\'s own going on is no word of the world');
  const end = F.at(-1)!;
  assert.ok(r.held(end), 'the picture stands');
  assert.ok(end.tick * TICK_US <= to + GO_ON_US && end.tick * TICK_US > to + GO_ON_US - S, `at ${((end.tick * TICK_US - to) / S).toFixed(2)} s past the last word`);
  // #11186: first that the page waits, then that the stream is not there
  assert.deepEqual(r.notices.map((n) => n.says), [STREAM_WAITING, STREAM_NOTICE]);
  for (const [i, ms] of [STREAM_WAITS_MS, STREAM_SILENCE_MS].entries()) assert.ok(r.notices[i]!.at - word >= ms && r.notices[i]!.at - word < ms + 400, `the notice comes ${r.notices[i]!.at - word} ms after the last word`);
  // cut off: the reader's error says so at once, though the picture still goes on
  const cut = page({ stops: 11.9, until: 16, seconds: 20, more: [{ at: 16_500, m: { t: 'error', message: 'Failed to fetch' } }] });
  assert.deepEqual(cut.notices.map((n) => n.says), [STREAM_NOTICE]);
  assert.ok(cut.notices[0]!.at - 16_500 <= 200, `${cut.notices[0]!.at - 16_500} ms after the read failed`);
});

test('#11186 a stream that pauses and goes on: the page says that it waits, then that it catches up, then nothing, and everybody stands where the stream has them', () => {
  // she walks all the time; every part that ends in the pause comes when it is over. 8 s, 12 s and 20 s: the last is past
  // the 15 s after which the stream is said to be gone, and past what the clock plays: it cuts once
  for (const [pause, says] of [[8, [STREAM_WAITING, STREAM_CATCHING, null]], [12, [STREAM_WAITING, STREAM_CATCHING, null]], [20, [STREAM_WAITING, STREAM_NOTICE, STREAM_CATCHING, null]]] as const) {
    const on = 12 + pause, r = page({ stops: 90, seconds: on + 30, late: (end) => (end > 12 && end < on ? (on - end) * 1000 : 0) }), what = `${pause} s`;
    assert.deepEqual(r.notices.map((n) => n.says), says, what);
    assert.ok(r.notices[0]!.at > 12_000 + STREAM_WAITS_MS && r.notices[0]!.at < 12_600 + STREAM_WAITS_MS, `${what}: it waits from ${r.notices[0]!.at}`);
    const [again, level] = r.notices.slice(-2).map((n) => n.at) as [number, number], F = r.frames.filter((f) => f.now > 5000), behind = (f: Frame) => f.now / 1000 - r.sec(f);
    assert.ok(again >= on * 1000 && again < on * 1000 + 700, `${what}: it catches up from ${again}`);
    // while it says so the picture is late, and when it stops saying so it is where it was before the pause
    const before = behind(F[0]!), gone = F.find((f) => f.now >= level)!;
    assert.ok(behind(gone) - before < 1, `${what}: ${(behind(gone) - before).toFixed(2)} s late when the words go`);
    assert.ok(behind(F.find((f) => f.now >= level - 2200)!) - before > 0.5, `${what}: they went ${level - again} ms after it went on, late`);
    for (const f of F) assert.ok(Math.abs(f.x! - r.pos(r.sec(f))) < 0.02, `${what}: at ${r.sec(f).toFixed(2)} s she is drawn at ${f.x!.toFixed(2)} m, and was at ${r.pos(r.sec(f)).toFixed(2)}`);
    assert.equal(back(F), 0, `${what}: never back`);
  }
  // a part that is late by less, and a world that is still for a minute: no words
  assert.deepEqual(page({ stops: 90, seconds: 30, late: (end) => (end > 12 && end < 16 ? (16 - end) * 1000 : 0) }).notices, []);
  assert.deepEqual(page({ stops: 11.9, seconds: 70 }).notices, []);
});

test('#9657 a new generation, read while the world stands, stops nothing and is no word of its own', () => {
  const nodes = [world, { ...walker, pos: [Math.round(11.9 * V * S), 0, 0] }];
  for (const at of [13_100, 14_900]) {
    const r = page({ stops: 11.9, wakes: 17.3, seconds: 24, more: [{ at, m: { t: 'snapshot', s: { nodes, removed: [] } } as unknown as M }] }), F = r.frames.filter((f) => f.now > 5000);
    assert.deepEqual([F.filter(r.held).length, back(F)], [0, 0]);
    assert.ok(jump(F, 5000) < 0.02);
  }
});

test('#9657 a page that comes to a world already still draws it on, and sees it wake', () => {
  const r = page({ stops: 5, joins: 10, wakes: 16.3, seconds: 24 }), F = r.frames.filter((f) => f.now > 12_000);
  assert.deepEqual([F.filter(r.held).length, back(F)], [0, 0]);
  assert.ok(F.every((f) => f.x !== null));
  assert.ok(jump(F, 12_000) < 0.02);
});

test('#9657 a part that is late in a world that moves is waited for: nothing is drawn ahead without the world\'s word', () => {
  const r = page({ stops: 11.9, seconds: 20, until: 0 }), F = r.frames;
  assert.ok(r.held(F.at(-1)!));
  assert.equal(r.bridge.view.takes.chunks.at(-1)!.toTick * TICK_US, T0 + 11.5 * S, 'as far as the parts say, and no further');
});

test('#9657 and so it is when the world has just woken: from its first part on nothing is drawn ahead', () => {
  // the parts after the first ones come up to 2.5 s late: the picture waits for them, and the walker does not stand and then jump
  const r = page({ stops: 11.9, wakes: 16.05, seconds: 26, late: (end) => (end > 17 && end < 20 ? Math.max(0, 2500 - (end - 17.5) * 1000) : 0) }), F = r.frames.filter((f) => f.now > 5000);
  assert.ok(F.some((f) => r.held(f) && r.sec(f) >= 16.5), 'the picture waits');
  assert.ok(jump(F, 5000) < 0.02, `and the walker goes on from there (${jump(F, 5000).toFixed(2)} m)`);
});

test('#9657 what a word has borne out is not made again when the world wakes', () => {
  // words at 12.73, 13.73, ... 16.73 s, each 0.5 s old: the last says still up to 16.2 s. The first part is there at 17.7 s
  const had: RecordedChunk[][] = [], look = (b: V2Bridge) => { had.push([...b.view.takes.chunks]); };
  page({ stops: 11.9, wakes: 17.05, seconds: 20, calls: [17_680, 17_720].map((at) => ({ at, run: look })) });
  const kept = had[0]!.filter((c) => c.fromTick * TICK_US >= T0 + 13 * S && c.toTick * TICK_US <= T0 + 15.5 * S);
  assert.equal(kept.length, 5);
  for (const c of kept) assert.ok(had[1]!.includes(c), `the chunk from ${(c.fromTick * TICK_US - T0) / S} s is made again`);
});

test('#9657 a word further on than the page takes the world to be sets it right at once', () => {
  // the parts were 1 s on the way, the words 0.1 s
  const r = page({ stops: 11.9, seconds: 20, trip: 1000, old: 100, first: 1500 });
  for (const f of r.frames.filter((f) => f.now >= 13_500)) assert.ok((f.est * TICK_US - T0) / S >= f.now / 1000 - 1, `at ${f.now} ms the page takes the world to be at ${((f.est * TICK_US - T0) / S).toFixed(2)} s`);
});

test('#9657 a picture that waits just after the waking is not drawn on by something else that comes in', () => {
  // the first part comes late, with the picture already past it, and the next ones much later: a line said in private meanwhile
  const said = (b: V2Bridge) => b.heard({ conversation: 'c.1', speaker: 'b.1', at: T0 + 17 * S, words: 'hello' } as never), late = (end: number) => (end === 16.5 ? 1400 : end > 16.5 ? Math.max(0, 4000 - (end - 17) * 1000) : 0);
  const [a, b] = [[], [{ at: 19_500, run: said }]].map((calls) => page({ stops: 11.9, wakes: 16.05, seconds: 22, late, calls }).frames);
  assert.ok(a!.some((f) => f.now === 19_500 && f.tick === f.newest), 'the picture waits');
  assert.deepEqual(b!.map((f) => f.tick), a!.map((f) => f.tick));
});

test('#9657 a world that stood while its page went on is met where it says it is', () => {
  // the words stop at 14 s and come again 8 s later, saying the time went on from where it was
  const more = [0, 1, 2, 3, 4, 5, 6, 7].map((k) => ({ at: 22_000 + k * 1000, m: { t: 'pointer', p: { newest: null, newestTo: T0 + 12 * S, period: 500_000, anchorWorld: 0, anchorWallMs: 0, quietUntil: T0 + (14 + k) * S, stands: true } } as unknown as M }));
  const r = page({ stops: 11.9, until: 14, seconds: 30, more });
  assert.equal(back(r.frames.filter((f) => f.now > 5000)), 0);
  // from the second word on the page's estimate of the world's time is within a second of what the world says
  for (const f of r.frames.filter((f) => f.now >= 23_000 && f.now % 1000 === 0)) {
    const ahead = (f.est * TICK_US - T0) / S - (f.now / 1000 - 8);
    assert.ok(ahead <= 1, `at ${f.now} ms the page takes the world to be ${ahead.toFixed(2)} s further than its word`);
  }
});

const cableCar = { id: 'w.6', kind: 'eden:cable_car@1', parent: 'w.0', slot: null, pos: [20_000_000, 0, 0], rot: [Q, 0, 0, 0], at: null, origin: 'alpine-cable-car', slots: [[1, 0, 450, 0, 0, 1]], seats: { 1: new Uint8Array([2]) } };
const seatAt: CourseAt = (_f, t) => [0n, 450_000n, BigInt(Math.round(Number(t) - T0)), 0n, 0n, 1_000_000n];
test('#9657 a ride goes on along its course while the world stands, past the world\'s word too', () => {
  const r = page({ stops: 11.9, wakes: 17.3, seconds: 24, nodes: [cableCar], places: (from, to) => coursePlaces(seatAt, [cableCar] as never, from, to) });
  const F = r.frames.filter((f) => f.now > 5000);
  for (const f of F) assert.ok(Math.abs(f.z! - r.sec(f)) < 0.02, `at ${r.sec(f).toFixed(2)} s the cabin is at ${f.z!.toFixed(2)} m`);
  assert.ok(F.some((f) => f.tick * TICK_US > T0 + 12.5 * S));
});

test('#9799 a standing body that a still world turns to its hold is seen turning, and faces it by the hold', () => {
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))), deg = (r: number) => r * 180 / Math.PI;
  // `fresh`: the world's last word before the hold reaches almost up to it and comes just before the part with the hold, so what the
  // page has drawn up to 0.3 s before that word stands as said, without the turn. Else the word is a second old or so, and all that
  // is made again; then only the playhead sets a limit, where the part comes `late` (ms).
  for (const fresh of [true, false]) for (const late of [0, 600]) for (const wide of [90, 179, -179]) for (let phase = 1; phase <= 10; phase++) {
    const wakes = +(16 + phase * 0.05).toFixed(2), hold = T0 + Math.round(wakes * S), to = wide * Math.PI / 180, heard = (Math.floor(wakes * 2) / 2 + 0.5) * 1000 + 200 + late;
    const word = { t: 'pointer', p: { newest: null, newestTo: null, period: 500_000, anchorWorld: hold - 20_000, anchorWallMs: 0, quietUntil: hold - 20_000, stands: true } } as unknown as M;
    try {
      const r = page({ stops: 11.9, wakes, seconds: 19, late: (end) => (end > wakes ? late : 0), more: fresh ? [{ at: heard - 40, m: word }] : [], calls: [{ at: 0, run: (b) => setCarryHeading((_, t) => ((b.view.newestTo ?? 0) >= hold && t >= hold ? to : null)) }] });
      const F = r.frames.filter((f) => f.now > 14_000 && f.yaw !== null), left = wakes - r.sec(F.filter((f) => f.now < heard).at(-1)!);
      const what = `${fresh ? 'fresh' : 'old'} word, held at ${wakes} s, ${wide} degrees, heard with ${(left * 1000).toFixed(0)} ms left to draw`;
      assert.ok(left >= 0.4, `${what}: too late to turn in time`);
      // 22.5 degrees a tick at the most, as the page turns every body; half round 30, for it may have 350 ms for it and no more
      F.forEach((f, i) => i && assert.ok(deg(apart(f.yaw!, F[i - 1]!.yaw!)) <= (Math.abs(wide) > 135 ? 30 : 22.6) * (f.tick - F[i - 1]!.tick) + 0.1, `${what}: ${deg(apart(f.yaw!, F[i - 1]!.yaw!)).toFixed(0)} degrees in one frame, ${((r.sec(f) - wakes) * 1000).toFixed(0)} ms from the hold`));
      for (const f of F) if (r.sec(f) >= wakes) assert.ok(apart(f.yaw!, to) < 0.002, `${what}: ${((r.sec(f) - wakes) * 1000).toFixed(0)} ms after it`);
    } finally { setCarryHeading(null); }
  }
});

test('#9799 a page of a still world that read the state anew, which holds the load already, begins the turn to it once', () => {
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))), deg = (r: number) => r * 180 / Math.PI;
  // the state is there when the part with the hold should have been, and that part comes `late` ms after it
  for (const late of [600, 900]) for (const wide of [90, 179, -179]) for (let phase = 1; phase <= 10; phase++) {
    const wakes = +(16 + phase * 0.05).toFixed(2), hold = T0 + Math.round(wakes * S), to = wide * Math.PI / 180, read = (Math.floor(wakes * 2) / 2 + 0.5) * 1000 + 200;
    const state = { t: 'snapshot', s: { nodes: [world, { ...walker, pos: [Math.round(11.9 * V * S), 0, 0], at: T0 + 11.9 * S }], removed: [] } } as unknown as M;
    let knows = false;
    try {
      const r = page({ stops: 11.9, wakes, seconds: 19, late: (end) => (end > wakes ? late : 0), more: [{ at: read, m: state }], calls: [{ at: 0, run: () => setCarryHeading((_, t) => (knows && t >= hold ? to : null)) }, { at: read - 20, run: () => { knows = true; } }] });
      const F = r.frames.filter((f) => f.now > 14_000 && f.yaw !== null), what = `the part ${late} ms after the state, held at ${wakes} s, ${wide} degrees`;
      assert.ok(wakes - r.sec(F.filter((f) => f.now < read).at(-1)!) > 0.7, `${what}: known in time to turn at the page's own pace`);
      F.forEach((f, i) => i && assert.ok(deg(apart(f.yaw!, F[i - 1]!.yaw!)) <= 22.6 * (f.tick - F[i - 1]!.tick) + 0.1, `${what}: ${deg(apart(f.yaw!, F[i - 1]!.yaw!)).toFixed(0)} degrees in one frame, ${((r.sec(f) - wakes) * 1000).toFixed(0)} ms from the hold`));
      for (const f of F) if (r.sec(f) >= wakes) assert.ok(apart(f.yaw!, to) < 0.002, `${what}: ${((r.sec(f) - wakes) * 1000).toFixed(0)} ms after it`);
    } finally { setCarryHeading(null); }
  }
});
