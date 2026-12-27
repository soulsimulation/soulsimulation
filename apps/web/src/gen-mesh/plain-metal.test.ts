import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { mirrorPlainLight } from './plain-metal.ts';

const patched = (m: THREE.Material) => m.onBeforeCompile !== THREE.Material.prototype.onBeforeCompile;
const text = (m: THREE.Material) => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} };
  m.onBeforeCompile(shader as never, null as never); return shader.fragmentShader;
};

test('metal mirrors the hemisphere light, before three gathers the light and only without surroundings', () => {
  const m = new THREE.MeshStandardMaterial({ metalness: 1 }); mirrorPlainLight(m);
  const s = text(m), at = s.indexOf('radiance += around'), end = s.indexOf('#include <lights_fragment_end>');
  assert.ok(at > 0 && at < end, 'the text three edits is there');
  assert.match(s.slice(0, at), /! defined\( USE_ENVMAP \)/);
  assert.notEqual(m.customProgramCacheKey(), new THREE.MeshStandardMaterial().customProgramCacheKey());
});

test('a material without metal keeps its program, and one with a patch of its own keeps that', () => {
  const paint = new THREE.MeshStandardMaterial({ metalness: 0 }); mirrorPlainLight(paint); assert.ok(!patched(paint));
  const own = new THREE.MeshStandardMaterial({ metalness: 1 }), hook = () => {}; own.onBeforeCompile = hook; mirrorPlainLight(own); assert.equal(own.onBeforeCompile, hook);
});

test('a copy for one thing (a tint, a glow) mirrors too', () => {
  const m = new THREE.MeshStandardMaterial({ metalness: 1 }); mirrorPlainLight(m);
  const twice = m.clone().clone(); assert.equal(text(twice), text(m)); assert.equal(twice.customProgramCacheKey(), m.customProgramCacheKey());
});

test('only a model a creator brought: the library\'s, with the same numbers, shares no material with it', async (t) => {
  const location = Object.getOwnPropertyDescriptor(globalThis, 'location');
  Object.defineProperty(globalThis, 'location', { configurable: true, value: new URL('http://localhost/w/plain-metal') });
  t.after(() => { if (location) Object.defineProperty(globalThis, 'location', location); else Reflect.deleteProperty(globalThis, 'location'); });
  const { loadAsset, mirrorsPlainLight, setAssetLoader, setAssetSource } = await import('./gltf-assets.ts');
  const loader = new GLTFLoader(); t.after(setAssetLoader(loader));
  loader.loadAsync = async () => {
    const scene = new THREE.Group();
    for (const metalness of [1, 1, 0]) scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ metalness, roughness: 0.35 })));
    return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF;
  };
  const drawn = (g: GLTF) => g.scene.children.map((o) => (o as THREE.Mesh).material as THREE.MeshStandardMaterial).filter((m) => m?.name === 'merged');
  const library = drawn(await loadAsset('1'.repeat(64)));
  setAssetSource('2'.repeat(64), 'http://localhost/v2/uploads/x'); const brought = drawn(await loadAsset('2'.repeat(64)));
  assert.deepEqual([null, 'an-own-world-1', 'mars-2027-1', 'verdelis-eden-1'].map((w) => mirrorsPlainLight('2'.repeat(64), w)), [true, true, false, false], 'a world with a look of its own is left as it is');
  assert.equal(library.length, 2); assert.ok(library.every((m) => !patched(m)));
  assert.deepEqual(brought.map((m) => [m.metalness, patched(m)]), [[1, true], [0, false]]);
  assert.ok(library.includes(brought[1]), 'what is not metal is still one material for all');
});
