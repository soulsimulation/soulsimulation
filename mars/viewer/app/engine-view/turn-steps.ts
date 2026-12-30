// #12132: a body that turns on its spot steps round. The world gives the heading and the body follows it as before; only the feet
// are this file's: the one it stands on stays where it was set down, the other lifts, goes round and is set down ahead of the
// turn, one after the other, until both stand under the body again. A small turn takes no step: the hips go round over the feet.
import * as THREE from 'three';
import { UP, legTo, type Leg } from './rig.ts';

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

/** Where the feet of one body stand: `yaw`, `t`: at the last picture; `at`: the heading each foot was set down with; `up`: the foot in
 *  the air, since when, and from where; `going`: it is stepping round; `off`, `lift`: how they were drawn, or, `left` (since when it no
 *  longer stands free), were drawn as it left. */
export type TurnSteps = { yaw: number; t: number; at: number[]; up?: { i: number; since: number; from: number }; going: boolean; off: number[]; lift: number[]; left?: number };

const near = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const within = (a: number, most: number) => Math.max(-most, Math.min(most, a));
/** Sets off and arrives in a quarter of the way each, and goes evenly between. */
const ease = (u: number) => u < .25 ? u * u / .375 : u > .75 ? 1 - (1 - u) ** 2 / .375 : (u - .125) / .75;

/** The next picture's feet: how far (rad) each stands from where the pose has it, and how high (m). `sides`: +1 the left foot. */
export function stepRound(s: TurnSteps | undefined, yaw: number, t: number, free: boolean, sides: readonly number[]): { state?: TurnSteps; off: number[]; lift: number[] } {
  const still = sides.map(() => 0);
  if (s?.left !== undefined && t - s.left >= LEAVE) s = undefined;
  if (!s || t < s.t || t - s.t > GAP) return { state: free ? { yaw, t, at: sides.map(() => yaw), going: false, off: still, lift: still } : undefined, off: still, lift: still };
  if (!free || s.left !== undefined) { // (free again before its feet were back: they go back first)
    const left = s.left ?? s.t, k = 1 - ease(Math.min(1, (t - left) / LEAVE));
    return { state: { ...s, yaw, t, left }, off: s.off.map((o) => o * k), lift: s.lift.map((l) => l * k) };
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
  return { state: { yaw, t, at, up, going, off, lift }, off, lift };
}

const V = () => new THREE.Vector3(), _q = new THREE.Quaternion(), _k = new THREE.Quaternion();
/** The holder's heading, as the engine counts it. */
const way = (holder: THREE.Object3D) => -holder.rotation.y;

/** Puts the feet there, on top of the pose: each round the body's own middle, with the knee halfway. */
export function placeSteps(legs: readonly Leg[], ankle: readonly THREE.Vector3[], holder: THREE.Object3D, off: readonly number[], lift: readonly number[]): void {
  legs.forEach((leg, i) => {
    if (Math.abs(off[i]) < 1e-3 && lift[i] < 1e-4) return;
    const foot = leg.foot.getWorldPosition(V()), hip = leg.upper.getWorldPosition(V()), pole = leg.lower.getWorldPosition(V()).sub(hip.add(foot).multiplyScalar(.5));
    // (the engine's heading runs the other way round than a turn about up)
    const points = within(off[i], POINTS_MOST), goal = foot.sub(holder.position).applyAxisAngle(UP, -off[i]).add(holder.position); goal.y += lift[i];
    pole.applyAxisAngle(UP, -points / 2); _q.setFromAxisAngle(UP, -points);
    // where its leg is too short to reach a foot left behind, the heel comes up and the toes stay down
    const at = leg.upper.getWorldPosition(V()), knee = leg.lower.getWorldPosition(V()), long = .998 * (at.distanceTo(knee) + knee.distanceTo(leg.lower.localToWorld(ankle[i].clone()))), out = Math.hypot(goal.x - at.x, goal.z - at.z);
    const heel = Math.min(HEEL_MOST, Math.max(0, at.y - goal.y - Math.sqrt(Math.max(0, long * long - out * out))));
    if (heel > 0) { goal.y += heel; _q.premultiply(_k.setFromAxisAngle(V().set(Math.cos(way(holder) + points), 0, Math.sin(way(holder) + points)).cross(UP).normalize(), -Math.asin(heel / TOES))); }
    legTo(leg, ankle[i], goal, pole, .999, leg.foot.getWorldQuaternion(new THREE.Quaternion()).premultiply(_q));
  });
}
