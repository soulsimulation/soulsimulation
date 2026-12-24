// #9595: pools of see-through bodies draw back to front while the look asks for it, and as they were made otherwise.
import { test, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { drawOrder, InstanceOrder } from './InstanceOrder.ts';
import { rounder } from './rounder.ts';
import { MotionInstancer } from './MotionInstancer.ts';
import { EntityInstancer } from './EntityInstancer.ts';

beforeEach(() => { drawOrder.materials.clear(); drawOrder.eye.set(0, 0, 0); drawOrder.forward.set(0, 0, -1); Object.assign(drawOrder.round, { count: 0, within: 0, detail: 3 }); Object.assign(drawOrder.finest, { count: 0, size: 0.09, detail: 8 }); });
const look = (x: number, y: number, z: number, at: [number, number, number] = [0, 0, -1]) => { drawOrder.eye.set(x, y, z); drawOrder.forward.set(...at); };
const glass = () => new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.4 });
const depths = (m: THREE.InstancedMesh) => Array.from({ length: m.count }, (_, i) => m.instanceMatrix.array[i * 16] ? -m.instanceMatrix.array[i * 16 + 14] : null);
function floating(zs: number[], geometry = new THREE.SphereGeometry(1, 16, 10).toNonIndexed()) {
  const scene = new THREE.Scene(), inst = new MotionInstancer(), material = glass(); scene.add(inst.group);
  const bodies = zs.map((z) => { const g = new THREE.Group(); g.position.z = -z; g.add(new THREE.Mesh(geometry, material)); scene.add(g); inst.track(g); return g; });
  return { scene, inst, material, bodies, pool: () => inst.group.children[0] as THREE.InstancedMesh, near: () => inst.group.children[1] as THREE.InstancedMesh | undefined };
}

void test('a pool sorts when its material asks, follows its bodies through the order, and goes back to its slots', () => {
  const { inst, material, bodies, pool } = floating([5, 30, 10, 20]);
  inst.sync(); const before = Array.from(pool().instanceMatrix.array);
  assert.deepEqual(depths(pool()), [5, 30, 10, 20]);
  drawOrder.materials.add(material); inst.sync();
  assert.deepEqual(depths(pool()), [30, 20, 10, 5]);
  bodies[2].position.z = -11; inst.sync(); assert.deepEqual(depths(pool()), [30, 20, 11, 5], 'a body that moved is written where it stands in the order');
  bodies[1].visible = false; look(0, 0, -0.1); inst.sync(); look(0, 0, -1); inst.sync(); assert.deepEqual(depths(pool()), [null, 20, 11, 5], 'a hidden body leaves an empty place, first');
  bodies[1].visible = true; bodies[2].position.z = -10; look(0, 0, -40, [0, 0, 1]); inst.sync(); inst.sync(); look(0, 0, -41, [0, 0, 1]); inst.sync();
  assert.deepEqual(depths(pool()), [5, 10, 20, 30], 'from the other side the other way round');
  drawOrder.materials.clear(); inst.sync();
  assert.deepEqual(Array.from(pool().instanceMatrix.array), before);
  inst.dispose();
});

void test('it sorts again only when the eye has gone or turned enough, or after a while', () => {
  const order = new InstanceOrder(4), mesh = new THREE.InstancedMesh(new THREE.SphereGeometry(), glass(), 4);
  const put = (...zs: number[]) => zs.forEach((z, i) => mesh.setMatrixAt(i, new THREE.Matrix4().makeTranslation(0, 0, -z)));
  put(1, 2, 3); assert.equal(order.update(mesh, 3), true); assert.deepEqual(depths(mesh), [3, 2, 1]);
  put(1, 2, 3); look(0, 0, 0.1); assert.equal(order.update(mesh, 3), false, 'a step too small');
  look(0, 0, 1); assert.equal(order.update(mesh, 3), true);
  put(1, 2, 3); look(0, 0, 1, [0.05, 0, -0.9987]); assert.equal(order.update(mesh, 3), false, 'a turn too small');
  look(0, 0, 1, [0.2, 0, -0.98]); assert.equal(order.update(mesh, 3), true);
  put(1, 2, 3); let n = 1; while (!order.update(mesh, 3)) n++; assert.equal(n, 15, 'bodies float on their own');
});

void test('the nearest in view draw last, in a rounder shape; what stands behind the eye does not count', () => {
  const { inst, material, pool, near, bodies } = floating([5, 30, 10, 20, -4]);
  drawOrder.materials.add(material); Object.assign(drawOrder.round, { count: 2, within: 15 }); inst.sync();
  assert.deepEqual(depths(near()!), [10, 5]); assert.equal(pool().count, 3); assert.equal(near()!.material, material);
  assert.ok(near()!.geometry.attributes.position.count > pool().geometry.attributes.position.count);
  const s = near()!.boundingSphere!; for (const z of [5, 10]) assert.ok(s.containsPoint(new THREE.Vector3(0, 0, -z)));
  assert.ok(-s.center.z < -pool().boundingSphere!.center.z, 'three draws them after the rest');
  const made = near(); bodies[0].position.z = -40; look(0, 0, -1); inst.sync(); look(0, 0, -1.5); inst.sync();
  assert.deepEqual(depths(near()!), [10]); assert.equal(near(), made, 'the set changes by copying matrices');
  bodies.forEach((b) => { b.visible = false; }); inst.sync(); assert.equal(near()!.visible, false);
  drawOrder.materials.clear(); inst.sync(); assert.equal(inst.group.children.length, 1); assert.equal(pool().count, 5);
  inst.dispose();
});

void test('of the nearest, the few that fill the picture get the finest cut, and give it back as the eye goes away', () => {
  const { inst, material, pool, near } = floating([5, 30, 10, 20]), finest = () => inst.group.children[2] as THREE.InstancedMesh, triangles = (m: THREE.InstancedMesh) => m.geometry.attributes.position.count / 3;
  drawOrder.materials.add(material); Object.assign(drawOrder.round, { count: 3, within: 25 }); drawOrder.finest.count = 2; inst.sync();
  assert.deepEqual([pool(), near()!, finest()].map(depths), [[30], [20], [10, 5]]); // a ball of 1 m is that large up to 11 m away
  assert.equal(triangles(finest()), triangles(pool()) * 64); assert.equal(triangles(near()!), triangles(pool()) * 9);
  assert.ok(finest().boundingSphere!.center.z > near()!.boundingSphere!.center.z, 'three draws them last');
  const made = finest(); look(0, 0, 3); inst.sync(); assert.deepEqual([pool(), near()!, finest()].map(depths), [[30], [20, 10], [5]]); assert.equal(finest(), made);
  look(0, 0, 9); inst.sync(); assert.equal(finest().visible, false); assert.equal(finest().count, 0);
  drawOrder.materials.clear(); inst.sync(); assert.equal(inst.group.children.length, 1); assert.equal(pool().count, 4);
  inst.dispose();
});

void test('bodies that stand in one another draw small ones first', () => {
  const scene = new THREE.Scene(), inst = new MotionInstancer(), big = glass(), small = glass(), g = new THREE.Group();
  const a = new THREE.Mesh(new THREE.SphereGeometry(1), big), b = new THREE.Mesh(new THREE.SphereGeometry(0.3), small); b.position.z = 0.4;
  g.add(a, b); g.position.z = -10; scene.add(g, inst.group); inst.track(g); inst.sync();
  const [outer, inner] = inst.group.children as THREE.InstancedMesh[], z = (m: THREE.InstancedMesh) => -m.boundingSphere!.center.z;
  assert.ok(z(inner) < z(outer), 'by their middles the shell would come first');
  drawOrder.materials.add(big).add(small); inst.sync();
  assert.ok(z(inner) > z(outer)); for (const [m, z] of [[outer, 9.01], [outer, 10.99], [inner, 9.31], [inner, 9.89]] as const) assert.ok(m.boundingSphere!.containsPoint(new THREE.Vector3(0, 0, -z)));
  inst.dispose();
});

void test('things placed once: sorted per part, moved and removed by id, and back in their slots', () => {
  const inst = new EntityInstancer(), clear = glass(), proto = new THREE.Group(), stem = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()), cap = new THREE.Mesh(new THREE.SphereGeometry(), clear);
  cap.name = 'kit:glass:2'; proto.add(stem, cap); inst.ensure('tree', proto);
  const put = (id: string, z: number) => inst.set('tree', id, new THREE.Vector3(0, 0, -z), 0, 1), [stems, caps] = inst.group.children as THREE.InstancedMesh[];
  put('a', 5); put('b', 30); put('c', 10); inst.updateBounds();
  assert.equal(caps.userData.part, 'instances:kit:glass:2'); assert.equal(stems.userData.part, undefined);
  drawOrder.materials.add(clear); inst.updateBounds();
  assert.deepEqual([stems, caps].map(depths), [[5, 30, 10], [30, 10, 5]]);
  put('b', 31); inst.remove('tree', 'c'); look(0, 0, 1); inst.updateBounds();
  assert.deepEqual([stems, caps].map(depths), [[5, 31, null], [null, 31, 5]]);
  drawOrder.materials.clear(); inst.updateBounds();
  assert.deepEqual([stems, caps].map(depths), [[5, 31, null], [5, 31, null]]);
  inst.dispose();
});

void test('a rounder copy: a coarse ball comes nearer to a ball, a flat face stays flat, colours carry over', () => {
  const ball = new THREE.SphereGeometry(1, 10, 6).toNonIndexed(), box = new THREE.BoxGeometry(2, 2, 2);
  ball.setAttribute('color', new THREE.BufferAttribute(new Float32Array(ball.attributes.position.count * 3).fill(0.25), 3));
  const worst = (g: THREE.BufferGeometry) => { let w = 1; const p = g.attributes.position, v = new THREE.Vector3(), c = new THREE.Vector3(); for (let t = 0; t < p.count; t += 3) { c.set(0, 0, 0); for (let k = 0; k < 3; k++) c.add(v.fromBufferAttribute(p, t + k)); w = Math.min(w, c.length() / 3); } return w; };
  const round = rounder(ball, 3);
  assert.equal(round.attributes.position.count, ball.attributes.position.count * 9);
  assert.ok(1 - worst(round) < (1 - worst(ball)) / 4, `${worst(ball)} to ${worst(round)}`);
  assert.ok(round.attributes.color.array.every((x) => Math.abs(x - 0.25) < 1e-6));
  const flat = rounder(box, 2).attributes.position.array; for (let i = 0; i < flat.length; i += 3) assert.ok(Math.abs(Math.max(...[0, 1, 2].map((k) => Math.abs(flat[i + k]))) - 1) < 1e-6);
});
