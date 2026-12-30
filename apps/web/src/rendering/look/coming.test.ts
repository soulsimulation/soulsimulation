import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { comesSoon, isNew } from '../newly-come.ts';
import { anyBody } from '../../humanoid/compose.ts';
import { adoptInstance } from '../../gen-mesh/glb-instances.ts';
import { WorldShadowDetail } from '../../WorldShadowDetail.ts';
import { Coming, sizeless, WAITS_MS } from './coming.ts';
import { kindOf } from './first-picture.ts';
import { StillThings } from './still-things.ts';

const rig = (after = true) => {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 500), coming = new Coming(), lacking = new Set<THREE.Object3D>(); camera.position.set(0, 2, 10); coming.begin(); if (after) coming.open();
  const copies = () => coming.group.children as THREE.InstancedMesh[]; let now = 1000;
  /** One picture; `made`: the driver is through with what it was asked for. */
  const picture = (made: boolean, may = true, ms = 16) => { now += ms; const shade = coming.show(scene, camera, may, now); if (!made) for (const o of copies()) lacking.add(o); else lacking.clear(); coming.drawn({ owes: (o) => lacking.has(o) }); return shade; };
  return { scene, camera, coming, copies, picture };
};
const pool = (m = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true })) => { const g = new THREE.BoxGeometry(); g.deleteAttribute('normal'); g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(g.attributes.position.count * 4), 4, true)); const o = new THREE.InstancedMesh(g, m, 12); o.count = 0; o.castShadow = true; return o; };
const stand = (scene: THREE.Scene, visible = true) => { const o = new THREE.Group(); o.visible = visible; scene.add(o); return o; };
const settled = async (p: Promise<void> | null) => { let there = false; void p?.then(() => { there = true; }); await new Promise((r) => setImmediate(r)); return there; };

void test('behind the cover a body is put there at once; after it whoever has one waits until its programs are made; later nobody waits', async () => {
  const { scene, coming, copies, picture } = rig(false); assert.equal(comesSoon.ready!(anyBody()), null); assert.equal(scene.children.length, 0, 'the cover has nothing more to wait for'); coming.open(); const one = comesSoon.ready!(anyBody()), two = comesSoon.ready!(anyBody()); assert.ok(one && two);
  assert.equal(picture(true, false), false); assert.equal(copies().length, 0, 'the first ones are for what comes into view'); assert.equal(picture(false), true, 'its shadow is asked for too');
  assert.equal(coming.group.parent, scene); assert.equal(copies().length, 1, 'once for all of them'); assert.equal(isNew(copies()[0], 0, 1), true, 'it may be left out'); for (let i = 0; i < 5; i++) picture(false); assert.equal(await settled(two), false);
  picture(true); assert.equal(await settled(one), true); assert.equal(await settled(two), true); assert.deepEqual([scene.children.length, copies().length], [0, 0], 'nothing of it is left'); assert.equal(comesSoon.ready!(anyBody()), null); assert.equal(picture(true), false); coming.end();
});

void test('a marker never stays for good: after a short time the body is put there all the same, also when no picture had room for it', async () => {
  for (const may of [true, false]) { const { scene, coming, picture } = rig(), soon = comesSoon.ready!(anyBody()); picture(false, may); picture(false, may, WAITS_MS - 1); assert.equal(await settled(soon), false); picture(false, may, 1); assert.equal(await settled(soon), true); assert.equal(scene.children.length, 0); coming.end(); }
  assert.ok(WAITS_MS < 3000, 'less than a new thing may be left out');
});

void test('when the look goes off nobody waits any more, and nobody is asked; only its own', async () => {
  const { coming, picture } = rig(), soon = comesSoon.ready!(anyBody()); picture(false); const other = rig(), { ready } = comesSoon; coming.end(); assert.equal(await settled(soon), true); assert.equal(comesSoon.ready, ready); other.coming.end(); assert.equal(comesSoon.ready, null);
});

void test('a model many share that is not shown yet comes with the body that holds it; one that stands there is drawn itself', async () => {
  const { scene, coming, copies, picture } = rig(false), held = pool(), here = pool(), shade = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.ShaderMaterial({ name: 'shadow-proxy' }), 1);
  assert.equal(comesSoon.ready!(held, stand(scene, false)), null, 'it waits for nobody'); void comesSoon.ready!(here, stand(scene)); void comesSoon.ready!(shade, stand(scene, false)); coming.open(); const body = comesSoon.ready!(anyBody()); picture(false);
  assert.deepEqual(copies().map((o) => o.material), [held.material, anyBody().material]); assert.deepEqual([copies()[0].count, copies()[0].castShadow, copies()[0].frustumCulled], [1, true, false]); assert.equal(await settled(body), false); picture(true); assert.equal(await settled(body), true);
  void comesSoon.ready!(pool(), stand(scene, false)); picture(false); assert.equal(copies().length, 0, 'after the cover its programs are made before it is drawn'); coming.end();
});

void test('a model that stands a second time names its copies', () => {
  const { scene, coming, copies, picture } = rig(false), layer = stand(scene), paint = new THREE.MeshStandardMaterial();
  for (let i = 0; i < 2; i++) { const holder = new THREE.Group(), model = new THREE.Group(); model.add(new THREE.Mesh(new THREE.BoxGeometry(), paint)); holder.visible = false; holder.add(model); layer.add(holder); adoptInstance('coming-test', holder, model); }
  coming.open();
  picture(false); assert.deepEqual(copies().map((o) => [o.material, o.isInstancedMesh]), [[paint, true]]); coming.end();
});

void test('far from the middle of the world its shadow is asked for too, though the page leaves out those of small things; nobody who looks for still things finds it', () => {
  const { scene, camera, coming, copies, picture } = rig(), things = new StillThings(); things.changed(scene, 0); camera.position.set(400, 2, 10); void comesSoon.ready!(anyBody()); picture(false); scene.updateMatrixWorld(true);
  const detail = new WorldShadowDetail(scene); detail.apply(camera.position); assert.equal(detail.skipped, 0); assert.ok(copies().every((o) => o.castShadow && o.getWorldPosition(new THREE.Vector3()).distanceTo(camera.position) === 0)); detail.restore();
  assert.equal(things.changed(scene, 600), false); assert.deepEqual(things.gather(scene, [], 600), []); coming.end();
});

void test('the same kind of draw, so the same programs, and all of it in one point', () => {
  for (const like of [pool(), anyBody(), new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())]) { const o = sizeless(like, like.material as THREE.Material); assert.equal(kindOf(o), kindOf(like)); assert.ok((o.geometry.attributes.position.array as Float32Array).every((v) => v === 0)); assert.equal(o.geometry.attributes.color?.normalized, like.geometry.attributes.color?.normalized); }
  const body = sizeless(anyBody(), anyBody().material as THREE.Material) as THREE.SkinnedMesh; assert.equal(body.skeleton.bones.length, 1); assert.equal(body.userData.bodyModel, 'humanoid2'); assert.equal(anyBody().userData.toCome, undefined);
});
