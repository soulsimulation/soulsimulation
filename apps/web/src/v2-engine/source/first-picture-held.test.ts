// A page that opens on a world where little happens is given the parts since its baseline as one copy (first-picture.test.ts).
// Beside what stands where, those parts also tell what time it is in the world, without which the page draws nothing and its
// card stays, and what a Soul was last said to do. The page's worker runs here on a stand-in replica with the page's own
// bridge behind it: whatever is missing, late or refused, the page draws within 2.5 s of the last file that came, and
// within 6 s of its first data; and its list of Souls says who is idle, zombie or asleep, however long ago each was said to be.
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

const work = mkdtempSync(join(tmpdir(), 'v2-first-picture-held-'));
after(() => rmSync(work, { recursive: true, force: true }));
// The stand-in: a part's file is `{1: number, 3: its end, 6: its entries, 90: its events}`; the nodes are the baseline's.
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
import { decode, encode } from ${JSON.stringify(new URL('./profile.ts', import.meta.url).href)};
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline(h, b) { const p = new StreamPlayer(); p.rows = decode(b).get(9); return p; }
  constructor() { this.n = 0; this.rows = []; this.told = []; }
  next() { return BigInt(this.n); }
  play(b) {
    const m = decode(b), to = Number(m.get(3));
    if (Number(m.get(1)) !== this.n) throw new Error('stream-gap');
    this.n++; this.told = m.get(90) ?? [];
    return JSON.stringify({ number: this.n - 1, from: to - ${PERIOD_US}, to, version: 100 + this.n, hash: true });
  }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return encode(this.rows); }
  samples() { return '[]'; }
  events() { return encode(this.told); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });
const { V2Bridge } = await import('../bridge.ts');

type Id = [Uint8Array, number];
type Part = { to: number; happened?: [number, string][]; events?: Map<number, unknown>[]; said?: [Id, string][] };
const HOUR = 3600e6, NOW = 8 * HOUR, id = (n: number): Id => [new Uint8Array(16).fill(1), n];
const pose = (x: number) => new Map<number, unknown>([[2, [x, 0, 0]], [3, [1 << 30, 0, 0, 0]]]);
const ROWS = [new Map<number, unknown>([[1, id(0)], [2, 'souls:world@1'], [6, new Map()], [7, pose(0)]]), ...[1, 2, 3, 4].map((n) => new Map<number, unknown>([[1, id(n)], [2, 'souls:humanoid@1'], [3, id(0)], [6, new Map()], [7, pose(n * 1e6)],
  [9, [[id(90 + n), 'souls:body-of@1', id(n), new Map([[1, 1]])]]]]))];
const varint = (n: number) => { const o: number[] = []; for (; n > 127; n = Math.floor(n / 128)) o.push((n & 127) | 128); return [...o, n]; };
const pack = (b: Uint8Array) => Uint8Array.from([...varint(b.length), ...varint(b.length), ...b, 0]);
const fileOf = (n: number, p: Part) => encode(new Map<number, unknown>([[1, n], [3, p.to], [90, p.events ?? []],
  [6, pack(encode(new Map([[2, (p.happened ?? []).map(([who, name]) => new Map<number, unknown>([[2, p.to - 1000], [6, id(who)], [7, []], [8, [new Map<number, unknown>([[1, name], [2, new Map()]])]]]))]])))]]));
const ten = Array.from({ length: 10 }, (_, i): Part => ({ to: (i + 2) * HOUR / 2 }));

let pages = 0;
/** Opens a page on `parts` in a world that stands now; `answer` may hold a part's read up, or give another file for it;
 *  `text` holds up that of its words; `own`: what a body's own record says of its wind-down (#10989, field 171). */
async function open(parts: Part[], done: (b: InstanceType<typeof V2Bridge>) => boolean, answer: (n: number) => Promise<Response | void> | Response | undefined = () => undefined, for_ = 4000, text: (n: number) => Promise<void> | Response | undefined = () => undefined, own: Record<number, unknown> = {}) {
  const rows = ROWS.map((r, n) => (own[n] === undefined ? r : new Map(r).set(6, new Map([[171, own[n]]]))));
  const baseline = encode(new Map<number, unknown>([[3, new Map([[1, 100]])], [9, rows], [99, ++pages]])), generation = createHash('sha256').update(baseline).digest('hex'), dir = `/a/b/c/d/g/${generation}/`;
  const pointer = () => JSON.stringify({ newest: parts.length - 1, newestTo: parts.at(-1)!.to, period: PERIOD_US, anchorWorld: NOW, anchorWallMs: Date.now(), quietUntil: NOW, header: 'h', baseline: generation, generation });
  const bridge = new V2Bridge({ rulesVersion: 'test/1' } as never), polls: (() => Promise<void>)[] = [], posts: string[] = [], given: string[] = [];
  let first: number | null = null, take: number | null = null;
  const g = globalThis as { fetch: unknown; setInterval: unknown; self?: unknown }, before = { fetch: g.fetch, setInterval: g.setInterval, self: g.self };
  try {
    g.fetch = async (input: string | URL) => {
      const path = new URL(String(input)).pathname, file = path.startsWith(dir) ? path.slice(dir.length) : '';
      if (path === '/a/b/c/d/pointer') return new Response(pointer());
      if (path === '/a/headers/h') return new Response('header');
      if (file === 'baseline') { first ??= performance.now(); return new Response(baseline as BodyInit); }
      if (file.endsWith('.text')) { const other = await text(parseInt(file, 10)); if (other) return other; }
      if (file.endsWith('.text')) return new Response(encode((parts[parseInt(file, 10)]?.said ?? []).map(([ref, words]) => [ref, new TextEncoder().encode(words)])) as BodyInit);
      if (!/^\d+$/.test(file) || Number(file) >= parts.length) return new Response(null, { status: 404 });
      return (await answer(Number(file))) ?? new Response(fileOf(Number(file), parts[Number(file)]!) as BodyInit);
    };
    g.setInterval = (fn: () => Promise<void>) => (polls.push(fn), 1);
    g.self = { onmessage: null, postMessage: (m: { t: string; p?: { said?: { words: string }[] }; s?: { passed?: { said?: { words: string }[] } } }) => { posts.push(m.t); given.push(...(m.p?.said ?? m.s?.passed?.said ?? []).map((x) => x.words)); bridge.receive(structuredClone(m) as never); if (take === null && bridge.view.takes.chunks.length) take = performance.now() - first!; } };
    await import(new URL(`./worker.ts?held-${pages}`, import.meta.url).href);
    (g.self as { onmessage: (e: unknown) => void }).onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/' } });
    for (const until = Date.now() + for_; !done(bridge) && Date.now() < until;) { await new Promise((r) => setTimeout(r, 20)); void polls[0]?.(); }
  } finally { Object.assign(g, before); }
  return { bridge, posts, given, take: take as number | null, took: performance.now() - (first ?? 0), /* until `done` */ souls: Object.fromEntries([...bridge.view.souls.values()].map((s) => [s.name.replace('Soul ', ''), [s.doing, s.state]])) };
}
const told = (posts: string[]) => posts.filter((t) => t === 'snapshot' || t === 'part');
const drawn = (b: InstanceType<typeof V2Bridge>) => b.view.takes.chunks.length > 0, toNow = (b: InstanceType<typeof V2Bridge>) => b.view.newestTo === NOW;
const refused = (n: number) => new Response(encode(new Map([[1, 999], [3, ten[n]!.to]])) as BodyInit), gone = () => new Response(null, { status: 404 }), late = () => new Promise<void>((go) => setTimeout(go, 3500));

for (const [what, answer] of [['is missing', gone], ['cannot be played', refused], ['is late', late]] as const) for (const [which, n] of [['the first', 0], ['one half-way', 5], ['the last', 9]] as const)
  test(`old parts, of which ${which} ${what}: the page draws within 2.5 s of its first data`, async () => {
    const r = await open(ten, drawn, (k) => (k === n ? answer(n) : undefined));
    assert.ok(r.take !== null, 'it draws');
    assert.ok(r.take < 2500, `after ${Math.round(r.take)} ms`);
    assert.ok(r.bridge.view.newestTo! <= ten.at(-1)!.to, 'and says no time later than what it was given');
    assert.equal(r.bridge.view.takes.chunks.at(-1)!.toTick > 0, true);
  });

test('a part that is late: what it changed and the time after it come as it does', async () => {
  const r = await open(ten, toNow, (k) => (k === 5 ? late() : undefined), 6000);
  assert.equal(r.bridge.view.newestTo, NOW);
});

test('every part at hand: the page is told no time before the one of its newest part', async () => {
  const seen: (number | null)[] = [], r = await open(ten, (b) => (seen.push(b.view.newestTo), toNow(b)));
  assert.ok(r.take! < 1000);
  assert.deepEqual(told(r.posts), ['snapshot', 'part']);
  assert.ok(seen.every((t) => t === null || t >= ten.at(-1)!.to));
});

test('Souls wound down hours ago: the list says who is idle, zombie and asleep, and who woke again', async () => {
  const words: [number, string][] = [[1, 'souls:idle'], [2, 'souls:zombie'], [3, 'souls:asleep'], [4, 'souls:asleep'], [4, 'souls:awake']];
  const r = await open([...words.map((w, i): Part => ({ to: (i + 2) * HOUR, happened: [w] })), { to: 7 * HOUR }], toNow);
  assert.deepEqual(told(r.posts), ['snapshot', 'part'], 'in one copy, and the newest part');
  assert.deepEqual(r.souls, { 1: ['idle', 'idle'], 2: ['zombie', 'zombie'], 3: ['asleep', 'asleep'], 4: ['standing', 'awake'] });
});

test('the same with a part missing among them: what was said before it stands', async () => {
  const r = await open([{ to: 2 * HOUR, happened: [[1, 'souls:idle']] }, { to: 3 * HOUR, happened: [[3, 'souls:asleep']] }, { to: 3 * HOUR + PERIOD_US }, { to: 4 * HOUR }, { to: 5 * HOUR }], (b) => drawn(b), (k) => (k === 3 ? gone() : undefined));
  assert.deepEqual([r.souls[1], r.souls[2], r.souls[3]], [['idle', 'idle'], ['standing', 'awake'], ['asleep', 'asleep']]);
});

test('#10989: Souls that wound down before the starting picture: their own records say so, without a word of it in any part', async () => {
  const own = { 1: [1, HOUR], 2: [2, 2 * HOUR], 3: [3, 2 * HOUR], 4: [0, 3 * HOUR] };
  const r = await open([{ to: 5 * HOUR }, { to: 7 * HOUR }], toNow, undefined, undefined, undefined, own);
  assert.deepEqual(r.souls, { 1: ['idle', 'idle'], 2: ['zombie', 'zombie'], 3: ['asleep', 'asleep'], 4: ['standing', 'awake'] });
  const later = await open([{ to: 5 * HOUR, happened: [[3, 'souls:awake']] }, { to: 7 * HOUR }], toNow, undefined, undefined, undefined, { 3: own[3], 4: [9, HOUR] });
  assert.deepEqual([later.souls[3], later.souls[4]], [['standing', 'awake'], ['standing', 'awake']], 'a newer word stands; a state the page does not know is awake');
});

const move = (who: number, name: string, start: number, end: number, run: number) => new Map<number, unknown>([[1, 'souls:form-move'], [2, new Map<number, unknown>([[1, run], [3, new Map<number, unknown>([[1, id(who)], [2, name], [7, start], [8, [end]]])]])], [3, id(who)], [4, start]]);
const ended = (who: number, at: number, run: number) => new Map<number, unknown>([[1, 'souls:form-ended'], [2, new Map<number, unknown>([[1, run], [2, id(who)], [3, 'left']])], [3, id(who)], [4, at]]);
test('a move begun hours ago that goes on is drawn; one whose run has ended, or that is over, is not', async () => {
  const r = await open([{ to: 2 * HOUR, events: [move(1, 'souls:dance', 2 * HOUR - 1000, 20 * HOUR, 7), move(2, 'souls:dance', 2 * HOUR - 1000, 20 * HOUR, 8), move(3, 'souls:dance', 2 * HOUR - 1000, 2 * HOUR + 5e6, 9)] }, { to: 3 * HOUR, events: [ended(2, 3 * HOUR - 1000, 8)] }, { to: 7 * HOUR }], toNow);
  assert.deepEqual([r.souls[1], r.souls[2], r.souls[3]].map((x) => x![0]), ['dancing', 'standing', 'standing']);
});

const ref = (k: number): Id => [new Uint8Array(16).fill(k), k], said = (who: number, at: number, k: number) => new Map<number, unknown>([[1, 'souls:said'], [2, new Map<number, unknown>([[1, new Map([[21, ref(k)]])], [2, 10_000], [4, 2e6]])], [3, id(who)], [4, at]]);
/** `n` parts over six hours, each with a line. */
const spoken = (n: number) => Array.from({ length: n }, (_, i): Part => { const to = Math.round((i + 1) * 6 * HOUR / n); return { to, events: [said(1 + i % 4, to - 1000, i + 1)], said: [[ref(i + 1), `line ${i}`]] }; });
const lines = (b: InstanceType<typeof V2Bridge>) => b.view.speech.map((s) => s.text), all = (n: number) => Array.from({ length: n }, (_, i) => `line ${i}`), after_ = (ms: number) => () => new Promise<void>((go) => setTimeout(go, ms));

test('what was said in those parts is listed, once each', async () => {
  const r = await open(spoken(3), toNow);
  assert.deepEqual(lines(r.bridge), all(3));
});

test('also what was said in the parts that come after the first picture, and where the words come late', async () => {
  const listed = (b: InstanceType<typeof V2Bridge>) => toNow(b) && lines(b).length >= 10;
  assert.deepEqual(lines((await open(spoken(10), listed, (k) => (k === 1 ? late() : undefined), 7000)).bridge), all(10), 'a part is late');
  assert.deepEqual(lines((await open(spoken(10), listed, undefined, 7000, (k) => (k === 2 ? late() : undefined))).bridge), all(10), 'its words are');
});

test('and where the world of today never comes: the lines, and the time, of the parts that are in the picture', async () => {
  const r = await open(spoken(10), (b) => lines(b).length >= 8, (k) => (k === 5 ? late() : k === 9 ? refused(9) : undefined), 7000);
  assert.deepEqual(lines(r.bridge), all(8), 'the ninth was said in the last moment of that time, and the page plays two seconds behind it');
  assert.ok(r.bridge.view.newestTo! >= spoken(10)[8]!.to);
});

test('and where the page was told a time later than theirs before they came', async () => {
  const r = await open(spoken(10), (b) => lines(b).length >= 9, (k) => (k === 0 ? late() : k === 9 ? refused(9) : undefined), 7000);
  assert.deepEqual(lines(r.bridge), all(9));
});

test('and where words come after the last copy, the part after them being refused once; or only at a third read', async () => {
  const listed = (b: InstanceType<typeof V2Bridge>) => toNow(b) && lines(b).length >= 10;
  let k6 = 0, k2 = 0;
  assert.deepEqual(lines((await open(spoken(10), listed, (k) => (k === 6 && ++k6 === 1 ? refused(6) : undefined), 7000, (k) => (k === 5 ? late() : undefined))).bridge), all(10), 'after the copy: with the next part');
  assert.deepEqual(lines((await open(spoken(10), listed, undefined, 5000, (k) => (k === 2 && ++k2 <= 2 ? new Response(null, { status: 503 }) : undefined))).bridge), all(10), 'refused twice');
});

test('#10996: and where the page has to take its whole copy anew before the late words are here: each line is given once', async () => {
  const listed = (b: InstanceType<typeof V2Bridge>) => toNow(b) && lines(b).length >= 10, random = Math.random;
  Math.random = () => 0; // the wait before a copy is taken anew
  try {
    for (const [say, lateOnes, bad] of [['one part\'s words late', [7], [8]], ['two parts\'', [6, 7], [8]], ['the copy taken anew twice', [6, 7], [8, 9]]] as const) {
      const once = new Set<number>(bad), r = await open(spoken(10), listed, (k) => (once.delete(k) ? refused(k) : undefined), 14000, (k) => ((lateOnes as readonly number[]).includes(k) ? late() : undefined));
      assert.deepEqual([r.given, lines(r.bridge), once.size], [all(10), all(10), 0], say);
      assert.equal(r.posts.filter((t) => t === 'out-of-step').length, bad.length, say);
    }
  } finally { Math.random = random; }
});

test('#10996: what was said and not given yet when the next generation begins is given with its first parts, and those are counted anew', async () => {
  const { PassedParts } = await import('./passed-parts.ts'), p = new PassedParts(), line = (words: string) => [{ speaker: 's', at: 1, length: 1, reach: 0, ref: words, words }], got = (x: ReturnType<typeof p.take>) => (x.said ?? []).map((l) => l.words);
  p.lines(4, line('a')); assert.deepEqual(got(p.take()), ['a']);
  p.lines(5, line('b')); p.add({ happened: [{ node: 's', name: 'souls:slept', at: 1 }] } as never); p.next(); p.lines(0, line('c'));
  assert.deepEqual([got(p.take(1)), p.take()], [['b', 'c'], {}]);
  p.lines(1, line('d')); assert.deepEqual(p.take(), {}, 'given with part 1');
  const duck = { node: 'w', name: 'souls:placed', at: 2, made: 'd.1' }; p.add({ happened: [duck] } as never); assert.deepEqual(p.take(), { happened: [duck] }, 'what a creator placed meanwhile');
  p.lines(2, line('e')); p.drop(); p.lines(2, line('e')); assert.deepEqual(got(p.take()), ['e'], 'played again from the first');
});

test('a late part, and one after it refused once: what the parts between them changed is in the picture', async () => {
  let reads = 0;
  const parts = Array.from({ length: 30 }, (_, i): Part => ({ to: (i + 1) * HOUR / 5, ...(i === 5 ? { happened: [[1, 'souls:asleep'], [2, 'souls:idle']] } : {}) }));
  const r = await open(parts, toNow, (k) => (k === 3 ? late() : k === 8 && ++reads === 1 ? refused(8) : undefined), 9000);
  assert.ok(toNow(r.bridge));
  assert.deepEqual([r.souls[1], r.souls[2], r.souls[3]], [['asleep', 'asleep'], ['idle', 'idle'], ['standing', 'awake']]);
});

test('two Souls talked in private hours ago: the talk is as old as it is', async () => {
  const talk = new Map<number, unknown>([[1, 'souls:said-privately'], [2, new Map<number, unknown>([[1, id(77)], [3, [id(1), id(2)]]])], [3, id(1)], [4, 3 * HOUR]]);
  for (const n of [10, 60]) {
    const parts = spoken(n), r = await open(parts.map((p) => (p.to >= 3 * HOUR && p.to - 6 * HOUR / n < 3 * HOUR ? { ...p, events: [talk] } : p)), toNow);
    const at = r.bridge.view.conversations.filter((c) => c.kind === 'conversation.talking').map((c) => (Date.now() - (c as unknown as { at: number }).at) / 3600e3);
    assert.equal(at.length, 1);
    assert.ok(Math.abs(at[0]! - 5) < 0.01, `${at[0]} h ago, of ${n} parts`);
  }
});

test('a slow line: while files go on coming the page waits for the world of today, and shows that first', async () => {
  const r = await open(spoken(30), toNow, after_(1000), 9000, after_(1000));
  assert.deepEqual(told(r.posts), ['snapshot', 'part']);
  assert.ok(r.take! < 5000, `${Math.round(r.take!)} ms`);
  assert.deepEqual(lines(r.bridge), all(30));
});

test('but no longer than six seconds from its first data, whatever still comes', async () => {
  let then: number | null = null;
  const r = await open(ten.slice(0, 5), (b) => { if (drawn(b)) then ??= b.view.newestTo; return toNow(b); }, (k) => after_(1400 * (k + 1))(), 9500);
  assert.ok(r.take! > 5500 && r.take! < 6500, `${Math.round(r.take!)} ms`);
  assert.equal(then, ten[3]!.to, 'the world as far as its parts came');
  assert.ok(toNow(r.bridge), 'and the rest once it is there');
});

test('one read of the newest part refused: the others go on being read ahead, and today comes at once after', async () => {
  let k = 0;
  const r = await open(spoken(30), toNow, async (n) => { await after_(200)(); return n === 29 && ++k === 1 ? new Response(null, { status: 410 }) : undefined; } , 9000, after_(200));
  assert.equal(k, 2);
  assert.ok(toNow(r.bridge) && r.took < 3500, `${Math.round(r.took)} ms`);
});

test('the first part half a second long, and the next refused: the page draws all the same', async () => {
  const r = await open([{ to: NOW - PERIOD_US }, { to: NOW }], drawn, (k) => (k === 1 ? new Response(null, { status: 410 }) : undefined));
  assert.ok(r.take !== null && r.take < 2500, `${r.take}`);
});
