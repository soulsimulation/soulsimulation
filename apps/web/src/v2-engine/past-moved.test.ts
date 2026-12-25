// #10179: looking back, a thing the world itself moves is drawn where it was at the moment the page shows, not where it is now.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { V2History } from './history.ts';
import type { HistoryNode, HistoryTransition, Seeked } from './history-worker.ts';
import { movedBodies, setMovedBodies, MovedBodies } from './moved-bodies.ts';
import { Moving, rowsKept, rowsOver, ROW, STEP_US, type RoamAt } from './source/moving.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, S = 1_000_000, T0 = 1_000_000 * S, SPEED = 200; // mm/s
const node = (id: string, parent: string | null, more: Partial<HistoryNode> = {}): HistoryNode => ({ id, kind: parent === null ? 'souls:place@1' : 'yard:small@1', parent, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: null, ...more });
/** Along x at SPEED from T0; after a change it stands 2 m to the side. */
const roamAt: RoamAt = (_walk, change, from, step, count) => Array.from({ length: count }, (_, i) => {
  const t = Number(from) + i * Number(step), aside = change.length > 0;
  return [Math.round((t - T0) / S * SPEED * 1000), 0, aside ? 2 * S : 0, 1_000_000, 0, SPEED * 1000, 0, aside ? 5 : 0, 0, 0].map(BigInt);
}).flat();
const roam = { walk: Uint8Array.of(1) };

test('a look back has each moment of it as it was: placed in it, changed in it, on through a quiet, and taken away', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const at = (s: number) => T0 + s * S;
  const changes: HistoryTransition[] = [
    { at: at(3), nodes: [node('b.1', 'w.0', { roam })], removed: [], samples: [] },
    { at: at(6), nodes: [node('a.1', 'w.0', { roam: { ...roam, change: Uint8Array.of(1), since: at(6.5) } })], removed: [], samples: [] },
    { at: at(9), nodes: [], removed: ['b.1'], samples: [] },
  ];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; until?: number }) {
    const nodes = [node('w.0', null), node('a.1', 'w.0', { roam })];
    // the bundle ends at 10 s and none comes after it: the world was quiet on to the window's end
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: 10 * S, next: null, nodes, samples: [], timeline: { from: T0, transitions: changes }, moved: rowsOver(roamAt, nodes, changes, T0, m.until!) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  await h.chunks(T0 / TICK_US, at(20) / TICK_US, 200);
  // the live world is an hour on, and its thing somewhere else
  const live = new MovedBodies(), now = at(3600);
  live.keep({ 'a.1': { from: now, rows: new Float64Array(2 * ROW).fill(9 * S) } }, () => ({ look: { kind: 'yard:small', look: null, size_mm: [400, 250, 400] }, frame: { p: [0, 0, 0], q: [1, 0, 0, 0] } }));
  setMovedBodies(live);
  const shown = (s: number) => Object.fromEntries(movedBodies(at(s) / 1000, h).map((b) => { const is = b.at(at(s) / 1000); return [b.id, [Math.round(is.x), Math.round(is.z)]]; }));
  assert.deepEqual(shown(1), { 'a.1': [200, 0] });
  assert.deepEqual(shown(5), { 'a.1': [1000, 0], 'b.1': [1000, 0] });
  assert.deepEqual(shown(6.4), { 'a.1': [1280, 0], 'b.1': [1280, 0] }, 'a change that was said and does not hold yet');
  assert.deepEqual(shown(8), { 'a.1': [1600, 2000], 'b.1': [1600, 0] });
  assert.deepEqual(shown(9.5), { 'a.1': [1900, 2000] });
  assert.deepEqual(shown(18), { 'a.1': [3600, 2000] }, 'past the last bundle it goes on');
  assert.deepEqual(shown(2), { 'a.1': [400, 0] }, 'and back again');
  assert.deepEqual(movedBodies(now / 1000).map((b) => b.id), ['a.1'], 'live again');
  assert.deepEqual(movedBodies(at(1) / 1000), [], 'what is live says nothing of the past');
  setMovedBodies(null);
  assert.ok(movedBodies(0) === movedBodies(1), 'with none of them nothing is made for a picture');
});

test('a look back at a quiet world shows a thing whose last word is long past, and is handed its rows once a bundle', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/quiet/' };
  const at = (s: number) => T0 + s * S, asked: number[] = [], limited: RoamAt = (w, c, from, step, count) => (asked.push(Number(from)), roamAt(w, c, from, step, Math.min(count, 4096)));
  // the bundle's changes end after 3 s; the window is an hour on
  const changes: HistoryTransition[] = [1, 2, 3].map((s) => ({ at: at(s), nodes: [node('b.1', 'w.0', { roam: { ...roam, ...(s > 1 ? { change: Uint8Array.of(1), since: at(s) } : {}) } })], removed: [], samples: [] }));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; until?: number }) {
    const nodes = [node('w.0', null), node('a.1', 'w.0', { roam })];
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: 10 * S, next: null, nodes, samples: [], timeline: { from: T0, transitions: changes }, moved: rowsOver(limited, nodes, changes, Math.max(T0, m.at), m.until!) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }), keep = MovedBodies.prototype.keep, handed: string[][] = [];
  MovedBodies.prototype.keep = function (more, of) { if (more) handed.push(Object.keys(more)); return keep.call(this, more, of); };
  try { await h.chunks(at(3600) / TICK_US, at(3620) / TICK_US, 200); } finally { MovedBodies.prototype.keep = keep; }
  const shown = Object.fromEntries(movedBodies(at(3610) / 1000, h).map((b) => { const is = b.at(at(3610) / 1000); return [b.id, [Math.round(is.x), Math.round(is.z)]]; }));
  assert.deepEqual(shown, { 'a.1': [3610 * SPEED, 0], 'b.1': [3610 * SPEED, 2000] });
  assert.ok(asked.length > 0 && Math.min(...asked) >= at(3590), 'rows are read from the window on');
  assert.deepEqual(handed, [['a.1'], ['b.1']], 'not once a change');
});

test('a look back at a yard that was moved with such a thing in it has the thing in the yard, before and after', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/yard/' };
  const at = (s: number) => T0 + s * S, yard = (x: number) => node('y.1', 'w.0', { pos: [x * S, 0, 0] });
  // the yard is put 20 m to the side after 3 s, and nothing more is said; b.1 is in no yard
  const changes: HistoryTransition[] = [{ at: at(3), nodes: [yard(20)], removed: [], samples: [] }];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; until?: number }) {
    const nodes = [node('w.0', null), yard(0), node('a.1', 'y.1', { roam }), node('b.1', 'w.0', { roam })];
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: 5 * S, next: null, nodes, samples: [], timeline: { from: T0, transitions: changes }, moved: rowsOver(roamAt, nodes, changes, T0, m.until!) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }), keep = MovedBodies.prototype.keep, handed: string[][] = [];
  MovedBodies.prototype.keep = function (more, of) { if (more) handed.push(Object.keys(more)); return keep.call(this, more, of); };
  try { await h.chunks(T0 / TICK_US, at(30) / TICK_US, 200); } finally { MovedBodies.prototype.keep = keep; }
  // where it is drawn: its place in its frame, and the frame
  const shown = (s: number) => Object.fromEntries(movedBodies(at(s) / 1000, h).map((b) => { const is = b.at(at(s) / 1000); return [b.id, Math.round(is.x)]; }));
  assert.deepEqual(shown(2), { 'a.1': 400, 'b.1': 400 });
  assert.deepEqual(shown(4), { 'a.1': 20_800, 'b.1': 800 });
  assert.deepEqual(shown(28), { 'a.1': 25_600, 'b.1': 5600 }, 'as long as it stays quiet');
  assert.deepEqual(handed, [['a.1', 'b.1'], ['a.1']], 'only what went with the yard is handed over again');
});

test('a look back at what stood on a thing that set out has it along the whole way', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/punt/' };
  const at = (s: number) => T0 + s * S, punt = (x: number, more: Partial<HistoryNode> = {}) => node('y.1', 'w.0', { kind: 'yard:punt@1', pos: [x * S, 0, 0], ...more });
  // it stands 1 m from the middle of a punt that sets out after 2 s, goes 3 m a second and is put down after 4 s
  const changes: HistoryTransition[] = [{ at: at(2), nodes: [punt(0, { course: Uint8Array.of(1) })], removed: [], samples: [] }, { at: at(4), nodes: [punt(6)], removed: [], samples: [] }];
  const stands: RoamAt = (_w, _c, _f, _s, count) => Array.from({ length: count }, () => [S, 0, 0, 0, S, 0, 0, 2, 0, 0].map(BigInt)).flat();
  const courses = { 'y.1': Array.from({ length: 21 }, (_, i) => [at(2 + i / 10), i * 0.3 * S, 0, 0]).flat() };
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; until?: number }) {
    const nodes = [node('w.0', null), punt(0), node('a.1', 'y.1', { roam })];
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: 6 * S, next: null, nodes, samples: [], courses, timeline: { from: T0, transitions: changes }, moved: rowsOver(stands, nodes, changes, T0, m.until!) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  await h.chunks(T0 / TICK_US, at(20) / TICK_US, 200);
  const shown = (s: number) => movedBodies(at(s) / 1000, h).map((b) => [Math.round(b.at(at(s) / 1000).x)]).flat();
  assert.deepEqual([1, 2, 2.5, 3.95, 4, 9].map(shown), [[1000], [1000], [2500], [6850], [7000], [7000]]);
});

test('where the world kept only the first of an hour, each stands as it then was, until the next that was kept', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/thinned/' };
  const at = (s: number) => T0 + s * S, HOUR = 3600, ends = 10 * S;
  // of the first hour 10 s are kept: a.1 walks through them, b.1 is taken away in them, c.1 comes in them. The next hour's are kept too.
  const changes: HistoryTransition[] = [
    { at: at(4), nodes: [node('c.1', 'w.0', { roam: { ...roam, change: Uint8Array.of(1), since: at(4) } })], removed: [], samples: [] }, { at: at(9), nodes: [], removed: ['b.1'], samples: [] },
  ];
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number; until?: number }) {
    const second = m.at >= at(HOUR), start = second ? at(HOUR) : T0, nodes = [node('w.0', null), ...(second ? ['a.1'] : ['a.1', 'b.1']).map((id) => node(id, 'w.0', { roam }))], transitions = second ? [] : changes, next = second ? null : at(HOUR);
    const last = Math.max(start + ends, Math.min(next ?? m.until!, m.until!)), moved = rowsKept(roamAt, nodes, transitions, Math.max(start, m.at), last, second ? last : start + ends);
    const s: Seeked = { seq: m.seq, at: m.at, start, length: ends, next, nodes, samples: [], timeline: { from: start, transitions }, moved, ...(second ? {} : { thinned: true as const }) };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  const look = (from: number, to: number) => h.chunks(at(from) / TICK_US, at(to) / TICK_US, 200);
  const shown = (s: number) => Object.fromEntries(movedBodies(at(s) / 1000, h).map((b) => { const is = b.at(at(s) / 1000); return [b.id, [Math.round(is.x), Math.round(is.z), is.speed, is.doing]]; }));
  const stood = { 'a.1': [2000, 0, 0, 'stands'], 'c.1': [2000, 2000, 0, 'stands'] };
  await look(5, 25);
  assert.deepEqual(shown(7), { 'a.1': [1400, 0, 200, 'walks'], 'b.1': [1400, 0, 200, 'walks'], 'c.1': [1400, 2000, 200, 'waits'] });
  assert.deepEqual(shown(20), stood);
  await look(1800, 1820);
  assert.deepEqual(shown(1810), stood);
  await look(HOUR - 10, HOUR + 8);
  assert.deepEqual(shown(HOUR - 5), stood, 'at the end of the hour too, once the next is read');
  assert.equal(shown(HOUR + 5)['a.1'][0], (HOUR + 5) * SPEED, 'and from there on where that has it');
});

test('a whole copy of the world takes away what is not in it', () => {
  const b = new V2Bridge({ rulesVersion: 'test/1' }), nodes = [node('w.0', null), node('a.1', 'w.0', { roam })], rows = rowsOver(roamAt, nodes, [], T0, T0 + 5 * S);
  b.receive({ t: 'part', p: { number: 0, from: T0, to: T0 + S, nodes, removed: [], samples: [], moved: rows } } as never);
  assert.deepEqual(b.movers.at(T0 / 1000 + 900).map((x) => x.id), ['a.1']);
  b.receive({ t: 'snapshot', s: { nodes: [nodes[0]], removed: ['a.1'] } } as never);
  assert.deepEqual([b.movers.at(T0 / 1000 + 900).length, b.movers.at(T0 / 1000 + 1_000).length], [1, 0], 'drawn until the picture is there');
});

test('one whose walk is taken from it, or that is taken away and put back, is there only while it walks', () => {
  const at = (s: number) => T0 + s * S, first = [node('a.1', 'w.0', { roam }), node('b.1', 'w.0', { roam })], frame = { p: [0, 0, 0], q: [1, 0, 0, 0] } as const;
  const changes = [
    { at: at(3), nodes: [node('a.1', 'w.0')], removed: ['b.1'] }, { at: at(6), nodes: [node('a.1', 'w.0', { roam })], removed: [] },
    { at: at(8), nodes: [node('b.1', 'w.0', { roam })], removed: [] }, { at: at(12), nodes: [node('a.1', 'w.0')], removed: [] },
  ];
  const past = new MovedBodies(Infinity), look = { kind: 'yard:small', look: null, size_mm: [400, 250, 400] as [number, number, number] };
  past.keep(rowsOver(roamAt, first, changes, T0, at(20)), () => ({ look, frame }));
  const there = (s: number) => past.at(at(s) / 1000).map((b) => `${b.id} ${Math.round(b.at(at(s) / 1000).x)}`);
  for (const [s, is] of [[2.9, ['a.1 580', 'b.1 580']], [3, []], [5.9, []], [6.5, ['a.1 1300']], [8.5, ['a.1 1700', 'b.1 1700']], [12, ['b.1 2400']], [19, ['b.1 3800']], [1, ['a.1 200', 'b.1 200']]] as const) assert.deepEqual(there(s), is, `${s} s`);
  const [before] = past.at(at(2) / 1000);
  assert.equal(Math.round(before.at(at(4) / 1000).x), 580, 'asked ahead, past its end: as it last was');
  // live: it stands where the world has it as soon as that is said
  const live = new MovedBodies(), moving = new Moving();
  moving.know(first, [], T0); live.keep(moving.rows(roamAt, { has: () => true }, at(5)), () => ({ look, frame }));
  assert.equal(live.at(at(4) / 1000).length, 2);
  moving.know([node('a.1', 'w.0')], [], at(5)); live.keep(moving.rows(roamAt, { has: () => true }, at(5)), () => ({ look, frame }));
  assert.deepEqual(live.at(at(4) / 1000).map((b) => b.id), ['b.1']);
});

test('a live page draws the moment it shows, some seconds behind the newest word', () => {
  const m = new MovedBodies(), from = T0, rows = rowsOver(roamAt, [node('a.1', 'w.0', { roam })], [], from, from + 20 * S)!;
  m.keep(rows, () => ({ look: { kind: 'yard:small', look: null, size_mm: [400, 250, 400] }, frame: { p: [0, 0, 0], q: [1, 0, 0, 0] } }));
  for (const s of [0.05, 2, 11.37, 18]) { const t = (T0 + s * S) / 1000, [b] = m.at(t); assert.ok(Math.abs(b.at(t).x - s * SPEED) < 1e-6 + STEP_US / S, `${s}`); }
});
