// A thing that is a loaded model (a cup, a chair of the Mars library) was not drawn in a hand at all: a model is empty in the
// moment it is asked for, also one whose file the page has, and the hand measured it in that moment and let it go.
import test from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, setHeldKinds } from './creator-kinds.ts';

(globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/test/');
const later = globalThis.setTimeout; globalThis.setTimeout = ((f: () => void, ms = 0) => { const t = later(f, ms); if (ms >= 6000) t.unref(); return t; }) as never; // the page's long waits don't hold this file open
const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
const hook = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export {meshFor} from './registry.ts';" } : next(url, context); } });
const { WorldEntityLayer } = await import('../world/WorldEntityLayer.ts').finally(() => hook.deregister());
const { setAssetLoader } = await import('../gen-mesh/gltf-assets.ts'), { planEager } = await import('../gen-mesh/lazy-assets.ts');
await import('../gen-mesh/mesh.mesh.ts'); await new Promise((r) => setTimeout(r, 1));

const Q = 2 ** 30, body = { id: 'b.1', kind: 'souls:humanoid@1', parent: null, soul: 's', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null };
const meshes = (o: THREE.Object3D) => { let n = 0; o.traverse((c) => { if ((c as THREE.Mesh).isMesh && c.name !== 'asset frame hook') n++; }); return n; };

for (const def of ['core-mars-table-cup@2', 'core-mars-folding-chair@2']) for (const seen of [true, false]) test(`${def}, ${seen ? 'seen on its table before' : 'first seen in a hand'}: it is in the hand from the first picture on, and its model fills in`, async () => {
  let give = () => {}; const file = new Promise<void>((ok) => { give = ok; }), loader = new GLTFLoader(), [w, h, d] = coreLibrary().get(def)!.size.box as [number, number, number];
  loader.loadAsync = (async () => { await file; const g = new THREE.Group(); g.add(new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshStandardMaterial())); return { scene: g, scenes: [g], animations: [], userData: {} }; }) as never;
  const undo = setAssetLoader(loader); planEager({ entities: seen ? [{ id: 'e_table', def }] as never : [] }, (ref) => coreLibrary().get(ref), () => [0, 0]);
  const kinds = new CreatorKinds(), release = setHeldKinds(kinds), layer = new WorldEntityLayer((p) => p), model = new WorldModel({ constants: { ground: 'land' }, seed: 'held' });
  model.library = coreLibrary(); (layer as unknown as { model: WorldModel }).model = model;
  const thing = { id: 'w.1', kind: `eden:${def.split('@')[0].replaceAll('-', '_')}@1220${'ab'.repeat(32)}`, parent: 'b.1', slot: 1, pos: [0, 0, 0] as const, rot: [Q, 0, 0, 0] as const, origin: 'e_thing001', def };
  kinds.apply([body, thing] as never, []);
  const scene = new THREE.Scene(), box = { min: [-w / 2, 0, -d / 2], max: [w / 2, h, d / 2] };
  try {
    const held = layer.heldPicture(thing as never); assert.ok(held, 'it is in the hand before its file is here');
    assert.deepEqual(held.bounds, box, 'held by the size its def states'); assert.notEqual(held.current?.(), false, 'and not asked for again in every picture');
    scene.add(held.object);
    for (const o of [held.object, ...held.object.children]) o.onBeforeRender({ info: { render: { frame: 1 } } } as never, scene, new THREE.PerspectiveCamera(), null as never, null as never, null as never);
    give(); for (let i = 0; i < 100 && !meshes(held.object); i++) await new Promise((r) => setTimeout(r, 5));
    assert.ok(meshes(held.object), 'its model came into the hand');
    const again = layer.heldPicture(thing as never)!; assert.deepEqual(again.bounds, box, 'one whose file the page has, too'); again.dispose();
    const probe = layer.heldPicture(thing as never, 'probe')!; assert.deepEqual(probe.bounds, box); assert.equal(probe.object.children.length, 0); probe.dispose();
    held.dispose(); assert.equal(held.object.parent, null);
  } finally { give(); release(); layer.dispose(); undo(); }
});
