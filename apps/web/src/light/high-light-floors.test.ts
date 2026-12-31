// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/light/high-light-floors.test.ts
// #9705: the floor under a light standing high is asked again when something near that light came to rest, was taken up or
// went, not every 10 s for every light. Each edit here goes through the page's own layer; a second after what it moved
// has come to rest, every light has the floor that asking it afresh gives, and the lights far away were not asked.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, applyBatch, type Entity } from '@souls/world-compiler';
import { GodWorldLiving } from './world-env.ts';

type At = [number, number, number];
type Living = { floors: Map<string, number | null>; floorSpots: Map<string, { id: string; x: number; y: number; z: number }>; floorProbes: number; probeFloor(id: string, x: number, y: number, z: number): number | null };
type Inner = { model: WorldModel; now: number; seq: number; signal: AbortSignal; live: Set<string>; overrides: Map<string, THREE.Vector3> };

async function fixture() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('../world/WorldEntityLayer.ts').finally(() => hook.deregister()); await import('../gen-mesh/kit.mesh.ts'); await import('../gen-mesh/basic.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'floors' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner;
  inner.model = model; layer.active = true; layer.freezeSettled = true; inner.seq = 10; inner.now = 1000; inner.signal = new AbortController().signal;
  const scene = new THREE.Scene(); scene.add(layer.group);
  const living = new GodWorldLiving(layer), l = living as unknown as Living;
  let now = 1000, seq = 10;
  const run = (ms: number) => { for (let t = 0; t < ms; t += 50) { now += 50; layer.update(0.05, now); scene.updateMatrixWorld(); living.update(now, 0); } };
  const diff = (upserts: Entity[], removes: string[] = []) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'god', diff: { upserts, removes, defs: [], tiles: [] } } as never]);
  /** A thing of a library kind, put at a place in the air by the edit; `as`: the kind it is drawn as (a boat has no place on land). */
  const put = (def: string, name: string, p: At, as = def) => {
    const r = applyBatch(model, { ops: [{ op: 'place', def, name, p: [p[0], p[2]] }] }, 'god', seq); assert.equal(r.result.accepted, true, JSON.stringify(r.result));
    const e = structuredClone(model.get(name)!) as Entity & { p: At }; model.delete(e.id); e.p = [...p]; if (as !== def) e.def = as; diff([e]); return e;
  };
  const move = (e: Entity & { p: At }, p: At) => { const to = { ...structuredClone(e), p }; diff([to]); return to; };
  const floorOf = (e: Entity) => { const got = [...l.floors].filter(([key]) => key.startsWith(`${e.id}|`)); assert.equal(got.length, 1, `${e.id}: one place, one answer`); return got[0][1] === null ? null : +got[0][1].toFixed(2); };
  const asFresh = (what: string) => { for (const [key, floor] of l.floors) { const { id, x, y, z } = l.floorSpots.get(key)!, fresh = l.probeFloor(id, x, y, z); l.floorProbes--; assert.ok(floor === fresh || Math.abs(floor! - fresh!) < 1e-6, `${what}: ${id} has ${floor}, asked afresh ${fresh}`); } };
  return { layer, inner, l, run, diff, put, move, floorOf, asFresh, dispose: () => { living.dispose(); layer.dispose(); } };
}
const ARRIVE = 2600, REMOVE = 700, A_SECOND = 1000;   // the layer's eases (WorldEntityLayer.arrival.test.ts), then the second the page has

test('a floor built under a lamp and taken away, a table pushed under it, the lamp hung higher: each floor is found within a second, and only that lamp is asked', async (t) => {
  const f = await fixture(); t.after(f.dispose);
  let lamp = f.put('core/desk-lamp@1', 'lamp', [0, 3, 0]);
  for (let i = 0; i < 40; i++) f.put('core/desk-lamp@1', `far-${i}`, [30 + (i % 8) * 3, 3, Math.floor(i / 8) * 3]);
  f.run(ARRIVE + 2 * A_SECOND); assert.equal(f.floorOf(lamp), null, 'nothing under it'); f.asFresh('at first');
  let asked = f.l.floorProbes; const near = (what: string) => { f.asFresh(what); const n = f.l.floorProbes - asked; assert.ok(n >= 1 && n <= 6, `${what}: ${n} probes, for one lamp of 41`); asked = f.l.floorProbes; };

  const deck = f.put('core/platform@1', 'deck', [0, 2.7, 0]); f.run(ARRIVE + A_SECOND);
  assert.equal(f.floorOf(lamp), 3, 'a floor built under it'); near('built');
  f.diff([], [deck.id]); f.run(REMOVE + A_SECOND);
  assert.equal(f.floorOf(lamp), null, 'and taken away again'); near('taken away');

  let table = f.put('core/table@2', 'table', [9, 2.265, 0]); f.run(ARRIVE + A_SECOND); assert.equal(f.floorOf(lamp), null, 'a table beside it is not under it');
  asked = f.l.floorProbes; table = f.move(table, [0, 2.265, 0]); f.run(ARRIVE + A_SECOND);
  assert.notEqual(f.floorOf(lamp), null, 'a table pushed under it'); near('table under');

  table = f.move(table, [9, 2.265, 0]); f.run(ARRIVE + A_SECOND); assert.equal(f.floorOf(lamp), null, 'and pushed away'); near('table away');
  table = f.move(table, [0, 2.265, 0]); f.run(ARRIVE + A_SECOND); near('table back');

  lamp = f.move(lamp, [0, 4.2, 0]); f.run(ARRIVE + A_SECOND);
  assert.equal(f.floorOf(lamp), null, 'the lamp hung higher, over the table'); near('lamp higher');
  lamp = f.move(lamp, [0, 3, 0]); f.run(ARRIVE + A_SECOND); assert.notEqual(f.floorOf(lamp), null, 'and back on it'); near('lamp back');
  // a table somebody takes along (a body moves it: the page's own place for it, frame by frame)
  f.inner.overrides.set(table.id, new THREE.Vector3(9, 2.265, 0)); f.inner.live.add(table.id); f.run(A_SECOND);
  assert.equal(f.floorOf(lamp), null, 'the table taken along'); near('taken along');
  // a boat keeps bobbing and never rests: it is told when it has come to its place
  f.put('core/table@2', 'boat', [0, 2.6, 0], 'core/rowing-boat@1'); f.run(ARRIVE + A_SECOND);
  assert.notEqual(f.floorOf(lamp), null, 'a boat hung under it');
});

test('a lamp on a table lights the floor the table stands on, whichever of the two was put there first', async (t) => {
  for (const order of [['core/platform@1', 'core/table@2'], ['core/table@2', 'core/platform@1']]) {
    const f = await fixture(); t.after(f.dispose);
    for (const def of order) f.put(def, def.slice(5, -2), [0, def === 'core/table@2' ? 2.265 : 1.965, 0]);
    const lamp = f.put('core/desk-lamp@1', 'lamp', [0, 3, 0]); f.run(ARRIVE + 2 * A_SECOND);
    assert.equal(f.floorOf(lamp), 2.27, `${order[0]} first: the platform's top, not the table's (3.02)`);
  }
});

test('a new copy of the world asks every high light once more, and then nothing is asked but the slow round', async (t) => {
  const f = await fixture(); t.after(f.dispose);
  for (let i = 0; i < 20; i++) f.put('core/desk-lamp@1', `l${i}`, [i * 3, 3, 0]);
  f.run(ARRIVE + 2 * A_SECOND); const before = f.l.floorProbes;
  f.run(14_000); assert.ok(f.l.floorProbes - before <= 1, 'at rest: the round alone, one light each 15 s of twenty');
  const asked = f.l.floorProbes; f.inner.model = Object.create(f.inner.model) as WorldModel; f.run(A_SECOND);
  assert.ok(f.l.floorProbes - asked >= 20 && f.l.floorProbes - asked <= 21, `${f.l.floorProbes - asked} asked of 20`); f.asFresh('new copy');
});
