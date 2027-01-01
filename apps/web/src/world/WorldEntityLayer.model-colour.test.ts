// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.model-colour.test.ts
// A thing drawn from a model file is in every picture while it gets another colour or state: the picture that is replaced goes
// when the next one has its model, also when several changes come in a row, the thing is moved, or its file is broken.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { WorldModel, coreLibrary, type StoredDef } from '@souls/world-compiler';

const later = (ms = 0) => new Promise((r) => setTimeout(r, ms));

async function fixture(sha: string, file: () => Promise<THREE.Group>) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister());
  await import('../gen-mesh/kit.mesh.ts'); await import('../gen-mesh/mesh.mesh.ts');
  const { setAssetLoader } = await import('../gen-mesh/gltf-assets.ts'), loader = new GLTFLoader();
  loader.loadAsync = (async () => { const g = await file(); return { scene: g, scenes: [g], animations: [], userData: {} }; }) as never; setAssetLoader(loader);
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'colour' }); model.library = coreLibrary();
  model.defs.set('x/statue@1', { ref: 'x/statue@1', name: 'x-statue', hash: sha.slice(0, 8), tags: [], size: { box: [1, 1, 1] }, components: {}, params: {}, slots: [], surfaces: [], parts: [], solids: [], make: { kind: 'mesh', asset: sha } } as unknown as StoredDef);
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as { model: WorldModel; seq: number; now: number; signal: AbortSignal; thingsGroup: THREE.Object3D };
  inner.model = model; layer.active = true; inner.seq = 10; inner.now = 1000; inner.signal = new AbortController().signal; new THREE.Scene().add(layer.group);
  let now = 1000, seq = 10, shot = 0;
  const thing = { id: 'e_00000001', def: 'x/statue@1', in: { parent: 'world' }, p: [0, 0, 0], r: 0, by: 'v2', born: 0, v: 1 };
  const send = (more: object) => layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: ++seq, by: 'engine', diff: { upserts: [{ ...thing, ...more, v: seq }], removes: [], defs: [], tiles: [] } } as never]);
  /** One picture: where the bodies of the thing are that are drawn in it (its model, or the box for a broken file). */
  const picture = () => {
    now += 16; layer.update(0.016, now); inner.thingsGroup.updateMatrixWorld(true);
    const at: number[] = [];
    inner.thingsGroup.traverseVisible((o) => { if ((o as THREE.Mesh).isMesh && (o.name === 'body' || o.name === 'asset missing')) at.push(o.getWorldPosition(new THREE.Vector3()).x); });
    // the page's camera meets the hooks of what is drawn (a file that waits for it is asked for there)
    const camera = new THREE.PerspectiveCamera(); inner.thingsGroup.traverse((o) => { if (o.onBeforeRender !== THREE.Object3D.prototype.onBeforeRender) o.onBeforeRender({ info: { render: { frame: shot } } } as never, null as never, camera, null as never, null as never, null as never); });
    shot++;
    return at;
  };
  return { layer, send, picture };
}
const body = () => { const g = new THREE.Group(), m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); m.name = 'body'; g.add(m); return g; };

for (const [what, sha, file] of [['its file is there', 'a'.repeat(64), async () => body()], ['its file is broken', 'b'.repeat(64), async () => { throw Error('404'); }]] as const) {
  test(`a thing drawn from a model file is in every picture while its colour changes: ${what}`, async (t) => {
    const f = await fixture(sha, file); t.after(() => f.layer.dispose());
    f.send({}); let n = 0; while (!f.picture().length) { assert.ok(n++ < 200, 'drawn'); await later(5); }
    for (let i = 0; i < 60; i++) f.picture();
    const seen: number[][] = [];
    const look = async (more: object, pictures = 4) => { f.send(more); for (let i = 0; i < pictures; i++) { seen.push(f.picture()); await later(); } };
    await look({ state: { tint: 1 } });
    assert.deepEqual(seen, [[0], [0], [0], [0]], 'one of it in each');
    seen.length = 0; f.send({ state: { tint: 2 } }); f.send({ state: { tint: 3 } }); await look({ state: { tint: 4 } });
    assert.deepEqual(seen, [[0], [0], [0], [0]], 'three changes before one picture');
    seen.length = 0; await look({ state: { tint: 5 }, p: [2, 0, 0] });
    assert.ok(seen.every((at) => at.length === 1)); assert.deepEqual(seen.slice(1), [[2], [2], [2]], 'moved at the same time');
    f.layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: 1e6, by: 'engine', diff: { upserts: [], removes: ['e_00000001'], defs: [], tiles: [] } } as never]);
  });
}

test('#11553: a thing whose model comes from a file is worn as it comes in, at its real size, and plain again when nothing wears it', async (t) => {
  const f = await fixture('c'.repeat(64), async () => body()); t.after(() => f.layer.dispose());
  const drawn = () => { const all: THREE.Mesh[] = []; (f.layer as unknown as { thingsGroup: THREE.Object3D }).thingsGroup.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.name === 'body') all.push(o as THREE.Mesh); }); return all; };
  const shown = async (more: object) => { f.send(more); for (let n = 0; n < 40; n++) { f.picture(); await later(2); } const [m, ...rest] = drawn(); assert.equal(rest.length, 0, 'one of it'); const of = m.geometry.attributes.wornOf; return of ? [(of.getX(0) % 101) / 100, Math.floor(of.getX(0) / 101) / 100, of.getZ(0)] : null; };
  assert.deepEqual(await shown({ state: { weathered: '60 20' } }), [0.6, 0.2, 1]);
  assert.deepEqual(await shown({ state: { weathered: '60 20' }, s: 2 }), [0.6, 0.2, 2], 'made larger');
  assert.deepEqual(await shown({ state: { weathered: '10 0' }, s: 2 }), [0.1, 0, 2]);
  assert.equal(await shown({ state: {}, s: 2 }), null);
});
