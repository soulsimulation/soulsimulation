// #10941: the worker hands the camera the world's words on starts and ends (`told`). A viewer's page learns nothing by it that the
// stream did not hand it before, and all else the worker posts is what it posted before the field came, message for message.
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
import { toldOf } from './told-record.ts';

const id = (n: number): [Uint8Array, number] => [new Uint8Array(16).fill(1), n], key = (n: number) => `${'01'.repeat(16)}.${n}`;
const F = (o: Record<number, unknown>) => new Map(Object.entries(o).map(([k, v]) => [Number(k), v])), bytes = (s: string) => new TextEncoder().encode(s);
const WORDS = id(90), ANN = 1, BO = 2, TALK = 30;
const move = { 1: id(ANN), 2: bytes('souls:wave'), 3: 1, 4: [bytes('souls:hand-left')], 5: id(BO), 6: bytes('souls:argument'), 7: 400_000, 8: [600_000, 900_000] };
/** A part's events, `[name, node, µs, fields]`, as the world writes them (happenings.test.ts names the Rust code). */
const EVENTS: [string, number, number, Map<number, unknown>][] = [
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
  events() { return this.n === 1 ? globalThis.__told : new Uint8Array([0x80]); }
  publicHash() { return ''; }
  free() {}
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

/** Every message the worker at `url` posts while it plays two parts, the first with EVENTS. */
async function posts(url: string): Promise<{ t: string; p?: PartRec }[]> {
  const g = globalThis as unknown as Record<string, unknown>, out: { t: string; p?: PartRec }[] = [];
  g.__told = encode(EVENTS.map(([name, n, at, fields], i) => F({ 1: name, 2: fields, 3: id(n), 4: at, 5: i })));
  const baseline = encode(new Map([[3, new Map([[1, 0]])]])), generation = createHash('sha256').update(baseline).digest('hex'), g0 = `/a/b/c/d/g/${generation}/`;
  const pointer = JSON.stringify({ newest: 1, newestTo: 2 * PERIOD_US, period: PERIOD_US, anchorWorld: 2 * PERIOD_US, anchorWallMs: Date.now(), header: 'h', baseline: generation, generation });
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
  const all = await posts(new URL('./worker.ts?told', import.meta.url).href), parts = all.flatMap((m) => (m.t === 'part' ? [m.p!] : []));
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
});

test('of each event only what is named is passed: no words, no length of a private turn, not what stood in the way', () => {
  const row = (name: string, fields = EVENTS.find((e) => e[0] === `souls:${name}`)![3]) => toldOf(`souls:${name}`, fields, id(ANN), 5);
  assert.deepEqual(row('said'), { t: 'said', at: 5, body: key(ANN), length: 3_500_000, reach: 5000, to: key(BO), heard: [] });
  // a world that wrote a private turn's words or length by mistake: the page's camera would still not hear of them
  assert.deepEqual(row('said-privately', F({ 1: id(TALK), 3: [id(BO)], 2: 5000, 4: 3_500_000, 21: WORDS })), { t: 'private', at: 5, body: key(ANN), talk: key(TALK), members: [key(BO)] });
  assert.deepEqual(row('move-ended'), { t: 'walked', at: 5, body: key(BO), how: 'goal-unreachable', short: 900 });
  assert.deepEqual([toldOf('souls:act-ended', F({}), id(ANN), 5), toldOf('souls:constructor', F({}), id(ANN), 5), toldOf(7, null, null, 5), row('form-ended', F({ 1: 7 }))], [null, null, null, null]);
});
