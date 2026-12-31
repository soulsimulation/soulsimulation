// Legs, trunk and the ground: standing, lying, sitting, stairs, pedals and water. Each function turns bones of one person as posed so far.
import * as THREE from 'three';
import { humanGroundSampler } from './people-light.ts';
import { NEARBY, seatedFootWeight, seatedSupportY } from './seated-ground.ts';
import { BODY_MODEL, UP, armTo, legTo, palm, place, setWorldQuat, smooth, turn, type Arm, type Leg, type Spine } from './rig.ts';
import { BEND_SHARE, KNEEL_SIDE, shoulderAt, type Posture } from './posture.ts';
import { groundFootLift } from './ground-foot-fit.ts';
import { stairFootTarget, type Flight, type Gait } from './stair-gait.ts';
import { stairBearingRotation } from './stair-rig-contact.ts';
import { stairSoleFit } from './stair-sole.ts';
import { stairShoeTrajectory } from './stair-trajectory.ts';
import type { FramePose } from './frame-gait.ts';
import type { Expression } from './expression.ts';
import type { WaterMotion } from './water-motion.ts';
import { type Seated, V, type View, _ax, _c, _fwd, _goals, _hip, _knee, _qf, _qh, _qt, _right, _tmp } from './human-view.ts';
import { _vp, eachSkinnedWorld, groundUnder, lowestY, overSupport, restNeed } from './human-surface.ts';

export const PELVIS = 0.09; // m from the hip joints down to the sitting surface (thigh/buttock thickness)
const HEEL = 0.06; // m: trailing heel lifted at the end of a stair stance (toe-off)

/** How a head stands on its trunk in the bind pose, where it looks straight ahead. */
const AHEAD = new WeakMap<THREE.Object3D, THREE.Quaternion>();
/** The head by `k` of the way to straight ahead on its trunk. The head alone: the neck carries the shoulders. */
export function headStraight(head: THREE.Object3D, trunk: THREE.Object3D, k: number) {
  let ahead = AHEAD.get(head);
  if (!ahead) {
    let root = head, sk: THREE.Skeleton | undefined; while (root.parent) root = root.parent;
    root.traverse((o) => { const s = (o as THREE.SkinnedMesh).skeleton; if (!sk && s?.bones.includes(head as THREE.Bone) && s.bones.includes(trunk as THREE.Bone)) sk = s; });
    const inverse = (o: THREE.Object3D) => sk!.boneInverses[sk!.bones.indexOf(o as THREE.Bone)];
    AHEAD.set(head, ahead = sk ? new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().extractRotation(inverse(trunk).clone().multiply(inverse(head).clone().invert()))) : head.quaternion.clone());
  }
  head.quaternion.slerp(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(trunk.getWorldQuaternion(new THREE.Quaternion())).multiply(ahead), k);
}
/** The body's forward and right, turned by `yaw` rad to its left. */
export function turnedBy(yaw: number): [THREE.Vector3, THREE.Vector3] {
  const c = Math.cos(yaw), s = Math.sin(yaw); return yaw ? [V().copy(_fwd).multiplyScalar(c).addScaledVector(_right, -s), V().copy(_right).multiplyScalar(c).addScaledVector(_fwd, s)] : [_fwd, _right];
}
/** Bend the upper body forward by `bend` rad at the hips (60 %), abdomen (20 %) and torso (20 %). */
export function bendTorso(sp: Spine, bend: number) {
  _ax.crossVectors(UP, _fwd).normalize(); // rotating up about up×fwd tips it forward
  const [a, b, c] = BEND_SHARE;
  // #6499: three turns down one chain; the arms and the head are brought along once, after the last
  if (sp.hips) turn(sp.hips, _ax, bend * a, false);
  turn(sp.abdomen, _ax, bend * (sp.hips ? b - a : b), false);
  turn(sp.torso, _ax, bend * (c - b), false);
  (sp.hips ?? sp.abdomen).updateMatrixWorld(true);
}

/** Cosmetic surface swim: turn the rig around its own hips and keep those
 * hips just below the recorded datum. Holder/root/contact remain untouched;
 * this is no horizontal capsule, collision or support authority. */
export function surfaceSwimBody(v:View,motion:WaterMotion){
 if(!v.spine||v.legs.length<2||!v.dims)return;
 const sp=v.spine,h=v.rig.holder;
 _ax.crossVectors(UP,_fwd).normalize();
 turn(sp.body,_ax,motion.bodyPitch);
 h.updateMatrixWorld(true);
 const hipMid=v.legs.reduce((sum,l)=>sum.add(l.upper.getWorldPosition(V())),V()).multiplyScalar(1/v.legs.length);
 const goal=h.position.clone().addScaledVector(UP,motion.hipUp);
 place(sp.body,sp.body.getWorldPosition(V()).add(goal).sub(hipMid));
 if(sp.head)turn(sp.head,_ax,-motion.bodyPitch*.55);
 h.updateMatrixWorld(true);
}

/** Buoyant kicks solve baked foot targets. Surface strokes extend the legs behind
 * the rotated hips; treading retains the upright clip. Native root stays fixed. */
export function waterLegs(v:View,motion:WaterMotion){
 if(v.legs.length<2||!v.dims)return;
 const goals=v.legs.map((l,i)=>{
  const kick=motion.feet[l.side>0?0:1];
  if(motion.kind==='surface-swim'){
   const hip=l.upper.getWorldPosition(V());
   const length=hip.distanceTo(l.lower.getWorldPosition(V()))+l.lower.getWorldPosition(V()).distanceTo(l.lower.localToWorld(v.ankle[i].clone()));
   return {p:hip.addScaledVector(_fwd,-length*.965*Math.sin(motion.bodyPitch)+kick[0]).addScaledVector(_right,kick[1]).addScaledVector(UP,-length*.965*Math.cos(motion.bodyPitch)+kick[2]),q:footPitch(v,i,-Math.PI/2-motion.bodyPitch)};
  }
  return {p:l.foot.getWorldPosition(V()).addScaledVector(_fwd,kick[0]).addScaledVector(_right,kick[1]).addScaledVector(UP,kick[2]),q:l.foot.getWorldQuaternion(new THREE.Quaternion())};
 });
 v.legs.forEach((l,i)=>{
  legTo(l,v.ankle[i],goals[i].p,motion.kind==='surface-swim'?V().copy(UP).negate().addScaledVector(_right,-l.side*.05):V().copy(_fwd).addScaledVector(UP,.2).addScaledVector(_right,-l.side*.15),motion.kind==='surface-swim'?.995:.97,goals[i].q);
  if(motion.kind==='surface-swim'){
   // The original three rigs' forefoot is bone-local +Y. Idle feet can toe out:
   // calibrate the pointed foot to its actual solved shin, not the Idle heading.
   const q=l.foot.getWorldQuaternion(new THREE.Quaternion()),toe=V().set(0,1,0).applyQuaternion(q),shin=l.foot.getWorldPosition(V()).sub(l.lower.getWorldPosition(V())).normalize();
   setWorldQuat(l.foot,new THREE.Quaternion().setFromUnitVectors(toe,shin).multiply(q));
  }
 });
}

/** Planted groove: solve both legs back to the clip's original world ankle
 * pose after moving/twisting the pelvis. No foot lift, root displacement or new
 * support. Existing hand IK runs afterward against unchanged recorded targets. */
/** Standing cycles: feet apart (each side) under a hopping pelvis; the feet keep their rest orientation. */
export const _inv = new THREE.Matrix4();
/** Lying on the back: each leg nearly straight from its hip along the body, a hand's width apart, the knee toward
 * the sky, the heel resting on the ground at `floor` (the foot keeps its clip angle, so the toes point up). */
/** The ground a body lying along heading (c, s) from its hips at (x, z) rests on: the highest of the ground under
 * its head, back, hips and knees (so nothing sinks on a slope), never below the engine's own height. */
export const _tilt = new THREE.Quaternion(), _axis = new THREE.Vector3();
/** The ground a body lying along heading (c, s) from its hips at (x, z) rests on: a straight-line fit of the visual
 * ground under its head, back, hips and knees — height at the hips (never below the engine's own) and rise per metre
 * along the heading (0 on flat ground or without a ground sampler). */
export function lyingFloor(y: number, x: number, z: number, c: number, s: number) {
  const humanGround = humanGroundSampler();
  if (!humanGround) return { y, k: 0 };
  const pts: [number, number][] = [];
  for (const d of [-1.45, -0.9, -0.4, 0, 0.5]) { const g = humanGround(x + c * d, z + s * d); if (g !== null && Number.isFinite(g) && Math.abs(g - y) < 0.8) pts.push([d, g]); }
  if (pts.length < 2) return { y, k: 0 };
  const md = pts.reduce((a, p) => a + p[0], 0) / pts.length, mg = pts.reduce((a, p) => a + p[1], 0) / pts.length;
  let num = 0, den = 0; for (const [d, g] of pts) { num += (d - md) * (g - mg); den += (d - md) * (d - md); }
  const k = Math.max(-0.45, Math.min(0.45, den > 0 ? num / den : 0));
  return { y: Math.max(y, mg - k * md), k: Math.abs(k) < 0.01 ? 0 : k };
}
/** Lift (or lower) a body lying on its back so its torso / head rests just on the ground under each part of it. */
export function restOnGround(v: View, h: THREE.Object3D, floor: number, bench = 0) {
  h.updateMatrixWorld(true);
  let need = -Infinity;
  need = restNeed(v, 'back', bench, floor);
  if (!Number.isFinite(need) || Math.abs(need) < 0.003) return;
  h.position.y += need; h.updateMatrixWorld(true);
}

export function lyingLegs(v: View, floor: number, up = 0, planted = false) {
  // on a raised thing the feet stand on the ground beside it (sit-ups), or the legs lie on the thing (the sky watched from a hammock)
  const bench = planted ? up : 0, under = (x: number, z: number) => (up > 0 ? floor : groundUnder(x, z, floor));
  const hips = v.legs.map((l) => l.upper.getWorldPosition(V()));
  const mid = hips[0].clone().add(hips[1]).multiplyScalar(0.5);
  // along the body, from the head end to the hips (the clip's feet lie that way)
  const feet = v.legs.map((l) => l.foot.getWorldPosition(V()));
  const down = feet[0].clone().add(feet[1]).multiplyScalar(0.5).sub(mid).setY(0);
  if (down.lengthSq() < 1e-6) return;
  down.normalize();
  const across = V().crossVectors(UP, down).normalize();
  v.legs.forEach((l, i) => {
    const knee = l.lower.getWorldPosition(V()), len = hips[i].distanceTo(knee) + knee.distanceTo(feet[i]);
    const q = l.foot.getWorldQuaternion(new THREE.Quaternion());
    const side = Math.sign(V().subVectors(hips[i], mid).dot(across)) || (i ? -1 : 1);
    // on a bench: knees bent over its end, feet planted on the ground either side; on the ground: legs out long
    const goal = bench > 0 ? hips[i].clone().addScaledVector(down, len * 0.55).addScaledVector(across, side * 0.24).setY(floor - bench + 0.1)
      : hips[i].clone().addScaledVector(down, len * 0.96).addScaledVector(across, side * 0.06);
    if (!bench) goal.setY(under(goal.x, goal.z) + 0.1);
    legTo(l, v.ankle[i], goal, V().copy(UP).addScaledVector(across, side * 0.25), 0.999, q);
    l.foot.updateMatrixWorld(true);
    // rest the heel on the ground: lift (or lower) by the shoe's lowest point
    const low = lowestY(v.surf.foot.get(l.side));
    const sole = bench > 0 ? floor - bench : under(goal.x, goal.z);
    if (Number.isFinite(low) && Math.abs(low - (sole + 0.01)) > 0.005) legTo(l, v.ankle[i], goal.setY(goal.y + sole + 0.01 - low), V().copy(UP).addScaledVector(across, side * 0.25), 0.999, q);
  });
}

/** A free plank owns both legs; the idle clip's asymmetric stride is not a planted stance. Solve each leg from
 * its own hip to its measured rest lateral position, then fit its actual skinned shoe to support. No native root
 * is moved, and this layer never runs for held/native hand targets, seats, locomotion or airborne activities. */
export function frontLegs(v: View, h: THREE.Object3D, floor: number, weight: number) {
  if (!v.dims) return;
  const yaw = h.rotation.y, q = new THREE.Quaternion().setFromAxisAngle(UP, yaw);
  v.legs.forEach((leg, i) => {
    const goal = new THREE.Vector3(0, 0, v.footLat[i]).applyQuaternion(q).add(h.position);
    goal.y = groundUnder(goal.x, goal.z, floor) + v.dims!.ankleH;
    const original = leg.foot.getWorldPosition(V()), originalRotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    goal.lerp(original, 1 - weight);
    const rotation = originalRotation.slerp(q.clone().multiply(v.footRest[i]), weight);
    for (let j = 0; j < 3; j++) {
      legTo(leg, v.ankle[i], goal, V().copy(UP).addScaledVector(_right, -leg.side * .15), .999, rotation);
      h.updateMatrixWorld(true);
      const low = lowestY(v.surf.foot.get(leg.side));
      if (!Number.isFinite(low)) break;
      const delta = groundUnder(goal.x, goal.z, floor) + .003 - low;
      if (Math.abs(delta) < .001) break;
      goal.y += delta > 0 ? delta : delta * weight;
    }
  });
}

/** #11275: how thick an arm is round its elbow, m, at 1.75 m. */
const ELBOW = .05;
/** #11275: a hand in the ground comes up onto it; then an elbow in it turns up about the line from shoulder to palm, on its own side, until it lies on it. */
export function armOnGround(v: View, h: THREE.Object3D, arm: Arm, share = 1) {
  h.updateMatrixWorld(true);
  const at = palm(arm, V()), dip = share * (groundUnder(at.x, at.z, v.cur.p[1]) + .002 - lowestY(v.surf.hand.get(arm.side)));
  if (dip > 0) { const q = arm.hand.getWorldQuaternion(new THREE.Quaternion()), bends = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V())); armTo(arm, at.setY(at.y + dip), 1, BODY_MODEL.maxExtension, h, bends); setWorldQuat(arm.hand, q); h.updateMatrixWorld(true); }
  const from = arm.upper.getWorldPosition(V()), to = palm(arm, V()), n = to.clone().sub(from).normalize(), out = arm.lower.getWorldPosition(V()).sub(from), along = out.dot(n), round = out.addScaledVector(n, -along).length();
  const up = UP.clone().addScaledVector(n, -n.y).normalize(), side = V().crossVectors(n, up), foot = from.addScaledVector(n, along), steep = round * up.y, ground = groundUnder(foot.x + out.x, foot.z + out.z, v.cur.p[1]);
  const need = ground + ELBOW * (v.rig.template.bodyScale ?? 1) - foot.y; if (steep < .01 || out.y >= need) return;
  const c = Math.min(1, need / steep), q = arm.hand.getWorldQuaternion(new THREE.Quaternion());
  armTo(arm, to, 1, BODY_MODEL.maxExtension, h, up.multiplyScalar(c).addScaledVector(side, Math.sign(out.dot(side)) * Math.sqrt(1 - c * c)));
  setWorldQuat(arm.hand, q); h.updateMatrixWorld(true);
}

/** Pose interpolation can dip an otherwise clear free limb. Correct only actual penetration after blending;
 * unweighted limbs above support stay unweighted. Native hands, props, seats and locomotion never enter here. */
export function fitFreeGround(v: View, h: THREE.Object3D, floor: number) {
  for (let pass = 0; pass < 3; pass++) {
    h.updateMatrixWorld(true);
    const feet = v.legs.map(leg=>({p:leg.foot.getWorldPosition(V()),q:leg.foot.getWorldQuaternion(new THREE.Quaternion()),pole:leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()))}));
    const legLow=Math.min(...v.legs.map(leg=>lowestY(v.surf.leg?.get(leg.side))));
    if(v.spine&&Number.isFinite(legLow)&&legLow<floor+.002){
      place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(UP,floor+.002-legLow));
      h.updateMatrixWorld(true);
      v.legs.forEach((leg,i)=>legTo(leg,v.ankle[i],feet[i].p,feet[i].pole,.999,feet[i].q));
    }
    v.legs.forEach((leg, i) => {
      const at = leg.foot.getWorldPosition(V()), support = Math.max(floor, groundUnder(at.x, at.z, floor));
      const footLow = lowestY(v.surf.foot.get(leg.side)), legLow = lowestY(v.surf.leg?.get(leg.side));
      const low = Math.min(footLow, legLow);
      if (low >= support + .002 || !Number.isFinite(low)) return;
      const q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
      const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()));
      legTo(leg, v.ankle[i], at.setY(at.y + support + .002 - low), pole, .999, q);
    });
    h.updateMatrixWorld(true);
    v.arms.forEach(arm => {
      const at = palm(arm, V()), support = Math.max(floor, groundUnder(at.x, at.z, floor));
      const low = lowestY(v.surf.hand.get(arm.side));
      if (low >= support + .002 || !Number.isFinite(low)) return;
      const q = arm.hand.getWorldQuaternion(new THREE.Quaternion());
      const pole = arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V()));
      armTo(arm, at.setY(at.y + support + .002 - low), 1, BODY_MODEL.maxExtension, h, pole);
      setWorldQuat(arm.hand, q);
    });
  }
  h.updateMatrixWorld(true);
}

export function activityLegs(v: View, out: number) {
  v.legs.forEach((leg, i) => {
    // the clip's planted foot moved out sideways; it rises with the hop (the whole body leaves the ground)
    const foot = leg.foot.getWorldPosition(V()).addScaledVector(_right, -leg.side * out), q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    legTo(leg, v.ankle[i], foot, V().copy(_fwd).addScaledVector(UP, .2).addScaledVector(_right, -leg.side * .3), .999, q);
  });
}
export function expressionLegs(v:View,expression:Expression) {
  if(!v.spine||v.legs.length<2)return;
  const feet=v.legs.map(l=>({p:l.foot.getWorldPosition(V()),q:l.foot.getWorldQuaternion(new THREE.Quaternion())}));
  place(v.spine.body,v.spine.body.getWorldPosition(V()).addScaledVector(_right,expression.side).addScaledVector(UP,-expression.drop));
  turn(v.spine.body,UP,-expression.hipTwist);
  v.legs.forEach((leg,i)=>legTo(leg,v.ankle[i],feet[i].p,V().copy(_fwd).addScaledVector(UP,.2).addScaledVector(_right,-leg.side*.25),.999,feet[i].q));
}

/** The way a leg's knee points as it is drawn now (ahead, where it is straight). */
export const kneeWay = (l: Leg) => l.lower.getWorldPosition(V()).sub(l.upper.getWorldPosition(V()).add(l.foot.getWorldPosition(_tmp)).multiplyScalar(0.5)).addScaledVector(_fwd, 0.01).normalize();
/**
 * Posture legs: pelvis down by `drop` (and back to balance a standing hip bend, up by `rise`), feet stay
 * planted (leg IK, knees forward). Kneeling (`kneel` → 1): one knee on the floor straight under its hip
 * joint (the pelvis is at kneelDrop), that shin back along the floor with the toes tucked; the other
 * foot planted out to its side (KNEEL_SIDE) with that knee up — so a person kneeling on a beam keeps
 * both on the beam line. Which knee goes down is fixed per person (id hash).
 */
export function postureLegs(v: View, pz: Posture, knees?: readonly (THREE.Vector3 | null)[], fwd = 0, steps: readonly { side: number; by: number; k: number }[] = []) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2) return;
  const feet = v.legs.map((l, i) => l.foot.getWorldPosition(_goals[i]).clone());
  const floor = v.rig.holder.position.y;
  // heel raise: ankles up by `rise` (toes stay down)
  const back = shoulderAt(d, pz).back - fwd;
  for (const { side, by, k } of steps) v.legs.forEach((l, i) => { if (Math.sign(l.side) === side) feet[i].addScaledVector(_fwd, REACH_STEP * by * smooth(k)).addScaledVector(UP, REACH_STEP_LIFT * by * Math.sin(Math.PI * smooth(k))); });
  v.spine.body.getWorldPosition(_c);
  _c.addScaledVector(_fwd, -back);
  _c.y += pz.rise - pz.drop;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.2).clone();
  const kn = smooth(pz.kneel), down = v.vary < 0.5 ? -1 : 1; // side of the kneeling leg (+1 = left)
  const centre = v.rig.holder.position;
  v.legs.forEach((l, i) => {
    const goal = feet[i];
    goal.y += pz.rise;
    let kp = knees?.[i]?.clone() ?? pole.clone().addScaledVector(_right, -l.side * 0.25); // knees a little apart in a squat
    let q = pz.rise > 0 ? footPitch(v, i, -Math.asin(Math.min(0.9, pz.rise / 0.13))) : undefined;
    if (kn > 0) {
      l.upper.getWorldPosition(_hip);
      if (l.side === down) {
        // knee on the floor under the hip joint, a little forward; shin back along the floor, toes tucked
        const kf = 0.05, kneeY = _hip.y - Math.sqrt(Math.max(0, d.thigh * d.thigh - kf * kf));
        const ankleY = floor + 0.11, dy = kneeY - ankleY;
        const run = Math.sqrt(Math.max(0, d.shin * d.shin - dy * dy));
        const ankle = V().copy(_hip).addScaledVector(_fwd, kf - run);
        ankle.y = ankleY;
        goal.lerp(ankle, kn);
        kp = kp.lerp(V().copy(_fwd).addScaledVector(UP, -0.3), kn);
        q = l.foot.getWorldQuaternion(new THREE.Quaternion()).slerp(footPitch(v, i, -1.1), kn); // (from how a step has it, too)
      } else {
        // up-knee: foot planted out to its side, a little forward; the knee points forward and out
        const spot = V().copy(centre).addScaledVector(_right, -l.side * KNEEL_SIDE).addScaledVector(_fwd, 0.12);
        spot.y = floor + d.ankleH;
        goal.lerp(spot, kn);
        kp = kp.lerp(V().copy(_fwd).addScaledVector(UP, 0.4).addScaledVector(_right, -l.side * 0.6), kn);
        q = l.foot.getWorldQuaternion(new THREE.Quaternion()).slerp(footPitch(v, i, 0), kn);
      }
    }
    legTo(l, v.ankle[i], goal, kp, 0.999, q);
  });
}
/** #11415: how far a foot goes for a reach a body steps in for, at most, and how high on its way, m (listed stand-ins). */
const REACH_STEP = 0.5, REACH_STEP_LIFT = 0.07;

/** World foot rotation = rest (relative to the holder) pitched by `pitch` rad about the person's right axis (− = toes down). */
export function footPitch(v: View, i: number, pitch: number) {
  v.rig.holder.getWorldQuaternion(_qh);
  _qf.copy(_qh).multiply(v.footRest[i]);
  if (pitch) _qf.premultiply(_qt.setFromAxisAngle(_right, pitch));
  return _qf.clone();
}

/** Classify the drawn support, including library clips whose nominal body kind is 'stand'
 * but which actually kneel. No activity-name list can describe the pose being drawn. */
export function uprightLegs(v: View, holder: THREE.Object3D) {
  if (!v.dims || v.legs.length < 2) return 0;
  holder.updateMatrixWorld(true);
  let weight = 1;
  for (const leg of v.legs) {
    const hip = (leg.upper.getWorldPosition(V()).y - holder.position.y) / v.dims.hipH;
    const knee = (leg.lower.getWorldPosition(V()).y - holder.position.y) / v.dims.shin;
    // Fade before the authored kneeling layout takes over. Both ends have zero
    // slope, so crossing the support boundary cannot switch the rig in a frame.
    weight = Math.min(weight, smooth(Math.max(0, Math.min(1,(hip-.6)/.2))), smooth(Math.max(0, Math.min(1,(knee-.25)/.5))));
  }
  return weight;
}

export function fitGroundFeet(v: View, holder: THREE.Object3D, fullSkinWeight?: number) {
  if (!v.dims || v.legs.length < 2) return;
  holder.updateMatrixWorld(true);
  for (const [i, leg] of v.legs.entries()) {
    const ankle = leg.foot.getWorldPosition(V());
    if (fullSkinWeight === undefined) {
      const lift = groundFootLift(holder.position.y, lowestY(v.surf.foot.get(leg.side)), humanGroundSampler()?.(ankle.x, ankle.z));
      if (lift < .001) continue;
      const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()));
      legTo(leg, v.ankle[i], ankle.setY(ankle.y + lift), pole, .999, leg.foot.getWorldQuaternion(new THREE.Quaternion()));
      continue;
    }
    const originY = ankle.y, original = [leg.upper,leg.lower,leg.foot].map(b=>({p:b.position.clone(),q:b.quaternion.clone()}));
    const authoredOffset = ankle.clone().sub(leg.lower.localToWorld(v.ankle[i].clone()));
    const pole = leg.lower.getWorldPosition(V()).sub(leg.upper.getWorldPosition(V()).add(ankle).multiplyScalar(.5));
    if (pole.lengthSq() < 1e-8) pole.copy(_fwd).addScaledVector(UP,.1);
    const rotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    let corrected = false;
    // Skin blends between shin and foot bones, so one ankle correction does not
    // necessarily lift the complete surface by the same amount. Recheck the real
    // skin with the same fixed-length IK, keeping the original 8 cm total bound.
    for (let pass = 0; pass < 4; pass++) {
      const low = Math.min(lowestY(v.surf.foot.get(leg.side)), lowestY(v.surf.leg?.get(leg.side)));
      const lift = Math.min(.08 - (ankle.y - originY), groundFootLift(holder.position.y, low, humanGroundSampler()?.(ankle.x, ankle.z)));
      if (lift < .0001) break;
      legTo(leg, v.ankle[i], ankle.setY(ankle.y + lift), pole, .999, rotation);
      corrected = true;
      holder.updateMatrixWorld(true);
      leg.foot.getWorldPosition(ankle);
    }
    if (corrected && fullSkinWeight < 1) {
      [leg.upper,leg.lower,leg.foot].forEach((bone,index)=>{
        bone.position.lerp(original[index].p,1-fullSkinWeight);
        bone.quaternion.slerp(original[index].q,1-fullSkinWeight);
      });
      holder.updateMatrixWorld(true);
      // Foot is a Root sibling. Fade its authored offset with support, not across a different endpoint path.
      place(leg.foot,leg.lower.localToWorld(v.ankle[i].clone()).addScaledVector(authoredOffset,1-fullSkinWeight));
    }
  }
}

/** The joints that sitting sets: the pelvis and both legs. */
const jointsOf = (v: View) => [v.spine!.body, ...v.legs.flatMap((l) => [l.upper, l.lower, l.foot])];
/** So many pictures a seated body is taken to sit as before; then it is looked at again, for ground that changed between the places asked. */
const SEATED_ANEW = 60, /** and what counts as the same, m: a clip that stands still differs in its last digits */ STILL = 1e-7;
const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((x, i) => Math.abs(x - b[i]) <= STILL);
/** The ground round each foot, over the body's root: at the ankle and a foot's length round it; far below where there is none. */
function groundRound(h: THREE.Object3D, feet: readonly THREE.Vector3[]): number[] {
  const ground = humanGroundSampler(); if (!ground) return [];
  return feet.flatMap((f) => { const at = _tmp.copy(f).applyQuaternion(h.quaternion).add(h.position); return UNDER.map(([x, z]) => (ground(at.x + x, at.z + z) ?? -Infinity) - h.position.y); });
}
/** Whether ground like this bears the feet of `h` as it did. A body that is elsewhere now has other ground between the places asked too: so there
 *  it is level, or none of it comes near. */
function bornAlike(under: readonly number[], was: Seated, at: readonly number[]): boolean {
  const bears = (list: readonly number[]) => list.map((x) => seatedSupportY(0, x));
  if (!same(bears(under), bears(was.under))) return false;
  return same(at, was.at) || under.every((x) => Math.abs(x - under[0]) <= STILL) || under.every((x) => x < -.05 || x > NEARBY + .05);
}
const whereOf = ({ position: p, quaternion: q }: THREE.Object3D) => [p.x, p.y, p.z, q.x, q.y, q.z, q.w];
const UNDER = [[0, 0], [.15, 0], [-.15, 0], [0, .15], [0, -.15]];
/** Whoever sits still has the pelvis and the legs set once: while the clip's joints, the seat, the body's tilt and the ground under its feet are what
 *  they were then (not in the picture before, so nothing creeps), all as the body itself sees them, they are put where they were; the caller works
 *  out where that is in the world. So one in a boat or a bus sits still too. Says whether it was so; else the caller works it out and `seatedSo`. */
export function seatedAlready(v: View, offset: THREE.Vector3, weight: number): boolean {
  if (v.on || v.frame) { v.seated = undefined; return false; } // (`fitSeatedFoot` leaves these alone)
  const joints = jointsOf(v), h = v.rig.holder, from: number[] = [weight, h.scale.x], back = h.quaternion.clone().invert(), at = whereOf(h);
  const add = ({ position: p, quaternion: q }: THREE.Object3D) => { from.push(p.x, p.y, p.z, q.x, q.y, q.z, q.w); };
  for (const way of [offset, UP, _fwd]) { _tmp.copy(way).applyQuaternion(back); from.push(_tmp.x, _tmp.y, _tmp.z); }
  for (let o = v.spine!.body.parent; o && o !== h; o = o.parent) add(o);
  for (const o of joints) add(o);
  const was = v.seated;
  if (was && was.skin === v.surf && ++was.n < SEATED_ANEW && same(from, was.from) && bornAlike(groundRound(h, was.feet), was, at)) {
    joints.forEach((o, i) => { o.position.fromArray(was.is, i * 7); o.quaternion.fromArray(was.is, i * 7 + 3); });
    return true;
  }
  v.seated = { from, skin: v.surf, is: [], feet: [], under: [], at, n: Math.floor(v.vary * SEATED_ANEW / 2) }; return false;
}
/** Keeps how a body sits now for the pictures after this one. */
export function seatedSo(v: View) {
  const { seated } = v, h = v.rig.holder; if (!seated) return;
  const back = h.quaternion.clone().invert();
  seated.is = jointsOf(v).flatMap(({ position: p, quaternion: q }) => [p.x, p.y, p.z, q.x, q.y, q.z, q.w]);
  seated.feet = v.legs.map((l) => l.foot.getWorldPosition(V()).sub(h.position).applyQuaternion(back)); seated.under = groundRound(h, seated.feet);
}
/** Seat-owned leg correction, after its pelvis fit. No root/pelvis/bearing or hand-contact target changes. */
export function fitSeatedFoot(v: View, i: number, phase: number, liftOnly = false) {
  if (phase <= 0 || v.on || v.frame) return;
  const leg = v.legs[i], holder = v.rig.holder, refs = v.surf.foot.get(leg.side);
  if (!refs?.length) return;
  holder.updateMatrixWorld(true);
  const ankle = leg.foot.getWorldPosition(V()), hip = leg.upper.getWorldPosition(V()), knee = leg.lower.getWorldPosition(V());
  const end = leg.lower.localToWorld(v.ankle[i].clone()), length = hip.distanceTo(knee) + knee.distanceTo(end);
  const ground = humanGroundSampler(), legRefs = v.surf.leg?.get(leg.side);
  const clearance = () => {
    // Trouser cuffs blend across the ankle; they must also clear the support.
    return Math.min(overSupport(refs, holder.position.y, ground) - (liftOnly ? 0 : .003), overSupport(legRefs, holder.position.y, ground));
  };
  const before = clearance();
  if (!Number.isFinite(before) || liftOnly && before >= 0) return;
  const supportGoal = ankle.clone(); supportGoal.y -= before;
  const weight = seatedFootWeight(hip.toArray(), supportGoal.toArray(), length, phase);
  if (weight <= 0) return;
  const targetClearance = before * (1 - weight), rotation = leg.foot.getWorldQuaternion(new THREE.Quaternion());
  for (let pass = 0; pass < 3; pass++) {
    const delta = targetClearance - clearance();
    if (Math.abs(delta) < .0001) break;
    leg.foot.getWorldPosition(ankle); ankle.y += delta;
    legTo(leg, v.ankle[i], ankle, V().copy(_fwd).addScaledVector(UP, .35), .995, rotation);
    holder.updateMatrixWorld(true);
  }
}

/**
 * Stairs: plant each foot on its tread (stair-gait.ts), lower the pelvis just enough that no leg has
 * to over-extend (it rises riser by riser with the body point), knees forward, feet flat except the
 * trailing heel lifting before toe-off. Blended with the clip's legs by the gait weight at the ends.
 */
export function stairLegs(v: View, g: Gait, f: Flight, holder: THREE.Object3D) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2) return;
  const w = g.weight;
  const goals: THREE.Vector3[] = [];
  const pitches: number[] = [];
  const clipRotations=v.legs.map(l=>l.foot.getWorldQuaternion(new THREE.Quaternion()));
  const bearings=f.supports?v.legs.map((l,i)=>{
    const rest=footPitch(v,i,0),normal=f.supports&&v.stairContact?.normals.get(l.side);
    return normal?stairBearingRotation(rest,normal):rest;
  }):undefined;
  v.legs.forEach((l, i) => {
    const { foot, point, facing } = stairFootTarget(f, g, l.side > 0 ? 'left' : 'right', v.footLat[i], -holder.rotation.y);
    const clip = l.foot.getWorldPosition(V());
    // toe-off: the trailing heel comes up over the last half-step of the stance, in the travel direction
    let heel = 0;
    if (foot.planted&&!f.supports) {
      const behind = (g.u - foot.k) * facing; // how far the body has passed this foot (spots)
      heel = HEEL * smooth((behind - (facing > 0 ? 0 : 0.2)) / 0.5);
    }
    pitches.push(heel > 0 ? -Math.asin(Math.min(0.9, heel / 0.13)) : 0);
    const measured=f.supports?v.stairContact?.shoePoints.get(l.side):undefined;
    const trajectory=measured&&stairShoeTrajectory(f,g,foot,point,measured.map(p=>p.clone().applyQuaternion(bearings![i])));
    goals.push(clip.lerp(trajectory?new THREE.Vector3(trajectory.point[0],trajectory.y,trajectory.point[1]):new THREE.Vector3(point[0],foot.y+d.ankleH+heel,point[1]),w));
  });
  // pelvis: as the clip has it, lowered until both legs reach their feet at 0.97 of their length
  const hipY = (v.legs[0].upper.getWorldPosition(_hip).y + v.legs[1].upper.getWorldPosition(_knee).y) / 2;
  let target = hipY;
  v.legs.forEach((l, i) => {
    l.upper.getWorldPosition(_hip);
    const dh = Math.hypot(goals[i].x - _hip.x, goals[i].z - _hip.z);
    const reach = 0.97 * d.legLen;
    target = Math.min(target, goals[i].y + Math.sqrt(Math.max(0, reach * reach - dh * dh)));
  });
  v.spine.body.getWorldPosition(_c);
  _c.y += (target - hipY) * w;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.1).clone();
  const rotation=(i:number)=>{
    return f.supports&&v.stairContact?.normals.has(v.legs[i].side)?clipRotations[i].clone().slerp(bearings![i],w):footPitch(v,i,pitches[i]);
  };
  const rotations=v.legs.map((_,i)=>f.supports?rotation(i):w>.5?rotation(i):undefined);
  v.legs.forEach((l, i) => legTo(l, v.ankle[i], goals[i], pole, 0.999, rotations[i]));
  // Composed shoes include every vertex, including shin-weighted boot uppers.
  // A long boot may overhang the
  // lower side of a tread; shift it clear of the higher riser before fitting its
  // sole to the real top triangles. The native holder/root never moves.
  if(f.supports)v.stairResiduals=v.legs.map(()=>[]);
  if(f.supports&&w>0)for(let pass=0;pass<2;pass++){
    holder.updateMatrixWorld(true);
    v.legs.forEach((l,i)=>{
      const points:THREE.Vector3[]=[];
      const refs=v.stairShoes?(v.stairShoes.complete?v.stairShoes.refs.get(l.side):undefined):v.surf.foot.get(l.side);
      for(const r of refs??[])for(const idx of r.idx)points.push(r.mesh.getVertexPosition(idx,V()).applyMatrix4(r.mesh.matrixWorld));
      const fit=stairSoleFit(f,g.feet[l.side>0?0:1],points);
      v.stairResiduals![i].push(fit);
      if(Math.abs(fit.along)<.0001&&fit.lift<.0001)return;
      goals[i].x+=f.dir[0]*fit.along;goals[i].z+=f.dir[1]*fit.along;goals[i].y+=fit.lift;
      legTo(l,v.ankle[i],goals[i],pole,.999,rotations[i]??l.foot.getWorldQuaternion(new THREE.Quaternion()));
    });
  }
  if(f.supports)v.stairGoals=goals.map(p=>[p.x,p.y,p.z]);
}

/**
 * Rack structure (frame-gait.ts): each foot to its sole point (a rung of the ladder cycle, or the bracing
 * node of a stance), the pelvis over the body point, lowered by the posture's drop (a crouch on the rod)
 * and further until both legs reach their feet at 0.97 of their length; knees forward and up.
 * `w` blends it with the clip's legs (the first 0.2 m of a climb).
 */
export function frameLegs(v: View, fp: FramePose, pz: Posture, w: number) {
  const d = v.dims;
  if (!d || !v.spine || v.legs.length < 2 || !fp.feet) return;
  const goals = v.legs.map((l) => {
    const f = fp.feet![l.side > 0 ? 0 : 1];
    return l.foot.getWorldPosition(V()).lerp(new THREE.Vector3(f.p[0], f.p[1] + d.ankleH, f.p[2]), w);
  });
  const hipY = (v.legs[0].upper.getWorldPosition(_hip).y + v.legs[1].upper.getWorldPosition(_knee).y) / 2;
  let target = hipY - pz.drop - (fp.crouch ?? 0);
  v.legs.forEach((l, i) => {
    l.upper.getWorldPosition(_hip);
    const dh = Math.hypot(goals[i].x - _hip.x, goals[i].z - _hip.z);
    const reach = 0.97 * d.legLen;
    target = Math.min(target, goals[i].y + Math.sqrt(Math.max(0, reach * reach - dh * dh)));
  });
  v.spine.body.getWorldPosition(_c);
  _c.y += (target - hipY) * w;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.35).clone();
  v.legs.forEach((l, i) => legTo(l, v.ankle[i], goals[i], pole.clone().addScaledVector(_right, -l.side * 0.15), 0.999));
}

/**
 * Seated: lower the body so the hip joints sit PELVIS above the seat, then leg IK — thighs forward,
 * feet on the ground under the knees (the Foot bones are moved to the shin ends). Weight blends the
 * whole thing in/out (a crouch-down on the way). `cross`: one leg crossed over the other knee.
 */
export function sitPose(v: View, w: number, ground: number) {
  if (!v.spine || v.legs.length < 2) return;
  const legs = v.legs;
  // leg geometry from the clip pose, before anything moves
  const ends = legs.map((l, i) => l.foot.getWorldPosition(_goals[i]).clone());
  const lens = legs.map((l) => {
    l.upper.getWorldPosition(_hip);
    l.lower.getWorldPosition(_knee);
    return _hip.distanceTo(_knee);
  });
  const hipY = legs.reduce((s, l) => s + l.upper.getWorldPosition(_hip).y, 0) / legs.length;
  const drop = Math.max(0, hipY - (ground + v.seat + PELVIS * (v.rig.template.bodyScale ?? 1))) * w; // a composed look's thighs scale with its height
  v.spine.body.getWorldPosition(_c);
  _c.y -= drop;
  place(v.spine.body, _c.clone());
  const pole = _tmp.copy(_fwd).addScaledVector(UP, 0.3).clone(); // knees forward
  // crossing leg (right when `cross`): its ankle rests beside the other shin, knee over the other knee
  const crossW = v.cross ? smooth((w - 0.6) / 0.4) : 0;
  const order = [...legs.keys()].sort((i, j) => legs[j].side - legs[i].side); // left (the support leg) first
  for (const i of order) {
    const l = legs[i];
    const foot0 = ends[i];
    l.upper.getWorldPosition(_hip);
    // sitting target: under the knee of a horizontal thigh, at the clip's ankle height
    const sitGoal = V().copy(_hip).addScaledVector(_fwd, lens[i] * 0.95);
    sitGoal.y = foot0.y;
    const goal = foot0.clone().lerp(sitGoal, w);
    let kp = pole;
    if (crossW > 0 && l.side < 0) {
      // over the support knee: ankle beside the support shin, a little up and across
      const sup = legs.find((m) => m.side > 0)!;
      const sk = sup.lower.getWorldPosition(V());
      const cross = sk.clone().addScaledVector(UP, -0.18).addScaledVector(_fwd, 0.12).addScaledVector(_right, -0.06);
      goal.lerp(cross, crossW);
      kp = pole.clone().addScaledVector(UP, 1.2 * crossW).addScaledVector(_right, -0.6 * crossW);
    }
    legTo(l, v.ankle[i], goal, kp, 0.995);
    if (crossW <= 0 || l.side > 0) fitSeatedFoot(v, i, w);
  }
}

/** How far a pedalling leg stretches: a pedal farther off is reached for, with the knee still bent. */
const PEDAL_REACH = .97;
export type Tread = { ball: number; sole: number; level: THREE.Quaternion };
/** #10414: a foot as it treads, from its own surface: level as the body stands, but pointing ahead (a body may stand with a
 *  foot before the other, or turned out); from its ankle, how far ahead its ball is and how far below its sole, m. Measured once. */
export function treadOf(v: View, i: number): Tread {
  const known = v.treads?.[i]; if (known) return known;
  const { foot, side } = v.legs[i], ankle = foot.getWorldPosition(V()), rest = foot.getWorldQuaternion(new THREE.Quaternion()).invert().premultiply(v.footRest[i]);
  const at: THREE.Vector3[] = []; eachSkinnedWorld(v.surf.foot.get(side), _vp, (p) => { at.push(p.clone().sub(ankle).applyQuaternion(rest)); });
  const long = Math.max(0, ...at.map((p) => Math.hypot(p.x, p.z))), toes = V(); for (const p of at) if (Math.hypot(p.x, p.z) > long * .8) toes.add(p);
  const ahead = new THREE.Quaternion().setFromAxisAngle(UP, Math.atan2(toes.z, toes.x));
  return (v.treads ??= [])[i] = { ball: long * .6, sole: Math.max(0, ...at.map((p) => -p.y)), level: ahead.multiply(v.footRest[i]) };
}
/** #10414: the balls of the feet on the pedals, soles level, knees ahead and up. */
export function pedalLegs(v: View, pedals: NonNullable<View['pedals']>) {
  const { weight } = pedals;
  v.rig.holder.updateMatrixWorld(true);
  v.legs.forEach((leg, i) => {
    const { ball, sole, level } = treadOf(v, i), goal = V().fromArray(leg.side > 0 ? pedals.left : pedals.right).addScaledVector(UP, sole).addScaledVector(_fwd, -ball);
    const from = leg.foot.getWorldPosition(V()), flat = leg.foot.getWorldQuaternion(new THREE.Quaternion()).slerp(v.rig.holder.getWorldQuaternion(new THREE.Quaternion()).multiply(level), weight);
    legTo(leg, v.ankle[i], from.lerp(goal, weight), V().copy(_fwd).addScaledVector(UP, .35), .995 + (PEDAL_REACH - .995) * weight, flat);
  });
  v.rig.holder.updateMatrixWorld(true);
}
