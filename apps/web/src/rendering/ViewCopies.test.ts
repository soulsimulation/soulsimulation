import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { WebGLGeometries } from 'three/src/renderers/webgl/WebGLGeometries.js';
import { WebGLObjects } from 'three/src/renderers/webgl/WebGLObjects.js';
import { MotionPatches } from '../atmosphere/motion.ts';
import { WindPatches } from '../atmosphere/wind.ts';
import { ViewCopies } from './ViewCopies.ts';

const field = (places: readonly THREE.Vector3[], colour = false): THREE.InstancedMesh => {
  const g = new THREE.IcosahedronGeometry(0.5, 8), m = new THREE.InstancedMesh(g, new THREE.MeshStandardMaterial(), Math.max(4, places.length));
  places.forEach((p, i) => { m.setMatrixAt(i, new THREE.Matrix4().makeTranslation(p)); if (colour) m.setColorAt(i, new THREE.Color(i / 10, 0, 0)); });
  m.count = places.length; m.computeBoundingSphere(); return m as THREE.InstancedMesh;
};
const ahead = new THREE.Vector3(0, 0, -20), behind = new THREE.Vector3(0, 0, 20), aside = new THREE.Vector3(80, 0, -10), near = new THREE.Vector3(3, 0, -10);
function world(m: THREE.InstancedMesh, worth = 0) {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, 1.6, 0.1, 500), copies = new ViewCopies(worth); scene.add(m, copies.group, camera); scene.updateMatrixWorld(true);
  const hook = (which: 'onBeforeRender' | 'onAfterRender', by: THREE.Camera = camera) => (m[which] as unknown as (...a: unknown[]) => void).call(m, null, scene, by, m.geometry, m.material, null);
  /** What the picture draws of it: the x and z of each copy. */
  const drawn = (by: THREE.Camera = camera) => { hook('onBeforeRender', by); const at = new THREE.Matrix4(), out = Array.from({ length: m.count }, (_, i) => { m.getMatrixAt(i, at); return [at.elements[12], at.elements[14]].join(); }); hook('onAfterRender', by); return out; };
  return { scene, camera, copies, drawn };
}
const many = [ahead, behind, aside, near, behind, ahead, behind, aside];

test('the picture draws the copies in view, in their order; everyone else finds them all', () => {
  const m = field(many, true), whole = m.instanceMatrix, tint = m.instanceColor, { scene, camera, copies, drawn } = world(m);
  copies.apply(scene, camera);
  assert.equal(m.count, 8); assert.equal(m.instanceMatrix, whole);   // as the shadow maps and still things see it
  assert.deepEqual(drawn(), ['0,-20', '3,-10', '0,-20']);
  assert.equal(m.count, 8); assert.equal(m.instanceMatrix, whole); assert.equal(m.instanceColor, tint);
  assert.equal(drawn(new THREE.PerspectiveCamera()).length, 8);   // a mirror's camera
  copies.restore(); assert.equal(drawn().length, 8);   // and a picture nobody prepared
  const carrier = copies.group.children[0] as THREE.InstancedMesh, red = new THREE.Color(); carrier.getColorAt(1, red); assert.ok(Math.abs(red.r - 0.3) < 1e-6);
  assert.equal((carrier.material as THREE.Material).visible, false); assert.equal(carrier.count, 0); assert.equal(carrier.castShadow, false);
  assert.equal(copies.stats.drawn, 3); assert.equal(copies.stats.copies, 8);
});
test('a turn of the camera brings the others; small steps keep the list', () => {
  const m = field(many), { scene, camera, copies, drawn } = world(m);
  copies.apply(scene, camera); drawn(); copies.restore(); const lists = copies.stats.lists;
  camera.rotation.y = 0.01; copies.apply(scene, camera); assert.equal(copies.stats.lists, lists); copies.restore();
  camera.rotation.y = Math.PI; copies.apply(scene, camera); assert.deepEqual(drawn(), ['0,20', '0,20', '0,20']); copies.restore();
});
test('no copy is missed at any step between two lists', () => {
  const places = Array.from({ length: 400 }, (_, i) => new THREE.Vector3(Math.sin(i * 2.4) * (3 + i / 3), Math.cos(i) * 2, Math.cos(i * 2.4) * (3 + i / 3))), m = field(places), { scene, camera, copies, drawn } = world(m);
  const frustum = new THREE.Frustum(), ball = new THREE.Sphere(new THREE.Vector3(), 0.5);
  for (let step = 0; step < 300; step++) {
    camera.position.set(step * 0.11, 0, Math.sin(step / 9)); camera.rotation.y = step * 0.013; copies.apply(scene, camera); const seen = new Set(drawn()); copies.restore();
    frustum.setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    for (const p of places) if (frustum.intersectsSphere(ball.set(p, 0.5))) assert.ok(seen.has([Math.fround(p.x), Math.fround(p.z)].join()), `step ${step}`);
  }
  assert.ok(copies.stats.lists < 150);
});
test('a camera that whips round finds every copy in the very picture it comes into, also at the border', () => {
  const places = Array.from({ length: 400 }, (_, i) => new THREE.Vector3(Math.sin(i * 2.4) * (3 + i / 3), Math.cos(i) * 2, Math.cos(i * 2.4) * (3 + i / 3))), m = field(places), { scene, camera, copies, drawn } = world(m);
  const frustum = new THREE.Frustum(), ball = new THREE.Sphere(new THREE.Vector3(), 0.5);
  for (const turn of [0.039, 0.041, 0.3, 0.9, 2.5]) for (let step = 0; step < 60; step++) {   // radians a picture
    camera.rotation.y += turn * (step % 7 ? 1 : -1); camera.rotation.x = Math.sin(step) * 0.4; copies.apply(scene, camera); const seen = new Set(drawn()); copies.restore();
    frustum.setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    for (const p of places) if (frustum.intersectsSphere(ball.set(p, 0.5))) assert.ok(seen.has([Math.fround(p.x), Math.fround(p.z)].join()), `${turn} a picture, step ${step}`);
  }
});
test('a copy moved after the list was made: that picture draws them all, the next the right ones', () => {
  const m = field(many), { scene, camera, copies, drawn } = world(m);
  copies.apply(scene, camera); m.setMatrixAt(1, new THREE.Matrix4().makeTranslation(1, 0, -30)); m.instanceMatrix.needsUpdate = true;
  assert.equal(drawn().length, 8); copies.restore();
  copies.apply(scene, camera); assert.deepEqual(drawn(), ['0,-20', '1,-30', '3,-10', '0,-20']); copies.restore();
  m.geometry = new THREE.IcosahedronGeometry(200, 8); copies.apply(scene, camera); assert.equal(drawn().length, 8); copies.restore();   // another shape, larger: all in view
});
test('left alone: few triangles, copies with more than a place, a drawing with a hook of its own; and let go when it leaves', () => {
  const small = field(many); small.geometry = new THREE.BoxGeometry(); const own = field(many); own.geometry.setAttribute('rank', new THREE.InstancedBufferAttribute(new Float32Array(8), 1)); const hooked = field(many); const hook = hooked.onBeforeRender = () => {}, m = field(many);
  const { scene, camera, copies, drawn } = world(m); scene.add(small, own, hooked); copies.apply(scene, camera); copies.restore();
  assert.equal(copies.group.children.length, 1); assert.equal(hooked.onBeforeRender, hook);
  m.removeFromParent(); for (let i = 0; i < 121; i++) { copies.apply(scene, camera); copies.restore(); }
  assert.equal(copies.group.children.length, 0); assert.equal(Object.hasOwn(m, 'onBeforeRender'), false); assert.equal(drawn().length, 8);
});
test('a world with next to nothing to spare keeps no lists, until more copies come', () => {
  const m = field(many), { scene, camera, copies, drawn } = world(m, 20_000);   // 8 copies of 1,620 triangles
  copies.apply(scene, camera); assert.equal(drawn().length, 8); assert.equal(copies.stats.kinds, 0); copies.restore();
  scene.add(field(many)); for (let i = 0; i < 120; i++) { copies.apply(scene, camera); copies.restore(); }
  copies.apply(scene, camera); assert.equal(drawn().length, 3); assert.equal(copies.stats.kinds, 2); copies.restore();
});
test('never to be left out as a whole: only where the drawing says that its copies stand where they are placed', () => {
  const m = field(many), other = field(many); m.frustumCulled = other.frustumCulled = false; m.userData.copiesInView = true;
  const { scene, camera, copies, drawn } = world(m); scene.add(other); copies.apply(scene, camera); assert.equal(drawn().length, 3); assert.equal(copies.stats.kinds, 1); copies.restore();
  // laid anew in place, fewer than before, as the small stones of the ground are
  m.setMatrixAt(0, new THREE.Matrix4().makeTranslation(1, 0, -9)); m.count = 2; m.instanceMatrix.needsUpdate = true; copies.apply(scene, camera); assert.deepEqual(drawn(), ['1,-9']); copies.restore();
  m.count = 0; copies.apply(scene, camera); assert.equal(drawn().length, 0); copies.restore();
});

/** The part of three that brings shapes and lists to the graphics card; what is there now. */
function card() {
  const there = new Set<object>(), attributes = { get: (a: object) => there.has(a) ? {} : undefined, update: (a: object) => { there.add(a); }, remove: (a: object) => { there.delete(a); } };
  const info = { memory: { geometries: 0 }, render: { frame: 0 } }, bind = { releaseStatesOfGeometry() {}, releaseStatesOfObject() {} }, gl = { ARRAY_BUFFER: 1, ELEMENT_ARRAY_BUFFER: 2 };
  const geometries = new (WebGLGeometries as new (...a: unknown[]) => unknown)(gl, attributes, info, bind), objects = new (WebGLObjects as new (...a: unknown[]) => { update(o: THREE.Object3D): void })(gl, geometries, attributes, bind, info);
  return { there, info, draw: (scene: THREE.Object3D) => { info.render.frame++; scene.traverseVisible((o) => { if ((o as THREE.Mesh).isMesh) objects.update(o); }); } };
}

const left = (g: THREE.BufferGeometry, c: ReturnType<typeof card>) => [...Object.values(g.attributes), g.index].filter((a) => a && c.there.has(a)).length;
test('a freed shape does not go back to the graphics card, whether its thing is taken away or wears another', () => {
  for (const goes of [true, false]) {
    const m = field(many), g = m.geometry, { scene, drawn, copies, camera } = world(m), c = card(), picture = () => { copies.apply(scene, camera); drawn(); copies.restore(); c.draw(scene); }; picture(); assert.ok(left(g, c) > 0);
    if (goes) m.removeFromParent(); else m.geometry = new THREE.IcosahedronGeometry(0.5, 8);
    g.dispose(); if (goes) m.dispose(); for (let i = 0; i < 300; i++) picture();
    assert.equal(left(g, c), 0);
  }
});
test('colours given after the copies were found, and another list of colours', () => {
  const m = field(many), { scene, camera, copies } = world(m); let seen = -1;
  const picture = () => { copies.apply(scene, camera); (m.onBeforeRender as unknown as (...a: unknown[]) => void)(null, scene, camera); seen = m.instanceColor?.array[0] ?? -1; const n = m.count; (m.onAfterRender as unknown as () => void)(); copies.restore(); return n; };
  assert.ok(picture() < many.length); many.forEach((_, i) => m.setColorAt(i, new THREE.Color(0.25, 1, 0))); picture(); assert.equal(seen, 0.25); assert.ok(picture() < many.length, 'sorted out again'); assert.equal(seen, 0.25);
  const next = new THREE.InstancedBufferAttribute(new Float32Array(m.instanceColor!.array.length).fill(0.75), 3); next.version = m.instanceColor!.version; m.instanceColor = next; picture(); assert.equal(seen, 0.75);
});
test('copies that are hidden, their places drawn by somebody else, get no list', () => {
  const m = field(many); m.visible = false; const { scene, camera, copies } = world(m); copies.apply(scene, camera); copies.restore(); assert.equal(copies.group.children.length, 0);
});
test('what the wind bends into the picture is on the list, also when the wind gets it later; what a shader takes elsewhere always is', () => {
  // trees of sixteen metres whose feet stand beside the view: the wind bends the tops some five metres
  const tree = new THREE.CylinderGeometry(0.2, 0.2, 16, 40, 20).translate(0, 8, 0), m = new THREE.InstancedMesh(tree, new THREE.MeshStandardMaterial(), 8); m.name = 'forest: branches'; let first = 0;
  for (let i = 0; i < 8; i++) m.setMatrixAt(i, new THREE.Matrix4().makeTranslation(26 + i * 6, 0, -20)); m.computeBoundingSphere();
  const { drawn, copies, scene, camera } = world(m), at = () => { copies.apply(scene, camera); const n = drawn().length; copies.restore(); return n; };
  first = at(); const wind = new WindPatches(); assert.equal(wind.scan(m.parent!, 0), 1); const bent = at(); assert.ok(bent > first, `${first}, then ${bent}`); assert.ok(bent < 8); wind.dispose(); assert.equal(at(), first);
  const sky = new THREE.Group(); sky.name = 'cloud family'; scene.add(sky); sky.add(m); m.material = new THREE.MeshStandardMaterial(); new MotionPatches().scan(scene, () => false); assert.equal(at(), 8);
});
test('hooks that somebody else puts in place of these stay when the kind is let go, and these are harmless when they come back', () => {
  const m = field(many), { copies, scene, camera } = world(m); copies.apply(scene, camera); copies.restore();
  const mine = m.onBeforeRender, theirs = () => {}; m.onBeforeRender = theirs; copies.dispose(); assert.equal(m.onBeforeRender, theirs); assert.ok(!Object.hasOwn(m, 'onAfterRender'));
  m.onBeforeRender = mine; const again = new ViewCopies(0); again.apply(scene, camera); (m.onBeforeRender as unknown as (...a: unknown[]) => void)(null, scene, camera); assert.equal(m.count, many.length);
});
