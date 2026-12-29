// #11075: how a Soul asleep on the ground is drawn: it has sat down there (GroundSit_Enter, clip-library.ts), and now its knees
// come up, its arms go round them and its head sinks onto them. A cosmetic layer on the bones over that clip: the body's point and
// heading stay the record's. It goes on and off by `weight`, without a step.
import * as THREE from 'three';
import { ASLEEP_DOWN, ASLEEP_UP } from './clip-library.ts';
import { UP, armTo, ankleLocal, legTo, place, setWorldQuat, turn, type Arm, type Leg, type Spine } from './rig.ts';

/** The activities of a sleeper on the ground: asleep, and getting up as it wakes. */
export const ASLEEP = 'sleep', GETS_UP = 'get-up';
/** #11275: sitting down on the ground, awake. */
export const GETS_DOWN = 'get-down';
/** #11290: lying down on the ground, lying there, getting up from that. */
export const LIES_DOWN = 'lay-down', LIES = 'lie-ground', LIES_UP = 'lay-up', LAYS: ReadonlySet<string> = new Set([LIES_DOWN, LIES, LIES_UP]);
/** On the way down to the ground or up from it, or asleep there: by a clip that is played once. */
export const ONCE_DOWN: ReadonlySet<string> = new Set([ASLEEP, GETS_DOWN, GETS_UP, LIES_DOWN, LIES_UP]);
export type AsleepBody = {
  spine: Spine; legs: Leg[]; arms: Arm[]; holder: THREE.Object3D;
  /** The way it faces, a turn about the vertical; each foot flat on the ground when it faces +x; the ankle's height then. */
  facing: THREE.Quaternion; flat: THREE.Quaternion[]; ankle: number;
  /** The end of each shin, in its own frame, as the figure is made. */
  shins: THREE.Vector3[];
  ground: (x: number, z: number) => number;
  /** Its height as a share of 1.75 m. */
  tall: number;
  /** Its bones as the figure is made: the pose is built from these, so it is the same over any frame (how its limbs are turned about themselves alone is the clip's). */
  made: ReadonlyMap<THREE.Object3D, { p: THREE.Vector3; q: THREE.Quaternion }>;
};
/** What it sits on (one that lies: all of its trunk); its left (1) and right (-1) leg before that; all its limbs before that. */
export type AsleepPart = 'seat' | 1 | -1 | 'limbs';
const V = () => new THREE.Vector3();
const S = (x: number) => { const t = Math.max(0, Math.min(1, x)); return t * t * (3 - 2 * t); };
/** Seconds: from when on, while it still sits down, it curls up, and for how long; and how long it takes to come out of it. */
const FROM = ASLEEP_DOWN * .5, CURL = 1.3, OUT = .6;

/** How far behind the point where it stood it sits, m; how high its hip joints are then, about; and how each part of its back is bent then: hips, belly, chest, head. */
const SITS = .32, HIPS = .1, BEND = [-.05, .06, .12, 1.05];
/** How far under its shoulders its knees come up at least, m, at 1.75 m; how far its toes point outward, per metre forward. */
const UNDER = .07, TOES = .12;
/** How far the weight of a body 1.75 m tall presses its seat into the ground, m: of the figure as made only the seam between its legs would touch it. */
const PRESSED = .03;

/** How far a sleeper is in its pose, `age` seconds after it fell asleep, or (`up`) after it woke. */
export const asleepWeight = (age: number, up = false) => up ? 1 - S(age / OUT) : S((age - FROM) / CURL);

/** How far the clip it goes down and gets up with is kept on the ground, `age` seconds into it: that clip alone hovers up to 9 cm. */
export const groundedWeight = (activity: string, age: number) => activity === ASLEEP || activity === GETS_DOWN || activity === LIES_DOWN ? S(age / .3) : activity === GETS_UP || activity === LIES_UP ? 1 - S((age - ASLEEP_UP + .3) / .3) : 0;

/** #11275: how far its soles are held flat on the ground, `age` seconds into it: getting up they let go of it before its seat leaves it, which takes three pictures. */
export const solesWeight = (activity: string, age: number) => activity === GETS_UP ? 1 - S((age - .1) / .3) : 1;

/** One share per Soul in [0, 1), a different one for each `salt`. */
const share = (id: string, salt: number) => { let h = 2166136261 ^ salt; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619); h ^= h >>> 15; h = Math.imul(h, 2246822507); return ((h ^ h >>> 13) >>> 0) / 4294967296; };

/** Poses the body, and keeps it on the ground by `grounded`, its soles by `soles`. `need`: how far a part of it must rise to rest just on the ground, as it is posed then. */
export function asleepPose(b: AsleepBody, id: string, seconds: number, weight: number, grounded: number, need: (part: AsleepPart) => number, soles = 1, laid = 0): void {
  const { spine, legs, arms } = b;
  if (legs.length < 2 || arms.length < 2) return;
  const rise = (by: number) => { if (Number.isFinite(by)) for (const o of [spine.body, ...legs.map((x) => x.foot)]) place(o, o.getWorldPosition(V()).addScaledVector(UP, by)); };
  if (weight > 1e-4) curl(b, id, seconds, weight, need, rise);
  // between two poses that both rest on the ground a body floats or sinks: down to it again, less and less towards the clip
  const on = Math.max(grounded, Math.min(1, weight * 4));
  if (weight < 1) {
    let by = 0;
    if (on > 0) {
      b.holder.updateMatrixWorld(true);
      const seat = need('seat'), up = Math.max(need('limbs'), seat - pressed(b) * weight) * on; rise(up); b.holder.updateMatrixWorld(true);
      by = S(1 - (up - seat) / LANDS) * on * (1 - laid) * soles;
    }
    joined(b); shoes(b, by, need);
  }
  if (laid > 1e-4) settle(b, laid, need, rise);
}

/** #11290: lying, its clip holds its legs in the air, stiff from its head on: it tips about its head until its legs rest on the ground too. */
export function settle(b: Pick<AsleepBody, 'spine' | 'legs' | 'holder'>, laid: number, need: (part: AsleepPart) => number, rise: (by: number) => void): number {
  let all = 0; if (!b.spine.head) return all;
  for (let i = 0; i < 3; i++) {
    const far = tipped(b), gap = -need('limbs');
    if (far < .3 || !(gap > .002)) break;
    const by = Math.atan(gap / far) * (i ? 1 : laid); tipped(b, by); all += by;
    rise(Math.max(need('limbs'), need('seat'))); b.holder.updateMatrixWorld(true);
    if (laid < 1) break;
  }
  return all;
}
/** Tips a lying body by `by` rad about its head, its feet down; how far they are from it, m. */
export function tipped(b: Pick<AsleepBody, 'spine' | 'legs' | 'holder'>, by = 0): number {
  const { spine, legs } = b, at = (o: THREE.Object3D) => o.getWorldPosition(V()), head = at(spine.head!), along = at(legs[0].foot).add(at(legs[1].foot)).multiplyScalar(.5).sub(head).setY(0), far = along.length();
  if (!by) return far;
  const q = new THREE.Quaternion().setFromAxisAngle(V().crossVectors(UP, along).normalize(), by);
  const to = [spine.body, ...legs.map((x) => x.foot)].map((o) => ({ o, p: at(o).sub(head).applyQuaternion(q).add(head), q: o.getWorldQuaternion(new THREE.Quaternion()).premultiply(q) }));
  for (const x of to) { place(x.o, x.p); setWorldQuat(x.o, x.q); }
  b.holder.updateMatrixWorld(true); return far;
}

/** #11275: a foot hangs on the root, not on its shin, so between two poses the two part, by up to 34 cm as one sits down or gets up: each leg reaches for its foot. */
function joined(b: AsleepBody): void {
  b.holder.updateMatrixWorld(true);
  b.legs.forEach((leg, i) => {
    const foot = leg.foot.getWorldPosition(V()), end = leg.lower.localToWorld(b.shins[i].clone()); if (end.distanceTo(foot) < .003) return;
    const bends = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()).add(foot).multiplyScalar(.5)).addScaledVector(V().set(1, 0, 0).applyQuaternion(b.facing), .05);
    legTo(leg, b.shins[i], foot, bends, .999);
  });
  b.holder.updateMatrixWorld(true);
}

/** #11275: how near the ground its seat is as its shoes begin to go down to it, m. */
const LANDS = .07;
/** Sitting, its clip holds its shoes 9 cm in the air, on their heels: each shin turns about its knee, and the shoe about its ankle, until the sole
 *  is flat and it or the heel's end of the shin rests on the ground; the knees stay under its arms, and each shoe points where the clip has it. */
function shoes(b: AsleepBody, by: number, need: (part: AsleepPart) => number): void {
  if (!(by > 1e-3)) return;
  b.legs.forEach((leg, i) => {
    const knee = leg.lower.getWorldPosition(V()), was = leg.foot.getWorldPosition(V()), turned = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    const up = UP.clone().applyQuaternion(turned.clone().multiply(b.facing.clone().multiply(b.flat[i]).invert()));
    const flat = new THREE.Quaternion().slerp(new THREE.Quaternion().setFromUnitVectors(up, UP), by).multiply(turned), long = was.distanceTo(knee), way = V().copy(was).sub(knee).setY(0);
    if (way.length() < .02) return;
    const stand = (lift: number) => {
      const y = Math.max(was.y + (b.ground(was.x, was.z) + b.ankle + lift - was.y) * by - knee.y, -.98 * long), goal = V().copy(way).setLength(Math.sqrt(Math.max(0, long * long - y * y))).setY(y).add(knee);
      legTo(leg, b.shins[i], goal, V().copy(knee).sub(leg.upper.getWorldPosition(V()).add(goal).multiplyScalar(.5)), .999, flat); b.holder.updateMatrixWorld(true);
    };
    stand(0); const more = need(leg.side > 0 ? 1 : -1); if (more > .002) stand(more);
  });
}

const pressed = (b: AsleepBody) => PRESSED * b.tall;
function curl(b: AsleepBody, id: string, seconds: number, weight: number, need: (part: AsleepPart) => number, rise: (by: number) => void): void {
  const { spine, legs, arms } = b;
  const bones = [spine.body, spine.hips, spine.abdomen, spine.torso, spine.head, ...arms.flatMap((a) => [a.shoulder, a.upper, a.lower, a.hand]), ...legs.flatMap((l) => [l.upper, l.lower, l.foot])].filter((o): o is THREE.Object3D => !!o);
  const was = bones.map((o) => ({ o, p: o.position.clone(), q: o.quaternion.clone() }));
  b.holder.updateMatrixWorld(true); const had = legs.map((l) => ankleLocal(l));
  for (const o of bones) { const m = b.made.get(o); if (m) { o.position.copy(m.p); o.quaternion.copy(m.q); } }
  b.holder.updateMatrixWorld(true);
  const at = (o: THREE.Object3D) => o.getWorldPosition(V());
  const ankles = legs.map((l) => ankleLocal(l)), front = V().set(1, 0, 0).applyQuaternion(b.facing), left = V().crossVectors(UP, front);
  const own = share(id, 2), breath = Math.sin((seconds / 4.6 + share(id, 3)) * 2 * Math.PI);
  // as it is made it stands with one hip before the other: asleep it sits square, its back turned no further than it was
  const across = at(legs[0].upper).sub(at(legs[1].upper)).setY(0).multiplyScalar(legs[0].side), askew = Math.atan2(V().crossVectors(across, left).y, across.dot(left));
  turn(spine.body, UP, askew); turn(spine.hips ?? spine.abdomen, UP, -askew); b.holder.updateMatrixWorld(true);
  // the back round, the head down: turns about the body's cross axis, along the chain (a positive one leans it forward)
  const back = [spine.hips, spine.abdomen, spine.torso, spine.head], lean = (by: (i: number) => number) => { back.forEach((o, i) => { if (o) turn(o, left, by(i)); }); b.holder.updateMatrixWorld(true); };
  lean((i) => BEND[i]);
  // its knees come up before it to a little below its shoulders, never beside or behind them (they stay there as it breathes)
  const high = (at(arms[0].upper).y + at(arms[1].upper).y - at(legs[0].upper).y - at(legs[1].upper).y) / 2 - (UNDER + .03 * own) * b.tall;
  lean((i) => (i === 1 ? -.03 : i === 2 ? .045 : 0) * breath);
  const seat = at(legs[0].upper).add(at(legs[1].upper)).multiplyScalar(.5), goes = b.holder.position.clone().addScaledVector(front, -SITS).sub(seat).setY(0);
  goes.y = b.ground(seat.x + goes.x, seat.z + goes.z) + HIPS - seat.y;
  place(spine.body, at(spine.body).add(goes));
  // its limbs go into the pose from where the clip has them, not from how they are made: the way between the two poses is then short, and none swings
  // round behind it as it curls up or wakes
  const fromClip = (limb: (THREE.Object3D | undefined)[]) => { for (const w of was) if (limb.includes(w.o)) { w.o.position.copy(w.p); w.o.quaternion.copy(w.q); } b.holder.updateMatrixWorld(true); };
  fromClip(legs.flatMap((l) => [l.upper, l.lower]));
  // the feet flat on the ground before it, each by its `lift` higher, the knees up
  const stand = (lift: number[]) => { b.holder.updateMatrixWorld(true); legs.forEach((leg, i) => {
    const hip = at(leg.upper), knee = at(leg.lower), thigh = hip.distanceTo(knee), shin = knee.distanceTo(leg.lower.localToWorld(ankles[i].clone())), out = leg.side > 0 ? 1 : -1;
    const along = (long: number, up: number) => Math.sqrt(Math.max(.1 * long * long, long * long - up * up));
    const goal = hip.clone().addScaledVector(front, along(thigh, high) + along(shin, hip.y + high - b.ground(hip.x, hip.z) - b.ankle)).addScaledVector(left, -out * .02); goal.y = b.ground(goal.x, goal.z) + b.ankle + lift[i];
    legTo(leg, ankles[i], goal, UP, .995);
    const foot = b.facing.clone().multiply(b.flat[i]), toe = V().set(0, 1, 0).applyQuaternion(foot).setY(0), to = front.clone().addScaledVector(left, out * TOES);
    setWorldQuat(leg.foot, foot.premultiply(new THREE.Quaternion().setFromAxisAngle(UP, Math.atan2(V().crossVectors(toe, to).y, toe.dot(to)))));
  }); b.holder.updateMatrixWorld(true); };
  // the seat goes down to the ground with the legs as they are then (they pull its cloth along), and the soles onto it
  const flat = legs.map(() => 0); stand(flat); const down = need('seat') - pressed(b); if (Number.isFinite(down)) { place(spine.body, at(spine.body).addScaledVector(UP, down)); stand(flat); }
  stand(legs.map((leg) => { const by = need(leg.side > 0 ? 1 : -1); return Number.isFinite(by) ? by : 0; }));
  // its forearms over its knees, one on the other, the head on them
  fromClip(arms.flatMap((a) => [a.shoulder, a.upper, a.lower, a.hand]));
  const over = at(legs[0].lower).add(at(legs[1].lower)).multiplyScalar(.5).addScaledVector(UP, .08 * b.tall).addScaledVector(front, .07 * b.tall);
  for (const arm of arms) {
    const out = left.clone().multiplyScalar(arm.side > 0 ? 1 : -1);
    armTo(arm, over.clone().addScaledVector(out, -.12 * b.tall), 1, .97, b.holder, out.clone().addScaledVector(UP, -.3));
  }
  b.holder.updateMatrixWorld(true); rise(Math.max(0, need('limbs')));
  if (weight < 1) {
    for (const w of was) { w.o.position.lerpVectors(w.p, w.o.position.clone(), weight); w.o.quaternion.slerpQuaternions(w.q, w.o.quaternion.clone(), weight); }
    b.holder.updateMatrixWorld(true);
    // a foot is no part of its shin's chain: between the two poses each goes its own way, so the leg reaches for its foot, the knee where it bends by
    // itself; as far from the shin's end as the two poses have it (a clip's own feet are up to 6 cm off), so that nothing twitches as this begins or ends
    legs.forEach((leg, i) => { const goal = at(leg.foot), hip = at(leg.upper); legTo(leg, had[i].lerp(ankles[i], weight), goal, at(leg.lower).sub(hip.add(goal).multiplyScalar(.5)), .9999); });
  }
  b.holder.updateMatrixWorld(true);
}
