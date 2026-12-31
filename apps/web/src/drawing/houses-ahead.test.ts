// #12105: a cut into a town on a phone: the building workers are asked for a few houses ahead, not for all that came into reach, what they
// made counts in the budget, and nothing made is left over.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, applyBatch, type StoredDef } from '@souls/world-compiler';
import { StreamRing } from './StreamRing.ts';
import { HeldBudget } from './held-budget.ts';
import { PHONE_NEAR_BUILD } from './quality-tier.ts';
import { buildingBuffers, type BuildingBuffers } from '../gen-mesh/building-buffers.ts';
import { packRaw } from '../gen-mesh/building-kit.ts';

const g = globalThis as unknown as { location?: unknown; Worker?: unknown }; g.location ??= new URL('http://offline.invalid/w/fixture');
let asked = 0, answered = 0, ended = 0, one = 0;
/** The building workers, in this thread: each job is answered a little later, packed as building.worker.ts packs it. */
g.Worker = class { onmessage?: (e: { data: { id: number; out: BuildingBuffers } }) => void; terminate() { ended++; } postMessage({ id, job }: { id: number; job: Parameters<typeof buildingBuffers>[0] }) { asked++; setTimeout(() => { const made = buildingBuffers(job), out = { ...made, raw: packRaw(made.raw) }; answered++; one = Math.max(one, out.raw.reduce((n, r) => n + Object.values(r).reduce((q: number, v) => q + (ArrayBuffer.isView(v) ? v.byteLength : 0), 0), 0)); this.onmessage?.({ data: { id, out } }); }, 0); } };
const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
const { WorldEntityLayer, loadNearPart } = await import('../world/WorldEntityLayer.ts').finally(() => hook.deregister()); await loadNearPart();
const { builtWaiting, keepFewBuildings } = await import('../gen-mesh/building.mesh.ts');

test('a cut into a town asks for a few houses ahead, counts what waits, and leaves nothing behind', async (t) => {
  const lib = coreLibrary(), houses = [...(lib as unknown as { all(): Iterable<StoredDef> }).all()].filter((d) => d.make.kind === 'gen' && (d.make as { gen?: string }).gen === 'building/1');
  const model = new WorldModel({ constants: { ground: 'land', extent: 8000 }, seed: 'town' }); model.library = lib;
  let town = 0;
  for (let k = 0; k < 120; k++) { const d = houses[k % houses.length]!; const r = applyBatch(model, { ops: [{ op: 'place', def: (d as { ref?: string }).ref ?? `core/${d.name}@${d.version}`, name: `h${k}`, p: [(k % 12) * 28 - 154, Math.floor(k / 12) * 28 + 40 + (k < 60 ? 0 : 2500)], params: { wall: `#${(0x808080 + k * 3).toString(16)}` } }] } as never, 'god', k + 1); if (r.result.accepted) town++; }
  assert.ok(town > 60, `${town} houses stand`);
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as { model: WorldModel; seq: number; now: number; signal: AbortSignal; streaming: unknown; ring: StreamRing; budget: HeldBudget; heldShapes: number; streamPending: Map<string, unknown>; streamQueue: string[]; unloadQueue: string[]; askedAhead: Set<string>; ringSet(e: unknown, d: StoredDef): void; drawn: Map<string, unknown> };
  t.after(() => layer.dispose());
  self.model = model; layer.active = true; layer.freezeSettled = true; self.seq = 10; self.now = 1000; self.signal = new AbortController().signal; keepFewBuildings(true);
  const phone = PHONE_NEAR_BUILD; self.streaming = { inner: phone.maxM, outer: phone.maxM * 1.3, step: 4, phone }; self.ring = new StreamRing({ inner: phone.maxM, outer: phone.maxM * 1.3, step: 4 });
  self.ring.reachTo(1, phone.minM); self.budget = new HeldBudget(20e6);
  const given: [number, number][] = [], step = self.budget.step.bind(self.budget); self.budget.step = (held, ...rest) => { given.push([held, self.heldShapes + builtWaiting()]); return step(held, ...rest); };
  for (const e of model.entities.values()) { const def = model.resolvedDef(e.def); if (def) self.ringSet(e, def); }
  let now = 1000, most = 0, bytes = 0; const ever = new Set<string>();
  const frame = async (x: number, z: number) => { now += 33; self.now = now; layer.streamFrom(new THREE.Vector3(x, 2, z)); layer.update(0.033, now); await new Promise((r) => setTimeout(r, 1)); most = Math.max(most, self.askedAhead.size); for (const id of self.askedAhead) ever.add(id); bytes = Math.max(bytes, builtWaiting()); };
  const settle = async (x: number, z: number) => { for (let i = 0; i < 3000; i++) { await frame(x, z); if (i > 20 && !self.streamQueue.length && !self.unloadQueue.length && !self.askedAhead.size) return; } assert.fail('it never settled'); };
  await settle(0, 90_000); assert.equal(self.drawn.size, 0);
  await frame(0, 150); assert.ok(asked <= 6, `${asked} asked for at once`);
  await settle(0, 150); assert.ok(self.drawn.size > 5); const stand = [...self.drawn.keys()].filter((id) => { const m = model.resolvedDef(model.entities.get(id)!.def)!.make as { kind: string; gen?: string }; return m.kind === 'gen' && m.gen === 'building/1'; });
  // what the page gives back of a worker's answer is never what a shape holds: an empty normal or colour, and the card draws nothing of the house
  let shapes = 0; for (const id of stand) (self.drawn.get(id) as { obj: THREE.Object3D }).obj.traverse((o) => { const at = (o as THREE.Mesh).geometry?.attributes; if (at) { shapes++; for (const [name, a] of Object.entries(at)) assert.ok(a.array.length >= a.count * a.itemSize, `${o.name}: ${name} holds ${a.array.length} numbers for ${a.count} corners`); } });
  assert.ok(shapes >= stand.length && stand.length > 0);
  // the budget goes by the real clock: on a slow machine one house may be made and then lie outside the reach again, so more may be asked for than stand
  assert.deepEqual(stand.filter((id) => !ever.has(id)), [], 'every house that stands was made by a worker, none on the page itself'); assert.ok(asked >= stand.length && asked <= stand.length + 6, `${asked} asked for, ${stand.length} stand`); assert.equal(asked, ever.size, 'no house was made twice'); assert.ok(asked > 6, 'the workers made the rest one after another');
  await settle(0, 90_000); for (let k = 0; k < 24; k++) for (let i = 0; i < 3; i++) await frame(0, k % 2 ? 2700 : 150);   // from one town to the other and back before either is finished
  assert.ok(bytes <= 6 * one, `${bytes} bytes waited, the largest house has ${one}`);
  await settle(0, 90_000);
  assert.ok(most <= 6, `${most} at once`); assert.ok(bytes > 0); assert.equal(builtWaiting(), 0, 'nothing made is left'); assert.equal(answered, asked); assert.ok(ended > 0, 'the workers are let go');
  assert.ok(given.some(([held, all]) => held === all && all > 0) && given.every(([held, all]) => held === all), 'the budget is asked with what waits in it');
});
