import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { comesSoon } from '../newly-come.ts';
import { anyBody } from '../../humanoid/compose.ts';
import { Coming, sizeless } from './coming.ts';
import { kindOf } from './first-picture.ts';
import { WorldShadowDetail } from '../../WorldShadowDetail.ts';

const rig = () => { const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 500), coming = new Coming(); camera.position.set(0, 2, 10); camera.lookAt(0, 0, 0); coming.begin(); return { scene, camera, coming }; };
const pool = (m = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true })) => { const g = new THREE.BoxGeometry(); g.deleteAttribute('normal'); g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(g.attributes.position.count * 4), 4, true)); const o = new THREE.InstancedMesh(g, m, 12); o.count = 0; o.castShadow = true; return o; };
const at = (x: number, z: number) => new THREE.Matrix4().makeTranslation(x, 0, z);
const stand = (scene: THREE.Scene, visible = true) => { const o = new THREE.Group(); o.visible = visible; scene.add(o); return o; };

void test('what is still to come is drawn once a material and kind, in one point, only where the picture looks', () => {
  const { scene, camera, coming } = rig(), shared = pool(), beside = pool(), here = stand(scene);
  comesSoon.take!(shared, here, at(0, 0)); comesSoon.take!(shared, here, at(1, 0)); comesSoon.take!(beside, here, at(0, 400)); coming.show(scene, camera);
  assert.equal(coming.group.parent, scene); assert.equal(coming.group.children.length, 1);
  const one = coming.group.children[0] as THREE.InstancedMesh; assert.equal(one.material, shared.material); assert.equal(one.count, 1); assert.equal(one.castShadow, true); assert.equal(one.frustumCulled, false);
  assert.ok((one.geometry.attributes.position.array as Float32Array).every((v) => v === 0)); assert.equal(one.geometry.attributes.color.normalized, true);
  comesSoon.take!(shared, here, at(0, 0)); coming.show(scene, camera); assert.equal(coming.group.children.length, 1);
});

void test('what is not shown yet has no place to go by: in the hand of a body still to come, or its file on the way', () => {
  const { scene, camera, coming } = rig(), held = pool(), loose = pool();
  comesSoon.take!(held, stand(scene, false), at(0, 400)); comesSoon.take!(loose, new THREE.Group(), at(0, 400)); coming.show(scene, camera);
  assert.deepEqual(coming.group.children.map((o) => (o as THREE.Mesh).material), [held.material, loose.material]); coming.end();
});

void test('far from the middle of the world its shadow is drawn too, though the page leaves out those of small things', () => {
  const { scene, camera, coming } = rig(); camera.position.set(400, 2, 10); comesSoon.take!(anyBody()); comesSoon.take!(pool()); coming.show(scene, camera); scene.updateMatrixWorld(true);
  const detail = new WorldShadowDetail(scene); detail.apply(camera.position); assert.equal(detail.skipped, 0); assert.ok(coming.group.children.every((o) => o.castShadow && o.getWorldPosition(new THREE.Vector3()).distanceTo(camera.position) === 0));
  detail.restore(); coming.end();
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
