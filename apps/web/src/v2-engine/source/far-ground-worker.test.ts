// #10197: the page's worker (worker.ts) on the stream of a large world, whose ground is in files of its own (far-ground.ts):
// the ground's node names its sheets in place of tiles, the ground from afar is here before the first picture, a square
// wanted is read beside the parts of the generation being played, a part that changes the ground brings the changed sheet,
// and a ground whose files are not there keeps no picture. The worker runs here on a stand-in for the replica's WASM.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { encode } from 'cborg';
import { decode } from './profile.ts';
import { PERIOD_US } from './clock.ts';
import type { GroundMsg } from './far-ground.ts';
import type { NodeRec, PartRec } from './source.ts';

const work = mkdtempSync(join(tmpdir(), 'v2-far-ground-'));
after(() => rmSync(work, { recursive: true, force: true }));

// The stand-in: a part `n:version` changes the ground's node; the node as it is at each version is `globalThis.farNode(version)`.
// A sheet's file is the JSON of its squares, a square's the words `<x>,<z>`; each names the hash it was asked for.
const fake = join(work, 'replica.mjs');
writeFileSync(fake, `
const text = (b) => new TextDecoder().decode(b), hex = (b) => Buffer.from(b).toString('hex');
export default async function init() {}
export const readPointer = (b) => text(b);
export class StreamPlayer {
  static fromBaseline(h, b) { const p = new StreamPlayer(); p.v = b[b.length - 1]; return p; }
  constructor() { this.n = 0; this.v = 0; }
  next() { return BigInt(this.n); }
  play(b) {
    const [k, v] = text(b).split(':').map(Number);
    if (k !== this.n) throw new Error('stream-gap');
    this.n++; this.v = v;
    return JSON.stringify({ number: k, from: k * ${PERIOD_US}, to: (k + 1) * ${PERIOD_US}, version: v, hash: true });
  }
  playDeferred(b) { return this.play(b); }
  verify() {}
  query(q) { return globalThis.farQuery(q, this.v); }
  snapshot() { return globalThis.farSnapshot(this.v); }
  samples() { return '[]'; }
  events() { return new Uint8Array([0x80]); }
  publicHash() { return 'd' + this.v; }
  cross(g, d) { if (d !== 'd' + this.v) throw new Error('stream-handoff-state'); this.n = 0; }
  free() {}
}
export function groundSheet(x, z, hash, file) {
  const f = JSON.parse(text(file));
  if (f.x !== x || f.z !== z || f.hash !== hex(hash)) throw new Error('ground-file');
  return { heights: () => new Int32Array([1]), slopeX: () => new Int16Array(1), slopeZ: () => new Int16Array(1), steepest: () => new Uint8Array(1),
    lowest: () => new Int32Array(1), highest: () => new Int32Array(1), classes: () => new Uint8Array(1), squares: () => JSON.stringify(f.squares), free() {} };
}
export function groundSquare(id, x, z, hash, file) {
  if (text(file) !== x + ',' + z + ',' + hex(hash)) throw new Error('ground-file');
  globalThis.farAskedFor = hex(id);
  return new Uint8Array([0x81, 0x84, 0x00, 0x01, 0x41, 7, 0x41, 9]);   // [[0, 1, h'07', h'09']]
}
`);
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(fake).href, shortCircuit: true } : next(s, c)) });

const sha = (what: string) => createHash('sha256').update(what).digest('hex');
const id: [Uint8Array, number] = [new Uint8Array(16).fill(3), 7], GROUND = `${'03'.repeat(16)}.7`;
type Square = [number, number, string, number, number];
/** The ground at a version: one sheet, whose square (1, 0) is another from version 10 on. */
const squaresAt = (v: number): Square[] => [[0, 0, sha('q0'), 5, 0], [1, 0, sha(v < 10 ? 'q1' : 'q1 dug'), 5, 0]];
const sheetAt = (v: number) => { const squares = squaresAt(v), hash = sha(JSON.stringify(squares)); return { hash, file: JSON.stringify({ x: 0, z: 0, hash, squares }) }; };
const nodeAt = (v: number) => new Map<number, unknown>([[1, id], [2, 'eden:ground@1'],
  [6, new Map<number, unknown>([[24, 64_000], [25, new Map<number, unknown>([[1, 1], [2, [[0, 0, Buffer.from(sheetAt(v).hash, 'hex'), 9]]], [3, [0, -64, 512, 192]]])], [103, 'souls:desert']])],
  [7, new Map<number, unknown>([[2, [0, 0, 0]], [3, [1 << 30, 0, 0, 0]]])]]);
/** Two places, one of them the world's bounds (field 20: what it is made from). */
const place = (n: number, from: string) => new Map<number, unknown>([[1, [new Uint8Array(16).fill(3), n]], [2, 'eden:place@1'], [6, new Map<number, unknown>([[20, from]])]]);
Object.assign(globalThis, {
  farSnapshot: (v: number) => encode([nodeAt(v), place(8, 'eden:extent'), place(9, 'eden:garden')]),
  // query 5: what changed above a version (above 0: every node, as the baseline gave each one its version); 1 and 7: a node, or several, as they are
  farQuery: (q: Uint8Array, v: number) => {
    const m = decode(q) as Map<number, unknown>, arg = m.get(2);
    if (m.get(1) === 5) return encode(arg === 0 ? [[id, v], [[id[0], 8], 1], [[id[0], 9], 1]] : [[id, v]]);
    if (m.get(1) === 7) return encode((arg as [Uint8Array, number][]).map(([, n]) => (n === 8 ? place(8, 'eden:extent') : n === 9 ? place(9, 'eden:garden') : nodeAt(v))));
    return encode(nodeAt(v));
  },
});

type Gen = { id: string; first: number; count: number };
const baselineOf = (first: number) => encode(new Map<number, unknown>([[1, 4], [3, new Map([[1, first]])]]));
const gen = (first: number, count: number): Gen => ({ id: createHash('sha256').update(baselineOf(first)).digest('hex'), first, count });
const pointerOf = (g: Gen, newest: number, from?: Gen) => JSON.stringify({
  newest, newestTo: (newest + 1) * PERIOD_US, period: PERIOD_US, anchorWorld: (newest + 1) * PERIOD_US, anchorWallMs: Date.now(), header: 'h', baseline: g.id, generation: g.id,
  ...(from ? { legacyVersion: from.first + from.count, legacyNext: from.count, legacyHash: `d${from.first + from.count}`, handoffFrom: from.id } : {}),
});
type Told = { t: 'ground'; g: GroundMsg } | { t: 'snapshot'; s: { nodes: NodeRec[] } } | { t: 'part'; p: PartRec } | { t: 'error'; message: string } | { t: 'pointer' } | { t: 'format' };

/** A page on a stream: `step` moves the stream's pointer and lets the worker read it, `want` asks for squares. */
async function page(gens: Gen[], first: string, absent: (file: string) => boolean = () => false) {
  const fetched: string[] = [], told: Told[] = [], polls: (() => Promise<void>)[] = [];
  const host = `f${Math.random().toString(36).slice(2)}.stream.example.invalid`;
  let pointer = first;
  const file = (path: string): Uint8Array | string | null => {
    if (path === '/a/b/c/d/pointer') return pointer;
    if (path === '/a/headers/h') return 'header';
    for (const g of gens) {
      const dir = `/a/b/c/d/g/${g.id}/`;
      if (!path.startsWith(dir)) continue;
      const name = path.slice(dir.length);
      if (name === 'baseline') return baselineOf(g.first);
      if (/^\d+$/.test(name) && Number(name) < g.count) return `${name}:${g.first + Number(name) + 1}`;
      if (!name.startsWith('f/') || absent(name)) return null;
      const hash = name.slice(2);
      for (const v of [0, 10]) {
        if (sheetAt(v).hash === hash) return sheetAt(v).file;
        for (const [x, z, h] of squaresAt(v)) if (h === hash) return `${x},${z},${h}`;
      }
    }
    return null;
  };
  const before = { fetch: globalThis.fetch, setInterval: globalThis.setInterval, self: (globalThis as { self?: unknown }).self };
  globalThis.fetch = (async (input: string | URL) => {
    const url = new URL(String(input));
    if (url.host !== host) return new Response(null, { status: 403 });
    fetched.push(url.pathname.slice('/a/b/c/d/'.length));
    const body = file(url.pathname);
    return body === null ? new Response(null, { status: 404 }) : new Response(body as BodyInit);
  }) as typeof fetch;
  (globalThis as { setInterval: unknown }).setInterval = (fn: () => Promise<void>) => (polls.push(fn), 1);
  const self = { onmessage: null as unknown as (e: unknown) => void, postMessage: (m: Told) => told.push(m) };
  (globalThis as { self?: unknown }).self = self;
  await import(new URL(`./worker.ts?far-${Math.random()}`, import.meta.url).href);
  self.onmessage({ data: { stream: `https://${host}/a/b/c/d/` } });
  const settled = () => new Promise((r) => setTimeout(r, 30));
  for (const until = Date.now() + 10_000; !polls.length && Date.now() < until;) await settled();
  return {
    fetched, told, settled,
    step: async (p: string) => { pointer = p; await polls[0]!(); await settled(); },
    want: async (squares: [number, number][]) => { self.onmessage({ data: { want: squares } }); await settled(); },
    grounds: () => told.flatMap((m) => (m.t === 'ground' ? [m.g] : [])),
    errors: () => told.flatMap((m) => (m.t === 'error' ? [m.message] : [])),
    end: () => { globalThis.fetch = before.fetch; globalThis.setInterval = before.setInterval; (globalThis as { self?: unknown }).self = before.self; },
  };
}

test('a large ground comes from afar with the first picture, its squares as they are wanted, and an edit as what it changed', async () => {
  const a = gen(0, 10), b = gen(10, 2);
  const w = await page([a, b], pointerOf(a, 2));
  try {
    assert.deepEqual(w.errors(), []);
    const first = w.told.filter((m) => m.t === 'ground' || m.t === 'snapshot');
    assert.deepEqual(first.map((m) => m.t), ['ground', 'snapshot'], 'the sheet, then the picture');
    const ground = (first[1] as { s: { nodes: NodeRec[] } }).s.nodes[0]!;
    assert.equal(ground.tiles, undefined);
    assert.deepEqual(ground.far, [{ x: 0, z: 0, hash: sheetAt(0).hash, bytes: 9 }]);
    assert.deepEqual(ground.farBox, [0, -64, 512, 192], 'how far the ground goes');
    assert.equal(ground.groundPalette, 'souls:desert');
    assert.deepEqual((first[1] as { s: { nodes: NodeRec[] } }).s.nodes.map((n) => n.bounds), [undefined, true, undefined], 'which place says the bounds');
    await w.want([[1, 0]]);
    const square = w.grounds().at(-1)!;
    assert.deepEqual(square, { t: 'square', ground: GROUND, x: 1, z: 0, hash: sha('q1'), tiles: [[0, 1, new Uint8Array([7]), new Uint8Array([9])]] });
    assert.equal((globalThis as { farAskedFor?: string }).farAskedFor, Buffer.from(encode(id)).toString('hex'), "the ground's own id");
    // part 9 digs in square (1, 0)
    await w.step(pointerOf(a, 9));
    const [sheets, dug] = w.grounds().slice(-2);
    assert.ok(sheets!.t === 'sheets' && dug!.t === 'square');
    assert.deepEqual(sheets.sheets.map((s) => [s.hash, s.changed]), [[sheetAt(10).hash, [[1, 0]]]]);
    assert.equal(dug.hash, sha('q1 dug'));
    // in the next generation a square is read beside that one's parts
    await w.step(pointerOf(b, 1, a));
    await w.want([[1, 0], [0, 0]]);
    assert.ok(w.fetched.includes(`g/${b.id}/f/${sha('q0')}`));
    assert.deepEqual(w.fetched.filter((f) => f.endsWith(sha('q1 dug'))), [`g/${a.id}/f/${sha('q1 dug')}`], 'what the page has is not read again');
    assert.deepEqual(w.errors(), []);
  } finally { w.end(); }
});

test('ground whose files are not there is said, and the picture and the parts come without it', async () => {
  const a = gen(0, 3);
  const w = await page([a], pointerOf(a, 2), () => true);
  try {
    assert.deepEqual(w.errors(), [], 'a missing file is no fault of the stream');
    assert.deepEqual(w.told.flatMap((m) => (m.t === 'part' ? [m.p.number] : [])), [0, 1, 2]);
    assert.equal(w.told.filter((m) => m.t === 'snapshot').length, 1);
    assert.deepEqual(w.grounds(), [{ t: 'late', ground: GROUND, what: 'sheet', x: 0, z: 0, tries: 1, why: 'not there' }]);
  } finally { w.end(); }
});
