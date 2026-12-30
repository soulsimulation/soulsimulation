// #12132: a body that turns on its spot steps round. The world gives the heading and the body follows it as before; only the feet
// are this file's: the one it stands on stays where it was set down, the other lifts, goes round and is set down ahead of the
// turn, one after the other, until both stand under the body again. A small turn takes no step: the hips go round over the feet.
import * as THREE from 'three';
import { UP, type Leg } from './rig.ts';

/** How far (rad) a body turns over a standing foot before that foot steps, and how near to its place a foot must stand once the turn is over. */
export const NO_STEP = 0.5, HOME = 0.06;
/** A step: how long (s), how high (m), and how far ahead of the turn the foot is set down (s of the turn as it goes now; rad at most). */
const STEP = 0.19, LIFT = 0.055, AHEAD = 0.04, AHEAD_MOST = 0.4;
/** Farther than this (rad) no foot stays behind: then it goes along on the ground. And the most a foot points away from the body: past it, it turns on its spot. */
const BEHIND_MOST = 1.8, POINTS_MOST = 1;
/** The heel of a foot left behind comes up by this at most (m); its toes are this far before the ankle (m). */
const HEEL_MOST = 0.06, TOES = 0.15;
/** How long (s) a foot takes back to the pose's own place when the body leaves its stand (a walk, a sit); and the longest time between two pictures of one turn. */
const LEAVE = 0.2, GAP = 0.3;
/** Faster than this (m/s) the world moves a standing body along: what carries it turns with it, and its feet stay on that (#11091). */
const ALONG = 0.05;

/** Where the feet of one body stand: `yaw`, `t`: at the last picture; `at`: the heading each foot was set down with; `up`: the foot in
 *  the air, since when, and from where; `going`: it is stepping round; `off`, `lift`: how they were drawn, or, `left` (since when it no
 *  longer stands free), were drawn as it left; `x`, `z`: its place. */
export type TurnSteps = { yaw: number; t: number; at: number[]; up?: { i: number; since: number; from: number }; going: boolean; off: number[]; lift: number[]; left?: number; x?: number; z?: number };

const near = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const within = (a: number, most: number) => Math.max(-most, Math.min(most, a));
/** Sets off and arrives in a quarter of the way each, and goes evenly between. */
const ease = (u: number) => u < .25 ? u * u / .375 : u > .75 ? 1 - (1 - u) ** 2 / .375 : (u - .125) / .75;

/** The next picture's feet: how far (rad) each stands from where the pose has it, and how high (m). `sides`: +1 the left foot; `place`: the body's. */
export function stepRound(s: TurnSteps | undefined, yaw: number, t: number, free: boolean, sides: readonly number[], { x, z } = { x: 0, z: 0 }): { state?: TurnSteps; off: number[]; lift: number[] } {
  const still = sides.map(() => 0);
  if (s && t > s.t && Math.hypot(x - (s.x ?? x), z - (s.z ?? z)) > ALONG * (t - s.t)) free = false;
  if (s?.left !== undefined && t - s.left >= LEAVE) s = undefined;
  if (!s || t < s.t || t - s.t > GAP) return { state: free ? { yaw, t, x, z, at: sides.map(() => yaw), going: false, off: still, lift: still } : undefined, off: still, lift: still };
  if (!free || s.left !== undefined) { // (free again before its feet were back: they go back first)
    const left = s.left ?? s.t, k = 1 - ease(Math.min(1, (t - left) / LEAVE));
    return { state: { ...s, yaw, t, x, z, left }, off: s.off.map((o) => o * k), lift: s.lift.map((l) => l * k) };
  }
  if (t === s.t && yaw === s.yaw) return { state: s, off: s.off, lift: s.lift };
  const turned = near(yaw - s.yaw), rate = t > s.t ? turned / (t - s.t) : 0, at = [...s.at], lift = [...still];
  let { up, going } = s;
  const ahead = within(rate * AHEAD, AHEAD_MOST);
  if (up && t - up.since >= STEP) { at[up.i] = yaw + ahead; up = undefined; }
  if (!up) {
    const off = at.map((a) => near(a - yaw)), most = Math.max(...off.map(Math.abs));
    going = most > NO_STEP || going && (Math.abs(rate) > .2 || most > HOME);
    // the foot on the side it turns to goes first, then the one that is farthest behind
    const behind = off.map((o, i) => Math.abs(o) + (Math.sign(rate) === -sides[i] ? .01 : 0)), i = behind.indexOf(Math.max(...behind));
    if (going && Math.abs(off[i]) > HOME) up = { i, since: t, from: at[i] };
  }
  const off = at.map((a, i) => {
    if (up?.i !== i) { const o = near(a - yaw), held = within(o, BEHIND_MOST); at[i] = yaw + held; return held; }
    const u = Math.min(1, (t - up.since) / STEP); lift[i] = LIFT * Math.sin(Math.PI * u);
    const from = near(up.from - yaw); return from + (ahead - from) * ease(u);
  });
  return { state: { yaw, t, x, z, at, up, going, off, lift }, off, lift };
}

const TURN = new THREE.Matrix4(), [S, K, E, F, GOAL, POLE, ELBOW, DIR, A, B] = Array.from({ length: 10 }, () => new THREE.Vector3());
const [UPPER_IN, FOOT_IN, UPPER, LOWER, FOOT, BY, TREAD, TIP] = Array.from({ length: 8 }, () => new THREE.Quaternion());
/** The turn that takes the direction `from` to `to`, both from `o`. */
const swung = (o: THREE.Vector3, from: THREE.Vector3, to: THREE.Vector3) => BY.setFromUnitVectors(A.subVectors(from, o).normalize(), B.subVectors(to, o).normalize());

/** Puts the feet there, on top of the pose: each round the body's own middle, with the knee halfway. The leg is worked out here as
 *  `legTo` (rig.ts) does it, but reads the bones above it once: a crowd turns to who speaks in one and the same picture. */
export function placeSteps(legs: readonly Leg[], ankle: readonly THREE.Vector3[], holder: THREE.Object3D, off: readonly number[], lift: readonly number[]): void {
  let above: THREE.Object3D | null = null;
  legs.forEach(({ upper, lower, foot }, i) => {
    if (Math.abs(off[i]) < 1e-3 && lift[i] < 1e-4) return;
    if (upper.parent !== above) (above = upper.parent!).updateWorldMatrix(true, false);
    if (foot.parent !== above) foot.parent!.updateWorldMatrix(true, false);
    upper.updateWorldMatrix(false, false); lower.updateWorldMatrix(false, false); foot.updateWorldMatrix(false, false);
    UPPER_IN.setFromRotationMatrix(TURN.extractRotation(above!.matrixWorld)); FOOT_IN.setFromRotationMatrix(TURN.extractRotation(foot.parent!.matrixWorld));
    UPPER.multiplyQuaternions(UPPER_IN, upper.quaternion); LOWER.multiplyQuaternions(UPPER, lower.quaternion); FOOT.multiplyQuaternions(FOOT_IN, foot.quaternion);
    S.setFromMatrixPosition(upper.matrixWorld); K.setFromMatrixPosition(lower.matrixWorld); F.setFromMatrixPosition(foot.matrixWorld); E.copy(ankle[i]).applyMatrix4(lower.matrixWorld);
    // (the engine's heading runs the other way round than a turn about up)
    const points = within(off[i], POINTS_MOST), way = points - holder.rotation.y, a = S.distanceTo(K), b = K.distanceTo(E);
    GOAL.subVectors(F, holder.position).applyAxisAngle(UP, -off[i]).add(holder.position); GOAL.y += lift[i];
    POLE.addVectors(S, F).multiplyScalar(-.5).add(K).applyAxisAngle(UP, -points / 2); TREAD.setFromAxisAngle(UP, -points);
    // where its leg is too short to reach a foot left behind, the heel comes up and the toes stay down
    const long = .998 * (a + b), out = Math.hypot(GOAL.x - S.x, GOAL.z - S.z), heel = Math.min(HEEL_MOST, Math.max(0, S.y - GOAL.y - Math.sqrt(Math.max(0, long * long - out * out))));
    if (heel > 0) { GOAL.y += heel; TREAD.premultiply(TIP.setFromAxisAngle(DIR.set(Math.cos(way), 0, Math.sin(way)).cross(UP).normalize(), -Math.asin(heel / TOES))); }
    const c = Math.max(Math.abs(a - b) + .02, Math.min((a + b) * .999, S.distanceTo(GOAL))), along = Math.max(-1, Math.min(1, (a * a + c * c - b * b) / (2 * a * c)));
    DIR.subVectors(GOAL, S).normalize(); POLE.addScaledVector(DIR, -POLE.dot(DIR)).normalize(); GOAL.copy(S).addScaledVector(DIR, c);
    ELBOW.copy(S).addScaledVector(DIR, a * along).addScaledVector(POLE, a * Math.sqrt(1 - along * along));
    swung(S, K, ELBOW); UPPER.premultiply(BY); LOWER.premultiply(BY); K.sub(S).applyQuaternion(BY).add(S); E.sub(S).applyQuaternion(BY).add(S);
    swung(K, E, GOAL); LOWER.premultiply(BY); E.sub(K).applyQuaternion(BY).add(K);
    lower.quaternion.copy(TIP.copy(UPPER).invert().multiply(LOWER)); upper.quaternion.copy(UPPER_IN.invert().multiply(UPPER));
    foot.position.copy(E).applyMatrix4(TURN.copy(foot.parent!.matrixWorld).invert()); foot.quaternion.copy(FOOT_IN.invert().multiply(TREAD.multiply(FOOT)));
    upper.updateMatrixWorld(true); foot.updateMatrixWorld(true);
  });
}
