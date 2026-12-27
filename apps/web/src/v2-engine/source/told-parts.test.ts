// #10941: a page may play parts without showing them (the ones it missed), show them later than the ones around them, or take its copy
// of the world anew and play some a second time (#10959). Whatever happens to a part, what it says of starts and ends is told once, in
// order, and with the first picture that holds the part: never later, and never before it.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { encode } from './profile.ts';
import { PERIOD_US } from './clock.ts';
import type { PartRec, SnapshotRec } from './source.ts';
import { ToldParts, type Told, type Wrote } from './told-record.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-told-parts-'));
after(() => rmSync(work, { recursive: true, force: true }));
// The stand-in: a part's file is `{1: number, 3: its end, 90: its events}`; a copy whose number is in `__wrong` does not hold what it should, once.
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
import { decode, encode } from ${JSON.stringify(new URL('./profile.ts', import.meta.url).href)};
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline(h, b) { const p = new StreamPlayer(); p.rows = decode(b).get(9); return p; }
  constructor() { this.n = 0; this.rows = []; this.told = []; }
  next() { return BigInt(this.n); }
  play(b) { const s = this.playDeferred(b); this.verify(); return s; }
  playDeferred(b) {
    const m = decode(b), to = Number(m.get(3));
    if (Number(m.get(1)) !== this.n) throw new Error('stream-gap');
    this.n++; this.told = m.get(90) ?? [];
    return JSON.stringify({ number: this.n - 1, from: to - ${PERIOD_US}, to, version: 100 + this.n, hash: true });
  }
  verify() { if (globalThis.__wrong.delete(this.n - 1)) throw new Error('stream-digest'); }
  query() { return new Uint8Array([0x80]); }
  snapshot() { return encode(this.rows); }
  samples() { return '[]'; }
  events() { return encode(this.told); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

type Id = [Uint8Array, number];
const id = (n: number): Id => [new Uint8Array(16).fill(1), n], M = (...e: [number, unknown][]) => new Map<number, unknown>(e), HOUR = 3600e6, NOW = 8 * HOUR;
const pose = (x: number) => M([2, [x, 0, 0]], [3, [1 << 30, 0, 0, 0]]);
const ROWS = [M([1, id(0)], [2, 'souls:world@1'], [6, M()], [7, pose(0)]), M([1, id(1)], [2, 'souls:humanoid@1'], [3, id(0)], [6, M()], [7, pose(1e6)])];
type Part = { to: number; events: Map<number, unknown>[] };
const event = (name: string, at: number, fields: Map<number, unknown>) => M([1, name], [2, fields], [3, id(0)], [4, at]);
/** `n` parts, each of which ends the walk of the one before it and begins another; `to`: the end of the i-th. */
const walks = (n: number, to: (i: number) => number, from = 0): Part[] => Array.from({ length: n }, (_, i) => ({ to: to(i), events: [
  ...(i + from ? [event('souls:move-ended', to(i) - 2000, M([1, id(1)]))] : []), event('souls:move-started', to(i) - 1000, M([1, id(1)], [3, [0, 0, 0]], [4, id(0)], [5, 0]))] }));
const timesOf = (parts: Part[]) => parts.flatMap((p) => p.events.map((e) => e.get(4) as number));

type Post = { t: 'snapshot'; s: SnapshotRec } | { t: 'part'; p: PartRec } | { t: 'pointer' } | { t: 'error'; message: string };
/** Its generations of parts, which of them the pointer names (the first unless said), and that one's newest part. */
type World = { gens: Part[][]; at?: number; newest: number };
let pages = 0;
/** What the page's worker posts while `world` goes on: `step` may change it at each poll, and says when it is over. */
async function page(world: World, step: (posts: Post[]) => boolean, o: { part?: (n: number) => Promise<Response | void> | Response | void; text?: (n: number) => Response | void; wrong?: number[]; for?: number } = {}): Promise<Post[]> {
  const mine = ++pages, bases = world.gens.map((_, g) => encode(M([3, M([1, 100])], [9, ROWS], [99, mine * 10 + g]))), names = bases.map((b) => createHash('sha256').update(b).digest('hex'));
  const g = globalThis as unknown as Record<string, unknown>, before = { fetch: g.fetch, setInterval: g.setInterval, self: g.self }, posts: Post[] = [], polls: (() => unknown)[] = [];
  g.__wrong = new Set(o.wrong);
  try {
    g.fetch = async (input: string | URL) => {
      const path = new URL(String(input)).pathname, at = world.at ?? 0, parts = world.gens[at]!, [, gen, file] = /\/g\/([0-9a-f]{64})\/(.+)$/.exec(path) ?? [];
      if (path === '/a/b/c/d/pointer') return new Response(JSON.stringify({ newest: world.newest, newestTo: parts[world.newest]!.to, period: PERIOD_US, anchorWorld: NOW, anchorWallMs: Date.now(), quietUntil: null, header: 'h', baseline: names[at], generation: names[at] }));
      if (path === '/a/headers/h') return new Response('header');
      const k = names.indexOf(gen ?? ''), n = Number(/^\d+/.exec(file ?? '')?.[0] ?? -1);
      if (file === 'baseline') return new Response(bases[k] as BodyInit);
      if (file?.endsWith('.text')) return o.text?.(n) || new Response(encode([]) as BodyInit);
      const p = world.gens[k]?.[n];
      if (!p || !/^\d+$/.test(file!) || (k === at && n > world.newest)) return new Response(null, { status: 404 });
      return (await o.part?.(n)) || new Response(encode(M([1, n], [3, p.to], [90, p.events])) as BodyInit);
    };
    g.setInterval = (fn: () => unknown) => (polls.push(fn), 1);
    g.self = { onmessage: null, postMessage: (m: Post) => posts.push(structuredClone(m)) };
    await import(new URL(`./worker.ts?told-${mine}`, import.meta.url).href);
    (g.self as { onmessage: (e: unknown) => void }).onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/' } });
    for (const until = Date.now() + (o.for ?? 5000); !step(posts) && Date.now() < until;) { await new Promise((r) => setTimeout(r, 20)); polls[0]?.(); }
  } finally { Object.assign(g, before); }
  return posts;
}
const rowsOf = (m: Post): readonly Told[] => (m.t === 'snapshot' ? m.s.told?.rows ?? [] : m.t === 'part' ? m.p.told ?? [] : []), toOf = (m: Post) => (m.t === 'snapshot' ? m.s.told?.to ?? null : m.t === 'part' ? m.p.to : null);
const shown = (posts: Post[]) => posts.filter((m) => m.t === 'snapshot' || m.t === 'part'), reached = (to: number) => (posts: Post[]) => posts.some((m) => toOf(m) === to);
/** Each start and end of `parts` told once, in order, and with the first picture that holds it. */
function once(posts: Post[], parts: Part[]): void {
  const all = timesOf(parts), told: number[] = [];
  for (const m of shown(posts)) { told.push(...rowsOf(m).map((r) => r.at)); const to = toOf(m); if (to !== null) assert.deepEqual(told, all.filter((at) => at <= to), `up to ${to}`); else assert.deepEqual(told, []); }
  assert.deepEqual(told, all);
}
const kinds = (posts: Post[]) => shown(posts).map((m) => m.t), old = (i: number) => (i + 2) * HOUR / 2, bad = () => new Response(encode(M([1, 999], [3, 0])) as BodyInit);

test('parts passed over tell their starts and ends with the copy they make, the newest with its own', async () => {
  const parts = walks(10, old), posts = await page({ gens: [parts], newest: 9 }, reached(parts[9]!.to));
  once(posts, parts);
  assert.deepEqual(kinds(posts), ['snapshot', 'part'], 'and no message more');
});

test('a part that comes late: those before it are told with the first picture, it and the rest as they come', async () => {
  const parts = walks(10, old), posts = await page({ gens: [parts], newest: 9 }, reached(parts[9]!.to), { for: 8000, part: (n) => (n === 5 ? new Promise<void>((go) => setTimeout(go, 3000)) : undefined) });
  once(posts, parts);
  assert.equal(rowsOf(shown(posts)[0]!).length, 9, 'five parts');
});

test('a part refused once: the copy is taken anew and plays the parts before it again, which tell nothing twice', async () => {
  for (const [which, n] of [['half-way', 5], ['the newest', 9]] as const) {
    let reads = 0;
    const parts = walks(10, old), posts = await page({ gens: [parts], newest: 9 }, reached(parts[9]!.to), { for: 9000, part: (k) => (k === n && ++reads === 1 ? bad() : undefined) });
    assert.ok(reads > 1 && posts.some((m) => m.t === 'error'), which);
    once(posts, parts);
  }
});

test('a copy that is not what the world says: the page shows its baseline, and is told nothing of parts it does not hold', async () => {
  const parts = walks(10, old), posts = await page({ gens: [parts], newest: 9 }, reached(parts[9]!.to), { for: 12_000, wrong: [4], part: (n) => (n === 5 ? new Promise<void>((go) => setTimeout(go, 3000)) : undefined) });
  assert.deepEqual([shown(posts)[0]!.t, toOf(shown(posts)[0]!)], ['snapshot', null]);
  once(posts, parts);
});

test('a page that plays live and falls far behind: the parts it skips are told with the copy, all of them', async () => {
  const parts = walks(80, (i) => NOW - (80 - i) * PERIOD_US), world: World = { gens: [parts], newest: 2 };
  const posts = await page(world, (p) => { if (reached(parts[2]!.to)(p)) world.newest = 79; return reached(parts[79]!.to)(p); }, { for: 8000 });
  once(posts, parts);
  const copy = shown(posts).filter((m) => m.t === 'snapshot').at(-1)!;
  assert.ok(copy.t === 'snapshot' && copy.s.told!.all && copy.s.told!.rows.length > 60);
});

test('a page that missed the rest of a generation is told so, and what the next one says', async () => {
  const first = walks(3, (i) => NOW - (100 - i) * PERIOD_US), next = walks(3, (i) => NOW - (3 - i) * PERIOD_US, 3), world: World = { gens: [first, next], newest: 2 };
  const posts = await page(world, (p) => { if (reached(first[2]!.to)(p)) world.at = 1; return reached(next[2]!.to)(p); });
  once(posts, [...first, ...next]);
  assert.deepEqual(shown(posts).flatMap((m) => (m.t === 'snapshot' && m.s.told ? [m.s.told.all] : [])), [false]);
});

test('nothing on how long a private talk lasted, or why an offer was over, is told of a part passed over', async () => {
  const talk = 'souls:conversation@12', dance = 'souls:dance@34', at = 2 * HOUR, offer = (n: number, kind: string, t: number) => event('souls:offer', t, M([1, id(n)], [2, kind], [3, [id(2)]], [4, t + 60e6], [5, id(1)]));
  const events = [offer(30, talk, at - 90_000), event('souls:activity-joined', at - 80_000, M([1, id(30)])), event('souls:said-privately', at - 70_000, M([1, id(30)], [3, [id(1)]])), event('souls:activity-ended', at - 60_000, M([1, id(30)])),
    offer(31, dance, at - 50_000), event('souls:offer-declined', at - 40_000, M([1, id(31)], [2, id(1)], [3, [id(2)]]))];
  const posts = await page({ gens: [[{ to: at, events }, { to: 3 * HOUR, events: [] }]], newest: 1 }, reached(3 * HOUR));
  assert.deepEqual(shown(posts).flatMap(rowsOf).map((r) => [r.t, at - r.at]), [['private', 70_000], ['offer', 50_000], ['over', 40_000]]);
  assert.ok(!JSON.stringify(posts, (_, v) => (typeof v === 'bigint' ? Number(v) : v)).includes('declined'));
});

test('the rows on their way: a part read twice counts once, also in how many may still answer an offer; no more are kept than a page needs', () => {
  const p = new ToldParts(), none = () => undefined, ask: Wrote = { t: 'offer', at: 1, offer: 'o', kind: 'souls:dance@1', by: 'a', asked: ['b', 'c'], until: 9e9, thing: null, group: true };
  assert.equal(p.take(-1), null);
  p.add(0, [ask], [], none, 10);
  const no: Wrote = { t: 'declined', at: 11, offer: 'o', bodies: ['b'], pair: null };
  p.add(1, [no], [], none, 20); p.add(0, [ask], [], none, 10); p.add(1, [no], [], none, 20);
  assert.deepEqual(p.take(0), { rows: [{ t: 'offer', at: 1, offer: 'o', kind: 'souls:dance@1', by: 'a', asked: ['b', 'c'], thing: null }], to: 10, all: true }, 'the second part waits for its picture');
  assert.deepEqual(p.take(1), { rows: [], to: 20, all: true }, 'c may still answer');
  p.next(false); p.add(0, [{ ...no, at: 21, bodies: ['c'] }], [], none, 30);
  assert.deepEqual(p.take(0), { rows: [{ t: 'over', at: 21, offer: 'o' }], to: 30, all: true });
  for (let n = 1; n < 100; n++) p.add(n, Array.from({ length: 50 }, (_, i): Wrote => ({ t: 'walk', at: n * 100 + i, body: 'a', to: null })), [], none, n * 100 + 99);
  const some = p.take(99)!;
  assert.deepEqual([some.all, some.rows.length, some.rows[0]!.at, some.rows.at(-1)!.at], [false, 2000, 6000, 9949]);
});
