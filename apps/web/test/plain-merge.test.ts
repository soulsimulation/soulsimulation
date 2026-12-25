import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { plainMerge, type PlainPart } from '../src/rendering/plain-merge.ts';

/** As it was made before: a copy of each, all copies put together. */
function copied(parts: PlainPart[]) {
  const indexed = parts.some((p) => p.geometry.index), out = mergeGeometries(parts.map(({ geometry: g, matrix, color, painted }) => {
    const copy = new THREE.BufferGeometry(), n = g.attributes.position.count, c = new Float32Array(n * 3), own = painted ? g.attributes.color : undefined; copy.setAttribute('position', g.attributes.position.clone());
    if (g.attributes.normal) copy.setAttribute('normal', g.attributes.normal.clone()); else copy.computeVertexNormals();
    for (let i = 0; i < n; i++) { c[i * 3] = color.r * (own ? own.getX(i) : 1); c[i * 3 + 1] = color.g * (own ? own.getY(i) : 1); c[i * 3 + 2] = color.b * (own ? own.getZ(i) : 1); }
    copy.setAttribute('color', new THREE.BufferAttribute(c, 3)); if (g.index) copy.setIndex(g.index.clone()); else if (indexed) copy.setIndex(Array.from({ length: n }, (_, i) => i)); return copy.applyMatrix4(matrix);
  }), false)!; out.computeBoundingBox(); out.computeBoundingSphere(); return out;
}
const run = (parts: PlainPart[]) => { const work = plainMerge(parts); let pauses = 0, step = work.next(); while (!step.done) { pauses++; step = work.next(); } return { out: step.value, pauses }; };
const place = (x: number, turn: number, scale: number) => new THREE.Matrix4().compose(new THREE.Vector3(x, 2, -x), new THREE.Quaternion().setFromEuler(new THREE.Euler(turn, 2 * turn, 0)), new THREE.Vector3(scale, 0.7, -1.3));

void test('a piece of plain things is the same to the last bit as copies put together: corners, order, index and bounds', () => {
  const ball = new THREE.SphereGeometry(2, 24, 12), loose = new THREE.BoxGeometry(1, 2, 3).toNonIndexed(), painted = new THREE.PlaneGeometry(9, 9, 5, 5), bare = new THREE.BoxGeometry().toNonIndexed(); bare.deleteAttribute('normal');
  painted.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(painted.attributes.position.count * 4).map((_, i) => i * 7), 4, true));
  const part = (geometry: THREE.BufferGeometry, k: number, own = false): PlainPart => ({ geometry, matrix: place(3 * k, 0.4 * k, 1 + k), color: new THREE.Color(0.2 * k, 0.5, 0.9), painted: own });
  for (const parts of [[part(ball, 1), part(loose, 2), part(painted, 3, true), part(bare, 4)], [part(loose, 1), part(bare, 2, true)]]) {
    const was = copied(parts), { out } = run(parts);
    for (const name of ['position', 'normal', 'color']) assert.deepEqual(out.attributes[name].array, was.attributes[name].array, name);
    assert.deepEqual(Object.keys(out.attributes), Object.keys(was.attributes)); assert.equal(!!out.index, !!was.index); assert.deepEqual(out.index?.array, was.index?.array);
    assert.deepEqual(out.boundingBox, was.boundingBox); assert.deepEqual(out.boundingSphere, was.boundingSphere);
  }
});
void test('one large ground does not hold the page: there is a pause every so many corners', () => {
  const land = new THREE.PlaneGeometry(500, 500, 512, 512), corners = land.attributes.position.count, { out, pauses } = run([{ geometry: land, matrix: new THREE.Matrix4(), color: new THREE.Color(1, 1, 1), painted: false }, { geometry: new THREE.PlaneGeometry(), matrix: new THREE.Matrix4(), color: new THREE.Color(1, 1, 1), painted: false }]);
  assert.ok(pauses >= corners / 32768, `${pauses}`); assert.equal(out.attributes.position.count, corners + 4); assert.ok(out.index!.array instanceof Uint32Array); assert.equal(out.index!.getX(out.index!.count - 1), corners + 1);
});
