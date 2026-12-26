// The past's hash-named minutes are read near the viewer first and from the world's own host when that one fails or is late
// (history-worker.ts `nearest`). Run on the worker itself, with a stand-in for the engine library.
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { randomBytes } from 'node:crypto';
import { deflateRawSync } from 'node:zlib';
import { encode } from './source/profile.ts';
import type { HistoryMsg } from './history-worker.ts';

const MIN = 60_000_000, DAY = 86_400_000_000, OWN = 'https://world.example', NEAR = 'https://near.example', bytes = (s: string) => new TextEncoder().encode(s);
const page = globalThis as unknown as Record<string, unknown>;
page.readTimeline = (_h: Uint8Array, _b: Uint8Array, _s: Uint8Array, from: bigint, to: bigint) => encode(new Map<number, unknown>([[1, Number(from)], [2, []], [3, []], [4, Number(from)], [5, Number(to - from)], [7, [0, 0, 0]]]));
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: 'data:text/javascript,export default async()=>{};export const historyTimeline=(...a)=>globalThis.readTimeline(...a);', shortCircuit: true } : next(s, c)) });

// ten minutes; the last has no hash in its name (an older one, which its host may write anew). Each is more than one part long
const files = new Map<string, Uint8Array>([['/past/header', bytes('header')]]);
const minutes = Array.from({ length: 10 }, (_, n) => ({ start: n * MIN, key: `bundles/00000000/${n * MIN}${n === 9 ? '' : `-${String(n).repeat(64)}`}`, sha: new Uint8Array(32).fill(n) }));
for (const m of minutes) files.set(`/past/${m.key}`, new Uint8Array(deflateRawSync(encode(new Map<number, unknown>([[3, m.start], [4, MIN], [5, new Map()], [6, new Map([[8, []]])], [99, new Uint8Array(randomBytes(600 * 1024))]])))));
files.set('/past/bundles/00000000/index', encode(new Map<number, unknown>([[3, minutes.map((m) => [m.start, bytes(m.key), m.sha])]])));

let asked: string[] = [], how: Record<string, 'fails' | 'hangs' | 'refuses' | undefined> = {}, held: (() => void)[] = [];
page.fetch = async (u: URL, o?: { headers?: { Range?: string } }) => {
  const name = u.pathname.split('/').at(-1)!, range = o?.headers?.Range?.slice(6);
  asked.push([u.origin === NEAR ? 'near' : 'own', /^\d/.test(name) ? range : name].filter(Boolean).join(' '));
  const f = files.get(u.pathname), does = how[u.origin];
  if (does === 'fails') throw new TypeError('no line');
  if (does === 'refuses') return new Response('blocked', { status: 403 });
  if (does === 'hangs') await new Promise<void>((ok) => held.push(ok));
  const r = /bytes=(\d+)-(\d*)/.exec(o?.headers?.Range ?? '');
  if (!f || !r) return new Response(f as BodyInit | undefined, { status: f ? 200 : 404 });
  if (Number(r[1]) >= f.length) return new Response(null, { status: 416 });
  const part = f.slice(Number(r[1]), r[2] ? Number(r[2]) + 1 : undefined);
  return new Response(part, { status: 206, ...(u.origin === NEAR ? {} : { headers: { 'content-range': `bytes ${r[1]}-${Number(r[1]) + part.length - 1}/${f.length}` } }) });
};

let said: (m: HistoryMsg) => void = () => {};
const worker = { onmessage: null as unknown as (e: { data: unknown }) => void, postMessage: (m: HistoryMsg) => said(m) };
page.self = worker;
mock.timers.enable({ apis: ['setTimeout'] });
await import('./history-worker.ts');
let seq = 0;
const settle = async () => { for (let i = 0; i < 60; i++) await new Promise((ok) => setImmediate(ok)); };
const step = (n: number) => new Promise<number | string>((ok) => { said = (m) => ok(m.t === 'seeked' ? m.s.start / MIN : m.message); worker.onmessage({ data: { base: `${OWN}/past/`, seq: ++seq, at: n * MIN + 1, now: 2 * DAY } }); });
const fresh = () => { asked = []; how = {}; held = []; worker.onmessage({ data: { near: NEAR } }); };

test('without a near host all is read from the world\'s own, as before', async () => {
  assert.equal(await step(0), 0);
  assert.deepEqual(asked.sort(), ['own', 'own header', 'own index']);
});

test('a minute named by its hash is read from the near host alone; the index and an older minute never are', async () => {
  fresh();
  assert.equal(await step(1), 1);
  assert.equal(await step(9), 9);
  assert.deepEqual(asked.filter((x) => x !== 'own index'), ['near', 'own']);
});

test('a near host that fails or refuses: the world\'s own answers, and the near one is not asked again', async () => {
  for (const [n, does] of [[2, 'fails'], [4, 'refuses']] as const) {
    fresh(); how[NEAR] = does;
    assert.equal(await step(n), n);
    assert.equal(await step(n + 1), n + 1);
    assert.deepEqual(asked, ['near', 'own', 'own'], does);
  }
});

test('a near host that has not begun to answer in two seconds: both are asked, the first whole answer counts', async () => {
  fresh(); how[NEAR] = 'hangs';
  const got = step(6);
  await settle(); mock.timers.tick(1_999); await settle();
  assert.deepEqual(asked, ['near'], 'not before');
  mock.timers.tick(1);
  assert.equal(await got, 6);
  assert.deepEqual(asked, ['near', 'own']);
  // the near one after all, while the world's own hangs or fails
  for (const [n, does] of [[7, 'hangs'], [8, 'fails']] as const) {
    fresh(); how[NEAR] = 'hangs'; how[OWN] = does;
    const got = step(n);
    await settle(); mock.timers.tick(2_000); await settle();
    assert.deepEqual(asked, ['near', 'own']);
    held[0]();
    assert.equal(await got, n, does);
  }
});

test('read ahead in parts, whose size the near host does not say: the whole minute, asked for once', async () => {
  fresh();
  worker.onmessage({ data: { base: `${OWN}/past/`, seq: 0, at: 3 * MIN + 1, now: 2 * DAY, ahead: true } });
  await settle();
  const parts = asked.length;
  assert.ok(parts >= 2 && asked.every((x) => x.startsWith('near ')), asked.join());
  assert.equal(await step(3), 3);
  assert.equal(asked.length, parts, 'the seek asks for nothing more');
});
