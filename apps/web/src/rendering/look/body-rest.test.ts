import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { REST_GLSL, REST_MOST, REST_REACH, restBodies, restUniforms } from './body-rest.ts';
import { BodyShadows } from './body-shadows.ts';

const u = restUniforms;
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

/** The shader's own sums, as numbers: one head of 0.24 m `high` over flat ground, seen from `aside` metres beside it. */
const left = (much: number, high: number, aside = 0, heads = 1, flat = 1, r = 0.24, far = true) => {
  const [fades, ends] = REST_GLSL.match(/1\.0 - smoothstep\( (\d+\.\d), (\d+\.\d), d \/ r/)!.slice(1).map(Number);
  const [low, gone] = REST_GLSL.match(/smoothstep\( (\d\.\d), (\d\.\d), dot\( to, up \)/)!.slice(1).map(Number), most = Number(REST_GLSL.match(/, (0\.\d+) \* \( 1\.0 - exp/)![1]);
  const step = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); }, d = Math.hypot(high, aside), over = high / d;
  const share = over * r ** 2 / d ** 2 * (1 - step(low, gone, high)) * step(1.4, 1.8, d / r) * (far ? 1 - step(fades, ends, d / r) : 1);
  return 1 - Math.max(Math.min(heads * share * Math.min(1, much), 1), most * (1 - Math.exp(-Math.max(much - 1, 0) * flat * heads * share * over ** 6 / most)));
};

test('under a floating head: four percent as it is, about a quarter when raised, raised no further for a crowd, nothing from 2.5 m up', () => {
  assert.ok(Math.abs(left(1, 1.2) - 0.96) < 0.001); const one = left(15, 1.2); assert.ok(one > 0.73 && one < 0.78, `${one}`);
  assert.ok(left(15, 1.2, 0, 5) >= 0.7); assert.ok(left(15, 1.2, 1.2) > 0.97, 'drawn together below it'); assert.equal(left(15, 2.5), 1); assert.equal(left(0, 1.2), 1);
  assert.ok(left(15, 1.2, 0, 1, 0) > 0.95, 'a wall keeps what is true'); assert.equal(left(15, 0.3), 1, 'not on the body itself');
});

test('far from a body its share fades out, and nothing one could see goes with it: no edge round it', () => {
  let lost = 0, edge = 0;
  for (const r of [0.21, 0.24, 0.3]) for (const much of [1, 15]) for (const flat of [0, 1]) for (let high = 0.6; high < 2.5; high += 0.1) for (let aside = 1.5; aside < 6; aside += 0.02) {
    const now = left(much, high, aside, 1, flat, r); lost = Math.max(lost, Math.abs(now - left(much, high, aside, 1, flat, r, false))); edge = Math.max(edge, Math.abs(now - left(much, high, aside + 0.02, 1, flat, r)));
  }
  assert.ok(lost < 0.005, `${lost}`); assert.ok(edge < 0.0025, `${edge} in 2 cm`);
  const [ends, passes] = [REST_GLSL.match(/, (\d+\.\d), d \/ r \) \); \/\/ not on/)![1], REST_GLSL.match(/dd > (\d+\.\d) \* r \* r \) continue/)![1]].map(Number); assert.equal(passes, ends ** 2, 'passed over only where nothing is left');
});
