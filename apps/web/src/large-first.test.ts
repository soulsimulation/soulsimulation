import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { holdToo, largeFirst, shareOfPicture, type Box } from './large-first.ts';

const eye = () => { const c = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 1000); c.updateMatrixWorld(); return c; };
const thing = (size: [number, number, number], at: [number, number, number], material: THREE.Material = new THREE.MeshStandardMaterial()) => { const m = new THREE.Mesh(new THREE.BoxGeometry(...size), material); m.position.set(...at); m.geometry.computeBoundingSphere(); m.updateMatrixWorld(); return m; };
const none = (): Box => [Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity], share = (...b: Box) => shareOfPicture(b, eye());

test('the part of the picture a box takes, cut at its edges and at the eye', () => {
  const half = 10 * Math.tan(Math.PI / 8), wide = half * 16 / 9, front = share(-2, -2, -11, 2, 2, -10); assert.ok(Math.abs(front - 16 / (4 * half * wide)) < 1e-6, String(front));
  assert.ok(Math.abs(share(wide - 2, -2, -10.001, wide + 2, 2, -10) - front / 2) < 1e-3, 'half of it is off the picture');
  assert.equal(share(-2, -2, 9, 2, 2, 10), 0, 'behind the eye'); assert.equal(share(90, -2, -11, 94, 2, -10), 0, 'beside the picture');
  const past = share(2.5, -3, -20, 3.5, 3, 20); assert.ok(past > 0.3 && past < 0.5, `a wall that goes past the eye: ${past}`);
  assert.equal(share(-40, -5, -40, 40, 15, 40), 0, 'the eye is inside');
});

test('a box holds a turned thing whole, by its own box or by its ball', () => {
  const m = thing([4, 2, 0.2], [10, 1, 0]); m.rotation.y = Math.PI / 2; m.updateMatrixWorld(); const ball = none(); holdToo(ball, m, m.geometry); assert.ok(Math.abs(ball[3] - ball[0] - 2 * m.geometry.boundingSphere!.radius) < 1e-6);
  m.geometry.computeBoundingBox(); const box = none(); holdToo(box, m, m.geometry); [9.9, 0, -2, 10.1, 2, 2].forEach((v, i) => assert.ok(Math.abs(box[i]! - v) < 1e-6, String(box)));
});

test('a building seen from outside is drawn before what stands in it; from inside, and for a town all round, three\'s order stays', () => {
  const leaf = new THREE.MeshStandardMaterial(), town = new THREE.MeshStandardMaterial(), clay = new THREE.MeshStandardMaterial(), m = () => new THREE.MeshStandardMaterial();
  const things: Record<string, THREE.Mesh> = { plant: thing([1, 2, 1], [0, 0, -22], leaf), herb: thing([1, 1, 1], [3, 0, -24], leaf), east: thing([5, 5, 5], [60, 0, 0], town), west: thing([5, 5, 5], [-60, 0, -20], town), south: thing([5, 5, 5], [0, 0, 60], town), left: thing([1, 9, 12], [-9, 0, -22], clay), right: thing([1, 9, 12], [9, 0, -22], clay), copies: new THREE.InstancedMesh(new THREE.BoxGeometry(20, 9, 1), m(), 4), hook: thing([1, 1, 1], [0, 0, -30], m()), land: thing([90, 0.1, 60], [0, -5, -31], m()) };
  things.copies!.position.z = -15; things.copies!.updateMatrixWorld(); things.copies!.geometry.computeBoundingSphere(); things.hook!.renderOrder = -1; things.land!.renderOrder = 1;
  const items = Object.values(things).map((o, i) => ({ id: o.id, object: o, geometry: o.geometry, material: o.material as THREE.Material, groupOrder: 0, renderOrder: o.renderOrder, z: i }));
  let asked = 0; const renderer = { info: { render: { frame: 1 } }, renderLists: { get: () => { asked++; return { opaque: items }; } } } as unknown as THREE.WebGLRenderer, camera = eye(), sort = largeFirst(renderer, new THREE.Scene(), camera);
  const order = () => items.slice().sort(sort).map((i) => Object.keys(things).find((k) => things[k] === i.object)), before = ['hook', 'plant', 'herb', 'east', 'west', 'south', 'left', 'right', 'copies', 'land'];
  assert.deepEqual(order(), ['hook', 'left', 'right', 'plant', 'herb', 'east', 'west', 'south', 'copies', 'land']); assert.equal(asked, 1, 'found once a picture');
  camera.position.z = -21; camera.updateMatrixWorld(); order(); assert.equal(asked, 1); renderer.info.render.frame++; assert.deepEqual(order(), before, 'the eye is in the building'); assert.equal(asked, 2);
  camera.position.z = 0; camera.rotation.y = Math.PI; camera.updateMatrixWorld(); renderer.info.render.frame++; assert.deepEqual(order(), before, 'the building is behind the eye');
});
