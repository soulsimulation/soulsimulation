// #10723: soft grounds laid beside the page. The real worker file runs in a Node worker, over the browser's own clone and transfer.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Worker as Thread } from 'node:worker_threads';
import * as THREE from 'three';
import { Terrain, emptyGround, type Ground } from '../../../../packages/ground/src/index.ts';
import { clearSoftAhead, softAhead, takeSoft } from './soft-ahead.ts';
import { laySoft, type SoftLay } from './soft-ground.ts';
import { runSteps } from './registry.ts';

const hills: Ground = { ...emptyGround(300), landforms: [{ id: 'h', kind: 'bump', c: [40, 20], r: 90, h: 14, peak: 1 }] as unknown as Ground['landforms'] };
const lays: SoftLay[] = [
  { poly: [[-120, -90], [130, -70], [110, 100], [-80, 120], [-140, 10]], fade: 24, whole: '', out: '', end: null },
  { poly: [[-200, 150], [200, 150], [200, 260], [-200, 240]], fade: 9, whole: 'n', out: 'e', end: null },
  { poly: [[0, 0], [2, 0.3], [40, 3], [39, 5], [1, 2]], fade: 1.5, whole: '', out: '', end: [[[-50, -50], [60, -50]]] },
  { poly: [[0, 0], [30, 0], [30, 30], [0, 30], [0, 0], [-60, -5], [-60, -40], [-5, -40]], fade: 5, whole: '', out: '', end: null }];
const same = (a: THREE.BufferGeometry, b: THREE.BufferGeometry) => { for (const k of ['position', 'normal', 'color']) assert.deepEqual(a.attributes[k].array, b.attributes[k].array, k); assert.deepEqual(a.index?.array, b.index?.array); assert.ok(a.boundingBox!.equals(b.boundingBox!)); assert.equal(a.boundingSphere!.radius, b.boundingSphere!.radius); };
const here = (lay: SoftLay) => { const t = new Terrain(hills); return runSteps(laySoft(lay, (x, z) => t.sample(x, z))).made()!; };

/** A browser's Worker, on a Node thread that runs the file it is given. */
class Beside {
  static all: Beside[] = []; onmessage: ((e: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null; gone = false; private t: Thread;
  constructor(url: URL) {
    Beside.all.push(this);
    this.t = new Thread(`const { parentPort } = require('node:worker_threads'), early = []; let to = (d) => early.push(d); parentPort.on('message', (d) => to(d));
      globalThis.self = { postMessage(m, t = []) { parentPort.postMessage(m, t); } }; import(${JSON.stringify(url.href)}).then(() => { to = (data) => self.onmessage({ data }); early.forEach(to); });`, { eval: true });
    this.t.on('message', (data) => this.onmessage?.({ data })); this.t.on('error', () => this.onerror?.());
  }
  postMessage(m: unknown) { this.t.postMessage(m); }
  terminate() { this.gone = true; void this.t.terminate(); }
}
const withWorker = async (W: unknown, run: () => Promise<void>) => { const was = globalThis.Worker; globalThis.Worker = W as typeof Worker; try { await run(); } finally { clearSoftAhead(); globalThis.Worker = was; } };

test('what the workers lay is, to the bit, what the page would lay; taken once; the workers go with the first build', { timeout: 60_000 }, () => withWorker(Beside, async () => {
  const all = lays.map((lay) => softAhead(lay, hills)); assert.ok(all.every(Boolean)); assert.equal(Beside.all.length, 2); await Promise.all(all);
  for (const lay of lays) { const g = takeSoft(lay); assert.ok(g, 'ready'); same(g, here(lay)); assert.equal(takeSoft(lay), null, 'once'); }
  assert.ok(here(lays[0]).attributes.position.count > 1000); const ys = here(lays[0]).attributes.position; let high = 0; for (let i = 0; i < ys.count; i++) high = Math.max(high, ys.getY(i)); assert.ok(high > 5, 'on the hill, not under it');
  // another land: other workers, and nothing of the old one is left over
  await softAhead(lays[0], hills); const flat = emptyGround(300); const p = softAhead(lays[1], flat); assert.equal(takeSoft(lays[0]), null); assert.deepEqual(Beside.all.map((w) => w.gone), [true, true, false, false]); await p; assert.equal(takeSoft(lays[1])!.attributes.position.getY(0), Math.fround(0.014));
  void softAhead(lays[2], flat); clearSoftAhead(); assert.ok(Beside.all.every((w) => w.gone));
}));

test('where a worker fails nothing waits for it, and the page lays the ground itself', { timeout: 20_000 }, async () => {
  class Dumb { onmessage: ((e: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null; postMessage(m: { id?: number }) { if (m.id !== undefined) queueMicrotask(() => this.onmessage?.({ data: { id: m.id, out: null } })); } terminate() { /* nothing */ } }
  await withWorker(Dumb, async () => { await softAhead(lays[0], hills); assert.equal(takeSoft(lays[0]), null); });
  let over = false; await withWorker(class extends Dumb { override postMessage() { /* no answer */ } }, async () => { const p = softAhead(lays[0], hills)!.then(() => { over = true; }); clearSoftAhead(); await p; }); assert.ok(over, 'a build that ends lets go of all who wait');
  assert.equal(softAhead(lays[0], hills), null, 'no workers at all');
  await withWorker(class extends Dumb { override postMessage() { queueMicrotask(() => this.onerror?.()); } }, async () => { await softAhead(lays[0], hills); assert.equal(takeSoft(lays[0]), null); assert.equal(softAhead(lays[1], hills), null, 'not tried again in this page'); });
});
