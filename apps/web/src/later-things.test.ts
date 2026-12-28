// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/later-things.test.ts
// #10723: the wide grounds far from the arrival come after the first picture: a little work in each picture, the nearest first,
// from nothing to what they are. Near ones, and one of each program, are in the first picture; other worlds are drawn as before.
// Compared here are names, numbers, hashes and true or false, never a mesh or a record: a failing assert writes out all it was given.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { TILE_M, TILE_N } from '@souls/ground';
import { WorldModel, applyBatch, coreLibrary, type Entity } from '@souls/world-compiler';
import './gen-mesh/areas.mesh.ts';
import { arrivalMark } from './arrival-marks.ts';
import { groundTime, type Heights } from './v2-engine/ground-time.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';
import { COMES_IN_MS, ComingIn, LATER_BEYOND_M, firstUse, waits } from './later-things.ts';
import { viewKnown } from './place-link.ts';

type Drawn = { obj: THREE.Object3D; noFreeze?: boolean };
type Inner = { model: WorldModel; drawn: Map<string, Drawn>; later: Map<string, string>; firstOnes: string[]; seq: number; streamParts: { done: boolean } | null; groundMaker: { busy: boolean } | null; rebuildTerrain(tiles?: Set<string>): void; signal: AbortSignal;
  putOff(m: WorldModel, list: readonly Entity[], target: number[], eye: number[]): readonly Entity[]; draw(e: Entity, ease: boolean): void; settle(tiles: Set<string>): void };
const ground = (name: string, x: number, more: object = {}) => ({ op: 'place', def: 'core/lawn@1', name, shape: { area: [[x, 0], [x + 120, 0], [x + 120, 90], [x, 90]] }, soft: { fade: 5, close: 0.5, color: '#b09a78', streaks: x / 10_000, ...more } });

async function world(ops: { op: string; name: string; soft?: object; [k: string]: unknown }[], extent = 4000) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent }, seed: 'later' }); model.library = coreLibrary();
  const r = applyBatch(model, { ops: ops.map(({ soft: _, ...op }) => op) } as never, 'god', 0) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  for (const { name, soft } of ops) if (soft) model.get(name)!.params = soft as never;   // a creator's own kind takes these fields; only the drawing is asked here
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; self.model = model; self.seq = 1; self.signal = new AbortController().signal; layer.active = true;
  const all = [...model.entities.values()], id = (name: string) => model.get(name)!.id;
  let now = 1000; const frame = (ms = 16) => { now += ms; layer.update(ms / 1000, now); };
  const eye = (x: number) => layer.streamFrom(new THREE.Vector3(x, 10, 0)); eye(0);
  const has = (name: string) => !!mesh(name), mesh = (name: string) => self.drawn.get(id(name))?.obj as THREE.Mesh | undefined, clear = (name: string) => (mesh(name)!.material as THREE.Material).opacity;
  const first = () => { const list = self.putOff(model, all, [0, 0], [0, 0]); for (const e of list) self.draw(e, false); return list; };
  return { layer, self, model, all, id, frame, eye, has, mesh, clear, first };
}
/** Runs with a clock that goes on by `ms` each time it is read: work stops where its time is over, on any machine. */
function slowly(ms: number, run: () => void) { const clock = performance.now; let t = clock.call(performance); performance.now = () => (t += ms); try { run(); } finally { performance.now = clock; } }
const bytes = (m: THREE.Mesh) => { const h = createHash('sha256'), { attributes, index } = m.geometry; for (const [k, a] of [...Object.entries(attributes), ['index', index] as const]) if (a) { const { buffer, byteOffset, byteLength } = a.array as Float32Array; h.update(k).update(new Uint8Array(buffer, byteOffset, byteLength)); } return h.digest('hex'); };
/** Pictures until `done`, `most` of them at most. */
function until(what: string, most: number, done: () => boolean, frame: () => void): number { let n = 0; while (!done()) { if (n++ >= most) assert.fail(`${what}: not after ${most} pictures`); frame(); } return n; }

test('a look near the arrival stays whole, and of each program the nearest', () => {
  const at = (of: string, look: string, program: string, away: number) => ({ of, away, later: { look, program } }), far = LATER_BEYOND_M + 1;
  const { wait, first } = waits([at('a', 'A', 'p', 10), at('a2', 'A', 'p', 2000), at('b', 'B', 'p', far), at('c', 'C', 'q', 900), at('d', 'D', 'q', 1800), at('e', 'E', 'p', LATER_BEYOND_M)]);
  assert.deepEqual([...wait.keys()], ['b', 'd']); assert.deepEqual(first, ['a', 'a2', 'c']);
});
test('one that came goes from nothing to all of it without a step anybody sees', () => {
  const c = new ComingIn(), of = { opacity: 1 }; c.hold('x', of); assert.equal(of.opacity, 0); c.step(50); assert.equal(of.opacity, 0, 'not before its look stands whole');
  c.go('x', 100); let most = 0, was = 0; for (let t = 100; t <= 100 + COMES_IN_MS + 16; t += 16) { c.step(t); most = Math.max(most, of.opacity - was); was = of.opacity; }
  assert.equal(of.opacity, 1); assert.equal(c.size, 0); assert.ok(most < 0.02, `${most} in one picture`);
});
test('far grounds come after the first picture, nearest first, a little in each picture, and are what they would have been', async () => {
  const f = await world([ground('near', 20), ground('far', 1500), ground('farther', 1700), ground('plain', 1000, { close: 0 })]);
  assert.deepEqual(f.first().map((e) => e.id).sort(), [f.id('near'), f.id('plain')].sort()); assert.deepEqual([...f.self.later.keys()].sort(), [f.id('far'), f.id('farther')].sort());
  f.frame(); f.frame(); assert.equal(f.has('far'), false, 'not before the page is live'); arrivalMark('first-live-frame');
  let frames = 0; slowly(0.5, () => { frames = until('the nearest', 5000, () => f.has('far'), () => { f.frame(); assert.equal(f.has('farther'), false, 'the nearest first'); }); });
  assert.ok(frames > 3, `built over ${frames} pictures`); assert.equal(f.clear('far'), 0, 'nothing of it is seen in its first picture');
  let was = 0; for (let i = 0; i < 400 && (f.self.later.size || was < 1); i++) { f.frame(); assert.ok(f.clear('far') - was < 0.02); was = f.clear('far'); }
  for (let i = 0; i < 200; i++) f.frame();
  assert.equal(f.clear('far'), 1); assert.equal(f.clear('farther'), 1); assert.equal(f.self.drawn.get(f.id('far'))!.noFreeze, false);
  const g = await world([ground('near', 20), ground('far', 1500), ground('farther', 1700), ground('plain', 1000, { close: 0 })]); for (const e of g.all) g.self.draw(e, false);
  for (const n of ['far', 'farther']) { assert.equal(bytes(f.mesh(n)!), bytes(g.mesh(n)!), n); assert.equal(f.mesh(n)!.renderOrder, g.mesh(n)!.renderOrder); }
  f.layer.dispose(); g.layer.dispose();
});
test('who goes there meanwhile gets the ground there first; two of one look come together', async () => {
  arrivalMark('first-live-frame');
  const f = await world([ground('near', 20), ground('a', 1000, { streaks: 0.3 }), ground('b', 1200, { streaks: 0.3 }), ground('far', 1800)]); f.first(); f.eye(1850);
  until('the one at the eye', 200, () => f.has('far'), () => { f.frame(); assert.equal(f.has('a') || f.has('b'), false, 'the one at the eye first'); }); until('b', 200, () => f.has('b'), () => f.frame());
  if (!f.has('a')) { f.frame(200); assert.equal(f.clear('b'), 0, 'waits for the other half'); }
  until('a', 200, () => f.has('a'), () => f.frame()); assert.ok(f.mesh('a')!.material === f.mesh('b')!.material, 'one material'); for (let i = 0; i < 120; i++) f.frame(); assert.equal(f.clear('a'), 1); f.layer.dispose();
});
test('one that is changed, taken away, or whose land is shaped while it waits', async () => {
  arrivalMark('first-live-frame');
  const f = await world([ground('near', 20), ground('a', 1000, { streaks: 0.3 }), ground('b', 1200, { streaks: 0.3 }), ground('gone', 1500), ground('last', 1800)]); f.first();
  f.self.settle(new Set(Array.from({ length: 40 }, (_, i) => `${i},0`))); assert.equal(f.has('last'), false, 'the land under it is no reason to build it at once');
  f.self.draw(f.model.get('b')!, false); const gone = f.id('gone'); f.model.delete(gone);
  for (let i = 0; i < 20 && f.self.later.size; i++) { f.frame(); assert.equal(f.clear('b'), 1, 'one that is seen never vanishes'); }
  assert.equal(f.self.later.size, 0); assert.equal(f.self.drawn.has(gone), false); assert.ok(f.has('a')); assert.ok(f.has('last'));
  assert.ok(f.clear('last') < 1); const of = f.mesh('last')!.material as THREE.Material; f.layer.dispose(); assert.equal(of.opacity, 1, 'its material is used again by the next page');
});
test('where the page\'s camera stands when the cover is about to go decides, whatever way it came there', async () => {
  const ops = [ground('near', 20), ground('town', 1300, { streaks: 0.3 }), ground('half', 2600, { streaks: 0.3 }), ground('beach', 1900), ground('away', 3200)], no = new AbortController().signal;
  const f = await world(ops, 7000); f.first(); assert.equal(f.has('town'), false, 'the layer guessed the camp');
  await f.layer.buildBefore([[1320, 72], [1320, 50]], no); assert.deepEqual(['town', 'half', 'beach', 'away'].map(f.has), [true, true, false, false]); assert.deepEqual([f.clear('town'), f.clear('half')], [1, 1], 'seen whole in the first picture');
  assert.deepEqual([...f.self.later.keys()].sort(), [f.id('beach'), f.id('away')].sort()); f.layer.dispose();
  const g = await world(ops, 7000); g.first(); await g.layer.buildBefore([[0, 0], [0, 10]], no); assert.equal(g.self.later.size, 4, 'from the camp nothing more'); await g.layer.buildBefore(null, no); assert.equal(g.self.later.size, 0, 'not known where: all of it'); assert.ok(ops.every((o) => g.has(o.name) && g.clear(o.name) === 1)); g.layer.dispose();
});
test('which addresses say where the camera opens, and that the page asks its own camera before the cover goes', () => {
  for (const [search, hash] of [['', ''], ['?at=1320,50', ''], ['?at=1320,0,50', '#'], ['?eye=1,2,3&at=4,5,6', '#watch'], ['?place=', '']]) assert.equal(viewKnown(search, hash, false), true, search + hash);
  for (const [search, hash] of [['?place=The+pier', ''], ['', '#soul/ivy'], ['?follow=1', '#soul/ivy'], ['', '#something']]) assert.equal(viewKnown(search, hash, false), false, search + hash);
  assert.equal(viewKnown('', '#t=5', true), true, 'a moment'); assert.equal(viewKnown('?place=The+pier', '#t=5', true), false);
  const src = readFileSync(new URL('./LiveWorld.tsx', import.meta.url), 'utf8'), line = src.split('\n').find((l) => l.includes('entityLayer.buildBefore('))!;
  assert.match(line, /compileInitialPrograms\(\).*buildBefore\(viewFound.*camera\.position.*controls\.target.*:null,abort\.signal\)\)\.then\(done,done\)/, 'the frames are held (programsPending) until it is done');
});
const flat = (y: number) => new Float32Array(TILE_N * TILE_N).fill(y);
/** A world on flat tiles, and how many corners of a ground lie off the land. */
async function onTiles() {
  arrivalMark('first-live-frame'); const f = await world([ground('near', 20), ground('far', 1000)], 3000), heights = new Map<string, Float32Array>(); for (let z = -2; z < 4; z++) for (let x = -2; x < 20; x++) heights.set(`${x},${z}`, flat(0));
  const { loadFarGround } = await import('./WorldEntityLayer.ts'); await loadFarGround(); fixTerrain(f.model.terrain, heights); groundTime.now = heights; groundTime.past = null; groundTime.named = {} as never;
  Object.assign(f.layer, { fromStream: true, groundShown: heights }); f.first();
  const off = () => { const p = f.mesh('far')!.geometry.attributes.position; let n = 0; for (let i = 0; i < p.count; i++) if (Math.abs(p.getY(i) - f.model.terrain.sample(p.getX(i), p.getZ(i))) > 0.15) n++; return n; };
  const begun = () => slowly(0.5, () => { until('begun', 200, () => !!f.self.streamParts, () => f.frame()); f.frame(); }); return { ...f, heights, off, begun };
}
test('land shaped while a ground is half built: it lies on the new land', async () => {
  const f = await onTiles(), raised = new Map(f.heights); for (let z = 0; z < 2; z++) for (let x = Math.floor(1000 / TILE_M) - 1; x < 20; x++) raised.set(`${x},${z}`, flat(6));
  f.begun(); assert.ok(f.self.streamParts && !f.self.streamParts.done, 'half built'); const shown = () => (f.layer as unknown as { groundShown: Heights }).groundShown === raised;
  groundTime.now = raised; for (let i = 0; i < 4000 && !(shown() && !f.self.groundMaker!.busy); i++) { f.layer.followGround(null); await new Promise((r) => setTimeout(r)); } assert.ok(shown(), 'the land is exchanged'); assert.equal(f.has('far'), false);
  until('drawn', 2000, () => f.has('far'), () => f.frame()); assert.equal(f.off(), 0); f.layer.dispose(); groundTime.now = groundTime.named = null as never;
});
test('land that keeps coming begins it again and again; once it rests the ground is built', async () => {
  const f = await onTiles(); f.begun();
  slowly(0.5, () => { for (let k = 0; k < 40; k++) { f.self.rebuildTerrain(new Set(['0,3'])); for (let i = 0; i < 3; i++) f.frame(); } }); assert.equal(f.has('far'), false);
  slowly(0.5, () => { until('built', 5000, () => f.has('far'), () => f.frame()); }); assert.equal(f.off(), 0); f.layer.dispose(); groundTime.now = groundTime.named = null as never;
});
test('a world without such grounds is asked nothing more and drawn as before', async () => {
  const f = await world([{ op: 'place', def: 'core/lawn@1', name: 'lawn', shape: { area: [[2000, 0], [2100, 0], [2100, 90], [2000, 90]] } }]);
  assert.ok(f.first() === f.all, 'the same list'); assert.equal(f.self.later.size, 0); assert.equal(f.self.firstOnes.length, 0); f.layer.dispose();
});
test('the one that stays for its program is drawn once wherever it lies, then as any other', () => {
  const m = new THREE.Mesh(); let had = 0; m.onAfterRender = () => { had++; }; firstUse(m); assert.equal(m.frustumCulled, false);
  const drawn = () => (m.onAfterRender as () => void)(); drawn(); assert.equal(m.frustumCulled, true); drawn(); assert.equal(had, 2); firstUse(undefined);
});
