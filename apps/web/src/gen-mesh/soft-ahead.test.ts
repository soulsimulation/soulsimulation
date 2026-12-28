// #10723: soft grounds laid beside the page. The real worker file runs in a Node worker, over the browser's own clone and transfer.
// No row compares or prints a geometry (Node's message for one that differs takes gigabytes): bytes are compared, and the rows say yes or no.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Worker as Thread } from 'node:worker_threads';
import * as THREE from 'three';
import { TILE_M, Terrain, emptyGround, tileKey, type Ground } from '../../../../packages/ground/src/index.ts';
import { ALL_CELLS, HELD_BYTES, clearSoftAhead, softAhead, takeSoft } from './soft-ahead.ts';
import { LAND_M, LAY_CELLS, landKey, laySoft, softCells, type SoftLay } from './soft-lay.ts';
import { runSteps } from './registry.ts';

const hills: Ground = { ...emptyGround(300), landforms: [{ id: 'h', kind: 'bump', c: [40, 20], r: 90, h: 14, peak: 1 }] as unknown as Ground['landforms'] };
const hill = new Terrain(hills);
/** A land drawn from its stream: tiles of its own, and a recipe that knows no hill (scene-offer.ts fixTerrain). */
const streamed = (own = hill) => Object.assign(new Terrain(emptyGround(300)), { tile: (x: number, z: number) => own.tile(x, z) });
const lays: SoftLay[] = [
  { poly: [[-120, -90], [130, -70], [110, 100], [-80, 120], [-140, 10]], fade: 24, whole: '', out: '', end: null },
  { poly: [[-200, 150], [200, 150], [200, 260], [-200, 240]], fade: 9, whole: 'n', out: 'e', end: null },
  { poly: [[0, 0], [2, 0.3], [40, 3], [39, 5], [1, 2]], fade: 1.5, whole: '', out: '', end: [[[-50, -50], [60, -50]]] },
  { poly: [[0, 0], [30, 0], [30, 30], [0, 30], [0, 0], [-60, -5], [-60, -40], [-5, -40]], fade: 5, whole: '', out: '', end: null }];
const bytes = (a?: ArrayLike<number> | null) => { const v = a as Float32Array | undefined; return v ? Buffer.from(v.buffer, v.byteOffset, v.byteLength) : Buffer.alloc(0); };
/** Which of its numbers differ, by name. */
const differs = (a: THREE.BufferGeometry, b: THREE.BufferGeometry) => [...['position', 'normal', 'color'].filter((k) => !bytes(a.attributes[k].array).equals(bytes(b.attributes[k].array))), ...(bytes(a.index?.array).equals(bytes(b.index?.array)) ? [] : ['index']), ...(a.boundingBox!.equals(b.boundingBox!) && a.boundingSphere!.radius === b.boundingSphere!.radius ? [] : ['bounds'])];
const here = (lay: SoftLay, t = hill) => runSteps(laySoft(lay, (x, z) => t.sample(x, z))).made()!;
const there = (lay: SoftLay, t: Terrain) => { const g = takeSoft(lay, t); return g !== null; };

/** A browser's Worker, on a Node thread that runs the file it is given. */
class Beside {
  static all: Beside[] = []; onmessage: ((e: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null; gone = false; private t: Thread;
  constructor(url: URL) {
    Beside.all.push(this);
    this.t = new Thread(`const { parentPort } = require('node:worker_threads'), early = []; let to = (d) => early.push(d); parentPort.on('message', (d) => to(d));
      globalThis.self = { postMessage(m, t = []) { parentPort.postMessage(m, t); } }; import(${JSON.stringify(url.href)}).then(() => { to = (data) => self.onmessage({ data }); early.forEach(to); });`, { eval: true, resourceLimits: { maxOldGenerationSizeMb: 300 } });
    this.t.on('message', (data) => this.onmessage?.({ data })); this.t.on('error', () => this.onerror?.());
  }
  postMessage(m: unknown) { this.t.postMessage(m); }
  terminate() { this.gone = true; void this.t.terminate(); }
}
/** One that answers by itself: with what `reply` gives for a ground, or not at all. */
const fake = (reply: (m: { id?: number; lay?: SoftLay }) => unknown) => class { static made = 0; onmessage: ((e: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null;
  constructor() { (this.constructor as unknown as { made: number }).made++; } postMessage(m: { id?: number; lay?: SoftLay }) { const data = reply(m); if (data === 'error') queueMicrotask(() => this.onerror?.()); else if (data) queueMicrotask(() => this.onmessage?.({ data })); } terminate() { /* nothing */ } };
const withWorker = async (W: unknown, run: () => Promise<void> | void) => { const was = globalThis.Worker; globalThis.Worker = W as typeof Worker; try { await run(); } finally { clearSoftAhead(); globalThis.Worker = was; } };

test('what the workers lay is, to the bit, what the page would lay; taken once; the workers go with the first build', { timeout: 60_000 }, () => withWorker(Beside, async () => {
  assert.equal(LAND_M, TILE_M); assert.equal(landKey(-3, 7), tileKey(-3, 7));
  const land = streamed(), all = lays.map((lay) => softAhead(lay, land)); assert.ok(all.every((p) => p !== null)); assert.equal(Beside.all.length, 2); await Promise.all(all);
  for (const lay of lays) { const g = takeSoft(lay, land); assert.ok(g !== null, 'ready'); assert.deepEqual(differs(g, here(lay)), []); assert.equal(there(lay, land), false, 'once'); }
  const ys = here(lays[0]).attributes.position; let top = 0; for (let i = 0; i < ys.count; i++) top = Math.max(top, ys.getY(i)); assert.ok(ys.count > 1000 && top > 5, 'on the hill, not under it');
  // another land: other workers, nothing of the old one is left over, and nothing laid on one is taken for the other
  await softAhead(lays[0], land); const flat = streamed(new Terrain(emptyGround(300))); assert.equal(there(lays[0], flat), false, 'the page has another land by now');
  const p = softAhead(lays[1], flat); assert.equal(there(lays[0], land), false); assert.deepEqual(Beside.all.map((w) => w.gone), [true, true, false, false]); await p; assert.equal(there(lays[1], flat), true);
  void softAhead(lays[2], flat); clearSoftAhead(); assert.ok(Beside.all.every((w) => w.gone));
}));

test('only a land with tiles of its own is asked for, and each tile goes to a worker once', async () => {
  const sent: string[][] = [[], []]; let n = 0; const W = fake((m) => (m.id === undefined ? null : { id: m.id, out: null }));
  class Seen extends W { private at = n++; override postMessage(m: { id?: number; tiles?: [string, unknown][] }) { for (const [k] of m.tiles ?? []) sent[this.at].push(k); super.postMessage(m); } }
  await withWorker(Seen, async () => {
    assert.equal(softAhead(lays[0], hill) === null, true, 'a recipe'); assert.equal(softAhead(lays[0], Object.assign(streamed(), { sample: () => 3 })) === null, true, 'a large world has heights that are in no tile'); assert.equal(n, 0);
    const land = streamed(); await Promise.all([...lays, ...lays].map((lay) => softAhead(lay, land)));
  });
  for (const s of sent) { assert.ok(s.length > 5); assert.equal(new Set(s).size, s.length); }
});

test('what is laid beside the page is bounded: one ground, all of them, and what waits to be taken', async () => {
  const square = (side: number, at = 0): SoftLay => ({ poly: [[at, 0], [at + side, 0], [at + side, side], [at, side]], fade: 9, whole: '', out: '', end: null }), W = fake((m) => (m.id === undefined ? null : { id: m.id, out: null }));
  assert.ok(softCells(square(1000).poly) > 250_000 && softCells(square(1000).poly) < 252_000); for (const bad of [[], [[0, 0], [1, 1]], [[0, 0], [NaN, 1], [1, 0]], [[0, 0], [Infinity, 0], [1, 1]]]) assert.equal(softCells(bad as [number, number][]), Infinity);
  await withWorker(W, async () => {
    const land = streamed(new Terrain(emptyGround(300))); assert.ok(softCells(square(1600).poly) > LAY_CELLS); assert.equal(softAhead(square(1600), land) === null, true); assert.equal(softAhead({ ...square(1), poly: [[0, 0], [Infinity, 0], [1, 1]] }, land) === null, true); assert.equal(W.made, 0, 'not even a worker');
    const some = Array.from({ length: 30 }, (_, i) => softAhead(square(1000, i), land)).filter((p) => p !== null); assert.equal(some.length, Math.floor(ALL_CELLS / softCells(square(1000).poly))); await Promise.all(some);
  });
  const part = () => new Float32Array(HELD_BYTES / 4 / 3 / 2.5); await withWorker(fake((m) => (m.id === undefined ? null : { id: m.id, out: { position: part(), normal: part(), color: part(), index: null } })), async () => {
    const land = streamed(), some = lays.map((lay) => softAhead(lay, land)); await Promise.all(some); assert.deepEqual(lays.map((lay) => there(lay, land)), [true, true, false, false], 'two and a half fit');
    await softAhead(lays[2], land); assert.equal(there(lays[2], land), true, 'room again once they are taken');
  });
  let rows = 0; assert.throws(() => { for (const _ of laySoft(lays[0], (x, z) => hill.sample(x, z), 500)) rows++; }, /more triangles/); assert.ok(rows > 0 && rows < 60, 'stopped on the way');
});

test('where a worker fails nothing waits for it, and the page lays the ground itself', { timeout: 20_000 }, async () => {
  const land = streamed(); await withWorker(fake((m) => (m.id === undefined ? null : { id: m.id, out: null })), async () => { await softAhead(lays[0], land); assert.equal(there(lays[0], land), false); });
  let over = false; await withWorker(fake(() => null), async () => { const p = softAhead(lays[0], land)!.then(() => { over = true; }); clearSoftAhead(); await p; }); assert.ok(over, 'a build that ends lets go of all who wait');
  assert.equal(softAhead(lays[0], land) === null, true, 'no workers at all');
});

test('workers that do not come, or fall silent, are waited for once, not once for every ground', { timeout: 20_000 }, async () => {
  for (const [ready, most] of [[false, 900], [true, 2000]] as const) await withWorker(fake((m) => (ready && m.id === undefined ? { ready: true } : null)), async () => {
    const land = streamed(), t0 = performance.now(), all = Array.from({ length: 12 }, (_, i) => softAhead({ ...lays[0], fade: i + 1 }, land)!); for (const p of all) await p;
    const took = performance.now() - t0; assert.ok(took > 400 && took < most, `${Math.round(took)} ms`); assert.equal(there(lays[0], land), false);
  });
});

test('after an error they are not tried again in this page', { timeout: 20_000 }, () => withWorker(fake(() => 'error'), async () => {
  const land = streamed(); await softAhead(lays[0], land); assert.equal(there(lays[0], land), false); assert.equal(softAhead(lays[1], land) === null, true);
}));
