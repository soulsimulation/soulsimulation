// #11074: boats drawn from a creator's own model lie in the water by their hull, however many stand in the world.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { Entity, StoredDef } from '@souls/world-compiler';
(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
const { setAssetLoader } = await import('./gltf-assets.ts'), { planEager } = await import('./lazy-assets.ts'), { meshFor } = await import('./registry.ts'), { floatOf } = await import('./afloat.ts');
await import('./mesh.mesh.ts'); await new Promise((r) => setTimeout(r, 1));

/** Three things with one model, 1 m high and 3 m long, a moment after it has loaded. */
async function three(name: string, extra: object) {
  const loader = new GLTFLoader(); loader.loadAsync = (async () => { const g = new THREE.Group(); g.add(new THREE.Mesh(new THREE.BoxGeometry(1, 1, 3).translate(0, 0.5, 0), new THREE.MeshStandardMaterial())); return { scene: g, scenes: [g], animations: [], userData: {} }; }) as never;
  setAssetLoader(loader); planEager({ entities: [] }, () => undefined, () => null);
  const def = { ref: `x/${name}@1`, name: `x-${name}`, hash: name, tags: [], size: { box: [1, 1, 3] }, components: {}, params: {}, slots: [], surfaces: [], parts: [], solids: [], make: { kind: 'mesh', asset: name.repeat(64) }, ...extra } as unknown as StoredDef;
  const scene = new THREE.Scene(), root = new THREE.Group(); scene.add(root);
  const holders = [0, 1, 2].map((i) => { const h = meshFor(def)!.build({ def, entity: { id: `e_${name}${i}`, def: def.ref } as Entity, materials: { get: () => new THREE.MeshStandardMaterial() } } as never) as THREE.Object3D; h.position.x = i * 4; root.add(h); return h; });
  const camera = new THREE.PerspectiveCamera(); camera.position.set(4, 1, 10); camera.updateMatrixWorld();
  // a model is asked for when its thing is first drawn
  for (let frame = 1; frame < 30; frame++) {
    scene.updateMatrixWorld(true); const hooked: THREE.Object3D[] = []; scene.traverse((o) => { if (o.onBeforeRender !== THREE.Object3D.prototype.onBeforeRender) hooked.push(o); });
    for (const o of hooked) try { o.onBeforeRender({ info: { render: { frame } } } as never, scene, camera, null as never, null as never, null as never); } catch { /* a hook that needs a real renderer */ }
    await new Promise((r) => setTimeout(r, 3));
  }
  return holders.map((h) => floatOf(h)?.sinks ?? null);
}

test('three boats of one model each keep their hull; three crates of one model are drawn as one group', async () => {
  const boats = await three('a', { anchor: 'float', tags: ['boat'] });
  for (const sinks of boats) assert.ok(sinks !== null && Math.abs(sinks - 1 / 3) < 0.02, `each goes down by a third of its hull: ${boats}`);
  assert.deepEqual(await three('b', { anchor: 'base' }), [null, null, null]);
});
