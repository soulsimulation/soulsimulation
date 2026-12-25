// #10179: a world in which the world itself moves nothing pays nothing for it: the reader's worker posts the same bytes as with
// a replica that cannot tell where such a thing is, never asks for one, and no post has a field for them. One such thing: its
// posts say it is one and have its rows, and nothing else in them changes. With an older world's replica, which cannot tell where
// it is, and with one that refuses its walk, they say neither: the page draws it where it was placed, like any other thing; but one whose kind has
// a look of its own is said to stand there, and its look draws it (#10510).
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
import { setKindEntries } from '../kind-entries.ts';
import { V2Bridge } from '../bridge.ts';
import { KIND_MODELS } from './kind-models.ts';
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
writeFileSync(join(work, 'silent.mjs'), fake(`export const roamAt = (w, c, from, step, count) => w.length > 4 ? new BigInt64Array(0) : new BigInt64Array(count * ${ROW}).map((_, i) => i % ${ROW} === 0 ? 7_000_000n : i % ${ROW} === 4 ? 1_000_000n : 0n);`));
writeFileSync(join(work, 'refuses.mjs'), fake(`export const roamAt = (w, c, from, step, count) => { if (w.length > 4) throw Error('roam-malformed'); return new BigInt64Array(count * ${ROW}); };`));
let replica = '';
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: `${pathToFileURL(join(work, `${replica}.mjs`)).href}?${replica}`, shortCircuit: true } : next(s, c)) });

type Posted = { t: string; p?: Record<string, unknown> };
const before = { fetch: globalThis.fetch, setInterval: globalThis.setInterval, self: (globalThis as { self?: unknown }).self, now: Date.now };
after(() => { globalThis.fetch = before.fetch; globalThis.setInterval = before.setInterval; Date.now = before.now; (globalThis as { self?: unknown }).self = before.self; });

/** Everything the worker posts of a stream of three parts and then a quiet pointer, read with replica `which`. */
async function posts(which: 'with' | 'without' | 'refuses' | 'silent', things: Map<number, unknown>[], kinds: string[] = [], run = 0): Promise<Posted[]> {
  const world = [new Uint8Array(16).fill(7), 1], g = globalThis as { __snapshot?: Uint8Array; __asked?: number };
  g.__snapshot = encode([new Map<number, unknown>([[1, world], [2, 'world']]), ...things.map((f, i) => new Map<number, unknown>([[1, [new Uint8Array(16).fill(9), i + 1]], [2, kinds[i] ?? 'yard:small'], [3, world], [6, f], ...(kinds[i] ? [[7, new Map<number, unknown>([[2, [3_000_000 + i, 0, 1_000_000]], [3, [2 ** 30, 0, 0, 0]]])] as [number, unknown]] : [])]))]);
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
  await import(new URL(`./worker.ts?${which}-${things.length}-${things[0]?.size}-${run}`, import.meta.url).href);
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
  const nodes = (m: Posted) => ((m as { s?: { nodes: { roam?: unknown }[] } }).s ?? (m.p as { nodes?: { roam?: unknown }[] } | undefined))?.nodes ?? [];
  assert.ok(now.some((m) => nodes(m).some((n) => n.roam)), 'the page draws it where it goes, and not at its place');
  assert.ok(!bytes(old).includes('"moved"') && !bytes(old).includes('"roam"'), 'an older replica: it stands where it was placed');
  for (const m of now) { if (m.p) delete m.p.moved; for (const n of nodes(m)) delete n.roam; }
  assert.equal(bytes(now), bytes(old));
});

test('a walk the replica refuses leaves its thing where it was placed, and the others go on', async () => {
  // the walk of the first is longer than this replica reads
  const things = [new Map<number, unknown>([[30, 1], [112, new Map([[2, 250_000]])]]), new Map<number, unknown>([[30, 1], [112, new Map([[2, 1]])]])];
  const now = await posts('refuses', things), last = (id: string) => id.split('.').at(-1), mine = (id: string) => id.startsWith('09');
  const nodes = now.flatMap((m) => (m as { s?: { nodes: { id: string; roam?: unknown }[] } }).s?.nodes ?? []).filter((n) => mine(n.id));
  assert.deepEqual(Object.fromEntries(nodes.map((n) => [last(n.id), !!n.roam])), { 1: false, 2: true });
  assert.deepEqual([...new Set(now.flatMap((m) => Object.keys(m.p?.moved ?? {})).map(last))], ['2']);
});

test('one with a look of its own stands on the page where it was placed, whatever the replica lacks, and the others walk (#10510)', async () => {
  KIND_MODELS['yard:bug'] = 'look:bug';
  setKindEntries(new Map([['yard:bug', new TextEncoder().encode(JSON.stringify({ geometry: { bounds_mm: [370, 430, 370] }, looks: { model: 'look:bug' } }))]]));
  const walks = (long: boolean) => new Map<number, unknown>([[30, 1], [112, new Map([[2, long ? 250_000 : 1]])]]);
  try {
    for (const [run, which] of (['without', 'refuses', 'silent'] as const).entries()) {
      // the first one's walk is one this replica cannot read; the third has no look
      const now = await posts(which, [walks(true), walks(false), walks(true)], ['yard:bug@1220ab', 'yard:bug@1220ab', 'yard:small'], run + 1);
      const b = new V2Bridge({ rulesVersion: 'test/1' }); for (const m of now) b.receive(m as never);
      const t = 3 * PERIOD_US / 1000, there = Object.fromEntries(b.movers.at(t).map((x) => { const s = x.at(t); return [x.id.split('.').at(-1)!, [x.look, s.x, s.z, s.heading, s.speed, s.doing]]; }));
      const stands = (x: number) => ['look:bug', x, 1000, 0, 0, 'stands'];
      assert.deepEqual(there[1], stands(3000), which);
      if (which === 'without') assert.deepEqual(there[2], stands(3000.001)); else { assert.equal(there[2][0], 'look:bug'); assert.equal(there[2][5], 'walks'); assert.notEqual(there[2][1], 3000.001); }
      assert.deepEqual(Object.keys(there), ['1', '2'], 'the one without a look is a thing like any other');
    }
  } finally { delete KIND_MODELS['yard:bug']; setKindEntries(new Map()); }
});

test('one with a look of its own and no walk, or none yet, stands on the page where it was placed (#10178)', async () => {
  KIND_MODELS['yard:bug'] = 'look:bug';
  setKindEntries(new Map([['yard:bug', new TextEncoder().encode(JSON.stringify({ geometry: { bounds_mm: [370, 430, 370] }, looks: { model: 'look:bug' } }))]]));
  try {
    const now = await posts('with', [new Map<number, unknown>([[30, 1], [112, new Map()], [113, new Map([[8, 'souls:no-open-ground']])]]), new Map<number, unknown>([[30, 1]])], ['yard:bug@1220ab', 'yard:bug@1220ab'], 9);
    const b = new V2Bridge({ rulesVersion: 'test/1' }); for (const m of now) b.receive(m as never);
    const t = 3 * PERIOD_US / 1000, there = b.movers.at(t).map((x) => { const s = x.at(t); return [x.look, s.x, s.z, s.speed, s.doing, x.placed]; });
    assert.deepEqual(there, [['look:bug', 3000, 1000, 0, 'stands', true], ['look:bug', 3000.001, 1000, 0, 'stands', true]]);
  } finally { delete KIND_MODELS['yard:bug']; setKindEntries(new Map()); }
});
