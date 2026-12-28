import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { largeFirst, shareOfPicture } from './large-first.ts';

const eye = () => { const c = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 1000); c.updateMatrixWorld(); return c; };
const box = (size: [number, number, number], at: [number, number, number], turn = 0) => { const m = new THREE.Mesh(new THREE.BoxGeometry(...size), new THREE.MeshStandardMaterial()); m.position.set(...at); m.rotation.y = turn; m.geometry.computeBoundingSphere(); m.updateMatrixWorld(); return m; };
const share = (m: THREE.Mesh, least = 0) => shareOfPicture(m, m.geometry, eye(), least);

test('the part of the picture a thing takes is that of the box around it, cut at the edges', () => {
  const half = 10 * Math.tan(Math.PI / 8), front = share(box([4, 4, 0.01], [0, 0, -10])); assert.ok(Math.abs(front - 16 / (4 * half * half * 16 / 9)) < 0.002, String(front));
  assert.ok(Math.abs(share(box([4, 4, 0.01], [half * 16 / 9, 0, -10])) - front / 2) < 0.002, 'half of it is off the picture');
  assert.equal(share(box([4, 4, 0.01], [0, 0, 10])), 0, 'behind the eye'); assert.equal(share(box([4, 4, 0.01], [90, 0, -10])), 0, 'beside the picture');
  const past = share(box([1, 6, 40], [3, 0, 0])); assert.ok(past > 0.2 && past <= 0.5, `a wall that goes past the eye: ${past}`);
  assert.equal(share(box([90, 30, 90], [0, 0, 0])), 0, 'the eye is inside'); assert.equal(share(box([90, 30, 9], [2, 0, 1], 0.6)), 0, 'the eye is inside a turned one');
  assert.ok(share(box([90, 30, 9], [2, 0, -9], 0.3)) > 0.9);
  assert.equal(share(box([1, 1, 1], [0, 0, -40]), 1 / 6), 0, 'a small thing is done with at its ball');
});

test('what fills much of the picture comes first, the rest by material and depth as three has it, and own orders stand over all', () => {
  const things: Record<string, THREE.Mesh> = { pebble: box([0.1, 0.1, 0.1], [0, 0, -5]), hall: box([90, 30, 90], [0, 0, 0]), plant: box([0.3, 0.3, 0.3], [0, 0, -8]), copies: new THREE.InstancedMesh(new THREE.BoxGeometry(9, 9, 1), new THREE.MeshStandardMaterial(), 4), hook: box([1, 1, 1], [0, 0, -30]), land: box([90, 0.1, 60], [0, -1, -31]), dome: box([9, 9, 1], [0, 0, -12]) };
  things.copies!.position.z = -12; things.copies!.updateMatrixWorld(); things.copies!.geometry.computeBoundingSphere(); things.hook!.renderOrder = -1; things.land!.renderOrder = 1; things.plant!.material = things.pebble!.material;
  const items = Object.values(things).map((o, i) => ({ id: o.id, object: o, geometry: o.geometry, material: o.material as THREE.Material, groupOrder: 0, renderOrder: o.renderOrder, z: -i }));
  let asked = 0; const renderer = { info: { render: { frame: 1 } }, renderLists: { get: () => { asked++; return { opaque: items }; } } } as unknown as THREE.WebGLRenderer, camera = eye(), sort = largeFirst(renderer, new THREE.Scene(), camera);
  const order = () => items.slice().sort(sort).map((i) => Object.keys(things).find((k) => things[k] === i.object));
  assert.deepEqual(order(), ['hook', 'dome', 'plant', 'pebble', 'hall', 'copies', 'land']); assert.equal(asked, 1, 'found once a picture');
  camera.rotation.y = Math.PI; camera.updateMatrixWorld(); order(); assert.equal(asked, 1);
  renderer.info.render.frame++; assert.deepEqual(order(), ['hook', 'plant', 'pebble', 'hall', 'copies', 'dome', 'land'], 'looked away from: as three has it'); assert.equal(asked, 2);
});
