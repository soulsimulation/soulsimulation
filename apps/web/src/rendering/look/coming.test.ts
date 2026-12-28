import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { comesSoon } from '../newly-come.ts';
import { anyBody } from '../../humanoid/compose.ts';
import { Coming, sizeless } from './coming.ts';
import { kindOf } from './first-picture.ts';

const rig = () => { const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 500), coming = new Coming(); camera.position.set(0, 2, 10); camera.lookAt(0, 0, 0); coming.begin(); return { scene, camera, coming }; };
const pool = (m = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true })) => { const g = new THREE.BoxGeometry(); g.deleteAttribute('normal'); g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(g.attributes.position.count * 4), 4, true)); const o = new THREE.InstancedMesh(g, m, 12); o.count = 0; o.castShadow = true; return o; };
const at = (x: number, z: number) => new THREE.Matrix4().makeTranslation(x, 0, z);

void test('what is still to come is drawn once a material and kind, in one point, only where the picture looks', () => {
  const { scene, camera, coming } = rig(), shared = pool(), beside = pool();
  comesSoon.take!(shared, at(0, 0)); comesSoon.take!(shared, at(1, 0)); comesSoon.take!(beside, at(0, 400)); coming.show(scene, camera);
  assert.equal(coming.group.parent, scene); assert.equal(coming.group.children.length, 1);
  const one = coming.group.children[0] as THREE.InstancedMesh; assert.equal(one.material, shared.material); assert.equal(one.count, 1); assert.equal(one.castShadow, true); assert.equal(one.frustumCulled, false);
  assert.ok((one.geometry.attributes.position.array as Float32Array).every((v) => v === 0)); assert.equal(one.geometry.attributes.color.normalized, true);
  comesSoon.take!(shared, at(0, 0)); coming.show(scene, camera); assert.equal(coming.group.children.length, 1);
});

void test('the same kind of draw, so the same program', () => {
  for (const like of [pool(), anyBody(), new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())]) assert.equal(kindOf(sizeless(like, like.material as THREE.Material)), kindOf(like));
  const body = sizeless(anyBody(), anyBody().material as THREE.Material) as THREE.SkinnedMesh; assert.equal(body.skeleton.bones.length, 1); assert.equal(body.userData.bodyModel, 'humanoid2'); assert.equal(body.material, anyBody().material);
});

void test('after the first picture nothing of it is left, and nobody is asked any more; a world without such things has nothing added', () => {
  const { scene, camera, coming } = rig(); coming.show(scene, camera); assert.equal(scene.children.length, 0);
  comesSoon.take!(anyBody()); coming.show(scene, camera); assert.equal(scene.children.length, 1); coming.end(); assert.equal(scene.children.length, 0); assert.equal(comesSoon.take, null);
  const other = rig(); const { take } = comesSoon; coming.end(); assert.equal(comesSoon.take, take, 'only its own'); other.coming.end();
});
