import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bodyRest, REST_MOST, REST_REACH, restBodies } from './body-rest.ts';
import { BodyShadows } from './body-shadows.ts';

const u = bodyRest.uniforms as { uRestBodies: THREE.IUniform<number>; uRestAt: THREE.IUniform<THREE.Vector4[]>; uRestMuch: THREE.IUniform<number> };
const eye = new THREE.Vector3(), ball = (x: number) => new THREE.Sphere(new THREE.Vector3(x, 0, 0), 0.4);
/** What each of these bodies counts for now, by its place: its radius squared, 0 when it is left out. */
const counts = (balls: THREE.Sphere[]) => { restBodies(balls, eye, 1); return balls.map((b) => { const at = u.uRestAt.value.slice(0, u.uRestBodies.value).find((v) => v.x === b.center.x); return at ? at.w ** 2 : 0; }); };

test('nothing by day, without bodies, or before there is a camera', () => {
  restBodies([ball(3)], eye, 0); assert.equal(u.uRestBodies.value, 0);
  restBodies([], eye, 1); assert.equal(u.uRestBodies.value, 0);
  restBodies([ball(3)], null, 1); assert.equal(u.uRestBodies.value, 0);
  restBodies([ball(3)], eye, 1); assert.equal(u.uRestBodies.value, 1);
});

test('a body comes in and goes out little by little: at the end of the reach, and among more bodies than are reckoned with', () => {
  const crowd = Array.from({ length: REST_MOST + 3 }, (_, i) => ball(4 + 1.1 * i)); let most = 0, was: number[] | null = null, seen = 0;
  // the last of a crowd walks past all others up to the camera; then a body alone comes from beyond the reach
  for (let x = 20; x > 1; x -= 0.05) { crowd[crowd.length - 1].center.x = x + 0.001; const now = counts(crowd); if (was) now.forEach((v, i) => { most = Math.max(most, Math.abs(v - was![i])); }); was = now; seen = Math.max(seen, u.uRestBodies.value); }
  const full = (0.75 * 0.4) ** 2; assert.equal(seen, REST_MOST); assert.ok(most < 0.06 * full, `${most / full} of a body in 5 cm`);
  assert.ok(Math.abs(counts(crowd).at(-1)! - full) < 1e-9, 'the nearest counts in full');
  const alone = [ball(REST_REACH + 1)]; was = null; most = 0; for (let x = REST_REACH + 1; x > 10; x -= 0.05) { alone[0].center.x = x; const now = counts(alone); if (was) most = Math.max(most, Math.abs(now[0] - was[0])); was = now; } assert.ok(most < 0.02 * full); assert.ok(Math.abs(was![0] - full) < 1e-9);
});

test('a body that darkens the ground itself, and one nobody sees, are left out', () => {
  const scene = new THREE.Scene(), root = new THREE.Group(); root.name = 'floaters'; scene.add(root);
  const add = (x: number) => { const h = new THREE.Group(), m = new THREE.Mesh(new THREE.SphereGeometry(0.28, 12, 8), new THREE.MeshStandardMaterial()); h.userData.bodyModel = 'some'; h.position.set(x, 1.2, 0); h.add(m); root.add(h); return h; };
  add(1); const spots = new THREE.Mesh(new THREE.PlaneGeometry(), new THREE.MeshBasicMaterial()); spots.userData.contact = true; add(2).add(spots); add(3).visible = false; scene.updateMatrixWorld(true);
  const bodies = new BodyShadows(scene); bodies.update(['body:*'], true); assert.equal(bodies.count, 3);
  assert.deepEqual([...bodies.balls()].map((b) => b.center.x), [1]); bodies.dispose();
});

test('the ground\'s lamp light, and nothing else, is less below a body; no texture more; without the volume the text stays', () => {
  const lamps = 'irradiance += max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) ) * uVolumeLight;';
  assert.ok(readFileSync(new URL('./groups/volume.ts', import.meta.url), 'utf8').includes('max( 0.0, 0.25 * volumeCell.w + 0.5 * dot( volumeCell.xyz, volumeN ) )'), 'the volume says it in other words now: change both');
  const shader = { vertexShader: '', fragmentShader: `#include <common>\nuniform sampler3D uVolume;\n${lamps}`, uniforms: {} } as never as { fragmentShader: string }, patch = (s: object) => bodyRest.patch!(s as never, null as never);
  assert.equal(patch(shader), true); assert.match(shader.fragmentShader, /dot\( volumeCell\.xyz, volumeN \) \) \* restLeaves\( vEdenNightWorld, volumeN, volumeCell \) \* uVolumeLight;/); assert.equal(shader.fragmentShader.match(/sampler/g)!.length, 1);
  const none = { vertexShader: '', fragmentShader: '#include <common>', uniforms: {} }; assert.equal(patch(none), true); assert.equal(none.fragmentShader, '#include <common>');
});
