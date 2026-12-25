import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { packCorners } from '../src/rendering/packed-corners.ts';
import { StaticBatchOwner } from '../src/rendering/StaticBatchOwner.ts';

// #10663: a merged shape's directions and colours take 4 bytes a corner each. A shader still reads three numbers.
const shape = (normals: number[], colours: number[]) => {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(normals.map((_, i) => i), 3));
  g.setAttribute('normal', new THREE.Float32BufferAttribute(normals, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(colours, 3)); return g;
};
const bytes = (g: THREE.BufferGeometry) => Object.values(g.attributes).reduce((n, a) => n + a.array.byteLength, 0) / g.attributes.position.count;
const three = (a: THREE.BufferAttribute | THREE.InterleavedBufferAttribute, i: number) => new THREE.Vector3(a.getX(i), a.getY(i), a.getZ(i));

test('direction and colour take four bytes each, still three numbers, on a grid of four bytes; places stay as they are', () => {
  const g = shape([0, 1, 0, 0.6, 0, 0.8, -1, 0, 0], [0, 0.5, 1, 0.02, 0.2, 0.9, 1, 1, 1]), place = g.attributes.position; packCorners(g);
  assert.equal(bytes(g), 20); assert.equal(g.attributes.position, place);
  for (const name of ['normal', 'color']) { const a = g.attributes[name] as THREE.InterleavedBufferAttribute; assert.equal(a.itemSize, 3); assert.equal(a.count, 3); assert.equal(a.data.stride * a.array.BYTES_PER_ELEMENT, 4); assert.ok(a.normalized); }
  assert.ok(three(g.attributes.normal, 1).distanceTo(new THREE.Vector3(0.6, 0, 0.8)) < 0.005); assert.deepEqual(three(g.attributes.normal, 2).toArray(), [-1, 0, 0]);
  assert.deepEqual(three(g.attributes.color, 2).toArray(), [1, 1, 1]); assert.equal(g.attributes.color.getX(0), 0);
  for (const [i, k, want] of [[0, 'getY', 0.5], [1, 'getX', 0.02], [1, 'getZ', 0.9]] as const) assert.ok(Math.abs(g.attributes.color[k](i) - want) <= 0.5 / 255 + 1e-6);
});

test('a direction of any length keeps where it points, and none stays none', () => {
  const g = shape([0, 5, 0, 0.003, 0, 0.004, 0, 0, 0], new Array(9).fill(0.5)); packCorners(g);
  assert.deepEqual(three(g.attributes.normal, 0).toArray(), [0, 1, 0]); assert.ok(three(g.attributes.normal, 1).distanceTo(new THREE.Vector3(0.6, 0, 0.8)) < 0.005); assert.equal(three(g.attributes.normal, 2).length(), 0);
  let worst = 0; for (let i = 0; i < 3000; i++) {   // every way round: never more than half a degree off
    const v = new THREE.Vector3().setFromSphericalCoords(1, Math.acos(1 - 2 * (i + 0.5) / 3000), i * 2.399963), h = shape(v.toArray(), [0, 0, 0]); packCorners(h); worst = Math.max(worst, three(h.attributes.normal, 0).angleTo(v));
  }
  assert.ok(THREE.MathUtils.radToDeg(worst) < 0.5, String(THREE.MathUtils.radToDeg(worst)));
});

test('a material that lays a pattern along the direction gets it in eight bytes, exact to a hundredth of a degree', () => {
  let worst = 0; for (let i = 0; i < 500; i++) {
    const v = new THREE.Vector3().setFromSphericalCoords(1, Math.acos(1 - 2 * (i + 0.5) / 500), i * 2.399963), h = shape(v.toArray(), [0, 0, 0]); packCorners(h, true); assert.equal(bytes(h), 24); worst = Math.max(worst, three(h.attributes.normal, 0).distanceTo(v));
  }
  assert.ok(worst < 1e-4, String(worst));
});

test('a colour brighter than 1 keeps its brightness: that shape takes eight bytes', () => {
  const g = shape([0, 1, 0, 0, 1, 0], [0.02, 0.5, 1, 3.5, 0.001, 0]); packCorners(g);
  const a = g.attributes.color as THREE.InterleavedBufferAttribute; assert.equal(bytes(g), 24); assert.equal(a.normalized, false); assert.equal((a.data as unknown as { isFloat16BufferAttribute: boolean }).isFloat16BufferAttribute, true);
  const at = (i: number, k: number) => THREE.DataUtils.fromHalfFloat(a.array[i * 4 + k]); assert.equal(at(1, 0), 3.5); assert.ok(Math.abs(at(0, 0) - 0.02) < 2e-5); assert.ok(Math.abs(at(1, 1) - 0.001) < 1e-6);
});

test('what is packed already, or has another form, stays the same', () => {
  const g = shape([0, 1, 0], [0.1, 0.2, 0.3]); packCorners(g); const { normal, color } = g.attributes; packCorners(g); assert.equal(g.attributes.normal, normal); assert.equal(g.attributes.color, color);
  const h = shape([0, 1, 0], [0, 0, 0]), clear = new THREE.Float32BufferAttribute([1, 1, 1, 0.5], 4); h.setAttribute('color', clear); packCorners(h); assert.equal(h.attributes.color, clear);
});

test('merged things: packed on the card, also from colours that came in bytes; the limits and the things themselves stay as they were', async () => {
  const scene = new THREE.Scene(), root = new THREE.Group(), material = new THREE.MeshStandardMaterial({ vertexColors: true });
  const box = (x: number, colour: THREE.BufferAttribute) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), material); m.geometry.setAttribute('color', colour); m.position.x = x; root.add(m); return m; };
  const a = box(0, new THREE.Float32BufferAttribute(new Array(72).fill(0.25), 3)), b = box(2, new THREE.BufferAttribute(new Uint8Array(72).fill(51), 3, true)); scene.add(root); scene.updateMatrixWorld(true);
  const ray = () => new THREE.Raycaster(new THREE.Vector3(2, 5, 0.1), new THREE.Vector3(0, -1, 0)).intersectObject(root, true).map((h) => [h.object.uuid, h.distance, h.face?.normal.toArray()]), met = ray(); assert.equal(met[0][0], b.uuid);
  const owner = new StaticBatchOwner(scene); await owner.prepare([root], { generation: 1, sharePlainMaterials: true });
  const g = (owner.group.children[0] as THREE.Mesh).geometry, said = owner.inspection(); assert.equal(said.batches, 1); assert.equal(g.attributes.position.count, 48); assert.equal(bytes(g), 20);
  assert.equal(said.mergedBytes - said.cardBytes, 48 * 16); assert.ok(Math.abs(g.attributes.color.getX(0) - 0.25) < 0.002); assert.ok(Math.abs(g.attributes.color.getX(40) - 0.2) < 1e-6);
  owner.withRender(() => assert.equal(a.visible, false)); assert.deepEqual(ray(), met); assert.ok(a.geometry.attributes.normal.array instanceof Float32Array);
  owner.reset(); await owner.prepare([root], { generation: 2, sharePlainMaterials: true }); assert.equal(bytes((owner.group.children[0] as THREE.Mesh).geometry), 20); owner.dispose();   // the way back after a lost graphics context
});
