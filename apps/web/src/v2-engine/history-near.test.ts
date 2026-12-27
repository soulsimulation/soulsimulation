// The past's minutes are read near the viewer first and from the world's own host when that one fails, is late or gives
// something else (history-worker.ts `nearest`, `checked`), and what a jump does not need stops when it asks. Run on the
// worker itself, with a stand-in for the engine library that holds a minute against its hash, as the library does.
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { createHash, randomBytes } from 'node:crypto';
import { deflateRawSync } from 'node:zlib';
import { encode } from './source/profile.ts';
import type { HistoryMsg } from './history-worker.ts';

const MIN = 60_000_000, DAY = 86_400_000_000, OWN = 'https://world.example', NEAR = 'https://near.example', bytes = (s: string) => new TextEncoder().encode(s);
const page = globalThis as unknown as Record<string, unknown>;
const hash = (b: Uint8Array) => new Uint8Array(createHash('sha256').update(b).digest());
page.readTimeline = (_h: Uint8Array, b: Uint8Array, s: Uint8Array, from: bigint, to: bigint) => { if (Buffer.compare(hash(b), s)) throw new Error('not the minute the index names'); return encode(new Map<number, unknown>([[1, Number(from)], [2, []], [3, []], [4, Number(from)], [5, Number(to - from)], [7, [0, 0, 0]]])); };
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: 'data:text/javascript,export default async()=>{};export const historyTimeline=(...a)=>globalThis.readTimeline(...a);', shortCircuit: true } : next(s, c)) });

// minutes, each used by one test; the last has no hash in its name (an older one, which its host may write anew). Each is more than one part long
const files = new Map<string, Uint8Array>([['/past/header', bytes('header')]]);
const LAST = 31, minutes = Array.from({ length: LAST + 1 }, (_, n) => {
  const whole = encode(new Map<number, unknown>([[3, n * MIN], [4, MIN], [5, new Map()], [6, new Map([[8, []]])], [99, new Uint8Array(randomBytes(600 * 1024))]]));
  const key = `bundles/00000000/${n * MIN}${n === LAST ? '' : `-${Buffer.from(hash(whole)).toString('hex')}`}`;
  files.set(`/past/${key}`, new Uint8Array(deflateRawSync(whole)));
  return { start: n * MIN, key, sha: hash(whole) };
});
files.set('/past/bundles/00000000/index', encode(new Map<number, unknown>([[3, minutes.map((m) => [m.start, bytes(m.key), m.sha])]])));

let asked: string[] = [], stopped = 0, how: Record<string, 'fails' | 'hangs' | 'refuses' | 'other' | 'short' | undefined> = {}, held: (() => void)[] = [];
page.fetch = async (u: URL, o?: { headers?: { Range?: string }; signal?: AbortSignal }) => {
  const name = u.pathname.split('/').at(-1)!, range = o?.headers?.Range?.slice(6);
  asked.push([u.origin === NEAR ? 'near' : 'own', /^\d/.test(name) ? range : name].filter(Boolean).join(' '));
  const does = how[u.origin], f = does === 'other' ? files.get(`/past/${minutes[0].key}`) : does === 'short' ? files.get(u.pathname)?.slice(0, 400 * 1024) : files.get(u.pathname);
  if (does === 'fails') throw new TypeError('no line');
  if (does === 'refuses') return new Response('blocked', { status: 403 });
  if (does === 'hangs') await new Promise<void>((ok, no) => { held.push(ok); o?.signal?.addEventListener('abort', () => { stopped++; no(o.signal!.reason); }); });
  const r = /bytes=(\d+)-(\d*)/.exec(o?.headers?.Range ?? '');
  if (!f || !r) return new Response(f as BodyInit | undefined, { status: f ? 200 : 404 });
  if (Number(r[1]) >= f.length) return new Response(null, { status: 416 });
  const part = f.slice(Number(r[1]), r[2] ? Number(r[2]) + 1 : undefined);
  return new Response(part, { status: 206, ...(u.origin === NEAR ? {} : { headers: { 'content-range': `bytes ${r[1]}-${Number(r[1]) + part.length - 1}/${f.length}` } }) });
};

let said: (m: HistoryMsg) => void = () => {};
const worker = { onmessage: null as unknown as (e: { data: unknown }) => void, postMessage: (m: HistoryMsg) => said(m) };
page.self = worker;
mock.timers.enable({ apis: ['setTimeout', 'Date'] });
await import('./history-worker.ts');
let seq = 0;
const settle = async () => { for (let i = 0; i < 60; i++) await new Promise((ok) => setImmediate(ok)); };
const step = (n: number, more: { now?: number; until?: number } = {}) => new Promise<number | string>((ok) => { said = (m) => ok(m.t === 'seeked' ? m.s.start / MIN : m.message); worker.onmessage({ data: { base: `${OWN}/past/`, seq: ++seq, at: n * MIN + 1, now: 2 * DAY, ...more } }); });
const ahead = (n: number, ahead: true | 'newest' = true) => worker.onmessage({ data: { base: `${OWN}/past/`, seq: 0, at: n * MIN + 1, now: 2 * DAY, ahead } });
const fresh = () => { asked = []; stopped = 0; how = {}; held = []; worker.onmessage({ data: { near: NEAR } }); };

test('without a near host all is read from the world\'s own, as before', async () => {
  assert.equal(await step(0), 0);
  assert.deepEqual(asked.sort(), ['own', 'own header', 'own index']);
});

test('every minute is read from the near host alone, also one without a hash in its name; the index never is', async () => {
  fresh();
  assert.equal(await step(1), 1);
  assert.equal(await step(LAST), LAST);
  assert.deepEqual(asked.filter((x) => x !== 'own index'), ['near', 'near']);
});

test('a near host that gives other bytes, or cuts them short: the world\'s own are shown, and the near one is not asked again', async () => {
  for (const [n, does] of [[2, 'other'], [4, 'short']] as const) {
    fresh(); how[NEAR] = does;
    assert.equal(await step(n), n, does);
    assert.equal(await step(n + 1), n + 1);
    assert.deepEqual(asked, ['near', 'own', 'own'], does);
  }
});

test('damaged bytes from the world\'s own host are asked for once more, then the step says so and nothing of them is kept', async () => {
  fresh(); how[NEAR] = how[OWN] = 'short';
  assert.equal(typeof await step(6), 'string');
  assert.deepEqual(asked, ['near', 'own']);
  how = {}; asked = [];
  assert.equal(await step(6), 6);
  assert.deepEqual(asked, ['own index', 'own'], 'the index too: it may name another copy by now');
});

test('a near host that fails or refuses: the world\'s own answers, and the near one is not asked again', async () => {
  for (const [n, does] of [[10, 'fails'], [12, 'refuses']] as const) {
    fresh(); how[NEAR] = does;
    assert.equal(await step(n), n);
    assert.equal(await step(n + 1), n + 1);
    assert.deepEqual(asked, ['near', 'own', 'own'], does);
  }
});

test('a near host that has not begun to answer in two seconds: both are asked, the first whole answer counts', async () => {
  fresh(); how[NEAR] = 'hangs';
  const got = step(14);
  await settle(); mock.timers.tick(1_999); await settle();
  assert.deepEqual(asked, ['near'], 'not before');
  mock.timers.tick(1);
  assert.equal(await got, 14);
  assert.deepEqual(asked, ['near', 'own']);
  // the near one after all, while the world's own hangs or fails
  for (const [n, does] of [[15, 'hangs'], [16, 'fails']] as const) {
    fresh(); how[NEAR] = 'hangs'; how[OWN] = does;
    const got = step(n);
    await settle(); mock.timers.tick(2_000); await settle();
    assert.deepEqual(asked, ['near', 'own']);
    held[0]();
    assert.equal(await got, n, does);
  }
});

test('a window that goes on into the next minute has both on their way at once', async () => {
  fresh(); how[NEAR] = 'hangs';
  const got = step(17, { until: 18 * MIN + 1 });
  await settle();
  assert.deepEqual(asked, ['near', 'near']);
  held.forEach((ok) => ok());
  assert.equal(await got, 17);
  assert.equal(await step(18), 18);
  assert.equal(asked.length, 2, 'the second is here');
});

test('a jump stops a read ahead of another minute, and lets its own go on', async () => {
  fresh(); how[NEAR] = 'hangs';
  ahead(19); await settle();
  const got = step(20); await settle();
  assert.deepEqual([asked.length, stopped], [2, 1]);
  held.forEach((ok) => ok()); assert.equal(await got, 20);
  fresh(); how[NEAR] = 'hangs';
  ahead(21); await settle();
  const own = step(21); await settle();
  assert.deepEqual([asked.length, stopped], [1, 0]);
  how = {}; held.forEach((ok) => ok()); assert.equal(await own, 21);
});

test('the newest wish takes the place of those before it, and a jump to it finds it on its way', async () => {
  fresh(); how[NEAR] = 'hangs';
  ahead(22); ahead(23); ahead(24, 'newest'); await settle(); ahead(25, 'newest'); await settle();
  assert.deepEqual([asked, stopped], [['near', 'near'], 1], 'whole, and the first of the two stopped');
  const got = step(25); await settle();
  held.forEach((ok) => ok());
  assert.equal(await got, 25);
  assert.equal(asked.length, 2);
});

test('a jump given up is not read to its end, unless the next one wants the same minute', async () => {
  fresh(); how[NEAR] = 'hangs';
  void step(26); await settle();
  worker.onmessage({ data: { drop: seq } });
  const same = step(26); mock.timers.tick(50); await settle();
  assert.deepEqual([asked.length, stopped], [1, 0]);
  worker.onmessage({ data: { drop: seq } }); mock.timers.tick(50); await settle();
  assert.equal(stopped, 1);
  void same; how = {};
  assert.equal(await step(26), 26);
});

test('a browser that has no AbortSignal.any (Safari before 17.4) reads the past too, and stops what is not needed', async () => {
  const any = AbortSignal.any; (AbortSignal as { any?: unknown }).any = undefined;
  try {
    fresh(); how[NEAR] = 'hangs';
    ahead(28); await settle();
    const got = step(29); await settle();
    assert.deepEqual([asked.length, stopped], [2, 1], 'the read ahead of another minute');
    mock.timers.tick(2_000); assert.equal(await got, 29); await settle();
    assert.deepEqual([asked.at(-1), asked.length, stopped], ['own', 3, 2], 'and the near one once the world\'s own has it');
    fresh(); assert.equal(await step(30), 30); assert.deepEqual(asked, ['near']);
  } finally { AbortSignal.any = any; }
});

test('today\'s index is not asked for again by a jump to before its last minute', async () => {
  fresh();
  await step(28, { now: 40 * MIN }); mock.timers.tick(60_000); asked = [];
  await step(27, { now: 40 * MIN }); assert.ok(!asked.includes('own index'), asked.join());
  await step(LAST, { now: 40 * MIN }); assert.ok(asked.includes('own index'), 'the last one may still grow');
});

test('read ahead in parts, whose size the near host does not say: the whole minute, asked for once', async () => {
  fresh();
  worker.onmessage({ data: { base: `${OWN}/past/`, seq: 0, at: 7 * MIN + 1, now: 2 * DAY, ahead: true } });
  await settle();
  const parts = asked.length;
  assert.ok(parts >= 2 && asked.every((x) => x.startsWith('near ')), asked.join());
  assert.equal(await step(7), 7);
  assert.equal(asked.length, parts, 'the seek asks for nothing more');
});
