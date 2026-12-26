// A creator opens a world and edits it at once: the world tells this page of the edit (early-rows.ts) while its first picture still
// waits, for the parts written since the baseline or for the ground from afar. The edit is in that picture, and never posted before
// it: a page that has shown nothing has nothing to change. The worker is the page's; the replica is a stand-in.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import type { Change } from './early-rows.ts';
import { encode } from './profile.ts';
import type { PartRec, SnapshotRec } from './source.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-first-picture-edit-'));
after(() => rmSync(work, { recursive: true, force: true }));
const fake = join(work, 'replica.mjs');
// a part's file is `{1: number, 3: its end}`, as the real one's outside is; the parts change nothing here
writeFileSync(fake, `
import { decode, encode } from ${JSON.stringify(new URL('./profile.ts', import.meta.url).href)};
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline(h, b) { const p = new StreamPlayer(); p.rows = decode(b).get(3).get(2).map(([id, row]) => new Map([[1, id], ...[...row].map(([f, v]) => [f + 1, v])])); return p; }
  constructor() { this.n = 0; this.rows = []; }
  next() { return BigInt(this.n); }
  play(b) { const m = decode(b); if (m.get(1) !== this.n) throw new Error('stream-gap'); this.n++; return JSON.stringify({ number: m.get(1), from: m.get(3) - 500000, to: m.get(3), version: 100 + this.n, hash: true }); }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return encode(this.rows); }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

const own = new Uint8Array(16).fill(1), id = (n: number): [Uint8Array, number] => [own, n], HOUR = 3600e6;
/** The world's own record: what stands in it is held back until the world is drawn, but the world itself stands on nothing. */
const land = (x: number) => new Map<number, unknown>([[1, 'souls:world@1'], [4, 0], [5, new Map()], [6, new Map([[2, [x, 0, 0]], [3, [1 << 30, 0, 0, 0]]])]]);
/** A large world's ground, which names one file of its ground from afar. */
const ground = new Map<number, unknown>([[1, 'souls:ground@1'], [2, id(0)], [4, 0], [5, new Map([[25, new Map<number, unknown>([[1, 1], [2, [[0, 0, new Uint8Array(32).fill(7), 10]]]])]])]]);
type Msg = { t: string; at: number; e?: Change; p?: PartRec; s?: SnapshotRec; message?: string };

for (const [waits, far] of [['the newest part', false], ['the ground from afar', true]] as const) test(`an edit told while the first picture waits for ${waits} is in that picture, and not posted before it`, async () => {
  const baseline = encode(new Map<number, unknown>([[3, new Map<number, unknown>([[1, 100], [2, [[id(0), land(1)], ...(far ? [[id(1), ground]] : [])]]])]])), gen = createHash('sha256').update(baseline).digest('hex');
  const ends = [1 * HOUR, 2 * HOUR], posts: Msg[] = [], t0 = performance.now(), dir = `/a/b/c/d/g/${gen}/`;
  const pointer = JSON.stringify({ newest: 1, newestTo: ends[1], period: 500_000, anchorWorld: ends[1], anchorWallMs: Date.now(), quietUntil: 8 * HOUR, header: 'h', baseline: gen, generation: gen });
  const now = encode(new Map<number, unknown>([[1, 1], [2, new Uint8Array(Buffer.from(gen, 'hex'))], [3, 2], [4, new Map<number, unknown>([[1, 105], [2, [[id(0), land(5)]]]])]])); // the part after the newest will hold it
  const g = globalThis as { fetch: unknown; setInterval: unknown; self?: unknown }, before = { fetch: g.fetch, setInterval: g.setInterval, self: g.self };
  try {
    g.fetch = async (input: string | URL) => {
      const path = new URL(String(input)).pathname, file = path.startsWith(dir) ? path.slice(dir.length) : '';
      if (path.endsWith('/pointer')) return new Response(pointer);
      if (path.endsWith('/now')) return new Response(now as BodyInit);
      if (path === '/a/headers/h') return new Response('header');
      if (file === 'baseline') return new Response(baseline as BodyInit);
      if (file.endsWith('.text')) return new Response(encode([]) as BodyInit);
      if (file.startsWith('f/')) return new Promise<Response>(() => {}); // never there
      if (file === '1' && !far) await new Promise((go) => setTimeout(go, 1000)); // the newest part comes late: the picture waits for it
      return /^[01]$/.test(file) ? new Response(encode(new Map([[1, Number(file)], [3, ends[Number(file)]]])) as BodyInit) : new Response(null, { status: 404 });
    };
    g.setInterval = () => 1;
    g.self = { location: { origin: 'https://site.example.invalid' }, onmessage: null, postMessage: (m: Msg) => posts.push({ ...m, at: performance.now() - t0 }) };
    await import(new URL(`./worker.ts?first-picture-edit-${far}`, import.meta.url).href);
    const send = (data: unknown) => (g.self as { onmessage: (e: unknown) => void }).onmessage({ data });
    send({ stream: 'https://edge.example.invalid/a/b/c/d/' });
    await new Promise((go) => setTimeout(go, 400));
    send({ edited: 104 });
    for (const until = Date.now() + 6000; !posts.some((m) => m.t === 'part') && Date.now() < until;) await new Promise((r) => setTimeout(r, 10));
  } finally { Object.assign(g, before); }
  assert.deepEqual(posts.filter((m) => m.t === 'error'), []);
  const told = posts.filter((m) => ['snapshot', 'part', 'early'].includes(m.t));
  assert.equal(told[0]?.t, 'snapshot', `the picture comes first (${told.map((m) => `${m.t} at ${Math.round(m.at)} ms`).join(', ')})`);
  assert.deepEqual(told[0]!.s!.early?.nodes.map((n) => [n.kind, n.pos[0]]), [['souls:world@1', 5]], 'and has the edit');
});
