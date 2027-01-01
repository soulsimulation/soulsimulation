// The reader's worker with an edit of the page's own creator (early-rows.ts): told by the page, it reads the file beside
// the pointer from the page's own origin, says what it holds as a message of its own, and the part after it wins. The
// worker is the page's; the replica (WASM) is a stand-in whose parts are the rows they change.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { encode } from './profile.ts';
import type { Change } from './early-rows.ts';
import type { PartRec, SnapshotRec } from './source.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-early-'));
after(() => rmSync(work, { recursive: true, force: true }));
const fake = join(work, 'replica.mjs');
// a part's file is `[number, to, version, [[id, row] | [id], ...]]`; a row is the state's, and a query's one further on
writeFileSync(fake, `
import { decode, encode } from ${JSON.stringify(new URL('./profile.ts', import.meta.url).href)};
const k = (id) => id[1];
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline(h, b) { const p = new StreamPlayer(); p.put(decode(b).get(3).get(2)); p.said = []; return p; }
  constructor() { this.n = 0; this.rows = new Map(); this.said = []; }
  put(rows) { for (const [id, row] of rows) if (row) this.rows.set(k(id), new Map([[1, id], ...[...row].map(([f, v]) => [f + 1, v])])); else this.rows.delete(k(id)); this.said = rows.map(([id]) => id); }
  next() { return BigInt(this.n); }
  play(b) { const [n, to, v, rows] = decode(b); if (n !== this.n) throw new Error('stream-gap'); this.n++; this.put(rows); return JSON.stringify({ number: n, from: to - 500000, to, version: v, hash: true }); }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query(b) {
    const q = decode(b);
    if (q.get(1) === 5) return encode(this.said.map((id) => [id, 1]));
    if (q.get(1) === 1 && this.rows.has(k(q.get(2)))) return encode(this.rows.get(k(q.get(2))));
    throw new Error('not there');
  }
  snapshot() { return encode([...this.rows.values()]); }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return 'd'; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

const own = new Uint8Array(16).fill(1), id = (n: number): [Uint8Array, number] => [own, n];
const thing = (x: number, on = 0) => new Map<number, unknown>([[1, 'atelier:birdbath@1'], [2, id(on)], [4, 0], [5, new Map()], [6, new Map([[2, [x, 0, 0]], [3, [1 << 30, 0, 0, 0]]])]]);
const land = new Map<number, unknown>([[1, 'souls:world@1'], [4, 0], [5, new Map()]]);
type Msg = { t: string; e?: Change; p?: PartRec; s?: SnapshotRec; message?: string };

let pages = 0;
/** A page on a stream made up here, open: `run` tells it of edits and cuts parts. */
async function open(run: (w: {
  now: (part: number, version: number, rows: unknown[]) => void; told: (to: number) => void; cut: (part: number, version: number, rows: unknown[]) => void;
  until: (what: () => boolean) => Promise<void>; posts: Msg[]; asked: string[]; seen: () => string[] }) => Promise<void>) {
  const baseline = encode(new Map<number, unknown>([[3, new Map<number, unknown>([[1, 100], [2, [[id(0), land], [id(1), thing(1)]]]])]])), gen = createHash('sha256').update(baseline).digest('hex');
  const start = Date.now(), files = new Map<string, Uint8Array>(), asked: string[] = [], posts: Msg[] = [];
  let newest: number | null = null, to = 0;
  const pointer = () => new TextEncoder().encode(JSON.stringify({ newest, newestTo: to, period: 500_000, anchorWorld: 0, anchorWallMs: start, quietUntil: null, header: 'h', baseline: gen, generation: gen }));
  const real = { fetch: globalThis.fetch, setTimeout: globalThis.setTimeout, setInterval: globalThis.setInterval, self: (globalThis as { self?: unknown }).self };
  // the worker reads on for as long as the page is open; its timers do not hold the test's process
  Object.assign(globalThis, {
    setTimeout: (fn: () => void, ms?: number) => real.setTimeout(fn, ms).unref(), setInterval: (fn: () => void, ms?: number) => real.setInterval(fn, ms).unref(),
    fetch: async (input: string | URL) => {
      const u = new URL(String(input)), file = u.pathname.split('/').pop()!;
      asked.push(`${u.host} ${file}`);
      const b = file === 'pointer' ? pointer() : file === 'baseline' ? baseline : u.pathname.includes('/headers/') ? new Uint8Array([1]) : files.get(file);
      return new Response(b ? (b as Uint8Array<ArrayBuffer>) : null, { status: b ? 200 : 404 });
    },
    self: { location: { origin: 'https://site.example.invalid' }, onmessage: null, postMessage: (m: Msg) => { posts.push(m); } },
  });
  const until = async (what: () => boolean) => { for (let i = 0; i < 400 && !what(); i++) await new Promise((go) => real.setTimeout(go, 10)); assert.ok(what(), JSON.stringify(posts.filter((p) => p.t === 'error'))); };
  const send = (data: unknown) => (globalThis as unknown as { self: { onmessage: (e: unknown) => void } }).self.onmessage({ data });
  /** What a page that draws every message whole has shown, in order: `<number>:<place>`, or `<number>:-` when it went. */
  const seen = () => {
    const at = new Map<string, number>(), all: string[] = [];
    for (const m of posts) {
      const c = m.p ?? m.s, e = m.t === 'early' ? m.e : c?.early, says = new Map<string, number | null>();
      for (const n of c?.nodes ?? []) says.set(n.id, n.pos[0]);
      for (const x of [...c?.removed ?? [], ...e?.removed ?? []]) says.set(x, null);
      for (const n of e?.nodes ?? []) says.set(n.id, n.pos[0]);
      for (const [n, x] of says) { if ((at.get(n) ?? null) === x) continue; if (x === null) at.delete(n); else at.set(n, x); if (m.t !== 'snapshot') all.push(`${n.split(/\W/).pop()}:${x ?? '-'}`); }
    }
    return all;
  };
  try {
    await import(`./worker.ts?early-${start}-${pages++}`);
    send({ stream: 'https://edge.example.invalid/a/b/c/d/' });
    await until(() => posts.some((p) => p.t === 'snapshot'));
    await run({ until, posts, asked, seen, told: (n) => send({ edited: n }),
      now: (part, version, rows) => { files.set('now', encode(new Map<number, unknown>([[1, 1], [2, new Uint8Array(Buffer.from(gen, 'hex'))], [3, part], [4, new Map<number, unknown>([[1, version], [2, rows]])]]))); },
      cut: (part, version, rows) => { files.set(String(part), encode([part, (part + 1) * 500_000, version, rows])); newest = part; to = (part + 1) * 500_000; } });
    assert.deepEqual(posts.filter((p) => p.t === 'error'), []);
  } finally { Object.assign(globalThis, real); }
}

test('told of an edit, the worker says it before its part; the part is said as it is, and what it leaves out is put back', () => open(async (w) => {
  const [, one] = w.posts.find((p) => p.t === 'snapshot')!.s!.nodes.map((n) => n.id), before = w.asked.length;
  assert.equal(w.asked.some((a) => a.endsWith(' now')), false, 'nobody who made no edit asks for it');

  w.now(0, 102, [[id(1), thing(5)], [id(2), thing(7)]]); w.told(101);
  await w.until(() => w.posts.some((p) => p.t === 'early'));
  const early = w.posts.find((p) => p.t === 'early')!.e!;
  assert.deepEqual(early.nodes.map((n) => [n.pos[0], n.parent !== null]), [[5, true], [7, true]]);
  assert.equal(early.nodes[0]!.id, one);
  assert.deepEqual(w.asked.slice(before).filter((a) => a.endsWith(' now')), ['site.example.invalid now'], 'once, from the page\'s own origin');

  // the part holds the first change and not the second (undone within the same half second)
  w.cut(0, 103, [[id(1), thing(5)]]);
  await w.until(() => w.posts.some((p) => p.t === 'part'));
  const part = w.posts.find((p) => p.t === 'part')!.p!;
  assert.deepEqual(part.nodes, [early.nodes[0]], 'the same record, so nothing moves');
  assert.deepEqual(part.early, { nodes: [], removed: [early.nodes[1]!.id], settled: early.nodes.map((n) => n.id) });
}));

const count = (posts: Msg[], t: string) => posts.filter((p) => p.t === t).length;
test('an edit made while the page still waits for the part of the one before it takes nothing away', () => open(async (w) => {
  w.now(0, 102, [[id(2), thing(5)]]); w.told(101); await w.until(() => count(w.posts, 'early') === 1);
  w.now(1, 103, [[id(3), thing(7)], [id(4), thing(8, 2)]]); w.told(102); await w.until(() => count(w.posts, 'early') === 2);
  w.cut(0, 102, [[id(2), thing(5)]]); await w.until(() => count(w.posts, 'part') === 1);
  w.cut(1, 103, [[id(3), thing(7)], [id(4), thing(8, 2)]]); await w.until(() => count(w.posts, 'part') === 2);
  assert.deepEqual(w.seen(), ['2:5', '3:7', '4:8']);
}));

test('drawn early, then put by its part into something the page does not draw: it goes', () => open(async (w) => {
  w.now(0, 102, [[id(2), thing(5)]]); w.told(101); await w.until(() => count(w.posts, 'early') === 1);
  w.cut(0, 103, [[id(2), thing(5, 9)]]); await w.until(() => count(w.posts, 'part') === 1);
  assert.deepEqual(w.seen(), ['2:5', '2:-']);
}));

test('the weather of the whole world is said before its part, though its node lists seats on a course, none of them there; what its part says then is so', () => open(async (w) => {
  const world = (kind: string) => new Map<number, unknown>([[1, 'souls:world@1'], [4, 0], [5, new Map<number, unknown>([[60, 86400], [75, kind], [88, new Map()]])]]);
  const sky = (c?: { nodes: readonly { parent: string | null; sky?: Record<number, unknown> }[] }) => c?.nodes.map((n) => [n.parent, n.sky?.[75]]);
  w.now(0, 101, [[id(0), world('souls:snow')]]); w.told(101);
  await w.until(() => count(w.posts, 'early') === 1);
  assert.deepEqual(sky(w.posts.find((p) => p.t === 'early')!.e), [[null, 'souls:snow']]);
  // another creator's weather came after it within the same half second: the part holds that one, and nothing is drawn over it
  w.cut(0, 102, [[id(0), world('souls:rain')]]); await w.until(() => count(w.posts, 'part') === 1);
  const part = w.posts.find((p) => p.t === 'part')!.p!;
  assert.deepEqual([sky(part), part.early?.nodes, part.early?.removed], [[[null, 'souls:rain']], [], []]);
}));

test('a ride with a seat on a course waits for its part, also when that seat has just come or just gone', () => open(async (w) => {
  const ride = (x: number, seats: number) => new Map(thing(x)).set(5, new Map([[88, new Map(seats ? [[0, new Map()]] : [])]]));
  w.cut(0, 101, [[id(2), ride(1, 1)], [id(3), ride(2, 0)], [id(4), ride(3, 0)]]); await w.until(() => count(w.posts, 'part') === 1);
  // had a seat, now none; had none, now one; none before and after
  w.now(1, 102, [[id(2), ride(5, 0)], [id(3), ride(6, 1)], [id(4), ride(7, 0)]]); w.told(101); await w.until(() => count(w.posts, 'early') === 1);
  assert.deepEqual(w.posts.find((p) => p.t === 'early')!.e!.nodes.map((n) => n.pos[0]), [7]);
  w.cut(1, 102, [[id(2), ride(5, 0)], [id(3), ride(6, 1)], [id(4), ride(7, 0)]]); await w.until(() => count(w.posts, 'part') === 2);
  assert.deepEqual(w.seen(), ['2:1', '3:2', '4:3', '4:7', '2:5', '3:6'], 'each once, and none back');
}));
