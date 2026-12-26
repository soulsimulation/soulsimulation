// Offline: node --test --test-concurrency=1 apps/web/src/gen-mesh/rolling.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { coreLibrary } from '@souls/world-compiler';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../../tools/entry/look.mjs';
import { buildKit, parseKitArgs } from './kit.mesh.ts';
import { MaterialLib } from './materials.ts';
import { CRANK_TURN_M, roll, type Rolled } from './rolling.ts';

const lib = new MaterialLib();
const built = (name: string) => {
  const def = coreLibrary().all().find((d) => d.name === name) as unknown as { palette?: Record<string, string>; make: { args: Record<string, unknown> } };
  const args = parseKitArgs(def.make.args); assert.ok(args.success);
  return buildKit(args.data, { materials: lib, tint: (k, f) => (k && def.palette?.[k]) || f });
};
const role = (o: THREE.Object3D, r: string) => o.children.filter((c) => c.userData.role === r);
const near = (a: number, b: number) => assert.ok(Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) < 1e-6, `${a} is not ${b}`);

test('#4932: a bicycle\'s wheels turn each about its own axle by the way it has gone, its cranks slower, and back again', () => {
  const bike = built('core-bicycle'), [back, front] = role(bike, 'wheel'), [crank] = role(bike, 'crank');
  assert.deepEqual([back.position.z, front.position.z, crank.position.z], [-0.52, 0.52, -0.06]);
  let was: Rolled | null = null;
  // it faces +x and has stood somewhere: nothing turns until it goes
  bike.rotation.y = Math.PI / 2; bike.position.set(40, 0, 7); was = roll(bike, was);
  for (let i = 0; i < 5; i++) was = roll(bike, was);
  near(front.rotation.x, 0);
  for (let i = 0; i < 10; i++) { bike.position.x += 0.05; was = roll(bike, was); }
  // rolling forward turns the tread's top forward: about +x, by the way over the axle's height
  near(front.rotation.x, 0.5 / 0.33); near(back.rotation.x, 0.5 / 0.33); near(crank.rotation.x, 0.5 / CRANK_TURN_M * Math.PI * 2);
  assert.deepEqual([front.position.z, back.position.z], [0.52, -0.52], 'the axles stay where they are');
  bike.position.x -= 0.7; was = roll(bike, was); near(front.rotation.x, -0.2 / 0.33);
  bike.position.z += 0.4; was = roll(bike, was); near(front.rotation.x, -0.2 / 0.33);   // set aside: no wheel turns
  bike.position.x += 60; was = roll(bike, was); near(front.rotation.x, -0.2 / 0.33);     // a jump is no way gone
  // drawn anew, it goes on from there
  const again = built('core-bicycle'); again.rotation.y = Math.PI / 2; again.position.copy(bike.position); roll(again, was); near(role(again, 'wheel')[0].rotation.x, -0.2 / 0.33);
});

test('#4932: an open car\'s four wheels turn by the same rule', () => {
  const car = built('core-open-car'), wheels = role(car, 'wheel');
  assert.deepEqual(wheels.map((w) => [w.position.x, w.position.z]).sort((a, b) => a[0] - b[0] || a[1] - b[1]), [[-0.76, -1.2], [-0.76, 1.2], [0.76, -1.2], [0.76, 1.2]]);
  const was = roll(car, null); car.position.z += 0.5; roll(car, was);
  for (const w of wheels) near(w.rotation.x, 0.5 / 0.31);
});

test('#4932: an open car\'s front wheels stand the way it goes round its bend, forward and back, and as they were while it stands; its back wheels and a bicycle\'s do not', () => {
  const at = (o: THREE.Object3D) => role(o, 'wheel').map((w) => [w.position.z > 0, w.rotation.y] as const);
  // round a circle of `r` metres to its left (+x of its own) or right, `step` metres a frame
  const round = (o: THREE.Object3D, was: Rolled | null, r: number, step: number, way: number) => {
    for (let s = 0; s < way; s += Math.abs(step)) {
      const a = o.rotation.y, b = a + step / r;
      o.position.x += r * (Math.cos(a) - Math.cos(b)); o.position.z += r * (Math.sin(b) - Math.sin(a)); o.rotation.y = b; was = roll(o, was);
    }
    return was;
  };
  const car = built('core-open-car'), bend = Math.atan(2.4 / 4.5);
  let was = roll(car, null);
  for (let i = 0; i < 40; i++) { car.position.z += 0.1; was = roll(car, was); }
  for (const [, y] of at(car)) near(y, 0);
  const stands = (want: number) => { for (const [front, y] of at(car)) assert.ok(Math.abs(y - (front ? want : 0)) < 0.01, `${front ? 'front' : 'back'}: ${y}, not ${want}`); };
  was = round(car, was, 4.5, 0.1, 4); stands(bend);
  was = roll(car, was); stands(bend);                       // it stands: they stay
  was = round(car, was, 4.5, -0.1, 4); stands(bend);        // back the same way round
  was = round(car, was, -4.5, 0.1, 4); stands(-bend);
  was = round(car, was, -1, 0.05, 4); stands(-0.7);         // tighter than a wheel turns
  car.rotation.y += 1; was = roll(car, was); stands(-0.7);  // on the spot: no way gone
  // no wheel turns by a jolt: over a tenth of a metre at most a quarter of the way there
  const before = at(car).find(([front]) => front)![1]; was = round(car, was, 4.5, 0.1, 0.1); assert.ok(Math.abs(at(car).find(([front]) => front)![1] - before) < 0.4);
  const bike = built('core-bicycle'); round(bike, roll(bike, null), 3, 0.1, 4); for (const [, y] of at(bike)) near(y, 0);
});

test('#4932: only a wheel that says where it turns about steers: those of a rail wagon stand as they are built in a bend', () => {
  const { looks } = JSON.parse(readFileSync(new URL('../../../../content/kinds/vehicles/rail_wagon.json', import.meta.url), 'utf8'));
  const args = parseKitArgs(shapeInMetres(looks.shape)); assert.ok(args.success);
  const wagon = buildKit(args.data, { materials: lib, tint: (_, f) => f }), wheels = role(wagon, 'wheel');
  assert.ok(wheels.length, 'SETUP: it has wheels');
  let was = roll(wagon, null);
  for (let a = 0.02; a < 1.2; a += 0.02) { wagon.rotation.y = a; wagon.position.set(5 * (1 - Math.cos(a)), 0, 5 * Math.sin(a)); was = roll(wagon, was); }
  for (const w of wheels) assert.deepEqual([w.rotation.x, w.rotation.y], [0, 0]);
});

test('#4932: a wheel that does not stand on the ground does not roll when its thing is moved', () => {
  for (const name of ['core-ferris-wheel', 'core-carousel', 'core-cement-mixer']) {
    const thing = built(name); assert.ok(role(thing, 'wheel').length, name); assert.equal(roll(thing, null), null, name);
  }
  assert.equal(roll(built('core-bench'), null), null);
});
