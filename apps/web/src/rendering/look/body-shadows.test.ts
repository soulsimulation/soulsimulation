import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { BodyShadows, coarseCopy } from './body-shadows.ts';

const holder = (model: string, triangles: 'few' | 'many') => {
  const h = new THREE.Group(), tilt = new THREE.Group(), m = new THREE.Mesh(triangles === 'many' ? new THREE.SphereGeometry(0.28, 160, 120) : new THREE.SphereGeometry(0.28, 12, 8), new THREE.MeshStandardMaterial());
  h.userData.bodyModel = model; h.position.set(3, 1.2, 4); tilt.add(m); h.add(tilt); return { h, m };
};

test('a coarse copy keeps the outline and drops the triangles', () => {
  const from = new THREE.SphereGeometry(0.28, 160, 120), to = coarseCopy(from), p = new THREE.Vector3(); let least = 1, most = 0;
  for (let i = 0; i < to.attributes.position.count; i++) { const r = p.fromBufferAttribute(to.attributes.position, i).length(); least = Math.min(least, r); most = Math.max(most, r); }
  assert.ok(to.index!.count < from.index!.count / 4, `${to.index!.count / 3} of ${from.index!.count / 3}`);
  assert.ok(least > 0.268 && most < 0.281, `${least} to ${most}`);
});

test('bodies cast while they are named, and are as they were after', () => {
  const scene = new THREE.Scene(), root = new THREE.Group(); root.name = 'floaters'; scene.add(root);
  const few = holder('stand-in', 'few'), many = holder('kalama', 'many'); root.add(few.h, many.h);
  const bodies = new BodyShadows(scene), stands = () => many.m.children.filter((o) => o.userData.shadowProxy);
  bodies.update([]); assert.equal(bodies.count, 0); assert.equal(few.m.castShadow, false);
  bodies.update(['body:*']); assert.equal(bodies.count, 2); bodies.update(['body:*']); assert.equal(bodies.count, 2);
  assert.equal(few.m.castShadow, true); assert.equal(many.m.castShadow, false, 'the scan itself stays out of the maps'); assert.equal(stands().length, 1);
  few.h.userData.bodyModel = 'verdelis'; bodies.update(['body:kalama']); assert.equal(few.m.castShadow, false); assert.equal(stands().length, 1);
  bodies.dispose(); assert.equal(stands().length, 0); assert.equal(many.m.castShadow, false);
});
