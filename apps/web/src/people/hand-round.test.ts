// #11076: a hand on a round thing lies across it and closes on it. HUMAN_RIG_DIR names the bodies' folder where the checkout has none.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from './character-wire.ts';
import { templateFromGltf, type Template } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { roundAt, STEERING_HANDS, type Round } from '../things/round-thing.ts';

type P3 = [number, number, number];
const entry = async (name: string) => JSON.parse(await readFile(new URL(`../../../../content/kinds/vehicles/${name}.json`, import.meta.url), 'utf8'));
const near = (a: readonly number[], b: readonly number[], by = 1) => assert.ok(a.every((x, i) => Math.abs(x - b[i]) < by), `${a} is not ${b}`);

test('#11076: what is round where a hand is comes from the shape the entry draws', async () => {
  const car = await entry('open_car'), at = car.points.wheel.at_mm, [left, right] = [1, -1].map((s) => roundAt(car.looks.shape.shapes, [at[0] + s * STEERING_HANDS * 500, at[1], at[2]])!);
  // the wheel's rim, 170 mm out on either side, running up and, tilted by 25 degrees, forward
  near(left.at, [570, 1140, 600]); near(right.at, [230, 1140, 600]); assert.equal(left.r, 18);
  near(left.along.map(Math.abs), [0, Math.cos(25 / 180 * Math.PI), Math.sin(25 / 180 * Math.PI)], 1e-6);
  const bar = roundAt((await entry('bicycle')).looks.shape.shapes, [200, 950, 420])!; near(bar.at, [200, 950, 420]); near(bar.along.map(Math.abs), [1, 0, 0], 1e-6); assert.equal(bar.r, 18);
  const boat = await entry('rowing_boat'), oar = roundAt(boat.looks.shape.shapes, boat.points.oar_left.at_mm)!, pivot = boat.looks.shape.shapes.find((s: { role?: string }) => s.role === 'lever').pivot as P3;
  const to = new THREE.Vector3(...pivot).sub(new THREE.Vector3(...oar.at)).normalize(); assert.equal(oar.r, 25); assert.ok(Math.abs(to.dot(new THREE.Vector3(...oar.along))) > .999, 'the oar runs from its grip to its pivot');
  // a ring lies flat, a torus stands; each turned as the page turns it
  const flat = roundAt([{ kind: 'ring', at: [0, 1000, 0], r: 200, r2: 15 }], [210, 1000, 0])!; near(flat.at, [200, 1000, 0]); near(flat.along.map(Math.abs), [0, 0, 1], 1e-6);
  const turned = { kind: 'cyl', at: [10, 20, 30], r: 10, h: 400, pitch: 40000, yaw: 70000, roll: 20000 }, q = new THREE.Quaternion().setFromEuler(new THREE.Euler(40 / 180 * Math.PI, 70 / 180 * Math.PI, 20 / 180 * Math.PI, 'YXZ'));
  const on = new THREE.Vector3(0, 100, 0).applyQuaternion(q).add(new THREE.Vector3(10, 20, 30)), found = roundAt([turned], on.toArray())!; near(found.at, on.toArray(), 1e-6); near(found.along, new THREE.Vector3(0, 1, 0).applyQuaternion(q).toArray(), 1e-6);
  // nothing round to close on: a flat thing, a thick one, one farther off, no shape, an entry that says nonsense
  for (const none of [[{ kind: 'box', at: [0, 0, 0], size: [50, 50, 50] }], [{ kind: 'cyl', at: [0, 0, 0], r: 90, h: 500 }], [{ kind: 'cyl', at: [300, 0, 0], r: 15, h: 500 }], undefined, [null, { kind: 'cyl', at: [0, 0], r: 15 }, { kind: 'torus', at: [0, 0, 0], r: 0, r2: 10 }, { kind: 'cyl', at: [0, 0, 0], r: NaN }]]) assert.equal(roundAt(none, [0, 0, 0]), null);
});

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'casual' | 'punk' | 'woman', height: number): Promise<Template> {
  const wire = CHARACTER_WIRE[name], load = async (file: string) => { const b = await readFile(rigDir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await load(wire.mesh); mesh.animations = (await load(wire.clips)).animations;
  mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
const P = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
/** How far a point is from the round thing's middle line, m. */
const off = (p: THREE.Vector3, on: Round) => { const d = p.clone().sub(new THREE.Vector3(...on.at)), a = new THREE.Vector3(...on.along); return d.addScaledVector(a, -d.dot(a)).length(); };

test('#11076: a driver of any body and size has both hands closed round what it steers by, and no wrist is bent too far', async (t) => {
  setHumanGround(() => 0);
  try { for (const [name, height] of [['casual', 1.45], ['casual', 1.75], ['punk', 2], ['woman', 1.75], ['woman', 1.45]] as const) for (const [kind, slot, point, high] of [['open_car', 'driver', 'wheel', .42], ['open_bus', 'seat_4', 'wheel', .42], ['bicycle', 'saddle', 'handlebar', .85]] as const) {
    const e = await entry(kind), seat = e.slots[slot].at_mm as P3, at = e.points[point].at_mm as P3, foot = seat[1] - high * 1000;
    const hold = ([1, -1] as const).map((s): Round => { const r = roundAt(e.looks.shape.shapes, [at[0] + s * STEERING_HANDS * 500, at[1], at[2]])!; return { at: [(r.at[0] - seat[0]) / 1000, (r.at[1] - foot) / 1000, (r.at[2] - seat[2]) / 1000], along: r.along, r: r.r / 1000 }; });
    const driver = (k: number): SampledHuman => ({ id: 'driver', p: [0, 0, 0], yaw: Math.PI / 2, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: high, activityAge: 9, hands: { left: hold[0].at, right: hold[1].at }, rounds: { left: hold[0], right: hold[1] }, carryWeight: k });
    const views = new HumanViews(); views.setTemplates([await template(name, height)]);
    try {
      let was: THREE.Vector3[] | null = null, step = 0;
      for (let s = 0; s < 2; s += 1 / 60) {
        const k = Math.min(1, s / .4); views.setFrame([driver(k * k * (3 - 2 * k))], 9 + s); views.render(1);
        const now = views.bones('driver').driver.arms.map((a) => new THREE.Vector3(...a.palm)); if (was) now.forEach((p, i) => { step = Math.max(step, p.distanceTo(was![i])); }); was = now;
      }
      assert.ok(step < .06, `${name}, ${height}, ${kind}: a hand jumps ${step} m in a frame`);
      const root = views.bodyObject('driver')!; root.updateMatrixWorld(true);
      // who has to lean for it (a bicycle's bar) leans from the hips: the legs stay, and the head looks ahead
      const lone = new HumanViews(); lone.setTemplates([await template(name, height)]); lone.setFrame([{ ...driver(1), hands: undefined, rounds: undefined }], 11); lone.render(1); const up = lone.bodyObject('driver')!; up.updateMatrixWorld(true);
      const turnedBy = (n: string) => root.getObjectByName(n)!.getWorldQuaternion(new THREE.Quaternion()).angleTo(up.getObjectByName(n)!.getWorldQuaternion(new THREE.Quaternion()));
      t.diagnostic(`${name}, ${height} m, ${kind}: leans ${(turnedBy('Torso') * 180 / Math.PI).toFixed(0)} degrees, the head ${(turnedBy('Head') * 180 / Math.PI).toFixed(0)}`);
      assert.ok(turnedBy('Torso') < .7, `leans ${turnedBy('Torso')}`); assert.ok(turnedBy('Head') < .25, `the head is turned ${turnedBy('Head')}`); if (kind !== 'bicycle') assert.ok(turnedBy('Torso') < .15, 'a wheel within reach bends nobody');
      for (const n of ['UpperLegL', 'UpperLegR', 'FootL', 'FootR']) assert.ok(P(root.getObjectByName(n)!).distanceTo(P(up.getObjectByName(n)!)) < .002, `${n} stays`);
      lone.clear();
      for (const [i, side] of (['L', 'R'] as const).entries()) {
        const o = (n: string) => root.getObjectByName(n + side)!, wrist = P(o('Wrist')), knuckle = P(o('Middle2')), palm = wrist.clone().lerp(knuckle, .5), on = hold[i];
        const bend = knuckle.clone().sub(wrist).angleTo(wrist.clone().sub(P(o('LowerArm')))) * 180 / Math.PI;
        const from = off(palm, on) - on.r, tips = ['Index', 'Middle', 'Ring', 'Pinky'].map((f) => off(P(o(f + '4')), on) - on.r);
        // the finger ends are on the far side of the thing from the palm: the hand is round it
        const line = new THREE.Vector3(...on.along), to = (p: THREE.Vector3) => { const d = p.clone().sub(new THREE.Vector3(...on.at)); return d.addScaledVector(line, -d.dot(line)).normalize(); };
        const round = Math.min(...['Index', 'Middle', 'Ring', 'Pinky'].map((f) => to(palm).angleTo(to(P(o(f + '4')))) * 180 / Math.PI));
        t.diagnostic(`${name}, ${height} m, ${kind}, ${side}: palm ${(from * 1000).toFixed(0)} mm from the rim, finger ends ${tips.map((x) => (x * 1000).toFixed(0)).join(' ')} mm and at least ${round.toFixed(0)} degrees round it, wrist bent ${bend.toFixed(0)}`);
        assert.ok(from > .01 && from < .035, `the palm's skin is on the rim: ${from}`); assert.ok(Math.max(...tips) < .04 && Math.min(...tips) > -.005, `the fingers close on it: ${tips}`);
        assert.ok(round > 100, `the fingers go round it: ${round}`); assert.ok(bend < 45, `the wrist is bent ${bend}`);
      }
      // a hand at a place with nothing round there is drawn as it was
      const flat = (rounds?: SampledHuman['rounds']) => { const v = new HumanViews(); v.setTemplates([T]); v.setFrame([{ ...driver(1), rounds }], 9); v.render(1); const q: number[] = []; v.bodyObject('driver')!.traverse((x) => q.push(...x.quaternion.toArray())); v.clear(); return q; }, T = await template(name, height);
      assert.deepEqual(flat({ left: null, right: null }), flat(undefined));
    } finally { views.clear(); }
  } } finally { setHumanGround(null); }
});

test('#11134: whoever sits between the two ropes of a swing holds them with the elbows out at their sides, not folded before the chest', async () => {
  setHumanGround(() => 0); const e = JSON.parse(await readFile(new URL('../../../../content/kinds/play/swings.json', import.meta.url), 'utf8')), seat = e.slots.swing_1.at_mm as P3;
  const [left, right] = ['ropes_1_left', 'ropes_1_right'].map((n) => { const p = e.points[n].at_mm as P3, r = roundAt(e.looks.shape.shapes, p)!; return { at: [(r.at[0] - seat[0]) / 1000, r.at[1] / 1000, (r.at[2] - seat[2]) / 1000], along: r.along, r: r.r / 1000 } as Round; });
  for (const [name, height] of [['casual', 1.45], ['casual', 1.75], ['punk', 2], ['woman', 1.75], ['woman', 1.95]] as const) {
    const views = new HumanViews(); views.setTemplates([await template(name, height)]);
    try {
      views.setFrame([{ id: 'sitter', p: [0, 0, 0], yaw: Math.PI / 2, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: seat[1] / 1000, activityAge: 9, hands: { left: left.at, right: right.at }, rounds: { left, right }, carryWeight: 1 }], 9); views.render(1);
      const root = views.bodyObject('sitter')!; root.updateMatrixWorld(true); const at = (n: string) => P(root.getObjectByName(n)!);
      for (const [side, s] of [['L', 1], ['R', -1]] as const) assert.ok((at(`LowerArm${side}`).x - at(`UpperArm${side}`).x) * s > 0, `${name}, ${height}: the elbow ${side} is before the chest`);
    } finally { views.clear(); }
  }
});
