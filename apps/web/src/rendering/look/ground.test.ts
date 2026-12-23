import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { regionFor } from './ground/map.ts';
import { CLASSES, hash, stoneGeometry, tailGeometry, thickness } from './ground/stones.ts';
import { groundUniforms } from './ground/surface.ts';
import { findGround, ground } from './groups/ground.ts';
import { lookFrames, lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

const mesh = (name: string, material: THREE.Material = new THREE.MeshStandardMaterial()) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), material); m.name = name; return m; };

void test('the square seen from above lies around what is looked at, and stays put for small moves', () => {
  const eye = new THREE.Vector3(0, 2, 0), ahead = new THREE.Vector3(0, -0.05, -1).normalize(), first = regionFor(eye, ahead, 0, 256, null);
  assert.ok(Math.abs(first.x) < 9 && first.z < 0 && first.z > -80);
  assert.equal(regionFor(eye.clone().add(new THREE.Vector3(20, 0, 20)), ahead, 0, 256, first), first);
  assert.notEqual(regionFor(eye.clone().add(new THREE.Vector3(120, 0, 0)), ahead, 0, 256, first), first);
  // from high up: the place looked at, not the place under the camera
  const wide = regionFor(new THREE.Vector3(-190, 70, 170), new THREE.Vector3(190, -52, -170).normalize(), 0, 256, null); assert.ok(Math.hypot(wide.x, wide.z) < 90);
  // straight down and at the sky: still a finite square
  for (const f of [new THREE.Vector3(0, -1, 0), new THREE.Vector3(0, 1, 0)]) assert.ok(Object.values(regionFor(eye, f, 0, 256, null)).every(Number.isFinite));
});

void test('a stone is a closed round body with normals that point out, and the same one every time', () => {
  for (let s = 0; s < 6; s++) {
    const g = stoneGeometry(s, 2), p = g.attributes.position, n = g.attributes.normal, a = new THREE.Vector3(), b = new THREE.Vector3();
    for (let i = 0; i < p.count; i++) { a.fromBufferAttribute(p, i); b.fromBufferAttribute(n, i); assert.ok(a.length() > 0.3 && a.length() < 1.3); assert.ok(a.dot(b) > 0, `stone ${s}, corner ${i}`); assert.ok(Math.abs(b.length() - 1) < 1e-3); }
    assert.deepEqual(stoneGeometry(s, 2).attributes.position.array, p.array);
  }
});

void test('no stone is longer than 15 cm, and the sand behind one faces up and runs out at its end', () => {
  assert.ok(CLASSES.every((c) => c.most <= 0.075 && c.least < c.most));
  const g = tailGeometry(), p = g.attributes.position, n = g.attributes.normal;
  for (let i = 0; i < p.count; i++) { assert.ok(n.getY(i) > 0, `corner ${i}`); assert.ok(p.getX(i) >= 0 && p.getX(i) <= 1); if (p.getX(i) === 1) assert.ok(p.getY(i) <= 0); }
});

void test('stones lie thicker beside things, never thicker than one, by the place alone', () => {
  let open = 0, beside = 0;
  for (let i = 0; i < 400; i++) { const x = hash(i, 1, 1) * 300, z = hash(i, 2, 1) * 300, a = thickness(x, z, 0), b = thickness(x, z, 0.4); assert.ok(a >= 0 && b <= 1 && b >= a); open += a; beside += b; }
  assert.ok(beside > open * 1.5); assert.equal(thickness(3, 4, 0), thickness(3, 4, 0));
});

void test('ground is what the record names; glass, bodies that walk and its own shapes do not stand on it', () => {
  const scene = new THREE.Scene(), plain = mesh('lawn plain'), wall = mesh('wall'), fern = mesh('fern'), pane = mesh('pane', new THREE.MeshStandardMaterial({ transparent: true })), own = mesh('drift'), gone = mesh('gone');
  own.userData.lookGround = true; gone.visible = false; const body = new THREE.SkinnedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); scene.add(plain, wall, fern, pane, own, gone, body);
  const found = findGround(scene, ['lawn *'], ['fern']);
  assert.deepEqual(found.ground, [plain]); assert.deepEqual(found.standing.map((t) => [t.object.name, t.plant]), [['wall', false], ['fern', true]]);
});

void test('nothing is drawn by default, nor on phones; the shader text it edits is there', () => {
  assert.deepEqual(ground.of, []); installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'ground')!, record = resolveLook('phone', { ground: { of: ['*'] } });
  assert.ok(lookFrames().some((x) => x.id === 'ground')); assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'phone'), false);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false, 'only the copies the feature made');
  const lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, {} as LookPatchContext), false);
  for (const name of Object.keys(groundUniforms)) assert.ok(shader.fragmentShader.includes(name), name);
  assert.equal(patch.patch!({ vertexShader: '', fragmentShader: 'void main() {}', uniforms: {} } as unknown as LookShader, {} as LookPatchContext), false);
});
