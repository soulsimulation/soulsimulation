// #11033: a chime rung in a recorded minute is heard when the page plays over it, at its place: once each time it is played over, and
// not in a jump, paused or at another speed.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { StrikesThen, type Struck } from '../gen-mesh/struck.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { setKindEntries } from './kind-entries.ts';
import { CarriedParts, bundledEntries } from './take-parts.ts';
import { TICK_US, TICKS } from './takes.ts';

const T0 = 1_700_000_000_000_000, MINUTE = 60_000_000, Q = 2 ** 30, chime = readFileSync(new URL('../../../../content/kinds/music/wind_chime.json', import.meta.url));
const node = (id: string, kind: string, parent: string | null, pos: number[], more = {}) => ({ id, kind, parent, slot: null, at: null, pos: pos.map((v) => v * 1e6), rot: [Q, 0, 0, 0], ...more }) as never as Seeked['nodes'][number];
const nodes = [node('w', 'eden:ground', null, [0, 0, 0]), node('k', 'souls:kind', 'w', [0, 0, 0], { defines: 'eden:wind_chime@9', entry: new Uint8Array(chime) }), node('c', 'eden:wind_chime@9', 'w', [4, 0, 2]), node('b', 'eden:bench', 'w', [0, 0, 0])];
const ring = (s: number, to: number, on = 'c', field = 28) => ({ at: T0 + s * 1e6, node: on, field, to });
const page = async (happened: Seeked['happened'], from = 0, seconds = 20, all = nodes) => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const w = { onmessage: null as null | ((e: MessageEvent) => void), terminate() {}, postMessage(m: { seq: number; at: number; ahead?: unknown }) {
    if (m.seq === undefined || m.ahead) return;
    // the chime is carried 6 m on at the 10th second
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: MINUTE, next: null, nodes: all, samples: [], timeline: { from: T0, transitions: [{ at: T0 + 10e6, nodes: [node('c', 'eden:wind_chime@9', 'w', [10, 0, 2])], removed: [], samples: [] }] }, happened };
    queueMicrotask(() => w.onmessage!({ data: { t: 'seeked', s } } as MessageEvent));
  } };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }, undefined, new CarriedParts({ apply: () => {} }, bundledEntries({}))), at = T0 / TICK_US + from * TICKS;
  await h.chunks(at, at + seconds * TICKS, seconds);
  return h;
};
/** What is heard from second `from` to `to`, looked at every 0.1 s as the sound layer does. */
const heard = (h: V2History, ear: StrikesThen, from: number, to: number) => { const out: Struck[] = []; for (let t = from * 10; t <= to * 10; t++) out.push(...ear.due(h.struck(T0 + t * 1e5), T0 + t * 1e5)); return out.map((s) => [(s.at - T0) / 1e6, s.place[0], s.sounds.map((x) => x.sound).join()]); };
const three = [ring(3, 1), ring(7.25, 2), ring(12, 3), ring(8, 1, 'b'), ring(8, 1, 'c', 29), ring(8, 1, 'gone')];

test('three rings are heard, each at its time and where the chime was then; other fields and things are not', async () => {
  const h = await page(three);
  assert.deepEqual(heard(h, new StrikesThen(), 0, 20), [[3, 4, 'chime'], [7.25, 4, 'chime'], [12, 10, 'chime']]); h.stop();
});

test('a jump past two hears one; back over it and on, it is heard again; paused it is not', async () => {
  const h = await page(three), ear = new StrikesThen();
  assert.deepEqual(heard(h, ear, 1, 1.5), []);
  assert.deepEqual(heard(h, ear, 8, 13).map((x) => x[0]), [12], 'the jump from 1.5 to 8 s is over two');
  assert.deepEqual(heard(h, ear, 11.5, 12.5).map((x) => x[0]), [12]);
  for (let i = 0; i < 20; i++) assert.deepEqual(ear.due(h.struck(T0 + 12e6), T0 + 12e6), []);
  assert.deepEqual(ear.due(h.struck(T0 + 90e6), T0 + 90e6), [], 'a time no window holds is the present\'s'); assert.equal(h.struck(T0 + 90e6), null); h.stop();
});

test('at four times the speed it is silent, and back at the world\'s own it is heard again', async () => {
  const h = await page(three), ear = new StrikesThen(), at = (s: number, speed: number) => ear.due(h.struck(T0 + s * 1e6), T0 + s * 1e6, speed).map((x) => (x.at - T0) / 1e6);
  assert.deepEqual([at(2.6, 4), at(3, 4), at(3.4, 4), at(7.2, 1), at(7.3, 1)], [[], [], [], [], [7.25]]); h.stop();
});

test('a minute without such rows (an hour kept as its first minute, a world where nothing rang) is silent', async () => {
  const h = await page(undefined); assert.deepEqual(h.struck(T0 + 5e6), []); assert.deepEqual(heard(h, new StrikesThen(), 0, 20), []); h.stop();
});

// #11231: the library's entries come by a fetch of their own, often after the first window of the past was read.
test('a ring in a window read before the library\'s entries came is heard once they are here', async () => {
  const h = await page(three, 0, 20, nodes.filter((n) => !n.defines));
  try {
    assert.deepEqual(h.struck(T0 + 5e6), [], 'nothing is known of the kind yet');
    setKindEntries(new Map([['eden:wind_chime', new Uint8Array(chime)]]));
    assert.deepEqual(heard(h, new StrikesThen(), 0, 20), [[3, 4, 'chime'], [7.25, 4, 'chime'], [12, 10, 'chime']]);
    assert.equal(h.struck(T0 + 5e6), h.struck(T0 + 6e6), 'worked out once, not at every look');
  } finally { setKindEntries(new Map()); h.stop(); }
});

// #11231: a page plays the past window after window; a pendant rung in one swings on into the next, for five seconds.
test('a ring in the window before is still told in the next one, once, and heard in the last moment before it', async () => {
  const LONG = 10_000_000, minute = (n: number): Seeked => ({ seq: 0, at: 0, start: T0 + n * LONG, length: LONG, next: n < 2 ? T0 + (n + 1) * LONG : null, nodes, samples: [], timeline: { from: T0 + n * LONG, transitions: [], }, happened: [ring(9.95, 1), ring(13, 2), ring(24, 3)].filter((r) => Math.floor((r.at - T0) / LONG) === n) }) as never as Seeked;
  const w = { onmessage: null as null | ((e: MessageEvent) => void), terminate() {}, postMessage(m: { seq: number; at: number; ahead?: unknown }) { if (m.seq === undefined || m.ahead) return; const s = { ...minute(Math.min(2, Math.max(0, Math.floor((m.at - T0) / LONG)))), seq: m.seq, at: m.at }; queueMicrotask(() => w.onmessage!({ data: { t: 'seeked', s } } as MessageEvent)); } };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'fixture' }, undefined, new CarriedParts({ apply: () => {} }, bundledEntries({}))), t0 = T0 / TICK_US;
  for (const [from, to] of [[0, 10], [10, 20], [20, 28]]) await h.chunks(t0 + from * TICKS, t0 + to * TICKS, to - from);
  const told = (s: number) => h.struck(T0 + s * 1e6)!.map((x) => (x.at - T0) / 1e6).filter((x) => x <= s && x > s - 5);
  assert.deepEqual([9.98, 10.02, 12, 14.9, 15.1, 17.9, 20.5, 25].map(told), [[9.95], [9.95], [9.95], [9.95, 13], [13], [13], [], [24]]);
  assert.deepEqual(heard(h, new StrikesThen(), 0, 27).map((x) => x[0]), [9.95, 13, 24], 'each heard once');
  h.stop();
});
