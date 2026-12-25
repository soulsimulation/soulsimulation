// Phone arrival (lane L3): WorldVisibilityInstances splits big meshes into triangle cells for camera rays. However
// the points are stored, a cell's box holds its triangles, each triangle is in one cell, and the rays hit what three's own hit.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldVisibilityInstances } from '../src/WorldVisibilityInstances.ts';

function terrainLike(n: number, indexed: boolean, seed: number) {
  let s = seed; const r = () => ((s = (s * 1103515245 + 12345) >>> 0) / 4294967296);
  const g = indexed ? new THREE.PlaneGeometry(80, 60, n, n) : new THREE.PlaneGeometry(80, 60, n, n).toNonIndexed();
  const p = g.attributes.position as THREE.BufferAttribute;
  for (let i = 0; i < p.count; i++) p.setZ(i, (r() - 0.5) * 6 + (i % 7 === 0 ? -0 : 0));
  g.rotateX(-Math.PI / 2); g.computeBoundingSphere(); g.computeBoundingBox();
  return g;
}
type Cells = { cells: { box: THREE.Box3; geometry: THREE.BufferGeometry }[] } | null;
const cellsOf = (v: WorldVisibilityInstances, m: THREE.Mesh) => (v as unknown as { cellsOf(m: THREE.Mesh): Cells }).cellsOf(m);
const dump = (c: Cells) => c && c.cells.map((x) => ({ box: [...x.box.min.toArray(), ...x.box.max.toArray()], index: Array.from(x.geometry.index!.array) }));

test('cells are the same for points in a row and points between others (indexed, non-indexed, draw ranges), and rays hit the same', () => {
  for (const [n, indexed, seed] of [[40, true, 1], [37, false, 2], [64, true, 3]] as const) {
    const g = terrainLike(n, indexed, seed);
    if (seed === 3) g.setDrawRange(300, 9000);
    const mesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }));
    mesh.position.set(3, 1, -2); mesh.updateMatrixWorld(true);
    const fast = dump(cellsOf(new WorldVisibilityInstances(), mesh));
    const p = g.attributes.position as THREE.BufferAttribute, ib = new THREE.InterleavedBuffer(new Float32Array(p.array), 3);
    const g2 = g.clone(); g2.setAttribute('position', new THREE.InterleavedBufferAttribute(ib, 3, 0)); g2.boundingSphere = g.boundingSphere; g2.boundingBox = g.boundingBox; g2.setDrawRange(g.drawRange.start, g.drawRange.count);
    const slow = dump(cellsOf(new WorldVisibilityInstances(), new THREE.Mesh(g2, mesh.material)));
    assert.ok(fast && fast.length > 4, `cells ${fast?.length}`);
    assert.deepEqual(fast, slow);
    const v = new WorldVisibilityInstances(), ray = new THREE.Raycaster(), hits: THREE.Intersection[] = [], stock: THREE.Intersection[] = [];
    for (let i = 0; i < 50; i++) {
      ray.set(new THREE.Vector3(-30 + i * 1.3, 20, -20 + i * 0.7), new THREE.Vector3(0.1, -1, 0.05).normalize()); ray.near = 0; ray.far = 100;
      hits.length = 0; stock.length = 0; v.intersect(mesh, ray, hits); mesh.raycast(ray, stock);
      assert.deepEqual(hits.map((h) => [h.distance, ...h.point.toArray()]).sort((a, b) => a[0] - b[0]), stock.map((h) => [h.distance, ...h.point.toArray()]).sort((a, b) => a[0] - b[0]));   // (a cell's faceIndex counts within the cell)
    }
  }
});
test('packed points (#10655): boxes hold their triangles, no triangle is lost, rays hit what three\'s own hit', () => {
  const plain = terrainLike(48, true, 5), at = plain.attributes.position.array, n = at.length / 3, most = 41, near = at.map((v) => v / most);
  const packed = (Type: Int16ArrayConstructor | Int8ArrayConstructor, top: number, stride: number) => { const d = new Type(n * stride).fill(77); for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) d[i * stride + k + stride - 3] = Math.round(near[i * 3 + k] * top); return d; };
  const half = new Uint16Array(near.length); near.forEach((v, i) => { half[i] = THREE.DataUtils.toHalfFloat(v); });
  const kinds: [string, THREE.BufferAttribute | THREE.InterleavedBufferAttribute][] = [
    ['16 bits', new THREE.BufferAttribute(packed(Int16Array, 32767, 3), 3, true)], ['8 bits', new THREE.BufferAttribute(packed(Int8Array, 127, 3), 3, true)],
    ['16 bits with a gap', new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(packed(Int16Array, 32767, 4), 4), 3, 1, true)],
    ['whole numbers', new THREE.BufferAttribute(packed(Int16Array, 32767, 3), 3)], ['half floats', new THREE.Float16BufferAttribute(half, 3)],
  ];
  for (const [name, position] of kinds) {
    const g = new THREE.BufferGeometry(); g.setIndex(plain.index); g.setAttribute('position', position); g.computeBoundingSphere(); g.computeBoundingBox();
    const mesh = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide })), size = name === 'whole numbers' ? most / 32767 : most; mesh.scale.setScalar(size); mesh.position.set(3, 1, -2); mesh.updateMatrixWorld(true);
    const v = new WorldVisibilityInstances(), cells = cellsOf(v, mesh)!, p = new THREE.Vector3(), seen: string[] = [];
    for (const c of cells.cells) { const ix = c.geometry.index!; for (let i = 0; i < ix.count; i++) assert.ok(c.box.containsPoint(p.fromBufferAttribute(position, ix.getX(i))), name); for (let i = 0; i < ix.count; i += 3) seen.push([ix.getX(i), ix.getX(i + 1), ix.getX(i + 2)].join()); }
    const want: string[] = []; for (let i = 0; i < plain.index!.count; i += 3) want.push([0, 1, 2].map((k) => plain.index!.getX(i + k)).join());
    assert.ok(cells.cells.length > 4); assert.deepEqual(seen.sort(), want.sort(), name);
    const ray = new THREE.Raycaster(), far = (h: THREE.Intersection[]) => h.map((x) => x.distance).sort((a, b) => a - b); let hit = 0;
    for (let i = 0; i < 80; i++) { ray.set(new THREE.Vector3(-30 + i * 0.8, 20, -20 + i * 0.5), new THREE.Vector3(0.1, -1, 0.05).normalize()); const a: THREE.Intersection[] = [], b: THREE.Intersection[] = []; v.intersect(mesh, ray, a); mesh.raycast(ray, b); hit += b.length; assert.deepEqual(far(a), far(b), name); }
    assert.ok(hit > 40, name);
  }
});
test('copies among what answers for a level of detail (#10655): the ball of one says nothing about where the others stand', () => {
  const g = new THREE.PlaneGeometry(8, 20, 20, 10); g.computeBoundingSphere(); const both = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }), many = new THREE.InstancedMesh(g, both, 3);
  for (let i = 0; i < 3; i++) many.setMatrixAt(i, new THREE.Matrix4().makeTranslation(100 + i * 30, 0, 0)); many.computeBoundingSphere(); many.updateMatrixWorld(true);
  const level = new THREE.Mesh(g, both); level.userData.raysBy = () => [many]; level.updateMatrixWorld(true);
  const hits: THREE.Intersection[] = []; new WorldVisibilityInstances().intersect(level, new THREE.Raycaster(new THREE.Vector3(130.1, 0.7, 50), new THREE.Vector3(0, 0, -1)), hits); assert.equal(hits.length, 1); assert.equal(hits[0].object, level);
});
