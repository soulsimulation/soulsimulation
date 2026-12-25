import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bodiesOf, coarse, restone, Strewn } from './strewn.ts';

const triangles = (g: THREE.BufferGeometry) => (g.index ?? g.attributes.position).count / 3;
const heap = () => { const parts = [[0, 0.6], [2.2, 0.5], [-2, 0.12]].map(([x, r]) => new THREE.IcosahedronGeometry(r, 1).translate(x, r * 0.6, 0)), g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(parts.flatMap((p) => Array.from(p.attributes.position.array)), 3)); return g; };
const pools = (places: readonly number[]) => {
  const pool = new THREE.InstancedMesh(heap(), new THREE.MeshStandardMaterial(), places.length), m = new THREE.Matrix4(), strewn = new Strewn(); places.forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 0)));
  pool.castShadow = true; new THREE.Group().add(pool); while (strewn.dress([pool], [], ['#6b5c55'])); return { pool, strewn };
};
const drawn = (strewn: Strewn) => strewn.group.children.filter((o) => (o as THREE.InstancedMesh).isInstancedMesh && /near|middle|far/.test(o.name)) as THREE.InstancedMesh[];
const xs = (m: THREE.InstancedMesh) => Array.from({ length: m.count }, (_, i) => { const at = new THREE.Matrix4(); m.getMatrixAt(i, at); return at.elements[12]; });

void test('a far heap has a few triangles, and is as wide and as high as before; what is tiny in it is left out', () => {
  const served = heap(), mid = restone(served, [], 400, undefined, 0.025), far = coarse(mid); mid.computeBoundingBox(); assert.equal(bodiesOf(served).length, 3);
  assert.ok(triangles(far) <= 2 * 13, `${triangles(far)}`); const a = mid.boundingBox!, b = far.boundingBox!;
  assert.ok(b.max.y > 0.8 * a.max.y && b.max.y <= a.max.y + 1e-6, `${b.max.y} ${a.max.y}`); assert.ok(b.max.x > 0.85 * a.max.x && b.min.x > -1.2);
  for (const name of ['position', 'normal', 'stoneOwn', 'stoneKind', 'color']) for (const v of far.attributes[name].array) assert.ok(Number.isFinite(v), name);
});
void test('its faces look outward, and the light on them comes from the same side', () => {
  const far = coarse(restone(heap(), [], 400, undefined, 0.025)), p = far.attributes.position, n = far.attributes.normal, index = far.index!, [a, b, c, m] = Array.from({ length: 4 }, () => new THREE.Vector3()); let wrong = 0;
  for (let t = 0; t < index.count; t += 3) { a.fromBufferAttribute(p, index.getX(t)); b.fromBufferAttribute(p, index.getX(t + 1)); c.fromBufferAttribute(p, index.getX(t + 2)); const face = b.sub(a).cross(c.sub(a)); if (face.length() < 1e-6) continue; if (face.dot(m.fromBufferAttribute(n, index.getX(t))) < 0) wrong++; }
  assert.equal(wrong, 0);
});
void test('each copy is drawn once, whichever shape it has; the pool draws none and throws all the shadows', () => {
  const places = Array.from({ length: 60 }, (_, i) => 5 + i * 9), { pool, strewn } = pools(places), eye = new THREE.Vector3();
  for (const x of [0, 40, 200, 201, 500]) {
    eye.x = x; strewn.nearest(eye, false); const all = drawn(strewn); assert.deepEqual(all.flatMap(xs).sort((p, q) => p - q), places, `from ${x}`); assert.ok(all.every((m) => !m.castShadow)); assert.equal(pool.castShadow, true);
  }
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(), draw = (material: THREE.Material) => { pool.onBeforeRender(null as never, scene, camera, pool.geometry, material, null as never); const n = pool.count; pool.onAfterRender(null as never, scene, camera, pool.geometry, material, null as never); return n; };
  assert.equal(draw(pool.material as THREE.Material), 0); assert.equal(pool.count, 60); assert.equal(draw(new THREE.MeshBasicMaterial()), 60, 'a picture of masks or heights has them all');
  strewn.dispose(); assert.equal(pool.count, 60); assert.equal(Object.hasOwn(pool, 'onBeforeRender'), false);
});
void test('no ring: copies as far away as each other change their shape at different distances, and a long lens keeps more', () => {
  const m = new THREE.Matrix4(), { pool, strewn } = pools(Array(80).fill(0)); for (let i = 0; i < 80; i++) pool.setMatrixAt(i, m.makeRotationY(i / 80 * Math.PI * 2).setPosition(Math.cos(i / 80 * Math.PI * 2) * 300, 0, Math.sin(i / 80 * Math.PI * 2) * 300)); pool.instanceMatrix.needsUpdate = true;
  const eye = new THREE.Vector3(), share = (y: number, lens?: number) => { eye.y = y; strewn.nearest(eye, true, lens); return drawn(strewn).find((o) => /middle/.test(o.name))?.count ?? 0; };
  let part = 0; for (let lens = 200; lens < 6000; lens *= 1.05) { const n = share(0, lens); if (n > 8 && n < 72) part++; } assert.ok(part >= 3, `${part}`);
  assert.equal(share(0, 200), 0); assert.equal(share(0, 6000), 80); strewn.dispose();
});
void test('from every side it covers as much of the picture as the shape it stands for, no slivers', () => {
  // seen level from `way`: which points of a fine grid the triangles cover, above the ground
  const seen = (g: THREE.BufferGeometry, way: number) => { const p = g.attributes.position, index = g.index!, on = new Set<number>(), c = Math.cos(way), s = Math.sin(way), step = 0.02;
    for (let t = 0; t < index.count; t += 3) { const [A, B, C] = [0, 1, 2].map((e) => { const i = index.getX(t + e); return [p.getX(i) * c + p.getZ(i) * s, p.getY(i)]; }), area = (B[0] - A[0]) * (C[1] - A[1]) - (C[0] - A[0]) * (B[1] - A[1]); if (Math.abs(area) < 1e-9) continue;
      for (let u = Math.ceil(Math.min(A[0], B[0], C[0]) / step); u * step <= Math.max(A[0], B[0], C[0]); u++) for (let v = Math.max(0, Math.ceil(Math.min(A[1], B[1], C[1]) / step)); v * step <= Math.max(A[1], B[1], C[1]); v++) { const x = u * step, y = v * step, k = ((B[0] - A[0]) * (y - A[1]) - (x - A[0]) * (B[1] - A[1])) / area, l = ((x - A[0]) * (C[1] - A[1]) - (C[0] - A[0]) * (y - A[1])) / area; if (k >= 0 && l >= 0 && k + l <= 1) on.add(u * 10000 + v); } }
    return on.size; };
  for (const size of [40, 120, 400]) { const mid = restone(heap(), [], size, undefined, 0.025), far = coarse(mid); for (let k = 0; k < 6; k++) { const way = k / 6 * Math.PI, share = seen(far, way) / seen(mid, way); assert.ok(share > 0.8 && share < 1.2, `${size} triangles, side ${k}: ${share.toFixed(2)}`); } }
});
