// #10584: merging and the shadow copy leave a model alone when its meshes are large already.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { mergeStatic } from './static-merge.ts';
import { addShadowProxy } from './shadow-proxy.ts';
import { preciseBounds } from './fast-geometry.ts';

/** A packed mesh as a model file holds it: 16-bit places and normals, put in their place by the node. */
function packed(points: number, material: THREE.Material, at = 0): THREE.Mesh {
  const g = new THREE.BufferGeometry(), pos = new Int16Array(points * 3), nor = new Int16Array(points * 3), index = new Uint16Array(points);
  for (let i = 0; i < points; i++) { pos.set([i % 1000, (i * 7) % 900, (i * 13) % 800], i * 3); nor.set([0, 32767, 0], i * 3); index[i] = i; }
  g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.BufferAttribute(nor, 3, true)); g.setAttribute('uv', new THREE.BufferAttribute(new Uint16Array(points * 2), 2, true));
  g.setIndex(new THREE.BufferAttribute(index, 1));
  const m = new THREE.Mesh(g, material); m.castShadow = true; m.position.set(at, 0, 1); m.rotation.y = 0.4; m.scale.setScalar(1 / 1024); return m;
}
const pictured = () => new THREE.MeshStandardMaterial({ map: new THREE.Texture() });
const model = (...meshes: THREE.Object3D[]) => { const root = new THREE.Group(); root.add(...meshes); return root; };
const meshes = (root: THREE.Object3D) => { const out: THREE.Mesh[] = []; root.traverse((o) => { if ((o as THREE.Mesh).isMesh) out.push(o as THREE.Mesh); }); return out; };

const same = (a: THREE.Box3, b: THREE.Box3) => { for (const k of ['x', 'y', 'z'] as const) { assert.ok(Math.abs(a.min[k] - b.min[k]) < 1e-5); assert.ok(Math.abs(a.max[k] - b.max[k]) < 1e-5); } };

test('large pieces keep their meshes, their packing and their materials, and get no shadow copy', () => {
  const named = new THREE.MeshStandardMaterial({ name: 'clay' }), parts = [packed(9000, named), packed(8000, named, 2), packed(300, named, 4)], root = model(...parts),
    was = preciseBounds(root)!.clone(), shapes = parts.map((m) => m.geometry);
  assert.deepEqual(mergeStatic(root, false), { before: 3, after: 3 }); assert.equal(addShadowProxy(root), 0);
  assert.deepEqual(meshes(root).map((m) => m.geometry), shapes); assert.ok(meshes(root).every((m) => m.material === named && m.castShadow && m.geometry.attributes.position.array instanceof Int16Array));
  same(was, preciseBounds(root)!);
});

test('many small pieces are merged and share one shadow copy, as before', () => {
  const root = model(...[0, 1, 2, 3].map((i) => packed(300, new THREE.MeshStandardMaterial({ color: i }), i)));
  assert.deepEqual(mergeStatic(root, false), { before: 4, after: 1 });
  const [one] = meshes(root); assert.equal(one.geometry.attributes.position.count, 1200); assert.ok(one.geometry.attributes.position.array instanceof Float32Array);
  const two = model(packed(300, new THREE.MeshStandardMaterial()), packed(300, pictured(), 1)); assert.equal(addShadowProxy(two), 2);
});

test('a mesh with a picture of its own stays packed when it is not small, in the same place', () => {
  const root = model(packed(3000, pictured()), packed(3000, pictured(), 2), packed(500, pictured(), 4)), was = preciseBounds(root)!.clone();
  assert.deepEqual(mergeStatic(root, false), { before: 3, after: 3 });
  assert.deepEqual(meshes(root).map((m) => m.geometry.attributes.position.array.constructor.name), ['Int16Array', 'Int16Array', 'Float32Array']);
  same(was, preciseBounds(root)!);
  assert.ok(meshes(root).every((m) => m.castShadow));
});

test('one that a node cannot hold (sheared) is rewritten, with its picture', () => {
  const lean = new THREE.Group(), map = pictured(), m = packed(3000, map); lean.scale.set(1, 3, 1); m.rotation.z = 0.7; lean.add(m);
  const root = model(lean, packed(3000, pictured(), 2), packed(3000, pictured(), 4)); mergeStatic(root, false);
  const its = meshes(root).find((x) => x.material === map)!; assert.ok(its.geometry.attributes.position.array instanceof Float32Array);
});

test('a side with one caster gets no copy of it; a side with two does', () => {
  const both = () => new THREE.MeshStandardMaterial({ side: THREE.DoubleSide }), alone = model(packed(300, pictured()), packed(300, both(), 1));
  assert.equal(addShadowProxy(alone), 0); assert.ok(meshes(alone).every((m) => m.castShadow && !m.userData.shadowProxy));
  const three = model(packed(300, pictured()), packed(300, both(), 1), packed(300, both(), 2)); assert.equal(addShadowProxy(three), 2);
  assert.deepEqual(meshes(three).map((m) => [m.castShadow, !!m.userData.shadowProxy]), [[true, false], [false, false], [false, false], [true, true]]);
});

test('what the wind would move is merged as before, whatever its size', () => {
  const root = model(packed(9000, pictured()), packed(8000, pictured(), 2), packed(9000, pictured(), 4)); root.name = 'Palm leaves';
  mergeStatic(root, false); assert.ok(meshes(root).every((m) => m.geometry.attributes.position.array instanceof Float32Array && !m.userData.place));
});

test('kept pieces look to the rest of the page like merged ones: same parent, name and shadows, and their place written down', () => {
  const inner = new THREE.Group(), piece = packed(9000, pictured()); piece.name = 'flag of leaves'; piece.castShadow = false; inner.position.y = 2; inner.add(piece);
  const root = model(inner, packed(8000, pictured(), 2), packed(8000, pictured(), 3)); mergeStatic(root, false);
  for (const m of meshes(root)) { m.updateMatrix(); assert.deepEqual([m.parent, m.name, m.castShadow, m.receiveShadow], [root, 'merged', true, true]); m.matrix.elements.forEach((v, i) => assert.ok(Math.abs(v - m.userData.place[i]) < 1e-9)); }
  const copy = root.clone(); assert.deepEqual(meshes(copy)[0].userData.place, meshes(root)[0].userData.place);
});
