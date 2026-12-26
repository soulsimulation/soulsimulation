// #11075: how a Soul asleep on the ground is drawn, over the frame it has anyway (flat on its back, or standing): curled on
// one side with a hand under its head, or sitting with its arms round its knees and its head on them. A cosmetic layer on
// the bones: the body's point and heading stay the record's. Every angle is taken from the frame below, so it blends in and
// out by `weight` without a step.
import * as THREE from 'three';
import { UP, armTo, ankleLocal, legTo, place, setWorldQuat, turn, type Arm, type Leg, type Spine } from './rig.ts';

export type AsleepWay = 'curled' | 'sitting';
/** The activities that are such a sleep. */
export const ASLEEP: ReadonlyMap<string, AsleepWay> = new Map([['sleep', 'curled'], ['sleep-sit', 'sitting']]);
export type AsleepBody = { spine: Spine; legs: Leg[]; arms: Arm[]; holder: THREE.Object3D };
const V = () => new THREE.Vector3();
const S = (x: number) => { const t = Math.max(0, Math.min(1, x)); return t * t * (3 - 2 * t); };
/** Seconds: flat on the back before it turns onto its side; turning and curling up; sitting down; coming out of either. */
const FLAT = .75, CURL = 1.2, SIT = 1.1, OUT = .55;

/** How far a sleeper is in its pose, `age` seconds after it fell asleep, or (`up`) after it woke. */
export const asleepWeight = (way: AsleepWay, age: number, up = false) => up ? 1 - S(age / OUT) : way === 'curled' ? S((age - FLAT) / CURL) : S(age / SIT);

/** One share per Soul in [0, 1), a different one for each `salt`. */
const share = (id: string, salt: number) => { let h = 2166136261 ^ salt; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); h ^= h >>> 15; h = Math.imul(h, 2246822507); return ((h ^ h >>> 13) >>> 0) / 4294967296; };

/** Poses the body. `need`: how far its trunk, or all of it, must rise to rest just on the ground, as it is posed then. */
export function asleepPose(b: AsleepBody, way: AsleepWay, id: string, seconds: number, weight: number, need: (part: 'trunk' | 'all') => number): void {
  const { spine, legs, arms } = b;
  if (weight <= 1e-4 || legs.length < 2 || arms.length < 2) return;
  const bones = [spine.body, spine.hips, spine.abdomen, spine.torso, spine.head, ...arms.flatMap((a) => [a.shoulder, a.upper, a.lower, a.hand]), ...legs.flatMap((l) => [l.upper, l.lower, l.foot])].filter((o): o is THREE.Object3D => !!o);
  const was = bones.map((o) => ({ o, p: o.position.clone(), q: o.quaternion.clone() }));
  b.holder.updateMatrixWorld(true);
  const at = (o: THREE.Object3D) => o.getWorldPosition(V());
  const ankles = legs.map((l) => ankleLocal(l)), shins = legs.map((l) => ({ knee: l.lower.getWorldQuaternion(new THREE.Quaternion()), foot: l.foot.getWorldQuaternion(new THREE.Quaternion()) }));
  const stood = legs.map((x) => at(x.foot).y);
  // the body's own axes: `along` from the hips to the shoulders, `left` across them, `front` where the chest faces
  const hips = at(legs[0].upper).add(at(legs[1].upper)).multiplyScalar(.5), along = at(arms[0].upper).add(at(arms[1].upper)).multiplyScalar(.5).sub(hips).normalize();
  const l = legs.find((x) => x.side > 0) ?? legs[0], r = legs.find((x) => x !== l)!, left = at(l.upper).sub(at(r.upper)); left.addScaledVector(along, -left.dot(along)).normalize();
  const front = V().crossVectors(left, along).normalize();
  const curled = way === 'curled', onLeft = share(id, 1) < .5, knees = share(id, 2), breath = Math.sin((seconds / 4.6 + share(id, 3)) * 2 * Math.PI);
  if (curled) { // onto its side about its own length, the hips where they were
    const roll = new THREE.Quaternion().setFromAxisAngle(along, (onLeft ? 1 : -1) * 1.45);
    setWorldQuat(spine.body, roll.clone().multiply(spine.body.getWorldQuaternion(new THREE.Quaternion())));
    left.applyQuaternion(roll); front.applyQuaternion(roll);
  }
  // the back round, the head down: turns about the body's cross axis, along the chain (a positive one leans it forward)
  const bend = curled ? [.1, .28, .3, .3] : [.22, .3, .28, .5];
  [spine.hips, spine.abdomen, spine.torso, spine.head].forEach((o, i) => { if (o) turn(o, left, bend[i] + (i === 1 ? -.03 : i === 2 ? .045 : 0) * breath); });
  if (curled) { // on its side the head and the shoulders sink to the ground, the head onto its hand
    const side = front.clone().multiplyScalar(onLeft ? -1 : 1);
    turn(spine.torso, side, .1); if (spine.head) turn(spine.head, side, .22);
  }
  if (!curled) { b.holder.updateMatrixWorld(true); const down = need('trunk'); if (Number.isFinite(down)) place(spine.body, at(spine.body).addScaledVector(UP, down)); }
  legs.forEach((leg, i) => {
    const hip = at(leg.upper), knee = at(leg.lower), thigh = hip.distanceTo(knee), shin = knee.distanceTo(leg.lower.localToWorld(ankles[i].clone())), out = leg.side > 0 ? 1 : -1;
    if (!curled) { // sitting: the feet flat on the ground before it, as high as they stood, the knees up
      const goal = hip.addScaledVector(front, (thigh + shin) * (.4 + .08 * knees)).addScaledVector(left, out * .02).setY(stood[i]);
      legTo(leg, ankles[i], goal, UP.clone().addScaledVector(front, .1), .995); setWorldQuat(leg.foot, shins[i].foot); return;
    }
    // on its side: each thigh drawn up from its hip, each shin folded back from its knee, the upper leg down on the lower
    const under = (leg.side > 0) === onLeft, up = 1.55 + .35 * knees + (under ? -.08 : .04), back = 2.25, fall = under ? 0 : .34;
    const ray = (a: number, k: number) => V().copy(along).multiplyScalar(-Math.cos(a)).addScaledVector(front, Math.sin(a)).addScaledVector(left, -out * k).normalize();
    const mid = hip.clone().addScaledVector(ray(up, fall), thigh);
    legTo(leg, ankles[i], mid.clone().addScaledVector(ray(up - back, fall * .3), shin), mid.sub(hip), .995);
    setWorldQuat(leg.foot, leg.lower.getWorldQuaternion(new THREE.Quaternion()).multiply(shins[i].knee.clone().invert()).multiply(shins[i].foot)); // the foot goes with its shin
  });
  b.holder.updateMatrixWorld(true);
  const head = at(spine.head ?? spine.torso), kneesAt = legs.map((x) => at(x.lower)), middle = kneesAt[0].clone().add(kneesAt[1]).multiplyScalar(.5);
  for (const arm of arms) {
    const out = arm.side > 0 ? 1 : -1, shoulder = at(arm.upper), low = curled && (arm.side > 0) === onLeft;
    const goal = !curled ? middle.clone().addScaledVector(UP, -.15).addScaledVector(front, .1).addScaledVector(left, -out * .06)
      : low ? head.clone().addScaledVector(front, .09).addScaledVector(left, out * .11).addScaledVector(along, .04)
        : shoulder.clone().addScaledVector(front, .13).addScaledVector(along, -.03).addScaledVector(left, -out * .24);
    armTo(arm, goal, 1, .97, b.holder, curled ? (low ? front.clone().addScaledVector(along, -.6) : along.clone().multiplyScalar(-1).addScaledVector(front, .8)) : left.clone().multiplyScalar(out).addScaledVector(UP, -.4));
  }
  b.holder.updateMatrixWorld(true);
  const lift = need('all');
  if (Number.isFinite(lift)) for (const o of [spine.body, ...legs.map((x) => x.foot)]) place(o, at(o).addScaledVector(UP, lift));
  if (weight < 1) {
    for (const w of was) { w.o.position.lerpVectors(w.p, w.o.position.clone(), weight); w.o.quaternion.slerpQuaternions(w.q, w.o.quaternion.clone(), weight); }
    // between two poses that both rest on the ground a body floats or sinks: down to it again, less and less towards the frame below
    b.holder.updateMatrixWorld(true); const off = need('all') * Math.min(1, weight * 4);
    if (Number.isFinite(off)) for (const o of [spine.body, ...legs.map((x) => x.foot)]) place(o, at(o).addScaledVector(UP, off));
  }
  b.holder.updateMatrixWorld(true);
}
