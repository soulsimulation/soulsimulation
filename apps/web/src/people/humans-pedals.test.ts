import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE, CHARACTER_CLIPS } from './character-wire.ts';
import { templateFromGltf, type Template } from './people.ts';
import { HumanViews, bikesReady, setHumanGround, type SampledHuman } from './humans.ts';
import { pedallingFeet } from '../things/recorded-games.ts';
import { CRANK_TURN_M, crankTurn, goneAt } from './way-gone.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
/** One of the page's own bodies, as tall as a composed look says (people.ts bodyScaleOf). */
async function template(name: 'casual' | 'punk' | 'woman', height: number): Promise<Template> {
  const wire = CHARACTER_WIRE[name], load = async (file: string) => { const b = await readFile(rigDir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await load(wire.mesh); mesh.animations = (await load(wire.clips)).animations; assert.ok(CHARACTER_CLIPS[wire.clips]);
  mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
// the bicycle's saddle and pedals as its entry has them (content/kinds/vehicles/bicycle.json), m from the body's ground point
const SADDLE = 0.85, state = { seatIn: 'bike', pedals: { at: [[0.31, 0.345, 0.15], [-0.03, 0.345, -0.15]], of: [0.2, 0], since: 0 } };
const joints = (h: THREE.Object3D, s: 'L' | 'R') => ['UpperLeg', 'LowerLeg', 'Foot'].map((n) => h.getObjectByName(n + s)!.getWorldPosition(new THREE.Vector3()));
/** The drawn shoe of one side: its lowest and its foremost point (it rides toward +z), and its length from the ankle. */
function shoe(h: THREE.Object3D, s: 'L' | 'R') {
  let low = Infinity, toe = -Infinity, long = 0; const p = new THREE.Vector3(), a = joints(h, s)[2];
  h.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || !m.userData.bodyDraw) return;
    const { skinIndex: si, skinWeight: sw, position } = m.geometry.attributes, foot = m.skeleton.bones.findIndex((b) => b.name === 'Foot' + s);
    for (let i = 0; i < position.count; i++) { let k = 0; for (let j = 1; j < 4; j++) if (sw.getComponent(i, j) > sw.getComponent(i, k)) k = j;
      if (si.getComponent(i, k) !== foot) continue; m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld); low = Math.min(low, p.y); toe = Math.max(toe, p.z); long = Math.max(long, Math.hypot(p.x - a.x, p.z - a.z)); } });
  return { low, toe, long };
}
const rider = (z: number, us: number, was = { x: 0, z: 0, gone: 0 }, more: object = {}): SampledHuman => {
  const p: [number, number, number] = [0, 0, z], yaw = Math.PI / 2, pedals = pedallingFeet({ ...state, pedals: { ...state.pedals, ...more } }, us, p, yaw, new Map([['bike', was]]))!;
  return { id: 'rider', p, yaw, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: SADDLE, activityAge: 9, pedals };
};

test('#10414: the pedals go round with the way the thing has gone from where it was last drawn, forward over the top', () => {
  assert.equal(goneAt({ x: 1, z: 2, gone: 7 }, 1, 2.5, 0, 1), 7.5);
  assert.equal(goneAt({ x: 1, z: 2, gone: 7 }, 1.5, 2, 0, 1), 7, 'set aside sideways');
  assert.equal(goneAt({ x: 1, z: 2, gone: 7 }, 1, 40, 0, 1), 7, 'come from elsewhere');
  assert.equal(crankTurn(CRANK_TURN_M), Math.PI * 2);
  const at = (z: number, was?: { x: number; z: number; gone: number }) => { const f = rider(z, 9e6, was).pedals!; return [f.left, f.right].map((p) => p.map((x, i) => +(i === 2 ? x - z : x).toFixed(3))); };
  // it faces +z, its left is +x; its middle is 0.2 m ahead of its saddle
  const rest = { x: 0, z: 0.2, gone: 0 };
  assert.deepEqual(at(0, rest), [[0.15, 0.345, -0.03], [-0.15, 0.345, 0.31]], 'as built');
  assert.deepEqual(at(CRANK_TURN_M / 4, rest), [[0.15, 0.515, 0.14], [-0.15, 0.175, 0.14]], 'a quarter on: the one behind is on top');
  assert.deepEqual(at(CRANK_TURN_M / 4, { x: 0, z: 0.2 + CRANK_TURN_M / 4, gone: CRANK_TURN_M / 4 }), at(CRANK_TURN_M / 4, rest), 'the same drawn there already');
  assert.equal(pedallingFeet({}, 0, [0, 0, 0], 0), null);
});

test('#10414: a rider of any body and size has its feet on the pedals or as near as its legs go, the knee bent and nothing stretched', async (t) => {
  setHumanGround(() => 0);
  try { for (const [name, height] of [['casual', 1.45], ['casual', 1.75], ['casual', 2], ['punk', 1.75], ['woman', 1.75], ['woman', 1.45]] as const) {
    const who = `${name}, ${height} m`;
    const views = new HumanViews(); views.setTemplates([await template(name, height)]);
    try {
      const draw = (f: SampledHuman, time = f.p[2] / 5 + 9) => { views.setFrame([f], time); views.render(1); return views.bodyObject('rider')!; };
      const long = (h: THREE.Object3D) => (['L', 'R'] as const).map((s) => { const [a, b, c] = joints(h, s); return [a.distanceTo(b), b.distanceTo(c)]; });
      const { pedals: _, ...chair } = rider(0, 9e6), bones = long(draw(chair));
      let off = 0, aside = 0, turned = 0, sharp = 180, straight = 0, stretched = 0, step = 0, last: THREE.Vector3[] | null = null;
      for (let k = 0; k <= 48; k++) {
        const z = k / 48 * CRANK_TURN_M, f = rider(z, 9e6, { x: 0, z: z + 0.15, gone: z - 0.05 }), h = draw(f), now: THREE.Vector3[] = [];
        for (const [i, s] of (['L', 'R'] as const).entries()) {
          const [hip, knee, ankle] = joints(h, s), pedal = new THREE.Vector3(...(f.pedals![s === 'L' ? 'left' : 'right']));
          const bend = THREE.MathUtils.radToDeg(hip.clone().sub(knee).angleTo(ankle.clone().sub(knee)));
          const sole = shoe(h, s); off = Math.max(off, Math.abs(sole.low - pedal.y)); if (bend < 150) aside = Math.max(aside, Math.abs((pedal.z - ankle.z) / sole.long - 0.6)); turned = Math.max(turned, Math.acos(Math.min(1, (sole.toe - ankle.z) / sole.long)) * 180 / Math.PI); sharp = Math.min(sharp, bend); straight = Math.max(straight, bend);
          stretched = Math.max(stretched, Math.abs(hip.distanceTo(knee) - bones[i][0]), Math.abs(knee.distanceTo(ankle) - bones[i][1]));
          assert.ok(knee.z > hip.z + 0.05, 'the knee is ahead of the hip');
          now.push(ankle.clone().setZ(ankle.z - z));
        }
        if (last) step = Math.max(step, ...now.map((p, i) => p.distanceTo(last![i]))); last = now;
      }
      // on: from the chair's legs to the pedals over 0.4 s; off again as it begins to get up
      let jerk = 0, was: THREE.Vector3[] | null = null;
      for (let us = 0; us <= 2.4e6; us += 16_667) {
        const age = (us - 1.2e6) / 1e6, up = { activity: 'idle', baseActivity: undefined, seatHeight: undefined, activityAge: age, postureChange: { from: 'sit', fromBase: 'sit', to: 'idle', age, fromAge: 9 }, seatOrigin: { height: SADDLE, phase: 0, sample: { ...chair, activityAge: 9 } } };
        const h = draw(age < 0 ? rider(0, us, undefined, { since: 2e5 }) : { ...rider(0, us, undefined, { until: 1.2e6 }), ...up }, 9 + us / 1e6), now = [joints(h, 'L')[2], joints(h, 'R')[2]];
        if (was) jerk = Math.max(jerk, ...now.map((p, i) => p.distanceTo(was![i]))); was = now;
      }
      t.diagnostic(`${who}: ${(off * 1000).toFixed(1)} mm off at most, ball of the foot ${(aside * 100).toFixed(1)} % of its length off, turned ${turned.toFixed(0)}, knee ${sharp.toFixed(0)} to ${straight.toFixed(0)} degrees, bones ${(stretched * 1000).toFixed(2)} mm, ${(step * 1000).toFixed(0)} mm a 1/48 turn, on and off ${(jerk * 1000).toFixed(0)} mm a frame`);
      assert.ok(off < (height < 1.7 ? 0.02 : 0.004), `${who}: soles on the pedals: ${off}`);
      assert.ok(aside < 0.02, `${who}: the ball of the foot over the pedal: ${aside}`);
      assert.ok(turned < 15, `${who}: the foot points ahead: ${turned} degrees`);
      assert.ok(sharp > 40 && straight < 160, `${who}: the knee between ${sharp} and ${straight} degrees`);
      assert.ok(stretched < 0.0005, `${who}: no bone longer or shorter: ${stretched}`);
      assert.ok(step < 0.03 && jerk < 0.07, `${who}: no step on the way round (${step}), nor getting on and off (${jerk})`);
    } finally { views.clear(); }
  } } finally { setHumanGround(null); }
});

test("#11938: an old recording's bicycle is fetched as somebody rides one: until then the rider is drawn at the same height without it", async () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([await template('casual', 1.75)]);
  try {
    const draw = (activity: string, t: number) => { views.setFrame([{ id: 'rider', p: [0, 0, t], yaw: Math.PI / 2, walk: 0, walkDist: t, activity }], t); views.render(1); return views.bodyObject('rider')!; };
    const crank = () => { let on: THREE.Object3D | undefined; views.group.traverse((o) => { if (o.name === 'crank' && o.parent!.visible) on = o; }); return on; };
    const hips = (h: THREE.Object3D) => joints(h, 'L')[0].y;
    const before = hips(draw('cycle', 9)); assert.equal(crank(), undefined); assert.ok(before > .7 && before < 1.1, `sits ${before} m up`);
    await bikesReady();
    const h = draw('cycle', 9); assert.ok(crank(), 'the bicycle is under the rider'); assert.ok(Math.abs(hips(h) - before) < .02, 'who sits no higher than before');
    const [, , l] = joints(h, 'L'), [, , r] = joints(h, 'R'); assert.ok(Math.abs(l.y - r.y) > .05 || Math.abs(l.z - r.z) > .05, 'a foot on each pedal');
    draw('idle', 20); assert.equal(crank(), undefined, 'and gone after the ride');
  } finally { views.clear(); }
});
