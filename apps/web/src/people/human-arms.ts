// Arms and hands: reaching, holding, leaning to reach, handles and handrails. Each function turns bones of one person as posed so far.
import { asHeld, HELD_HANDLE, heldBeside, heldGripBounds, type HeldPicture } from './held-projection.ts';
import * as THREE from 'three';
import { BODY_MODEL, UP, applyWorld, armLen, armTo, clamp01, contact, curlHand, ik, palm, palmToward, place, setWorldQuat, smooth, swing, turn, type Arm } from './rig.ts';
import { NEUTRAL, downTime, farIn, reachBend, reachDown, reachFar, shoulderAt, SQUAT_HIP, type Target } from './posture.ts';
import type { WaterMotion } from './water-motion.ts';
import { activityFrame, type ActivityFrame } from './activity-poses.ts';
import { type Place, type ReachLeft, V, type View, _fwd, _hip, _knee, _right, _s, _tmp, armSide } from './human-view.ts';
import { bendTorso, postureLegs, surfaceSwimBody, waterLegs } from './human-legs.ts';
import { lowestY } from './human-surface.ts';

const WARM_REACH = 1.2; // m from the fire's edge within which people hold their hands out
/** #8856: a body on its feet leans over for a thing beyond its arm, this far at most, rad (farther, it folds over the table
 *  rather than leans); a near thing keeps the reach's own small lean (activity-poses.ts). A lean cut short straightens
 *  over REACH_LEAN_OUT, s. */
export const REACH_LEAN = 0.12, REACH_LEAN_MAX = 50 * Math.PI / 180;
export const REACH_LEAN_OUT = 0.5;

/** Evaluate the recorded prior water pose before blending to this frame's target. */
export function applyWaterPose(v:View,motion:WaterMotion){
 if(motion.kind==='surface-swim')surfaceSwimBody(v,motion);if(motion.floating)waterLegs(v,motion);
 const targets=v.arms.map((arm,i)=>{const q=motion.hands[armSide(v,i)==='left'?0:1];return V().copy(v.rig.holder.position).addScaledVector(_fwd,q[0]).addScaledVector(_right,q[1]).addScaledVector(UP,q[2]);});reachTo(v,targets,false);closeHands(v,targets.map(()=>0));
}

/** #9788: how low this body may go for `l`, m below standing: a full squat, the bent shoulder no nearer than most of an arm above the thing
 *  (one far off is leaned for), and no more than keeps the hips under 18 m/s2 in the time they have; a deeper bend makes up for the rest. */
const lowest = (v: View, l: { up: number; stood: number }) => { const d = v.dims!; return Math.max(0, Math.min(d.hipH - SQUAT_HIP, 2.8 * l.stood ** 2, shoulderAt(d, { ...NEUTRAL, bend: REACH_LEAN_MAX }).up - l.up - 0.6 * d.armLen)); };
const lowTarget = (l: { hand: 'left' | 'right'; f: number; lat: number; up: number }): Target => ({ f: l.f, lat: l.hand === 'left' ? Math.min(l.lat, -0.01) : Math.max(l.lat, 0.01), up: l.up });
/** How far down it goes for `l`, m, worked out once for each. */
function depthFor(v: View, l: NonNullable<View['lows']>[number]): number {
  const known = v.lowDepths ??= new Map(), key = `${l.hand} ${l.f} ${l.lat} ${l.up} ${l.stood}`;
  let d = known.get(key); if (d === undefined) known.set(key, d = reachDown(v.dims!, lowTarget(l), REACH_LEAN, REACH_LEAN_MAX, 1, lowest(v, l)).drop);
  return d;
}
/** #9788: how far the hips are down for the low things this body takes or lays down, m. They have a clock of their own, by the world's
 *  moment and how far down it is: down when the world has the hand there (half of it on the last steps of a walk), for as long as the arm
 *  stays out, and up again; a body that leaves comes up as it goes. For several at once: as low as the lowest, never their sum. */
export function hipsDown(v: View): number {
  if (!v.lows?.length) { v.lowDepths = undefined; return 0; }
  let down = 0, most = 1e-6;
  for (const l of v.lows) {
    const d = depthFor(v, l), off = l.off ?? Infinity, gone = (has: number) => smooth(1 + Math.min(l.t, off, 0) / Math.min(has, Math.max(0.4, downTime(d))));
    const now = d * 0.5 * (gone(l.has) + gone(l.stood)) * (1 - smooth(Math.max(0, l.t - Math.min(0.3, off)) / Math.max(0.5, 1.2 * downTime(d))));
    most = Math.max(most, d); down += now - down * now / most;
  }
  return down;
}

/** #11213: how far before its feet a body leans after what swings away from its hand, m. */
const LEAN_AFTER = .82, LEAN_BACK = .27;
/** and how far a palm's middle is from its skin, how much nearer a body leans than the arm needs, m. */
export const PALM_THICK = .04, SKIN_SLOPE = .6, LEAN_SURE = .05;
/** `at` ([3]: how far the back leans away there) for the lean to it, which counts on a hand stretched out: this one is bent up on the back, so its
 *  wrist is under it, and the lean goes to where the hand would end stretched out from there. No further than LEAN_AFTER before the body; from what is far they come upright again. */
export function near(v: View, at: readonly number[], yaw: number): [number, number, number] {
  const o = v.rig.holder.position, c = Math.cos(yaw), s = Math.sin(yaw), sh = shoulderAt(v.dims!, NEUTRAL), long = v.arms[0].palmLocal.length(), f = (at[0] - o.x) * c + (at[2] - o.z) * s;
  const wf = f - long * Math.sin(at[3]), wy = at[1] - long * Math.cos(at[3]), df = wf - sh.f, dy = wy - o.y - sh.up, k = long / Math.max(Math.hypot(df, dy), .01);
  const to = Math.min(wf + df * k + LEAN_SURE, LEAN_AFTER) - LEAN_BACK * smooth((f - LEAN_AFTER) / .6); return [at[0] + (to - f) * c, wy + dy * k, at[2] + (to - f) * s];
}

/** #8856: how much farther than the reach's own small lean this body, where it stands in a reach, bends for it, rad: with its hips as far
 *  down as they go for it (#9788), as much of that as it stands (`stands`). */
export function reachLean(v: View, { at: place, hand, from, yaw }: Pick<ReachLeft, 'at' | 'hand' | 'from' | 'yaw'>, turns: number, stands: number): { bend: number; far: number } {
  const c = Math.cos(yaw), s = Math.sin(yaw), body = v.dims!, by = atHandle(v, hand, place, from, yaw), at = by ? by.wrist : place, d = by ? { ...body, armLen: body.armLen - by.hand } : body;
  const seen = (p: readonly [number, number, number, ...unknown[]]) => { const x = p[0] - from[0], z = p[2] - from[1]; return { f: x * c + z * s, lat: z * c - x * s, up: p[1] - v.rig.holder.position.y }; }, { f, lat, up } = seen(at), own = seen(place);
  // (of two low places of one hand, one soon after the other, the one it goes to)
  const off = (l: { f: number; lat: number }) => Math.hypot(l.f - own.f, l.lat - own.lat), low = v.lows?.filter((l) => l.hand === hand && Math.abs(l.up - own.up) < 0.02).sort((a, b) => off(a) - off(b))[0], drop = low ? depthFor(v, low) * stands : 0;
  const t: Target = by ? { f, lat, up, side: hand === 'left' ? -1 : 1 } : lowTarget({ hand, f, lat, up }); // (to a handle a hand goes across the body, too)
  // #11415: beyond that it goes farther in, as much as it stands
  const bend = reachBend(d, t, REACH_LEAN, REACH_LEAN_MAX, turns, drop), farther = stands <= 0 || !handled(place) ? null : reachFar(d, t, REACH_LEAN, REACH_LEAN_MAX, turns, drop);
  return { bend: bend + ((farther?.bend ?? bend) - bend) * stands - REACH_LEAN, far: (farther?.far ?? 0) * stands };
}

/** #8856: the body bent at the hips by `bend`: the hips go back to balance it and down only as far as the legs need to
 *  stay on the feet, which stay where they are, or (#9788) by `down`; the chest turns the reaching
 *  shoulder forward by `aside` (to the right); the arm that does not reach hangs. `sits`: the seat has the hips' height.
 *  #11415: `far` (posture.ts `reachFar`): the hips come forward again, and from 1 on it steps in with the foot of the side it reaches by. */
export function leanOver(v: View, bend: number, aside: number, down: number, leans: readonly { hand: 'left' | 'right'; bend: number; full: number; k: number }[], sits: boolean, far = 0) {
  const d = v.dims!, own = shoulderAt(d, { ...NEUTRAL, bend }).back, fwd = farIn(own, far), back = own - fwd;
  // each knee keeps the way it points (from the middle of hip and ankle): turned to a way of its own it snapped 8 cm aside
  // in the first and the last frame of every lean
  const knees = v.legs.map((l) => { const way = l.lower.getWorldPosition(V()).addScaledVector(l.upper.getWorldPosition(_hip), -0.5).addScaledVector(l.foot.getWorldPosition(_tmp), -0.5); return way.lengthSq() > 1e-8 ? way : null; });
  postureLegs(v, { ...NEUTRAL, bend, drop: sits ? 0 : Math.max(down, (d.hipH - d.ankleH - Math.sqrt(Math.max(0, (0.998 * d.legLen) ** 2 - back * back))) * smooth(bend / 0.2)) }, knees, fwd, leans.flatMap((l) => l.full > 1 ? [{ side: l.hand === 'left' ? 1 : -1, by: l.full - 1, k: l.k }] : []));
  bendTorso(v.spine!, bend);
  turn(v.spine!.torso, V().copy(UP).multiplyScalar(Math.cos(bend)).addScaledVector(_fwd, Math.sin(bend)), -aside);
  v.rig.holder.updateMatrixWorld(true);
  const most = Math.max(...SIDES.map((hand) => bendOf(leans, hand))), reaches = (hand: 'left' | 'right') => most > 0 ? bendOf(leans, hand) / most : 1;
  v.arms.forEach((_, i) => { const k = reaches(armSide(v, i)); if (k < 1) dangle(v, bend, v.arms.map((_, j) => i === j ? 0 : 1), 0, 1 - k); });
  v.rig.holder.updateMatrixWorld(true);
}

/** #11076: how far whoever sits leans forward at most for what they hold there, rad. */
const HOLD_LEAN = .7;
/** #11076: whoever sits and holds something round beyond their arms (a bicycle's bar) leans forward from the hips as far as it
 *  takes for both hands to be on it, by share `k`, the head kept up; within reach nobody leans. The legs stay. */
export function leanToHold(v: View, targets: readonly (THREE.Vector3 | null)[], k: number) {
  const sp = v.spine; if (!sp || k <= 0) return;
  const lens = v.arms.map(armLen), pivot = V().setFromMatrixPosition((sp.hips ?? sp.abdomen).matrixWorld); let bent = 0; // (armLen brings what is above a hand up to date, bendTorso what is below)
  for (let n = 0; n < 6; n++) {
    let by = 0;
    v.arms.forEach((arm, i) => { const t = targets[i]; if (!t || !v.rounds![armSide(v, i)]) return;
      const s = V().setFromMatrixPosition(arm.upper.matrixWorld), to = V().copy(t).sub(s), far = to.length() - lens[i] * HOLD_REACH; if (far <= 0) return;
      // how much nearer the shoulder comes for each radian: its way about the hips, along the line to the hand
      const nearer = V().copy(_fwd).multiplyScalar(s.y - pivot.y).addScaledVector(UP, -V().copy(s).sub(pivot).dot(_fwd)).dot(to.normalize());
      if (nearer > .05) by = Math.max(by, far / nearer); });
    by = Math.min(by, HOLD_LEAN - bent); if (by < .002) break;
    bendTorso(sp, by); bent += by;
  }
  if (!bent) return;
  if (k < 1) bendTorso(sp, bent * (k - 1));
  if (sp.head) turn(sp.head, V().crossVectors(UP, _fwd).normalize(), -bent * k * .8);
  v.rig.holder.updateMatrixWorld(true);
}
/** #11076: how much of its length an arm that holds something round is stretched at most. */
const HOLD_REACH = .93;

/** #8856: a head that a lean has pitched by `pitch` and turned to the right by `turned` looks at the thing reached for, as far as a neck turns, by share `k`. */
export function lookAtReach(v: View, at: Readonly<Place>, pitch: number, turned: number, k: number) {
  const head = v.spine?.head; if (!head) return;
  const to = V().set(at[0], at[1], at[2]).sub(head.getWorldPosition(V())), f = to.dot(_fwd), side = to.dot(_right), parentQ = head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert();
  const down = Math.max(-0.7, Math.min(0.5, Math.atan2(-to.y, Math.max(0.05, Math.hypot(f, side))) - pitch)), aside = Math.max(-0.6, Math.min(0.6, Math.atan2(side, Math.max(0.05, f)) - turned));
  head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(_right.clone().applyQuaternion(parentQ), -down * k));
  head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(UP.clone().applyQuaternion(parentQ), -aside * k));
  v.rig.holder.updateMatrixWorld(true);
}

/**
 * A hand lying flat on the deck (by `w`): the wrist turned palm down, fingers forward and a little out (the rig's own
 * palm and finger-curl axes), the palm centre back on the point (the arm IK again after the wrist turns), then lifted
 * by whatever of the hand as rendered still dips below the deck. `way`: the fingers along F and the palm to N instead.
 */
export function flatHand(v: View, arm: Arm, t: THREE.Vector3, floor: number, w: number, pole: THREE.Vector3, way?: { F: THREE.Vector3; N: THREE.Vector3 }) {
  if (!arm.curlAxis) return;
  const fl = V().copy(arm.palmLocal).normalize(), nl = V().crossVectors(arm.curlAxis, fl).normalize(), bl = V().crossVectors(fl, nl);
  const F = way?.F ?? V().copy(_fwd).addScaledVector(_right, -arm.side * 0.35).normalize(), N = way?.N ?? V().set(0, -1, 0);
  const laid = (F: THREE.Vector3, N: THREE.Vector3) => new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(F, N, V().crossVectors(F, N)).multiply(new THREE.Matrix4().makeBasis(fl, nl, bl).transpose())), flatQ = laid(F, N);
  // (from hanging down to upright it turns by the front, the palm down: half round, the shorter way changes sides from one picture to the next)
  const front = way && laid(V().copy(_fwd), V().set(0, -1, 0));
  const lay = () => { const q = arm.hand.getWorldQuaternion(new THREE.Quaternion()); setWorldQuat(arm.hand, front ? q.slerp(front, w).slerp(front.clone().slerp(flatQ, w), w) : q.slerp(flatQ, w)); };
  if (way) { // (the arm brings the wrist to where the palm, turned so, is on the point)
    lay(); const wrist = arm.hand.getWorldPosition(V()), to = V().copy(t).add(wrist).sub(palm(arm, V()));
    ik(arm.upper, arm.lower, wrist, to, pole, 1, BODY_MODEL.maxExtension); lay(); return;
  }
  for (let it = 0; it < 2; it++) {
    lay();
    armTo(arm, t, 1, BODY_MODEL.maxExtension, v.rig.holder, pole);
  }
  lay();
  const dip = Number.isFinite(floor) ? floor + 0.002 - lowestY(v.surf.hand.get(arm.side)) : 0;
  if (dip > 0) {
    armTo(arm, t.setY(t.y + dip), 1, BODY_MODEL.maxExtension, v.rig.holder, pole);
    lay();
  }
}

/** #9685: a hand on its way: where to (absent in an old recording), for how long (s), and how far out it is, 0 to 1. */
export type Reaching = { at?: Readonly<Place>; age: number; k: number };
export const SIDES = ['left', 'right'] as const;
export const bendOf = (leans: readonly { hand: 'left' | 'right'; bend: number }[], hand: 'left' | 'right') => leans.reduce((sum, l) => l.hand === hand ? sum + l.bend : sum, 0);
/** #9658: the thing a hand holds, turned as it is held: not yet where it was taken, over the hand's way back from there (0.3 s after it
 *  the hand leaves, as in activity-poses.ts `reach`), and no more by the time it is laid down (0.4 s into that reach). */
export function heldAs(v: View, id: string, { picture, hand }: { picture: HeldPicture; hand: 'left' | 'right' }, lean = 0) {
  const entry = v.heldEntries?.entries.find((e) => e.id === id);
  if (!entry) return entry;
  const by = v.grips?.[hand], share = heldShare(v, hand), as = asHeld(picture, entry, hand, share, (lean + ((by?.lean ?? lean) - lean) * (by?.w ?? 0)) * (1 - sipped(v, hand)));
  if (!by || !by.at && !heldBeside(picture, entry)) return as;
  // #11415: at the place it is taken from or goes to, its handle is in the fingers of the hand as that is there, and points as it does
  // there: from that way to the one it is held by it turns by the same share
  const turn = turnOf(as.rot).premultiply(new THREE.Quaternion().setFromAxisAngle(UP, roundTo(by.rest - headingOf(V().set(1, 0, 0).applyQuaternion(turnOf(entry.rot))), hand) * (1 - share) * by.w));
  return { ...as, rot: [turn.w, turn.x, turn.y, turn.z] as typeof as.rot, pos: as.pos.map((um, i) => um + ((by.at?.getComponent(i) ?? um / 1e6) * 1e6 - um) * by.w) as unknown as typeof as.pos };
}
/** A world turn (w first, whole numbers of any length) as one that turns, and which way about the vertical a direction points. */
const turnOf = ([w, x, y, z]: readonly [number, number, number, number]) => new THREE.Quaternion(x, y, z, w).normalize();
const headingOf = (d: THREE.Vector3) => Math.atan2(-d.z, d.x);
/** #11415: a turn the way round that a thing in `hand` takes: over the front and the hand's own side. The two ways part behind the other
 *  shoulder (a listed stand-in), not at a quarter turn, where things do stand. */
const WAY_ROUND = Math.PI / 2 + 0.5;
function roundTo(turn: number, hand: 'left' | 'right'): number {
  const side = hand === 'left' ? 1 : -1, whole = 2 * Math.PI, a = side * turn + WAY_ROUND;
  return side * (a - Math.floor(a / whole) * whole - WAY_ROUND);
}
/** #10373: how much of the way to the mouth `hand` is, 0 to 1. #11345: there the forearm points up at the face: by it a cup was drawn in the
 *  throat, so a thing beside the hand goes over to the way the body faces. */
const sipped = (v: View, hand: 'left' | 'right') => v.sip?.hand === hand ? v.sip.k : 0;
/** #11345: how much of it is turned to stand beside the hand now, 0 to 1. */
export function besideAs(v: View, id: string, { picture, hand }: { picture: HeldPicture; hand: 'left' | 'right' }): number {
  const entry = v.heldEntries?.entries.find((e) => e.id === id);
  return entry ? heldBeside(picture, entry) * heldShare(v, hand) : 0;
}
/** #11345: how far (radians about the vertical) a forearm points off the way its body, turned `body`, faces; none where it points up,
 *  down or behind, and no more than ARM_LEAN (a listed stand-in: a wrist turns no further). */
const ARM_LEAN = Math.PI / 3;
export function armLean(arm: Arm, body: THREE.Quaternion): number {
  const d = arm.hand.getWorldPosition(V()).sub(arm.lower.getWorldPosition(V())).applyQuaternion(body.clone().invert()), flat = Math.hypot(d.x, d.z);
  if (flat < 1e-6) return 0;
  return Math.max(-ARM_LEAN, Math.min(ARM_LEAN, Math.atan2(-d.z, d.x))) * smooth((flat / d.length() - .4) / .3) * smooth((d.x / flat + .8) / .3);
}
/** #11345: the hand rolled by `w` so that its palm looks to the thing that stands beside it, palm and elbow where they were. With its
 *  edge to a cup held by the handle, the hand went through the cup. */
export function rollBeside(v: View, arm: Arm, w: number) {
  if (w <= 0) return;
  const body = v.rig.holder.getWorldQuaternion(new THREE.Quaternion()), at = palm(arm, V()), elbow = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
  palmToward(arm, V().set(-1, 0, 0).applyAxisAngle(UP, arm.side * Math.PI / 2 + armLean(arm, body) * (1 - sipped(v, arm.side > 0 ? 'left' : 'right'))).applyQuaternion(body), w);
  armTo(arm, at, 1, 1, v.rig.holder, elbow);
  v.rig.holder.updateMatrixWorld(true);
}
/** #11345: the fingers and the thumb, by `w`, closed round a handle: further than round a thing in the palm (FIST, a listed stand-in),
 *  and whatever the pose under it does with them. */
const FIST = 1.9;
export function gripHandle(arm: Arm, w: number) {
  if (w <= 0) return;
  const own = arm.rest.slice(1), was = own.map(({ o }) => o.quaternion.clone());
  for (const { o, q } of own) o.quaternion.copy(q);
  arm.hand.updateMatrixWorld(true); curlHand(arm, FIST);
  own.forEach(({ o }, k) => o.quaternion.copy(was[k].slerp(o.quaternion, w)));
  arm.hand.updateMatrixWorld(true);
}
/** #11415: whether a hand goes to this place by a handle. */
export const handled = (place?: Readonly<Place>) => !!place && place[5]! > 0;
/** #11415: a thing with no handle, held off its middle (a bowl by its rim), points at its place (`rest`) as the world has it there, taken
 *  or put down, by the reach's share `k`: `heldAs` turns it from that way to the one it is held, or back. */
export function turnsTo(v: View, hand: 'left' | 'right', place: Readonly<Place>, k: number) {
  if (place.length < 7) return;
  const to = V().set(place[0] - place[3]!, 0, place[2] - place[4]!).applyQuaternion(v.rig.holder.getWorldQuaternion(new THREE.Quaternion()).invert());
  (v.grips ??= {})[hand] = { w: smooth(k / 0.12), rest: headingOf(to) };
}
/** #11415: how a hand is at a thing with a handle (`place` with its shape), for a body at `from` turned `yaw`: beside it on the handle's
 *  side, the palm to it and the handle in the closed fingers, as it is held afterwards (HELD_HANDLE), the fingers along its side, down
 *  or as the arm comes. With the handle in the open palm the wrist was over the thing or in it. `handle`: which way the handle points,
 *  if the thing is turned. World axes: `palm` where it is, `wrist` where that is, as the fingers open if that is farther off; `hand`: how much of the arm that takes, m. */
function atHandle(v: View, hand: 'left' | 'right', place: Readonly<Place>, from: readonly [number, number], yaw: number, handle?: THREE.Vector3) {
  if (!handled(place)) return null;
  const arm = v.arms.find((a) => (a.side > 0 ? 'left' : 'right') === hand); if (!arm?.curlAxis) return null;
  const at = V().set(place[0], place[1], place[2]), u = handle ?? V().set(at.x - place[3]!, 0, at.z - place[4]!).normalize(), half = v.dims!.shHalf * arm.side;
  const way = V().set(at.x - from[0] - Math.sin(yaw) * half, 0, at.z - from[1] + Math.cos(yaw) * half).normalize(); // (its shoulder is `half` to the left)
  const off = Math.max(0, way.dot(u)), along = way.addScaledVector(UP, -1).addScaledVector(u, -way.dot(u)).normalize(), long = palm(arm, V()).distanceTo(arm.hand.getWorldPosition(V()));
  const at0 = at.clone().addScaledVector(u, HELD_HANDLE[0] / 1000).addScaledVector(along, HELD_HANDLE[1] / 1000), w = at0.clone().addScaledVector(along, -long).addScaledVector(u, off * HAND_OPENS);
  return { u, along, palm: at0, wrist: [w.x, w.y, w.z] as Place, hand: long + (1 - off) * LEAN_SHORT };
}
/** #11415: the hand on its way to a handle or from it (`atHandle`), by the reach's share `k`, over what the reach has drawn. An empty hand
 *  comes down on it from over the thing, and goes up from it and over it, where the thing is in its way. */
export function reachHandle(v: View, arm: Arm, place: Readonly<Place>, k: number, age: number, has: { id: string; current: { picture: HeldPicture; hand: 'left' | 'right' } } | undefined) {
  const hand = arm.side > 0 ? 'left' : 'right', h = v.rig.holder, body = h.getWorldQuaternion(new THREE.Quaternion()), yaw = Math.atan2(_fwd.z, _fwd.x), from = [h.position.x, h.position.z] as const, rest = k > 0 && atHandle(v, hand, place, from, yaw);
  if (!rest) return;
  // (which way its handle points there, by the body: the thing in the hand, and so the hand, goes over from that way or into it)
  const all = smooth(k / 0.12), by = (v.grips ??= {})[hand] = { w: all, lean: armLean(arm, body), rest: headingOf(rest.u.clone().applyQuaternion(body.clone().invert())), at: V() };
  const held = has && heldAs(v, has.id, has.current, by.lean), to = held ? atHandle(v, hand, place, from, yaw, V().set(1, 0, 0).applyQuaternion(turnOf(held.rot)).applyQuaternion(body))! : rest;
  const t = palm(arm, V()), up = place[1] - t.y, round = held ? 1 : 1 - smooth(Math.abs(age - REACH_AT) / GRASP), w = smooth(k / 0.6);
  let level = 0, ahead = to.along;
  const bones = [arm.upper, arm.lower, arm.hand, ...arm.fingers], saved = bones.map((o) => o.quaternion.clone());
  // no lower than the place, as in reachOver, and by the place's own share to the side of it where the palm is
  if (up > 0) t.y += Math.min(up, REACH_LIFT) * smooth(k / (age > REACH_TURN ? REACH_DOWN : REACH_UP));
  // (what the arms still come from has them beside the place: none of that is left where the hand is on it. Sitting on the ground they are
  // so far beside it that all of that in the last fifth was a snatch, up to 0.19 m in a frame)
  const nears = v.groundSeat ? 0.2 : 0.8;
  t.lerp(V().set(place[0], place[1], place[2]), smooth((k - nears) / (1 - nears)));
  t.addScaledVector(V().set(to.palm.x - place[0], to.palm.y - place[1], to.palm.z - place[2]), k);
  if (!held) {
    const home = V().set(from[0], 0, from[1]).addScaledVector(_right, -arm.side * v.dims!.shHalf).sub(to.palm).setY(0), whole = home.length(), far = (1 - k) * Math.max(1, (whole - 0.2) / 0.5); home.normalize(); // (by how far it has gone, not by its share of a longer way)
    const mid = V().set(place[3]! - to.palm.x, 0, place[4]! - to.palm.z), on = mid.dot(home), beside = Math.sqrt(Math.max(0, mid.lengthSq() - on * on));
    const inWay = smooth((place[5]! + HAND_WIDE + HAND_OPENS - beside) / 0.04) * smooth(on / 0.02);
    // (from the handle's own side it stays on that side of it: straight at the thing's middle first, its fingers went through the thing)
    const short = V().copy(to.palm).sub(t).setY(0).dot(to.u);
    if (short > 0) t.addScaledVector(to.u, short * (1 - inWay) * smooth((to.u.dot(home) + 0.2) / 0.2) * smooth(k / 0.4));
    if (inWay > 0) {
      // straight up first, then along
      const go = 1 - inWay * (1 - smooth((far - 0.04) / 0.3)), over = Math.max(0, place[6]! - to.palm.y) + 0.06 + HAND_LONG * Math.max(0, -to.along.y);
      t.x = to.palm.x + (t.x - to.palm.x) * go; t.z = to.palm.z + (t.z - to.palm.z) * go;
      const past = smooth((V().copy(t).sub(to.palm).dot(home) - on - place[5]! - HAND_LONG) / Math.max(0.2, 0.6 * (whole - on - place[5]! - HAND_LONG))); // (level, its fingers go before it; from far off it rises on the way)
      t.y = Math.max(t.y, to.palm.y + over * inWay * smooth(far / 0.1) * (1 - past));
      level = inWay * smooth((far - 0.04) / 0.12); ahead = home.clone().negate(); // over it the hand goes level, the fingers ahead
    }
    t.addScaledVector(to.u, 4 * round * (1 - round) * HAND_OPENS);
  }
  const fl = V().copy(arm.palmLocal).normalize(), nl = V().crossVectors(arm.curlAxis!, fl).normalize(), own = new THREE.Matrix4().makeBasis(fl, nl, V().crossVectors(fl, nl)).transpose();
  const turn = (fingers: THREE.Vector3, face: THREE.Vector3) => new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(fingers, face, V().crossVectors(fingers, face)).multiply(own));
  const N = V().copy(to.u).negate(), q = turn(to.along, N); if (level > 0) q.slerp(turn(ahead, V().copy(UP).negate()), level);
  const pole = V().copy(_right).multiplyScalar(-arm.side * .6).addScaledVector(UP, -.5).addScaledVector(_fwd, -.2), was = (held && palmToward(arm, N, 1), h.updateMatrixWorld(true), arm.hand.getWorldQuaternion(new THREE.Quaternion()));
  // the fingers go straight from the one way to the other, and the palm turns about them as a forearm turns it, past the body's middle:
  // the shortest turn went now one way round, now the other, half a turn in one frame
  const across = V().copy(_right).multiplyScalar(arm.side), inward = (f: THREE.Vector3) => across.clone().addScaledVector(f, -across.dot(f)).normalize();
  const way = (o: THREE.Quaternion) => { const f = fl.clone().applyQuaternion(o), n = inward(f), a = -arm.side * Math.atan2(n.clone().cross(nl.clone().applyQuaternion(o)).dot(f), nl.clone().applyQuaternion(o).dot(n)); return { f, a: a > PALM_ROUND ? a - 2 * Math.PI : a }; };
  const came = way(was), goes = way(q), f = came.f.lerp(goes.f, w).normalize(), n = inward(f), a = came.a + (goes.a - came.a) * w;
  const now = turn(f, n.clone().multiplyScalar(Math.cos(a)).addScaledVector(V().crossVectors(f, n), -arm.side * Math.sin(a)));
  for (let i = 0; i < 4; i++) { setWorldQuat(arm.hand, now); armTo(arm, t, 1, .995, h, pole); }
  setWorldQuat(arm.hand, now);
  openFingers(arm, 1);
  bones.forEach((o, i) => o.quaternion.slerpQuaternions(saved[i], o.quaternion.clone(), all));
  h.updateMatrixWorld(true);
  // the thing with its handle in those fingers
  const along = palm(arm, V()).sub(arm.hand.getWorldPosition(V())).normalize();
  by.at.copy(to.u).multiplyScalar(-HELD_HANDLE[0] / 1000).addScaledVector(along, -HELD_HANDLE[1] / 1000).applyQuaternion(body.invert());
}
/** #11415: half a hand's width, how far open fingers reach beyond the palm, and how far it backs off for them to close round a handle or
 *  to open, m (listed stand-ins). */
const HAND_WIDE = 0.07, HAND_LONG = 0.1, HAND_OPENS = 0.045;
/** #11415: how far round, from facing the body's middle over the front, a palm turns at most to a handle, rad: farther round it goes the
 *  other way (a listed stand-in; between two of the ways a handle points when a body stands square before the thing). */
const PALM_ROUND = 2.75;
/** #11415: by how much a far lean, as it is drawn, falls short of the one that is worked out, m, where the open hand's way leaves no room for it. */
const LEAN_SHORT = 0.035;
/** How far (0 to 1) what `hand` took is in, by the same times. #11242: all of it through a give: there it neither comes from a surface nor
 *  goes onto one, and turned back a thing with a handle lay against the forearm. */
export function heldShare(v: View, hand: 'left' | 'right'): number {
  if (v.given?.[hand] !== undefined) return 1;
  const age = v.activity !== 'reach' ? undefined : v.reaches ? v.reaches[hand]?.age : hand === (v.gestureHand ?? 'right') ? v.since : undefined;
  return smooth(((v.takenAt?.[hand]?.age ?? 1) - .3) / .5) * (age !== undefined && age < .5 ? 1 - smooth(age / .4) : 1);
}
/** Of a thing held on both sides: from the other hand's side of it to `hand`'s, in the body's own axes. */
export function sideOf(pair: NonNullable<HeldPicture['pair']>, hand: 'left' | 'right', entry: { readonly rot: readonly [number, number, number, number] }): THREE.Vector3 {
  const k = hand === 'left' ? 0 : 1, [w, x, y, z] = entry.rot;
  return new THREE.Vector3(...pair[k]).sub(new THREE.Vector3(...pair[1 - k])).applyQuaternion(new THREE.Quaternion(x, y, z, w).normalize());
}
export const reachOut = (seconds: number, id: string, age: number) => activityFrame('reach', 'idle', seconds, id, { since: age })!.reach!;
/** #9685: the frame of a body whose hands reach each by a clock of its own (`ages`, s): the lean and the look are those of the one
 *  farther out. `share`: how much of the arm the reach has. */
export function reachFrame(seconds: number, id: string, ages: { [hand in 'left' | 'right']?: { age: number } }, share?: (hand: 'left' | 'right', age: number, k: number) => number): ActivityFrame {
  const f = SIDES.map((hand) => ages[hand] ? activityFrame('reach', 'idle', seconds, id, { since: ages[hand].age })! : null), far = (f[0]?.reach ?? -1) > (f[1]?.reach ?? -1) ? f[0]! : f[1]!;
  return { ...far, hands: [f[0]?.hands![1] ?? null, f[1]?.hands![1] ?? null], ...(share ? { handW: SIDES.map((hand, i) => f[i] ? share(hand, ages[hand]!.age, f[i]!.reach!) : 1) as [number, number] } : {}) };
}

/** #8653: seconds into a reach at which the hand is at the place and goes out no further (activity-poses.ts `reach`). */
export const REACH_TURN = 0.5;
/** #11242: seconds into a reach at which the world has the thing go into the hand or out of it, and how long the fingers take to close
 *  round it after that, or to open before (a listed stand-in: the world says the moment, not how a hand grasps). */
export const REACH_AT = 0.4, GRASP = 0.12;
/** #8653: the fingers opened by `w` toward the way the palm points, each joint about the axis its finger bends about. */
export function openFingers(arm: Arm, w: number) {
  if (!arm.curlAxis || arm.fingers.length < 16) return;
  const hq = arm.hand.getWorldQuaternion(new THREE.Quaternion()), axis = V().copy(arm.curlAxis).applyQuaternion(hq), ahead = V().copy(arm.palmLocal).applyQuaternion(hq).normalize();
  for (let f = 0; f < 4; f++) for (const j of [1, 2]) {
    const along = arm.fingers[f * 4 + j + 1].getWorldPosition(V()).sub(arm.fingers[f * 4 + j].getWorldPosition(V()));
    turn(arm.fingers[f * 4 + j], axis, -w * Math.atan2(axis.dot(V().crossVectors(ahead, along)), ahead.dot(along)));
  }
}

/** #8653: the share of a reach over which the hand comes up to the height of the place it reaches for (REACH_UP, and for a
 *  rise of more than REACH_RISE m as much more as it is higher, so that it goes up no faster), and over which it goes down
 *  again from it (listed stand-ins: the world says where the hand is at the moment, not its way there). It is
 *  lifted no more than REACH_LIFT m over its own way: where the grip is far above the thing's foot the way itself clears it. */
const REACH_UP = 0.2, REACH_RISE = 0.17, REACH_DOWN = 0.5, REACH_LIFT = 0.25;
/**
 * #8653: a hand on its way to or from the place the world names (`at`: where the palm is with the thing at rest there) stays
 * over the surface the thing lies on, whatever the pose before and the fades made of the way: the palm no lower than at that
 * place, and, where the thing is turned in the hand so that more of it hangs below the palm, higher by that. A hand that
 * points down at the place lies level there, palm down; its fingers open, since bent as they rest they reach into the surface.
 * Neither takes the palm away from the place: at full stretch a level hand adds no length to the arm, and it stays as it was.
 * Drawn last, over the attained pose, in by the reach's own share, so nothing jumps; at the place itself the palm is where
 * the world says.
 */
export function reachOver(v: View, arm: Arm, at: Readonly<Place>, reach: number, back: boolean, held?: { current: { picture: HeldPicture }; entry: Parameters<typeof heldGripBounds>[1] }, age = 0, given = false) {
  const t = palm(arm, V());
  const hangs = held && heldGripBounds(held.current.picture, held.entry)?.min.y, rests = held && heldGripBounds(held.current.picture, { ...held.entry, rot: [1, 0, 0, 0] })?.min.y;
  const goal = V().set(at[0], at[1] + (hangs !== undefined && rests !== undefined ? Math.max(0, rests - hangs) : 0), at[2]), up = goal.y - t.y;
  // (what is left to rise at this share of the way gives the whole of it)
  const rise = Math.max(0, up) / Math.max(0.2, 1 - reach), w = smooth(reach / (back ? REACH_DOWN : Math.min(1, REACH_UP * Math.max(1, rise / REACH_RISE))));
  const down = arm.hand.getWorldPosition(V()).sub(t).normalize().y, level = smooth(down / 0.3);
  if (w <= 0) return;
  const bones = [arm.upper, arm.lower, arm.hand, ...arm.fingers], saved = bones.map(o => o.quaternion.clone());
  const noFarther = (from: THREE.Vector3, change: () => void) => {
    const miss = () => palm(arm, V()).distanceTo(from), before = miss(), plain = bones.map(o => o.quaternion.clone());
    change();
    const less = smooth((miss() - before) / 0.02);
    if (less > 0) bones.forEach((o, k) => o.quaternion.slerp(plain[k], less));
  };
  if (up > 0) t.y += Math.min(up, REACH_LIFT);
  const pole = V().copy(_right).multiplyScalar(-arm.side * .6).addScaledVector(UP, -.5).addScaledVector(_fwd, -.2);
  noFarther(goal, () => armTo(arm, t, 1, .98, v.rig.holder, pole));
  if (level > 0) noFarther(t, () => flatHand(v, arm, t, -Infinity, level, pole));
  // Where the hand could not be laid level, straight fingers reach further down than bent ones, through the surface: they stay bent.
  const low = () => Math.min(...arm.fingers.map(o => o.getWorldPosition(V()).y)), rest = low(), bent = arm.fingers.map(o => o.quaternion.clone());
  openFingers(arm, 1);
  const lower = smooth((rest - low()) / 0.02);
  if (lower > 0) arm.fingers.forEach((o, k) => o.quaternion.slerp(bent[k], lower));
  // #11242: from hand to hand there is no surface: the fingers are round the thing, close as it is taken, and open as it is given.
  const round = held && given ? smooth(Math.abs(age - REACH_AT) / GRASP) : 0;
  if (round > 0) arm.fingers.forEach((o, k) => o.quaternion.slerp(bent[k], round));
  bones.forEach((o, k) => o.quaternion.slerpQuaternions(saved[k], o.quaternion.clone(), w));
  v.rig.holder.updateMatrixWorld(true);
}

/** Closed hand on every arm that holds something (contact from 0.3, fully closed by 0.8). */
export function closeHands(v: View, contacts: number[]) {
  v.arms.forEach((arm, i) => curlHand(arm, smooth(((contacts[i] ?? 0) - 0.3) / 0.5)));
}

/** Seated hand resting on its thigh (arm i). */
export function handOnThigh(v: View, i: number, w: number) {
  const leg = v.legs.find((l) => l.side === v.arms[i].side) ?? v.legs[i];
  if (!leg) return;
  leg.upper.getWorldPosition(_hip);
  leg.lower.getWorldPosition(_knee);
  const goal = _hip.clone().lerp(_knee, 0.6).addScaledVector(UP, 0.1);
  armTo(v.arms[i], goal, w * 0.9, 0.97, v.rig.holder);
}

/**
 * Arms onto their targets (world points; null = that arm free), reach-honest: contact weight by
 * shoulder distance (full within 1.02 arm lengths, none beyond 1.25); a small shoulder shrug toward
 * the target height (up to 5 cm when reaching overhead). `pole`: which way each elbow points.
 */
export type Poles = (arm: Arm, t: THREE.Vector3) => THREE.Vector3;
export function reachTo(v: View, targets: (THREE.Vector3 | null)[], overhead: boolean, maxExt: number = BODY_MODEL.maxExtension, pole?: Poles, farther = 1) {
  v.reachRatio = v.arms.map(() => null);
  const contacts = v.arms.map(() => 0);
  v.arms.forEach((arm, i) => {
    const t = targets[i];
    if (!t) return;
    const len = armLen(arm), shoulder = () => _s.setFromMatrixPosition(arm.upper.matrixWorld); // (up to date: armLen, applyWorld, place)
    shoulder();
    let k = contact(_s.distanceTo(t) / farther, len);
    v.reachRatio[i] = +(_s.distanceTo(t) / len).toFixed(2);
    if (k <= 0) return;
    if (arm.shoulder) {
      // shrug: up to BODY_MODEL.shrug when the hand goes ≥ 0.5 m above the shoulder (or heels are up), 2.5 cm down
      // (weighted by the contact the shrugged shoulder would have: the shrug is what brings the top of the reach in)
      const up = t.y - _s.y;
      const full = up >= 0 ? BODY_MODEL.shrug * (overhead ? 1 : clamp01(up / 0.5)) : -0.025 * clamp01(-up / 0.4);
      const dy = full * contact(_tmp.copy(_s).addScaledVector(UP, full).distanceTo(t) / farther, len);
      // turn the clavicle until the shoulder joint has risen by dy (a swing toward a raised point only
      // gets part of the way: the joint moves on a circle about the clavicle's root)
      const y0 = _s.y + dy;
      // (worked out from the two joints, and the arm brought along once)
      const root = V().setFromMatrixPosition(arm.shoulder.matrixWorld), a = V(), b = V(), by = new THREE.Quaternion(), all = new THREE.Quaternion();
      for (let it = 0; it < 6 && Math.abs(y0 - _s.y) > 0.001; it++) {
        a.subVectors(_s, root); b.copy(a).addScaledVector(UP, 1.5 * (y0 - _s.y)).normalize();
        all.premultiply(by.setFromUnitVectors(_tmp.copy(a).normalize(), b)); _s.copy(root).add(a.applyQuaternion(by));
      }
      const rise = y0 - _s.y, girdle = Math.abs(rise) > 0.001; applyWorld(arm.shoulder, all, !girdle);
      // the circle tops out after ~3 cm: the rest is the shoulder girdle elevating (the clavicle root moves up)
      if (girdle) place(arm.shoulder, root.addScaledVector(UP, rise));
      shoulder();
      k = contact(_s.distanceTo(t) / farther, len);
    }
    contacts[i] = k;
    armTo(arm, t, k, maxExt, v.rig.holder, pole?.(arm, t));
  });
  return contacts;
}

/**
 * On a bent body a free arm (no target, or its target out of reach) hangs with gravity — straight
 * down from the shoulder, a little forward — instead of keeping the clip's arm pose, which would
 * point backwards on a torso pitched 80°. Only arms with no contact at all, from ~30° of bend.
 */
const DANGLE_FROM = 0.5, DANGLE_FULL = 1.1;
export const _m = new THREE.Matrix4();
export function dangle(v: View, bend: number, contacts: number[], from = DANGLE_FROM, keep = 1) {
  const b = smooth((bend - from) / (DANGLE_FULL - from)) * keep; // from ~30° of bend, fully by ~63°
  if (b <= 0) return;
  v.arms.forEach((arm, i) => {
    if ((contacts[i] ?? 0) > 0) return; // touching (even partly): the reach IK owns the arm
    const w = b;
    const len = armLen(arm);
    arm.upper.getWorldPosition(_s);
    const goal = _s.clone().addScaledVector(UP, -0.9 * len).addScaledVector(_fwd, 0.08 * len);
    armTo(arm, goal, w, 0.95, v.rig.holder, _tmp.copy(_fwd).multiplyScalar(-0.3).addScaledVector(UP, -0.2).clone());
  });
}

/** Warming: hands held out, a little down, toward the fire when its edge is within WARM_REACH. */
export function warmHands(v: View, w: number, at: THREE.Vector3) {
  const [fx, fz, r] = v.fire!;
  const edge = Math.hypot(fx - at.x, fz - at.z) - r;
  const k = w * clamp01((WARM_REACH - edge) / 0.2);
  if (k <= 0) return;
  const dir = new THREE.Vector3(fx - at.x, 0, fz - at.z).normalize();
  const ext = 0.6 + 0.12 * v.vary; // per-person, seeded by id
  v.arms.forEach((arm) => {
    const len = armLen(arm);
    arm.upper.getWorldPosition(_s);
    const goal = _s.clone().addScaledVector(dir, len * ext).addScaledVector(UP, -len * 0.38);
    armTo(arm, goal, k * 0.85, 0.95, v.rig.holder);
  });
}
