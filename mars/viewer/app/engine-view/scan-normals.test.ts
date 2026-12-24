import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { turnScanNormals } from './scan-normals.ts';

const KALAMA = { bytes: 70554, points: 10365 };
/** A loaded file as GLTFLoader hands it over: packed shape of `bytes`, `points` points, worn by `wearers` meshes. */
function file({ bytes, points }: { bytes: number; points: number }, { inside = true, wearers = 1, tangents = false } = {}) {
  const geometry = new THREE.BufferGeometry(), fill = (size: number, one: number[]) => new THREE.BufferAttribute(new Float32Array(points * size).map((_, i) => one[i % size]), size);
  geometry.setAttribute('position', fill(3, [0.1, 0.2, 0.3])); geometry.setAttribute('normal', fill(3, [0, 0, 1])); if (tangents) geometry.setAttribute('tangent', fill(4, [1, 0, 0, -1]));
  const scene = new THREE.Group(), associations = new Map<object, object>();
  for (let i = 0; i < wearers; i++) { const mesh = new THREE.Mesh(geometry); associations.set(mesh, { meshes: 0, primitives: 0 }); scene.add(mesh); }
  const json = { bufferViews: [{ byteLength: 5 }, { byteLength: bytes }], meshes: [{ primitives: [{ extensions: { KHR_draco_mesh_compression: { bufferView: 1, attributes: { POSITION: 1, ...(inside ? { NORMAL: 0 } : {}) } } } }] }] };
  return { gltf: { scene, parser: { json, associations } } as unknown as GLTF, at: (name: string) => [...geometry.getAttribute(name).array.slice(0, name === 'tangent' ? 4 : 3)].map((x) => Math.round(x * 100) / 100 + 0) };
}

test('a known head has its normals and tangents turned to its shape, and the shape stays', () => {
  const { gltf, at } = file(KALAMA, { tangents: true });
  turnScanNormals(gltf);
  assert.deepEqual(at('normal'), [-0.03, 0, -1], 'half a turn and 1.7 degrees round the upright axis');
  assert.deepEqual(at('tangent'), [-1, 0, 0.03, -1], 'turned alike; its sign stays');
  assert.deepEqual(at('position'), [0.1, 0.2, 0.3]);
});

test('a shape that two meshes share is turned once', () => {
  const { gltf, at } = file(KALAMA, { wearers: 2 });
  turnScanNormals(gltf);
  assert.deepEqual(at('normal'), [-0.03, 0, -1]);
});

test('a head whose file was mended is left alone: another length, or its normals beside the pack', () => {
  for (const { gltf, at } of [file({ ...KALAMA, bytes: 74266 }), file(KALAMA, { inside: false })]) { turnScanNormals(gltf); assert.deepEqual(at('normal'), [0, 0, 1]); }
});

test('a file nobody measured is left alone, also one of the same length', () => {
  for (const { gltf, at } of [file({ bytes: 1234, points: 30 }), file({ ...KALAMA, points: 10364 })]) { turnScanNormals(gltf); assert.deepEqual(at('normal'), [0, 0, 1]); }
});
