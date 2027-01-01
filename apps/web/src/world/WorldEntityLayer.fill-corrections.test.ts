// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.fill-corrections.test.ts
// While a phone's page still fills (the things away from the first picture, a few a frame), what the world says of things the
// page has is right at once, in the log's order, and the filling draws every thing as the world has it by then.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, type Entity } from '@souls/world-compiler';
import { arrivalMark } from '../start/arrival-marks.ts';
import { setHandStep } from '../v2-engine/hand-step.ts';

type Inner = { model: WorldModel; seq: number; signal: AbortSignal; filling: boolean; fill: Promise<void>; stats: { applied: number; resyncs: number; lastError: string | null }; drawn: Map<string, { to: { p: THREE.Vector3 } }>;
  fillRest(m: WorldModel, all: readonly Entity[], from: number, pending: Map<string, Promise<void>>, signal: AbortSignal, workersNow: boolean): Promise<void>; draw(e: Entity, ...a: unknown[]): void; resync(): Promise<void>; rebuildTerrain(): void };
const thing = (id: string, x: number): Entity => ({ id, def: 'core/bench@1', name: id, in: { parent: 'world' }, p: [x, 0, 5], r: 0, state: {}, by: 'god', born: 0, v: 1 }) as never;

/** A page that has drawn `near` and stands in the middle of its filling: `held` is next, and comes when `go` is called. */
async function page() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture'); arrivalMark('first-live-frame');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('../gen-mesh/kit.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'fill' }); model.library = coreLibrary();
  const saved = ['near', 'held', 'far', 'gone', 'last'].map((id, i) => thing(id, i * 4)); for (const e of saved) model.insert(e);
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner, signal = new AbortController().signal; Object.assign(self, { model, seq: 10, signal }); layer.active = true;
  const drew: string[] = [], draw = self.draw; self.draw = function (e, ...a) { drew.push(`${e.id} ${(e.p as number[])[0]}`); return draw.call(this, e, ...a); };
  let resyncs = 0; self.resync = async () => { resyncs++; };
  self.draw(saved[0], false);
  let go!: () => void; const pending = new Map([['held', new Promise<void>((r) => { go = r; })]]);
  self.filling = true; self.fill = self.fillRest(model, saved, 1, pending, signal, false);
  await new Promise((r) => setTimeout(r, 20)); assert.deepEqual(drew, ['near 0']);
  const log: unknown[] = []; let seq = 10;
  /** One more diff in the page's log, and the next picture. */
  const say = (upserts: Entity[], removes: string[] = [], more: object = {}, diff: object = {}) => { log.push({ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'engine', ...more, diff: { upserts, removes, defs: [], tiles: [], ...diff } }); picture(); };
  const picture = () => layer.applyEdge(log as never);
  const at = (id: string) => self.drawn.get(id)?.to.p.x;
  const filled = async () => { go(); await self.fill; assert.equal(self.filling, false); };
  return { layer, self, log, drew, say, picture, at, filled, skip: () => seq++, asked: () => resyncs };
}

test('a correction that comes while the page fills is seen at once, and still after the filling', async () => {
  const p = await page(); p.say([thing('near', 90)]);
  assert.deepEqual([p.at('near'), p.self.seq, p.self.filling], [90, 11, true]);
  await p.filled(); p.picture(); assert.equal(p.at('near'), 90); p.layer.dispose();
});

test('a thing corrected before its turn is drawn once, as corrected, and one taken away is not drawn', async () => {
  const p = await page(); p.say([thing('far', 80), thing('near', 90)]); p.say([], ['gone']); p.say([thing('far', 81)]);
  await p.filled(); p.picture();
  assert.deepEqual(p.drew, ['near 0', 'near 90', 'held 4', 'far 81', 'last 16']); assert.deepEqual([p.at('far'), p.self.drawn.has('gone'), p.self.seq], [81, false, 13]); p.layer.dispose();
});

test('a diff that brings something new waits for the end of the filling, and so does all behind it', async () => {
  const p = await page(); p.say([thing('near', 90)]); p.say([thing('new', 50), thing('near', 91)]); p.say([thing('near', 92)]);
  assert.deepEqual([p.at('near'), p.self.model.entities.has('new'), p.self.seq], [90, false, 11]);
  await p.filled(); assert.deepEqual([p.at('near'), p.at('new')], [90, undefined]);
  p.picture(); assert.deepEqual([p.at('near'), p.at('new'), p.self.seq, p.self.stats.applied], [92, 50, 13, 3]); p.layer.dispose();
});

test('another ground waits too, a change of the weather does not', async () => {
  const p = await page(); let grounds = 0; p.self.rebuildTerrain = () => { grounds++; };
  p.say([thing('near', 90)], [], {}, { world: { weather: { sky: 'rain' } } }); assert.deepEqual([p.at('near'), p.self.seq], [90, 11]);
  p.say([thing('near', 91)], [], {}, { world: { ground: { palette: 'desert' } } }); assert.deepEqual([p.at('near'), grounds], [90, 0]);
  await p.filled(); p.picture(); assert.deepEqual([p.at('near'), grounds], [91, 1]); p.layer.dispose();
});

test('a diff that was missed is asked for after the filling, not in it', async () => {
  const p = await page(); p.skip(); p.say([thing('near', 90)]); assert.deepEqual([p.asked(), p.at('near')], [0, 0]);
  await p.filled(); p.picture(); assert.equal(p.asked(), 1); p.layer.dispose();
});

test('a thing taken into a hand and set down while the page fills is drawn where it was set down, at once and once', async (t) => {
  const p = await page(); let due: object[] = []; setHandStep(() => { const d = due; due = []; return d as never; }); t.after(() => setHandStep(null));
  const hand = (upserts: Entity[], removes: string[]) => { due = [{ type: 'edge', kind: 'world-diff', seq: 0, at: 0, by: 'engine', handed: ['last'], diff: { upserts, removes, defs: [], tiles: [] } }]; p.picture(); };
  hand([], ['last']); hand([thing('last', 70)], []); assert.equal(p.at('last'), 70);
  await p.filled(); assert.deepEqual([p.at('last'), p.drew.filter((d) => d.startsWith('last'))], [70, ['last 70']]); p.layer.dispose();
});

test('a thing that goes into a hand while a diff names it does not stop the log', async (t) => {
  const p = await page(); let due: object[] = [{ type: 'edge', kind: 'world-diff', seq: 0, at: 0, by: 'engine', handed: ['last'], diff: { upserts: [], removes: ['last'], defs: [], tiles: [] } }];
  let held = false; setHandStep((_, __, again) => { const d = due; due = []; if (d.length) held = true; return (d.length ? d : again && held && p.self.model.entities.has('last') ? [{ type: 'edge', kind: 'world-diff', seq: 0, at: 0, by: 'engine', handed: ['last'], diff: { upserts: [], removes: ['last'], defs: [], tiles: [] } }] : []) as never; }); t.after(() => setHandStep(null));
  p.say([thing('last', 60)]); p.say([thing('near', 90)]); p.say([thing('far', 91)]);
  assert.deepEqual([p.at('near'), p.self.seq, p.self.model.entities.has('last')], [90, 13, false]);
  await p.filled(); p.layer.update(0.05, 100); p.layer.update(0.05, 200); assert.deepEqual([p.at('far'), p.self.drawn.has('last')], [91, false]); p.layer.dispose();
});

test('one thing that cannot be drawn does not end the filling', async () => {
  const p = await page(), draw = p.self.draw; p.self.draw = function (e, ...a) { if (e.id === 'held') throw new Error('no picture'); return draw.call(this, e, ...a); };
  await p.filled(); assert.deepEqual([p.drew, p.self.stats.lastError], [['near 0', 'far 8', 'gone 12', 'last 16'], 'held: Error: no picture']); p.layer.dispose();
});

test('ground that is shaped anew waits, with what the diff says of a thing', async () => {
  const p = await page(); let grounds = 0; p.self.rebuildTerrain = () => { grounds++; };
  p.say([thing('near', 90)], [], { ground: { ...p.self.model.ground() } }, { tiles: ['0,0'] }); assert.deepEqual([p.at('near'), grounds, p.self.seq], [0, 0, 10]);
  await p.filled(); p.picture(); assert.deepEqual([p.at('near'), grounds, p.self.seq], [90, 1, 11]); p.layer.dispose();
});
