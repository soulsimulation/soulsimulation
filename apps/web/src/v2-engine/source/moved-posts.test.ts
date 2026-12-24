// #10179: a world in which the world itself moves nothing pays nothing for it: the reader's worker posts the same bytes as with
// a replica that cannot tell where such a thing is, never asks for one, and no post has a field for them. One such thing: its
// posts have its rows, and nothing else in them changes.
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
import { ROW } from './moving.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-moved-posts-'));
after(() => rmSync(work, { recursive: true, force: true }));
const fake = (roamAt: string) => `
const text = (b) => new TextDecoder().decode(b);
export default async function init() {}
export const readPointer = (b) => text(b);
export const courseAt = undefined;
${roamAt}
export class StreamPlayer {
  static fromBaseline() { return new StreamPlayer(); }
  constructor() { this.n = 0; }
  next() { return BigInt(this.n); }
  play(b) { const k = Number(text(b)); this.n = k + 1; return JSON.stringify({ number: k, from: k * ${PERIOD_US}, to: (k + 1) * ${PERIOD_US}, version: k + 1, hash: true }); }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return globalThis.__snapshot; }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`;
writeFileSync(join(work, 'without.mjs'), fake('export const roamAt = undefined;'));
writeFileSync(join(work, 'with.mjs'), fake(`export const roamAt = (w, c, from, step, count) => { globalThis.__asked++; return new BigInt64Array(count * ${ROW}); };`));
let replica = '';
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: `${pathToFileURL(join(work, `${replica}.mjs`)).href}?${replica}`, shortCircuit: true } : next(s, c)) });

type Posted = { t: string; p?: Record<string, unknown> };
const before = { fetch: globalThis.fetch, setInterval: globalThis.setInterval, self: (globalThis as { self?: unknown }).self, now: Date.now };
after(() => { globalThis.fetch = before.fetch; globalThis.setInterval = before.setInterval; Date.now = before.now; (globalThis as { self?: unknown }).self = before.self; });

/** Everything the worker posts of a stream of three parts and then a quiet pointer, read with replica `which`. */
async function posts(which: 'with' | 'without', things: Map<number, unknown>[]): Promise<Posted[]> {
  const world = [new Uint8Array(16).fill(7), 1], g = globalThis as { __snapshot?: Uint8Array; __asked?: number };
  g.__snapshot = encode([new Map<number, unknown>([[1, world], [2, 'world']]), ...things.map((f, i) => new Map<number, unknown>([[1, [new Uint8Array(16).fill(9), i + 1]], [2, 'yard:small'], [3, world], [6, f]]))]);
  g.__asked = 0; replica = which;
  Date.now = () => 5_000_000;
  const baseline = encode(new Map([[3, new Map([[1, 0]])]])), generation = createHash('sha256').update(baseline).digest('hex'), base = `/a/b/c/d/g/${generation}/`;
  const posted: Posted[] = [], polls: (() => Promise<void>)[] = [];
  let quiet = 0;
  const pointer = () => JSON.stringify({ newest: 2, newestTo: 3 * PERIOD_US, period: PERIOD_US, anchorWorld: 3 * PERIOD_US, anchorWallMs: 5_000_000, header: 'h', baseline: generation, generation, quietUntil: quiet || null });
  globalThis.fetch = (async (input: string | URL) => {
    const path = new URL(String(input)).pathname, n = path.startsWith(base) ? path.slice(base.length) : '';
    if (path === '/a/b/c/d/pointer') return new Response(pointer());
    if (path === '/a/headers/h') return new Response('header');
    if (n === 'baseline') return new Response(baseline as BodyInit);
    if (n === 'baseline.text' || (/^\d+\.text$/.test(n) && Number.parseInt(n, 10) <= 2)) return new Response(encode([]) as BodyInit);
    return /^\d+$/.test(n) && Number(n) <= 2 ? new Response(n) : new Response(null, { status: 404 });
  }) as typeof fetch;
  (globalThis as { setInterval: unknown }).setInterval = (fn: () => Promise<void>) => (polls.push(fn), 1);
  (globalThis as { self?: unknown }).self = { onmessage: null, postMessage: (m: Posted) => posted.push(structuredClone(m)) };
  await import(new URL(`./worker.ts?${which}-${things.length}-${things[0]?.size}`, import.meta.url).href);
  (globalThis as unknown as { self: { onmessage: (e: unknown) => void } }).self.onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/' } });
  const until = performance.now() + 20_000;
  while (posted.filter((m) => m.t === 'part').length < 3 && !posted.some((m) => m.t === 'error') && performance.now() < until) await new Promise((r) => setTimeout(r, 5));
  quiet = 3 * PERIOD_US + 2_000_000;
  for (const poll of polls) await poll();
  assert.deepEqual(posted.filter((m) => m.t === 'error'), []);
  assert.equal(posted.filter((m) => m.t === 'part').length, 3);
  assert.ok(posted.some((m) => m.t === 'pointer' && m.p!.quietUntil === quiet));
  return posted;
}
/** A post as bytes, but for how long this machine took over it. */
const bytes = (m: Posted[]) => JSON.stringify(m.map((x) => (x.p && 'asks' in x.p ? { ...x, p: { ...x.p, asks: undefined } } : x)), (_, v) => (ArrayBuffer.isView(v) ? [...(v as Uint8Array)] : typeof v === 'bigint' ? `${v}n` : v));

test('a world with none of them is posted as before, byte for byte', async () => {
  const things = [new Map<number, unknown>([[30, 1]])];
  const old = await posts('without', things), now = await posts('with', things);
  assert.equal(bytes(now), bytes(old));
  assert.equal((globalThis as { __asked?: number }).__asked, 0, 'nothing is asked of the replica');
  assert.ok(!bytes(now).includes('"moved"') && !bytes(now).includes('"roam"'));
});

test('one that has its walk is posted with its rows, in each part and in a still world\'s pointer', async () => {
  const things = [new Map<number, unknown>([[30, 1], [112, new Map([[2, 250_000]])]])];
  const now = await posts('with', things), old = await posts('without', things);
  const rows = now.filter((m) => m.p?.moved).map((m) => m.t);
  assert.ok(rows.includes('part') && rows.includes('pointer'), rows.join());
  for (const m of now) if (m.p) delete m.p.moved;
  assert.equal(bytes(now), bytes(old));
});
