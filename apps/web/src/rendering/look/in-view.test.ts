// #10723: of copies drawn together the page's picture takes those in view; shadows, rays and other cameras find all of them.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { EntityInstancer } from '../../EntityInstancer.ts';
import { ScatterPools } from '../../ScatterPools.ts';
import { InView, inView } from './in-view.ts';
import type { LookFrameContext } from './registry.ts';

const bush = (material: THREE.Material = new THREE.MeshStandardMaterial()) => { const g = new THREE.Group(), m = new THREE.Mesh(new THREE.SphereGeometry(1, 16, 12), material); m.castShadow = true; g.add(m); return g; };
const RING = 40, spot = (i: number) => new THREE.Vector3(Math.sin(i / RING * 2 * Math.PI) * 50, 0, -Math.cos(i / RING * 2 * Math.PI) * 50);
/** Forty bushes in a ring of 50 m round a camera that looks at the first one. */
function town(material?: THREE.Material) {
  const scene = new THREE.Scene(), inst = new EntityInstancer(), camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 2000), view = new InView(); scene.add(inst.group);
  inst.ensure('bush', bush(material)); for (let i = 0; i < RING; i++) inst.set('bush', `b${i}`, spot(i), 0, 1); inst.updateBounds(); scene.updateMatrixWorld(true); camera.updateMatrixWorld(true);
  const lots = () => inst.group.children as THREE.InstancedMesh[];
  return { scene, inst, camera, view, lot: () => lots()[0], frame: () => { inst.updateBounds(); camera.updateMatrixWorld(true); view.frame(scene, camera, [inst.group]); } };
}
const placesOf = (m: THREE.InstancedMesh) => Array.from({ length: m.count }, (_, i) => { const at = new THREE.Matrix4(); m.getMatrixAt(i, at); return at; });
/** What one picture draws, as three does it: the shadows' pass first, by the light's own view, then what the camera's view keeps. */
function draw(scene: THREE.Scene, camera: THREE.Camera) {
  scene.updateMatrixWorld(true); const all: THREE.InstancedMesh[] = [], shadow: THREE.Matrix4[] = [], picture: THREE.Matrix4[] = []; let draws = 0;
  scene.traverseVisible((o) => { if ((o as THREE.InstancedMesh).isInstancedMesh) all.push(o as THREE.InstancedMesh); });
  const seen = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)), listed = all.filter((o) => !o.frustumCulled || seen.intersectsObject(o));
  for (const o of all) if (o.castShadow) { o.onBeforeShadow(null!, o as unknown as THREE.Scene, camera, camera, o.geometry, o.material as THREE.Material, null!); shadow.push(...placesOf(o)); }
  for (const o of listed) { o.onBeforeRender(null!, scene, camera, o.geometry, o.material as THREE.Material, null!); picture.push(...placesOf(o)); draws += o.count ? 1 : 0; o.onAfterRender(null!, scene, camera, o.geometry, o.material as THREE.Material, null!); }
  return { shadow, picture, draws };
}
const inPicture = (places: THREE.Matrix4[], camera: THREE.Camera, reach = 1) => {
  const seen = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
  return places.filter((m) => seen.intersectsSphere(new THREE.Sphere(new THREE.Vector3().setFromMatrixPosition(m), reach))).map((m) => m.elements.join()).sort();
};

test('the first picture draws a lot whole; from the next one on only the copies in view, in one draw', () => {
  const t = town(); t.frame(); const first = draw(t.scene, t.camera); assert.equal(first.picture.length, RING);
  t.frame(); const next = draw(t.scene, t.camera); assert.equal(next.draws, 1); assert.ok(next.picture.length < RING / 2, `${next.picture.length} of ${RING}`);
  assert.deepEqual(inPicture(next.picture, t.camera), inPicture(first.picture, t.camera)); assert.equal(t.lot().count, RING, 'after the draw the lot is whole again');
});
test('shadows: what stands behind the camera throws its own into the picture as ever, and once', () => {
  const t = town(); t.frame(); const before = draw(t.scene, t.camera).shadow; t.frame(); const { shadow, picture } = draw(t.scene, t.camera);
  assert.equal(shadow.length, RING); assert.deepEqual(shadow.map((m) => m.elements.join()), before.map((m) => m.elements.join()));
  const behind = (m: THREE.Matrix4) => m.elements[14] > 20; assert.ok(shadow.filter(behind).length > 5); assert.equal(picture.filter(behind).length, 0);
});
test('any other camera, and rays, find the lot whole', () => {
  const t = town(); for (let i = 0; i < 2; i++) { t.frame(); draw(t.scene, t.camera); } t.frame();
  const above = new THREE.PerspectiveCamera(60, 1, 0.1, 2000); above.position.y = 200; above.lookAt(0, 0, 0); above.updateMatrixWorld(true);
  const got = draw(t.scene, above); assert.equal(got.picture.length, RING); assert.equal(got.draws, 1);
  const hits = new THREE.Raycaster(new THREE.Vector3(), new THREE.Vector3(0, 0, 1)).intersectObject(t.scene, true); assert.ok(hits.length); assert.ok(hits.every((h) => h.object === t.lot()));
});
test('wherever the camera goes and turns, nothing in view is missing', () => {
  const t = town(), all = placesOf(t.lot()); t.frame(); draw(t.scene, t.camera); let a = 1; const next = () => (a = a * 16807 % 2147483647) / 2147483647, turn = new THREE.Euler(0, 0, 0, 'YXZ');
  for (let i = 0; i < 600; i++) {
    const jump = i % 40 === 0; t.camera.position.add(new THREE.Vector3(next() - 0.5, (next() - 0.5) * 0.3, next() - 0.5).multiplyScalar(jump ? 60 : 3)); turn.y += (next() - 0.5) * (jump ? 6 : 0.12); turn.x = Math.max(-1, Math.min(1, turn.x + (next() - 0.5) * 0.08)); t.camera.quaternion.setFromEuler(turn);
    if (i % 90 === 0) { t.camera.fov = 25 + next() * 60; t.camera.updateProjectionMatrix(); }
    t.frame(); assert.deepEqual(inPicture(draw(t.scene, t.camera).picture, t.camera), inPicture(all, t.camera), `step ${i}`);
  }
  assert.ok(t.view.stats.chosen < 500, `a small step chooses nothing anew: ${t.view.stats.chosen}`);
});
test('a camera that left since the choice, without a frame of the look, sees the lot whole', () => {
  const t = town(); for (let i = 0; i < 2; i++) { t.frame(); draw(t.scene, t.camera); } t.camera.rotation.y = Math.PI; t.camera.updateMatrixWorld(true);
  assert.equal(draw(t.scene, t.camera).picture.length, RING);
});
test('a copy that is moved into view, taken away or put there is right in the same picture, also when the lot grows', () => {
  const t = town(); for (let i = 0; i < 2; i++) { t.frame(); draw(t.scene, t.camera); } const ahead = () => { t.frame(); return inPicture(draw(t.scene, t.camera).picture, t.camera).length; }, was = ahead();
  t.inst.set('bush', 'b20', new THREE.Vector3(0, 0, -20), 0, 1); assert.equal(ahead(), was + 1);
  t.inst.remove('bush', 'b20'); assert.equal(ahead(), was);
  for (let i = 0; i < 70; i++) t.inst.set('bush', `n${i}`, new THREE.Vector3(0, 0, -10 - i * 0.1), 0, 1); assert.equal(ahead(), was + 70); assert.equal(ahead(), was + 70);
  assert.equal(t.view.group.children.length, 1, 'the one beside the lot that grew has gone');
});
test('scattered things keep each its own colour', () => {
  const scene = new THREE.Scene(), pools = new ScatterPools(), view = new InView(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000), own = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 16, 12), new THREE.MeshStandardMaterial(), RING); scene.add(pools.group);
  for (let i = 0; i < RING; i++) { own.setMatrixAt(i, new THREE.Matrix4().setPosition(spot(i))); own.setColorAt(i, new THREE.Color(i / RING, 0, 1)); } pools.add('scrub', own); pools.updateBounds(); scene.updateMatrixWorld(true); camera.updateMatrixWorld(true);
  for (let i = 0; i < 2; i++) { view.frame(scene, camera, [undefined, pools.group]); draw(scene, camera); }
  const near = view.group.children[0] as THREE.InstancedMesh, colour = new THREE.Color(), at = new THREE.Vector3(); assert.ok(near.count > 0 && near.count < RING);
  for (let k = 0; k < near.count; k++) { const place = placesOf(near)[k]; near.getColorAt(k, colour); at.setFromMatrixPosition(place); const i = Array.from({ length: RING }, (_, q) => q).find((q) => spot(q).distanceTo(at) < 1e-3)!; assert.ok(Math.abs(colour.r - i / RING) < 1e-6); }
});
test('left alone: see-through lots, small ones, one with a hook of its own; and all is as it was once the look is off', () => {
  const glass = town(new THREE.MeshStandardMaterial({ transparent: true })); glass.frame(); assert.equal(glass.view.group.children.length, 0);
  const t = town(), { lot } = t, own = lot().onBeforeRender; for (let i = 0; i < 2; i++) { t.frame(); draw(t.scene, t.camera); } assert.notEqual(lot().onBeforeRender, own);
  t.view.dispose(); assert.equal(lot().onBeforeRender, own); assert.equal(lot().count, RING); assert.equal(t.scene.getObjectByName('copies in view'), undefined); assert.equal(draw(t.scene, t.camera).picture.length, RING);
  const hooked = town(); hooked.lot().onBeforeRender = () => {}; hooked.frame(); assert.equal(hooked.view.group.children.length, 0);
});
test('a world without such groups is not gone through every frame; a group that comes is found within a second, one that leaves is let go at once', () => {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000), feature = inView(), find = scene.getObjectByName; let asked = 0; scene.getObjectByName = function (n: string) { asked++; return find.call(this, n); };
  const frame = () => feature.frame!({ scene, camera, tier: 'full', early: false } as unknown as LookFrameContext);
  for (let i = 0; i < 120; i++) frame(); assert.ok(asked <= 4, `asked ${asked} times in 120 pictures`);
  const pools = new ScatterPools(), own = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 16, 12), new THREE.MeshStandardMaterial(), RING); for (let i = 0; i < RING; i++) own.setMatrixAt(i, new THREE.Matrix4().setPosition(spot(i)));
  pools.add('scrub', own); scene.add(pools.group); const beside = () => scene.children.find((o) => o.name === 'copies in view')!.children.length;
  for (let i = 0; i < 60; i++) frame(); assert.equal(beside(), 1); pools.group.removeFromParent(); frame(); assert.equal(beside(), 0);
});
