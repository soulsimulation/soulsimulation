// #10941: the worker hands the camera the world's words on starts and ends (`told`). The page's main thread is given no more about
// people than the camera needs: nothing of how a private talk began or ended, nor why an offer was over. All else the worker posts
// is what it posts with this reader taken out.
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
import type { PartRec } from './source.ts';
import { toldOf, ToldRows, type Told, type Wrote } from './told-record.ts';

const id = (n: number): [Uint8Array, number] => [new Uint8Array(16).fill(1), n], key = (n: number) => `${'01'.repeat(16)}.${n}`;
const F = (o: Record<number, unknown>) => new Map(Object.entries(o).map(([k, v]) => [Number(k), v])), bytes = (s: string) => new TextEncoder().encode(s);
const NOW = Date.now(), WORDS = id(90), ANN = 1, BO = 2, TALK = 30;
const move = { 1: id(ANN), 2: bytes('souls:wave'), 3: 1, 4: [bytes('souls:hand-left')], 5: id(BO), 6: bytes('souls:argument'), 7: 400_000, 8: [600_000, 900_000] };
/** A part's events, `[name, node, µs, fields]`, as the world writes them (happenings.test.ts names the Rust code). */
type Ev = [string, number, number, Map<number, unknown>];
const EVENTS: Ev[] = [
  ['souls:move-started', 0, 100_000, F({ 1: id(BO), 3: [0, 0, 0], 4: id(0), 5: 0, 6: id(ANN) })],
  ['souls:act-deadline', 0, 400_000, F({ 1: id(ANN), 5: 10_600_000 })],
  ['souls:form-started', ANN, 400_000, F({ 1: 7, 2: id(ANN) })],
  ['souls:form-move', ANN, 400_000, F({ 1: 7, 2: id(ANN), 3: F(move) })],
  ['souls:said', ANN, 410_000, F({ 1: F({ 21: WORDS }), 2: 5000, 4: 3_500_000, 5: id(BO) })],
  ['souls:said-privately', BO, 420_000, F({ 1: id(TALK), 3: [id(ANN)] })],
  ['souls:effect', ANN, 430_000, F({ 1: 1 })],
  ['souls:form-ended', ANN, 450_000, F({ 1: 7, 2: id(ANN), 3: bytes('souls:left') })],
  ['souls:move-ended', 0, 460_000, F({ 1: id(BO), 2: bytes('goal-unreachable'), 7: 900, 8: bytes('what stood in its way') })],
];

const work = mkdtempSync(join(tmpdir(), 'v2-told-'));
after(() => rmSync(work, { recursive: true, force: true }));
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
export default async function init() {}
export const readPointer = (b) => new TextDecoder().decode(b);
export class StreamPlayer {
  static fromBaseline() { return new StreamPlayer(); }
  constructor() { this.n = 0; }
  next() { return BigInt(this.n); }
  play() { const k = this.n++; return JSON.stringify({ number: k, from: k * ${PERIOD_US}, to: (k + 1) * ${PERIOD_US}, version: k + 1, hash: true }); }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query() { return new Uint8Array([0x80]); }
  snapshot() { return new Uint8Array([0x80]); }
  samples() { return '[]'; }
  events() { return globalThis.__told[this.n - 1] ?? new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`);
// the reader taken out, for a worker opened as `?without`
const none = join(work, 'none.mjs');
writeFileSync(none, 'export const toldOf = () => null; export class ToldParts { add() {} next() {} take() { return null; } }');
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true }
  : s === './told-record.ts' && c.parentURL?.endsWith('?without') ? { url: pathToFileURL(none).href, shortCircuit: true } : next(s, c)) });

/** Every message the worker opened as `?as` posts while it plays two parts with these events. */
async function posts(as: string, events: Ev[][]): Promise<{ t: string; p?: PartRec }[]> {
  const url = new URL(`./worker.ts?${as}`, import.meta.url).href;
  const g = globalThis as unknown as Record<string, unknown>, out: { t: string; p?: PartRec }[] = [];
  g.__told = events.map((part) => encode(part.map(([name, n, at, fields], i) => F({ 1: name, 2: fields, 3: id(n), 4: at, 5: i }))));
  const baseline = encode(new Map([[3, new Map([[1, 0]])]])), generation = createHash('sha256').update(baseline).digest('hex'), g0 = `/a/b/c/d/g/${generation}/`;
  const pointer = JSON.stringify({ newest: 1, newestTo: 2 * PERIOD_US, period: PERIOD_US, anchorWorld: 2 * PERIOD_US, anchorWallMs: NOW, header: 'h', baseline: generation, generation });
  const files: Record<string, BodyInit> = { '/a/b/c/d/pointer': pointer, '/a/headers/h': 'header', [`${g0}baseline`]: baseline, [`${g0}baseline.text`]: encode([]), [`${g0}0`]: '0', [`${g0}1`]: '1', [`${g0}0.text`]: encode([[WORDS, bytes('hello Bo')]]), [`${g0}1.text`]: encode([]) };
  const before = { fetch: globalThis.fetch, setInterval: globalThis.setInterval, self: g.self };
  try {
    globalThis.fetch = (async (input: string | URL) => { const b = files[new URL(String(input)).pathname]; return b === undefined ? new Response(null, { status: 404 }) : new Response(b); }) as typeof fetch;
    (globalThis as { setInterval: unknown }).setInterval = () => 1;
    g.self = { onmessage: null, postMessage: (m: { t: string; p?: PartRec }) => out.push(structuredClone(m)) };
    await import(url);
    (g.self as { onmessage: (e: unknown) => void }).onmessage({ data: { stream: 'https://stream.example.invalid/a/b/c/d/' } });
    for (const until = Date.now() + 10_000; out.filter((m) => m.t === 'part').length < 2 && Date.now() < until;) await new Promise((r) => setTimeout(r, 5));
  } finally { globalThis.fetch = before.fetch; globalThis.setInterval = before.setInterval; g.self = before.self; }
  return out;
}

test('a part has what it had, and `told` beside it; no message comes more, or in another order', async () => {
  const all = await posts('told', [EVENTS]), parts = all.flatMap((m) => (m.t === 'part' ? [m.p!] : []));
  assert.deepEqual(all.map((m) => m.t).filter((t) => t === 'part' || t === 'snapshot' || t === 'error').slice(0, 3), ['snapshot', 'part', 'part']);
  const { told, happened, carryError, ...was } = parts[0]!; // (the stand-in's part files hold no entries: what is read from their bytes says nothing here)
  assert.deepEqual(was, {
    nodes: [], removed: [], samples: [], number: 0, from: 0, to: PERIOD_US, hash: true, carryChanges: [],
    said: [{ speaker: key(ANN), at: 410_000, length: 3_500_000, reach: 5000, ref: was.said![0]!.ref, words: 'hello Bo' },
      { speaker: key(BO), at: 420_000, length: 0, reach: 0, ref: `private:${key(TALK)}`, words: null, private: { conversation: key(TALK), members: [key(ANN)] } }],
    moves: [{ run: '7', body: key(ANN), name: 'souls:wave', start: 400_000, ends: [600_000, 900_000], target: key(BO), limbs: ['souls:hand-left'], contact: 'souls:argument' }],
    runEnds: [{ body: key(ANN), at: 450_000, how: 'souls:left', run: '7' }],
  });
  assert.deepEqual(told!.map((e) => e.t), ['walk', 'due', 'act', 'move', 'said', 'private', 'acted', 'walked'], 'in the order they were written, each once');
  assert.deepEqual(parts[1]!.told, []);
  // the same stream, read by the same worker with the reader taken out
  const without = await posts('without', [EVENTS]), bare = (l: typeof all) => l.map((m) => (m.p ? { ...m, p: { ...m.p, told: [] } } : m));
  assert.deepEqual(bare(all), bare(without));
});

/** A private talk asked for, begun and ended, one asked for in vain, and two offers of a dance: one declined, one never answered. */
const talk = 'souls:conversation@12', dance = 'souls:dance@34', ASK = 40, LATE = 41, CY = 3;
const offer = (n: number, at: number, kind: string, asked: number[], until: number): Ev => ['souls:offer', 0, at, F({ 1: id(n), 2: kind, 3: asked.map(id), 4: until, 5: id(ANN) })];
const PEOPLE: Ev[][] = [[
  offer(TALK, 111_111, talk, [BO], 60_111_111),
  ['souls:activity-proposed', 0, 111_112, F({})],
  ['souls:activity-joined', TALK, 122_222, F({ 1: id(TALK) })],
  ['souls:activity-started', TALK, 133_333, F({})],
  ['souls:said-privately', BO, 144_444, F({ 1: id(TALK), 3: [id(ANN)] })],
  offer(ASK, 200_000, dance, [BO], 20_200_000),
  ['souls:offer-declined', ASK, 210_000, F({ 1: id(ASK), 2: id(ANN), 3: [id(BO)] })],
  offer(LATE, 220_000, dance, [CY], 30_440_000),
  ['souls:offer-lapsed', LATE, 440_000, F({ 1: id(LATE), 2: id(ANN), 3: [id(CY)] })],
], [
  ['souls:activity-left', TALK, 655_555, F({})],
  ['souls:activity-ended', ANN, 666_666, F({ 1: id(TALK), 2: 'souls:thing-gone' })],
  offer(TALK + 1, 677_777, talk, [CY], 60_677_777),
  ['souls:offer-declined', TALK + 1, 688_888, F({ 1: id(TALK + 1), 2: id(ANN), 3: [id(CY)] })],
]];

test('no message of the worker says when a private talk began or ended, who asked for it, or why an offer was over', async () => {
  const all = await posts('people', PEOPLE), told = all.flatMap((m) => m.p?.told ?? []);
  assert.deepEqual(all.filter((m) => m.t === 'error'), []);
  const said = JSON.stringify(all, (_, v) => (typeof v === 'bigint' ? Number(v) : v));
  assert.ok(!said.includes('"until"') && !said.includes('20200000') && !said.includes('30440000'), 'till when an offer could be answered');
  // every time of the talk but its single turn's, the words for an offer's end, and the kind of the talk
  for (const no of [111_111, 60_111_111, 111_112, 122_222, 133_333, 655_555, 666_666, 677_777, 60_677_777, 688_888, 'souls:conversation', 'declined', 'lapsed', 'thing-gone', key(TALK + 1)]) assert.ok(!said.includes(String(no)), String(no));
  assert.deepEqual(told, [
    { t: 'private', at: 144_444, body: key(BO), talk: key(TALK), members: [key(ANN)] },
    { t: 'offer', at: 200_000, offer: key(ASK), kind: dance, by: key(ANN), asked: [key(BO)], thing: null },
    { t: 'over', at: 210_000, offer: key(ASK) },
    { t: 'offer', at: 220_000, offer: key(LATE), kind: dance, by: key(ANN), asked: [key(CY)], thing: null },
    { t: 'over', at: 440_000, offer: key(LATE) },
  ]);
  assert.deepEqual(all.flatMap((m) => m.p?.said ?? []).map((x) => [x.at, x.length, x.words]), [[144_444, 0, null]], 'the single turn, as before');
});

test('an offer is over once nobody may still answer; an activity whose kind is not known tells nothing', () => {
  const at = 5, ask: Wrote = { t: 'offer', at, offer: 'o', kind: dance, by: 'a', asked: ['b', 'c'], until: 90, thing: null, group: true };
  const no = (who: string): Wrote => ({ t: 'declined', at, offer: 'o', bodies: [who], pair: null }), yes = (until: number | null): Wrote => ({ t: 'joined', at, activity: 'o', offer: 'o', until });
  const kinds = (wrote: Wrote[], known: Record<string, string> = {}, nodes: { id: string; kind: string; crewMembers?: [] }[] = []) => new ToldRows().rows(wrote, nodes, (n) => known[n], at).map((r: Told) => r.t);
  assert.deepEqual([kinds([ask, no('b')]), kinds([ask, no('b'), no('c')]), kinds([ask, no('b'), yes(null)]), kinds([ask, yes(99)]), kinds([ask, yes(null)])],
    [['offer'], ['offer', 'over'], ['offer', 'joined', 'over'], ['offer', 'joined'], ['offer', 'joined', 'over']]);
  const started: Wrote = { t: 'started', at, activity: 'x' }, made: Wrote = { t: 'proposed', at, place: 'g' };
  assert.deepEqual([kinds([started]), kinds([started], { x: talk }), kinds([started], { x: dance }), kinds([started], {}, [{ id: 'x', kind: talk }])], [[], [], ['started'], []]);
  // one whose end was in a part this page passed over
  const kept = new ToldRows(), late = (to: number) => kept.rows([], [], () => undefined, to);
  kept.rows([ask], [], () => undefined, at);
  assert.deepEqual([late(1_000_000), late(1_000_091), late(2_000_000)], [[], [{ t: 'over', at: 1_000_091, offer: 'o' }], []]);
  const node = (id: string, kind: string) => ({ id, kind, crewMembers: [] as [] });
  assert.deepEqual([kinds([made]), kinds([made], {}, [node('x', dance)]), kinds([made], {}, [node('x', dance), node('y', talk)])], [[], ['proposed'], []]);
});

test('of each event only what is named is passed: no words, no length of a private turn, not what stood in the way', () => {
  const row = (name: string, fields = EVENTS.find((e) => e[0] === `souls:${name}`)![3]) => toldOf(`souls:${name}`, fields, id(ANN), 5);
  assert.deepEqual(row('said'), { t: 'said', at: 5, body: key(ANN), length: 3_500_000, reach: 5000, to: key(BO), heard: [] });
  // a world that wrote a private turn's words or length by mistake: the page's camera would still not hear of them
  assert.deepEqual(row('said-privately', F({ 1: id(TALK), 3: [id(BO)], 2: 5000, 4: 3_500_000, 21: WORDS })), { t: 'private', at: 5, body: key(ANN), talk: key(TALK), members: [key(BO)] });
  assert.deepEqual(row('move-ended'), { t: 'walked', at: 5, body: key(BO), how: 'goal-unreachable', short: 900 });
  assert.deepEqual([toldOf('souls:act-ended', F({}), id(ANN), 5), toldOf('souls:constructor', F({}), id(ANN), 5), toldOf(7, null, null, 5), row('form-ended', F({ 1: 7 }))], [null, null, null, null]);
});
