// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.soft-ahead.test.ts
// #10723: a painted soft ground asked for ahead of the first build is the one the layer then draws, and lies where it would have lain.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { CORE_KIT, WorldModel, applyBatch, coreRef, type Entity } from '@souls/world-compiler';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';
import { cornersOf, laySoft, type SoftLay } from './gen-mesh/soft-lay.ts';
import { clearSoftAhead } from './gen-mesh/soft-ahead.ts';
import { runSteps } from './gen-mesh/registry.ts';

type Inner = { model: WorldModel; drawn: Map<string, { obj: THREE.Object3D }>; draw(e: Entity, ease: boolean): void; prefetchBuildings(m: WorldModel, list: readonly Entity[], pending: Map<string, Promise<void>>, grounds?: boolean): void };
async function layerClass() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./gen-mesh/areas.mesh.ts'); return WorldEntityLayer;
}
/** Hills in the recipe, or (as from a stream) in tiles of its own over a recipe that has none. */
function world(fromStream: boolean) {
  const make = (hills: boolean) => { const model = new WorldModel({ constants: { extent: 200, ground: 'land' }, seed: 'soft' }); for (const d of CORE_KIT) model.defineDef(d, 'core', 0);
    const r = applyBatch(model, { ops: [
      ...(hills ? [{ op: 'place', def: coreRef('hill'), name: 'hill', p: [10, 20], params: { height: 14, radius: 80 } }] : []),
      { op: 'define', def: { schema: 'def/1', name: 'lawn', version: 1, form: 'area', layer: 'surface', size: { box: [10, 0.1, 10] }, params: { fade: { type: 'number', min: 0, max: 100, default: 0 }, color: { type: 'color', default: '#aa9977' } }, make: { kind: 'gen', gen: 'lawn/1' } } },
      { op: 'place', def: 'lawn@1', name: 'soft', shape: { area: [[-70, -50], [80, -60], [70, 75], [-60, 60]] }, params: { fade: 12 } },
      { op: 'place', def: 'lawn@1', name: 'hard', shape: { area: [[-90, -90], [-75, -90], [-75, -75], [-90, -75]] } }] } as never, 'god', 1); assert.equal(r.result.accepted, true, JSON.stringify(r.result)); return model; };
  if (!fromStream) return make(true);
  const from = make(true).terrain, model = make(false), tiles = new Map<string, Float32Array>(); for (let z = -4; z < 4; z++) for (let x = -4; x < 4; x++) tiles.set(`${x},${z}`, from.tile(x, z)); fixTerrain(model.terrain, tiles); return model;
}
/** Answers as the worker does, in place, and marks what it laid by a colour no ground has. */
class Marks {
  static made = 0; static gone = 0; private land!: { sample(x: number, z: number): number }; onmessage: ((e: { data: unknown }) => void) | null = null; onerror = null; private of: (() => { sample(x: number, z: number): number });
  constructor() { Marks.made++; this.of = () => now!.terrain; }
  postMessage(m: { id?: number; lay?: SoftLay }) { if (m.id === undefined) return; this.land = this.of(); const out = cornersOf(runSteps(laySoft(m.lay!, (x, z) => this.land.sample(x, z))).made())!; out.color.fill(0.123); queueMicrotask(() => this.onmessage?.({ data: { id: m.id, out } })); }
  terminate() { Marks.gone++; }
}
let now: WorldModel | null = null;
const attribute = (o: THREE.Object3D, k: string) => { const out: number[] = []; o.traverse((c) => { const g = (c as THREE.Mesh).geometry; if ((c as THREE.Mesh).isMesh && g?.attributes[k]) out.push(...(g.attributes[k].array as Float32Array)); }); return out; };

test('asked for ahead, then drawn: the one laid beside the page, on the hills it would have lain on', { timeout: 60_000 }, async () => {
  const Layer = await layerClass(), was = globalThis.Worker; Marks.made = Marks.gone = 0;
  const on = (m: WorldModel) => { const layer = new Layer((p: string) => p), inner = layer as unknown as Inner; inner.model = m; layer.active = true; return { layer, inner }; };
  const plain = world(true), a = on(plain); a.inner.draw(plain.get('soft')!, false); const lies = attribute(a.inner.drawn.get(plain.get('soft')!.id)!.obj, 'position'); let top = 0; for (let i = 1; i < lies.length; i += 3) top = Math.max(top, lies[i]); assert.ok(lies.length > 3000 && top > 8, 'on the hill');
  globalThis.Worker = Marks as never;
  try {
    const recipe = world(false), r = on(recipe), none = new Map<string, Promise<void>>(); r.inner.prefetchBuildings(recipe, [recipe.get('soft')!], none); assert.deepEqual([none.size, Marks.made], [0, 0], 'a land of the recipe is laid by the page, as before'); r.layer.dispose();
    const m = now = world(true), b = on(m), soft = m.get('soft')!, hard = m.get('hard')!, pending = new Map<string, Promise<void>>();
    b.inner.prefetchBuildings(m, [soft, hard], pending, false); assert.deepEqual([pending.size, Marks.made], [0, 0], 'a step that waits for nothing asks for nothing');
    b.inner.prefetchBuildings(m, [soft, hard], pending); assert.deepEqual([...pending.keys()], [soft.id], 'only the soft one'); await pending.get(soft.id); assert.equal(pending.size, 0);
    b.inner.draw(soft, false); const obj = b.inner.drawn.get(soft.id)!.obj, at = attribute(obj, 'position'); assert.equal(at.length, lies.length); assert.ok(at.every((v, i) => v === lies[i]), 'where it would have lain');
    assert.ok(attribute(obj, 'color').every((v) => v === Math.fround(0.123)), 'the one that was laid ahead'); clearSoftAhead(); assert.equal(Marks.gone, 2); b.layer.dispose();
  } finally { clearSoftAhead(); globalThis.Worker = was; now = null; a.layer.dispose(); }
});
