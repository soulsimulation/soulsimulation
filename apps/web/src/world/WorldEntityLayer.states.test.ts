// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.states.test.ts
// #11023: a page's first picture has every door shut; the world's states come as a diff right after. Each door is then drawn as
// the world has it, whatever else goes wrong in that diff.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary, applyBatch, type Entity } from '@souls/world-compiler';

type Inner = { model: WorldModel; draw: (e: Entity, ease: boolean, force?: boolean, parent?: boolean) => void; drawn: Map<string, { frozen?: unknown; obj: THREE.Object3D }>; now: number; seq: number };

async function doors(ms = 16) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('../gen-mesh/kit.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'doors' }); model.library = coreLibrary();
  const r = applyBatch(model, { ops: [0, 1, 2].map((k) => ({ op: 'place', def: 'core/door@2', name: `d${k}`, p: [k * 3, 0] })) }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner;
  inner.model = model; layer.active = true; layer.freezeSettled = true; inner.seq = 10; inner.now = 1000;
  const scene = new THREE.Scene(); scene.add(layer.group);
  let now = 1000; const frames = (n: number) => { for (let i = 0; i < n; i++) { now += ms; inner.now = now; layer.update(ms / 1000, now); scene.updateMatrixWorld(); } };
  for (const e of model.entities.values()) inner.draw(e, false);
  frames(4);
  const ids = [0, 1, 2].map((k) => model.get(`d${k}`)!.id);
  /** How far the leaf is turned as it is drawn: by its matrix, which is what the picture is made from. */
  const turned = (id: string) => { let a = 0; inner.drawn.get(id)?.obj.traverse((o) => { if (o.userData.role === 'door') a = Math.max(a, Math.abs(new THREE.Euler().setFromQuaternion(new THREE.Quaternion().setFromRotationMatrix(o.matrixWorld), 'YXZ').y)); }); return a; };
  const open = (which: string[], seq = 11) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq, by: 'engine', diff: { upserts: which.map((id) => { const e = model.entities.get(id)!; return { ...e, state: { ...e.state, open: true } }; }), removes: [], defs: [], tiles: [] } } as never]);
  return { layer, inner, ids, frames, turned, open };
}

for (const ms of [8, 16, 33, 100, 500]) test(`a door that is open in the world is drawn open, at ${ms} ms a picture`, async () => {
  const w = await doors(ms); assert.deepEqual(w.ids.map(w.turned), [0, 0, 0]);
  w.open(w.ids); w.frames(100);
  for (const id of w.ids) assert.ok(w.turned(id) > 1, `drawn ${w.turned(id).toFixed(2)} rad open`);
});

test('a door shut again while it still swings ends shut, and rests', async () => {
  const w = await doors(); w.open(w.ids); w.frames(10);
  assert.ok(w.turned(w.ids[0]) > 0 && w.turned(w.ids[0]) < 1, 'under way');
  w.layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: 12, by: 'engine', diff: { upserts: w.ids.map((id) => ({ ...w.inner.model.entities.get(id)!, state: {} })), removes: [], defs: [], tiles: [] } } as never]);
  w.frames(100);
  for (const id of w.ids) { assert.ok(w.turned(id) < 1e-3, `drawn ${w.turned(id).toFixed(2)} rad open`); assert.ok(w.inner.drawn.get(id)!.frozen, 'and costs nothing more'); }
  assert.equal(w.layer.loopStats.live, 0);
});

/** The first door cannot be drawn `times` times. */
const breaks = (w: Awaited<ReturnType<typeof doors>>, times: number) => { let n = 0; const draw = w.inner.draw;
  w.inner.draw = function (e, ...rest) { if (e.id === w.ids[0] && n < times) { n++; throw Error('no picture'); } return draw.call(this, e, ...rest); }; return () => n; };

test('one door that cannot be drawn keeps no other shut, and is drawn when it can be', async () => {
  const w = await doors(33); breaks(w, 2);
  w.open(w.ids); w.frames(1);
  assert.match(w.layer.stats.lastError ?? '', /no picture/);
  w.frames(20);
  for (const id of w.ids.slice(1)) assert.ok(w.turned(id) > 1, `the others: ${w.turned(id).toFixed(2)} rad open`);
  w.frames(300);
  assert.ok(w.turned(w.ids[0]) > 1, `the one that failed twice: ${w.turned(w.ids[0]).toFixed(2)} rad open`);
});

test('one that can never be drawn is let be after a few tries', async () => {
  const w = await doors(33), tries = breaks(w, Infinity);
  w.open(w.ids); w.frames(2000);
  const n = tries(); assert.ok(n > 1 && n < 8, `${n} tries`); w.frames(2000); assert.equal(tries(), n);
  assert.match(w.layer.stats.lastError ?? '', /no picture/);
});
