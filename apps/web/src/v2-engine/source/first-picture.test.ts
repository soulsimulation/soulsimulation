// A page opens from its generation's baseline and then plays the parts written since. Where little happens a generation
// lasts for hours, so its baseline shows things and kinds the world no longer has, and a page that drew it first asked for
// models that were gone (404). The page's worker (worker.ts) runs here on a stand-in replica against a stream served from
// memory: its first picture is the world as it is, and a part that does not come holds it up for two seconds, no longer.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { encode } from 'cborg';
import { PERIOD_US } from './clock.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-first-picture-'));
after(() => rmSync(work, { recursive: true, force: true }));
// The stand-in: a part's file is `{1: number, 3: its end}`, as the real one's outside is; the copy after n parts is __copy(n).
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
import { decode } from ${JSON.stringify(import.meta.resolve('cborg'))};
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline() { return new StreamPlayer(); }
  constructor() { this.n = 0; }
  next() { return BigInt(this.n); }
  play(b) {
    const m = decode(b, { useMaps: true }), k = m.get(1), to = m.get(3);
    if (k !== this.n) throw new Error('stream-gap');
    this.n++;
    return JSON.stringify({ number: k, from: to - ${PERIOD_US}, to, version: k + 1, hash: true });
  }
  playDeferred(b) { for (const e = performance.now() + (globalThis.__slow ?? 0); performance.now() < e;); return this.play(b); }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return globalThis.__copy(this.n); }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

const HOUR = 3600e6, node = (k: number, kind: string) => new Map<number, unknown>([[1, [new Uint8Array(16).fill(k), 1]], [2, kind]]);
/** Part `takes` takes the old thing away: the copy after it has the world alone. */
let takes = 1;
(globalThis as { __copy?: (n: number) => Uint8Array }).__copy = (n) => encode(n <= takes ? [node(7, 'world'), node(8, 'old')] : [node(7, 'world')]);
type Told = { at: number; t: string; kinds?: string[]; number?: number; message?: string };
let pages = 0;

/** Opens a page on a stream whose parts end at `ends` (world time) in a world that stands until `now`; `answer` may hold a
 *  part's read up or refuse it (`n`: its number, `k`: how many reads of it came before). Polls until `done`, or 12 s. */
async function open(ends: number[], now: number, done: (told: Told[]) => boolean, answer: (n: number, k: number) => Promise<void> | Response | undefined = () => undefined) {
  const baseline = encode(new Map([[3, new Map([[1, 0]])], [99, new Map([[1, ++pages]])]])), generation = createHash('sha256').update(baseline).digest('hex');
  const newestTo = ends.at(-1)!, dir = `/a/b/c/d/g/${generation}/`;
  const pointer = JSON.stringify({ newest: ends.length - 1, newestTo, period: PERIOD_US, anchorWorld: newestTo, anchorWallMs: Date.now(), quietUntil: now, header: 'h', baseline: generation, generation });
  const told: Told[] = [], polls: (() => Promise<void>)[] = [], reads = new Map<number, number>(), t0 = performance.now();
  const g = globalThis as { fetch: unknown; setInterval: unknown; self?: unknown }, before = { fetch: g.fetch, setInterval: g.setInterval, self: g.self };
  try {
    g.fetch = async (input: string | URL) => {
      const path = new URL(String(input)).pathname, file = path.startsWith(dir) ? path.slice(dir.length) : '';
      if (path === '/a/b/c/d/pointer') return new Response(pointer);
      if (path === '/a/headers/h') return new Response('header');
      if (file === 'baseline') return new Response(baseline as BodyInit);
      if (file.endsWith('.text')) return new Response(encode(file === 'baseline.text' ? new Map() : []) as BodyInit);
      if (!/^\d+$/.test(file) || Number(file) >= ends.length) return new Response(null, { status: 404 });
      const n = Number(file), k = reads.get(n) ?? 0; reads.set(n, k + 1);
      const said = await answer(n, k);
      return said ?? new Response(encode(new Map([[1, n], [3, ends[n]]])) as BodyInit);
    };
    g.setInterval = (fn: () => Promise<void>) => (polls.push(fn), 1);
    g.self = { onmessage: null, postMessage: (m: { t: string; s?: { nodes: { kind: string }[] }; p?: { number?: number }; message?: string }) =>
      told.push({ at: performance.now() - t0, t: m.t, ...(m.t === 'snapshot' ? { kinds: m.s!.nodes.map((n) => n.kind) } : m.t === 'part' ? { number: m.p!.number } : m.t === 'error' ? { message: m.message } : {}) }) };
    await import(new URL(`./worker.ts?first-picture-${pages}`, import.meta.url).href);
    (g.self as { onmessage: (e: unknown) => void }).onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/' } });
    for (const until = Date.now() + 12000; !done(told) && Date.now() < until;) { await new Promise((r) => setTimeout(r, 10)); void polls[0]?.(); }
  } finally { Object.assign(g, before); }
  return { told, pictures: told.filter((m) => m.t === 'snapshot'), parts: told.filter((m) => m.t === 'part').map((m) => m.number), errors: told.filter((m) => m.t === 'error') };
}
const played = (n: number) => (told: Told[]) => told.some((m) => m.t === 'part' && m.number === n);

test('a world where little happens: the first picture has nothing the world took away since its baseline', async () => {
  const r = await open([1 * HOUR, 2 * HOUR, 3 * HOUR], 8 * HOUR, played(2));
  assert.deepEqual(r.errors, []);
  assert.deepEqual(r.pictures.map((m) => m.kinds), [['world']], 'one picture, without the old thing');
  assert.deepEqual(r.parts, [2], 'the newest part is played as a part: from it the page has its time');
});

test('the last thing that happened, hours ago, took a thing away: the first picture has it no more', async () => {
  takes = 2;
  try {
    const r = await open([1 * HOUR, 2 * HOUR, 3 * HOUR], 8 * HOUR, played(2));
    assert.deepEqual(r.errors, []);
    assert.deepEqual(r.told.filter((m) => m.t === 'snapshot' || m.t === 'part').map((m) => m.kinds ?? m.number), [['world'], 2], 'the picture first, then the part it is from');
    const late = await open([1 * HOUR, 2 * HOUR, 3 * HOUR], 8 * HOUR, played(2), (n) => (n === 2 ? new Promise((go) => setTimeout(go, 3000)) : undefined));
    assert.deepEqual(late.pictures.map((m) => m.kinds), [['world', 'old']], 'that part does not come: the picture as far as the others came');
    assert.ok(late.pictures[0]!.at >= 1900 && late.pictures[0]!.at < 2900, `after two seconds (${Math.round(late.pictures[0]!.at)} ms)`);
    assert.deepEqual(late.parts, [2], 'which says what it changed once it is there');
    const now = 3 * HOUR, recent = await open([1 * HOUR, 2 * HOUR, now], now, played(2));
    assert.deepEqual(recent.pictures.map((m) => m.kinds), [['world', 'old']], 'taken away just now: the page sees it go');
  } finally { takes = 1; }
});

test('something happens again after hours: the old parts are in the first picture, the last seconds are played', async () => {
  const now = 5 * HOUR, r = await open([1 * HOUR, 2 * HOUR, now - 3 * PERIOD_US, now - 2 * PERIOD_US, now - PERIOD_US, now], now, played(5));
  assert.deepEqual(r.errors, []);
  assert.deepEqual(r.pictures.map((m) => m.kinds), [['world']]);
  assert.deepEqual(r.parts, [2, 3, 4, 5]);
});

test('a world that is busy: its baseline is seconds old and shown at once, and every part since is played', async () => {
  const r = await open([1, 2, 3, 4].map((n) => HOUR + n * PERIOD_US), HOUR + 4 * PERIOD_US, played(3));
  assert.deepEqual(r.errors, []);
  assert.deepEqual(r.pictures.map((m) => m.kinds), [['world', 'old']]);
  assert.deepEqual(r.parts, [0, 1, 2, 3]);
});

test('a part that does not come holds the first picture up for two seconds, no longer; what comes later is shown', async () => {
  const r = await open([1 * HOUR, 2 * HOUR, 3 * HOUR], 8 * HOUR, played(2), (n) => (n === 0 ? new Promise((go) => setTimeout(go, 3000)) : undefined));
  assert.deepEqual(r.pictures.map((m) => m.kinds), [['world', 'old'], ['world']]);
  assert.ok(r.pictures[0]!.at >= 1900 && r.pictures[0]!.at < 2900, `the baseline is shown after two seconds (${Math.round(r.pictures[0]!.at)} ms)`);
  assert.deepEqual(r.parts, [2]);
});

test('a slow device: while it plays the parts that come the first picture waits, but no longer than six seconds', async () => {
  const g = globalThis as { __slow?: number };
  g.__slow = 58;
  try {
    const r = await open(Array.from({ length: 120 }, (_, i) => (i + 1) * HOUR / 60), 8 * HOUR, played(119));
    assert.deepEqual(r.errors, []);
    assert.ok(r.pictures[0]!.at < 6900, `${Math.round(r.pictures[0]!.at)} ms`);
    assert.deepEqual(r.pictures[0]!.kinds, ['world'], 'the world as far as its parts are played');
    assert.deepEqual(r.parts.at(-1), 119);
  } finally { g.__slow = 0; }
});

test('a part that is refused on the way: what was played is shown, and no change is left out', async () => {
  const r = await open([1, 2, 3, 4, 5].map((n) => n * HOUR), 8 * HOUR, played(4), (n, k) => (n === 2 && k < 2 ? new Response(null, { status: 503 }) : undefined));
  assert.deepEqual(r.pictures[0]!.kinds, ['world'], 'the first picture is as far as the parts came');
  assert.deepEqual(r.parts, [2, 3, 4], 'the rest one by one');
});
