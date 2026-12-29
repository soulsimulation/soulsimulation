// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.boards.test.ts
// A board that is written on anew, taken away or left behind gives its painted picture back to the graphics card. What another
// board still shows stays on it.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { StreamRing } from './StreamRing.ts';

const globals = globalThis as unknown as { location?: URL; document?: unknown };
async function fixture(streams: boolean) {
  globals.location ??= new URL('http://offline.invalid/w/fixture');
  const ink = { fillRect() {}, measureText: (s: string) => ({ width: s.length * 12 }), fillText() {} }, had = globals.document;
  globals.document = { createElement: () => ({ width: 0, height: 0, getContext: () => ink }) };
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister());
  await import('./gen-mesh/kits/sign.mesh.ts');
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'boards' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as { model: WorldModel; ring: StreamRing; seq: number; now: number; signal: AbortSignal; drawn: Map<string, { obj: THREE.Object3D }>; unload: (id: string) => void };
  inner.model = model; layer.active = true; inner.seq = 10; inner.now = 1000; inner.signal = new AbortController().signal; new THREE.Scene().add(layer.group);
  if (streams) { inner.ring = new StreamRing({ inner: 100, outer: 150 }); inner.ring.update(0, 0); }
  let seq = 10, now = 1000;
  const send = (diff: object) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'engine', diff: { upserts: [], removes: [], defs: [], tiles: [], ...diff } } as never]);
  const back = new Map<THREE.Texture, number>();
  return { inner,
    write: (id: string, text: string, x = 0) => send({ upserts: [{ id, def: 'core-sign@1', in: { parent: 'world' }, p: [x, 0, 0], r: 0, by: 'v2', born: 0, v: seq, state: { text } }] }),
    take: (id: string) => { send({ removes: [id] }); for (let i = 0; i < 200; i++) layer.update(0.05, now += 50); },
    /** The picture on board `id`; from now on it is counted how often it is given back. */
    picture: (id: string) => { let map: THREE.Texture | null = null; inner.drawn.get(id)!.obj.traverse((o) => { if (o.name === 'sign-face') map ??= ((o as THREE.Mesh).material as THREE.MeshStandardMaterial).map; });
      const m = map! as THREE.Texture; assert.ok(m, `${id} shows a picture`); if (!back.has(m)) { back.set(m, 0); m.addEventListener('dispose', () => back.set(m, back.get(m)! + 1)); } return m; },
    back: (m: THREE.Texture) => back.get(m)!, end: () => { layer.dispose(); globals.document = had; } };
}

for (const streams of [false, true]) test(`a board gives its picture back: ${streams ? 'a large world, drawn round the camera' : 'a small world, drawn whole'}`, async (t) => {
  const f = await fixture(streams); t.after(f.end);
  f.write('e_1', 'BREAD 3'); const first = f.picture('e_1');
  f.write('e_1', 'BREAD 4'); const second = f.picture('e_1');
  assert.notEqual(second, first); assert.equal(f.back(first), 1, 'written anew'); assert.equal(f.back(second), 0, 'the one on it stays');
  f.write('e_1', 'BREAD 3'); assert.notEqual(f.picture('e_1'), first, 'painted again, not kept for ever'); assert.equal(f.back(second), 1);
  const last = f.picture('e_1'); f.take('e_1');
  assert.equal(f.inner.drawn.has('e_1'), false); assert.equal(f.back(last), 1, 'taken away');
  if (streams) { f.write('e_2', 'HARBOUR'); const far = f.picture('e_2'); f.inner.unload('e_2'); assert.equal(f.back(far), 1, 'left behind'); }
});

test('two boards that say the same: the one that stays keeps what was painted, and so does one that comes after', async (t) => {
  const f = await fixture(false); t.after(f.end);
  f.write('e_1', 'OPEN'); f.write('e_2', 'OPEN', 4); const shared = f.picture('e_1'); assert.equal(f.picture('e_2'), shared, 'one picture for both');
  f.take('e_1'); assert.equal(f.picture('e_2'), shared); assert.ok(shared.image, 'its paint is still there: three.js sends it up again as it is next drawn');
  f.write('e_3', 'OPEN', 8); assert.ok(f.picture('e_3').image);
  const later = f.picture('e_3'), n = f.back(shared); f.take('e_2');
  assert.equal(f.back(shared), n + 1, 'and the last one that shows it gives it back'); assert.equal(f.back(later), 0);
});
