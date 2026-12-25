// #10212: at page start the reader asks for the world's state as soon as the pointer names it, beside the replica (ahead.ts).
// The worker runs here on a stand-in replica that loads when the test lets it, against a stream served from memory: each
// file is asked for once, in the new order; and where the page reads the pointer otherwise than the replica, cannot read
// it, or a file asked for ahead does not come, the reader does as before: never another world, never a stop.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { askAhead, namedBy } from './ahead.ts';
import { PERIOD_US } from './clock.ts';
import { encode } from './profile.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-ahead-'));
after(() => rmSync(work, { recursive: true, force: true }));
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
export default async function init() { await globalThis.__replica; }
export const readPointer = (b) => globalThis.__readPointer(b);
export class StreamPlayer {
  static fromBaseline(h, b) { globalThis.__shown.push(b); return new StreamPlayer(); }
  next() { return 0n; }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return globalThis.__snapshot; }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });
const G = globalThis as unknown as { __snapshot: Uint8Array; __shown: Uint8Array[]; __replica: Promise<void>; __readPointer: (b: Uint8Array) => string; self?: unknown };
G.__snapshot = encode([new Map<number, unknown>([[1, [new Uint8Array(16).fill(7), 1]], [2, 'world']])]);

const sha = (b: Uint8Array) => createHash('sha256').update(b).digest('hex'), bytes = (h: string) => Uint8Array.from(Buffer.from(h, 'hex'));
const world = (n: number, format = 4) => encode(new Map<number, unknown>([[1, format], [3, new Map([[1, 0]])], [4, n], [5, new Uint8Array(64)]]));
const HEADER = `1220${'ab'.repeat(32)}`;
/** A pointer's bytes as the engine writes them: fields 2 (period), 3 (header), 5 and 6 (the anchor), 8 (the generation). */
const pointerOf = (generation: string) => encode(new Map<number, unknown>([[2, PERIOD_US], [3, bytes(HEADER)], [5, 0], [6, 1], [8, bytes(generation)]]));
const said = (generation: string) => JSON.stringify({ newest: null, newestTo: null, period: PERIOD_US, anchorWorld: 0, anchorWallMs: Date.now(), header: HEADER, baseline: generation, generation });

/** Starts a fresh worker. `pointer`: the bytes served; `replicaReads`: the generation the replica reads in them (each time); `answer`:
 *  what is served instead for a read. The replica comes once nothing more is asked for without it. */
async function start(name: string, o: { worlds: Uint8Array[]; pointer: Uint8Array; replicaReads: string | ((n: number) => string); ahead?: boolean; answer?: (path: string, n: number) => Response | null }) {
  const files = new Map<string, Uint8Array>([['/a/b/c/d/pointer', o.pointer], [`/a/headers/${HEADER}`, encode('header')]]);
  for (const w of o.worlds) { files.set(`/a/b/c/d/g/${sha(w)}/baseline`, w); files.set(`/a/b/c/d/g/${sha(w)}/baseline.text`, encode([])); }
  const asked: string[] = [], posted: { t: string; message?: string; format?: number }[] = [], polls: unknown[] = [];
  const before = { fetch: globalThis.fetch, setInterval: globalThis.setInterval, self: G.self };
  let come = () => {}; G.__replica = new Promise<void>((r) => { come = r; }); G.__shown = []; let reads = 0; const reading = o.replicaReads; G.__readPointer = () => said(typeof reading === 'string' ? reading : reading(reads++));
  let without: string[] = [];
  try {
    globalThis.fetch = (async (input: string | URL) => {
      const path = new URL(String(input)).pathname, n = asked.filter((p) => p === path).length; asked.push(path);
      await new Promise((r) => setTimeout(r, 1));
      const b = files.get(path); return o.answer?.(path, n) ?? (b ? new Response(b as BodyInit) : new Response(null, { status: 404 }));
    }) as typeof fetch;
    (globalThis as { setInterval: unknown }).setInterval = (fn: unknown) => (polls.push(fn), 1);
    G.self = { onmessage: null, postMessage: (m: { t: string }) => posted.push(m) };
    await import(new URL(`./worker.ts?ahead-${name}`, import.meta.url).href);
    (G.self as { onmessage: (e: unknown) => void }).onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/', ...(o.ahead === undefined ? {} : { ahead: o.ahead }) } });
    await new Promise((r) => setTimeout(r, 40)); without = [...asked]; come();
    const until = Date.now() + 10_000, done = () => polls.length > 0 && posted.some((m) => m.t === 'snapshot') || posted.some((m) => m.t === 'format');
    while (!done() && Date.now() < until) await new Promise((r) => setTimeout(r, 5));
  } finally { globalThis.fetch = before.fetch; globalThis.setInterval = before.setInterval; G.self = before.self; }
  const short = (p: string) => p.replace('/a/b/c/d/', '').replace('/a/headers/', 'header ').replace(/g\/(\w{4})\w+\//, 'g/$1/');
  return { without: without.map(short), asked: asked.map(short), errors: posted.filter((m) => m.t === 'error').map((m) => m.message ?? ''), formats: posted.filter((m) => m.t === 'format').length, shown: G.__shown.map(sha), world: posted.some((m) => m.t === 'snapshot'), polls: polls.length };
}
const once = (l: string[], what: string) => l.filter((p) => p.endsWith(what)).length;

const one = world(1), two = world(2), A = sha(one), B = sha(two);

test('the header, the world and its words are asked for while the replica still loads, each once in all', async () => {
  const r = await start('order', { worlds: [one], pointer: pointerOf(A), replicaReads: A });
  assert.deepEqual([...r.without].sort(), [`g/${A.slice(0, 4)}/baseline`, `g/${A.slice(0, 4)}/baseline.text`, `header ${HEADER}`, 'pointer'].sort());
  for (const f of ['/baseline', '/baseline.text', HEADER]) assert.equal(once(r.asked, f), 1, f);
  assert.deepEqual([r.shown, r.world, r.polls, r.errors], [[A], true, 1, []]);
});

test('a phone asks for them after the replica, as before', async () => {
  const r = await start('phone', { worlds: [one], pointer: pointerOf(A), replicaReads: A, ahead: false });
  assert.deepEqual(r.without, ['pointer']);
  for (const f of ['/baseline', '/baseline.text', HEADER]) assert.equal(once(r.asked, f), 1, f);
  assert.deepEqual([r.shown, r.world, r.errors], [[A], true, []]);
});

test('the replica reads another generation in the pointer: its world is shown, the other one never, at the price of one more fetch', async () => {
  const r = await start('other', { worlds: [one, two], pointer: pointerOf(A), replicaReads: B });
  assert.equal(once(r.without, '/baseline'), 1); assert.equal(once(r.asked, '/baseline'), 2);
  assert.deepEqual([r.shown, r.world, r.polls, r.errors], [[B], true, 1, []]);
});

test('an old pointer names a generation that is gone: said, and the reader goes on with the pointer read again', async () => {
  const r = await start('gone', { worlds: [two], pointer: pointerOf(A), replicaReads: (n) => (n ? B : A) });
  assert.equal(r.errors.length, 1); assert.match(r.errors[0]!, /stream-baseline-refused/);
  assert.deepEqual([r.shown, r.world, r.polls], [[B], true, 1]); assert.ok(once(r.asked, 'pointer') >= 2, 'the pointer is read again');
});

test('bytes the page cannot read as a pointer: nothing is asked for ahead, the replica decides', async () => {
  const r = await start('unread', { worlds: [one], pointer: new Uint8Array([0xff, 1, 2]), replicaReads: A });
  assert.deepEqual(r.without, ['pointer']); assert.deepEqual([r.shown, r.world, r.errors], [[A], true, []]);
});

test('a file asked for ahead is refused, or holds other bytes: said once, then fetched anew', async () => {
  for (const [name, file, bad, says] of [['refused', '/baseline', () => new Response(null, { status: 503 }), /stream-baseline-refused/], ['header', HEADER, () => new Response(null, { status: 503 }), /no header/], ['bytes', '/baseline', () => new Response(two as BodyInit), /stream-baseline-hash/]] as const) {
    const r = await start(name, { worlds: [one], pointer: pointerOf(A), replicaReads: A, answer: (p, n) => (p.endsWith(file) && n === 0 ? bad() : null) });
    assert.equal(r.errors.length, 1, name); assert.match(r.errors[0]!, says); assert.deepEqual([r.shown, r.world, r.polls], [[A], true, 1], name);
  }
});

test('a world in a format this page cannot read is said as such, never played, and not read to its end', async () => {
  const far = world(1, 99), endless = () => new Response(new ReadableStream({ start(c) { c.enqueue(far); } }));   // only its beginning comes
  const r = await start('format', { worlds: [far], pointer: pointerOf(sha(far)), replicaReads: sha(far), answer: (p) => (p.endsWith('/baseline') ? endless() : null) });
  assert.equal(r.formats, 1); assert.deepEqual([r.shown, r.world], [[], false]); assert.equal(once(r.asked, '/baseline'), 1);
});

test('what a pointer names, and what names nothing', () => {
  assert.deepEqual(namedBy(pointerOf(A)), { generation: A, header: HEADER });
  for (const b of [new Uint8Array(0), encode(1), encode(new Map([[3, bytes(HEADER)]])), encode(new Map<number, unknown>([[3, bytes(HEADER)], [8, new Uint8Array(31)]])), encode(new Map<number, unknown>([[3, 'text'], [8, bytes(A)]]))]) assert.equal(namedBy(b), null);
  assert.equal(askAhead(encode(1), () => { throw new Error('asked'); }), null);
});
