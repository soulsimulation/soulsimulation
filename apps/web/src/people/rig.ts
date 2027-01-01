// Bone chains and IK helpers for the Quaternius rigs (people.ts), shared by the pose layers of
// humans.ts / posture.ts. Rig facts (animated-{casual,punk,woman}.glb): Root → Body (pelvis) →
// {Hips → Abdomen → Torso → Chest → Shoulder/UpperArm/LowerArm/Wrist, UpperLeg → LowerLeg};
// the Foot bones are children of Root (baked IK targets), not of LowerLeg, so moving the pelvis
// leaves the feet where they are and a leg IK must place the Foot bone at the shin end itself.
// All rotations are applied in world space on top of the clip pose; bone lengths never change.
import * as THREE from 'three';
import type { Rig } from './people.ts';

/**
 * The one body model (docs/architecture/people.md#the-body): the renderer's copy.
 * The engine mirrors these numbers in people/body/model.ts; e2e/poses.spec.ts measures the loaded rig
 * through the lab `bones()` / `probe()` hooks and pins it to them within 2 cm. Metres above the soles.
 */
export const BODY_MODEL = {
  /** Standing height, soles → crown (people.ts scales every template to it). */
  height: 1.75,
  /**
   * Shoulder joints (UpperArm origins), standing: people.ts scales every template uniformly to put them
   * here. The Quaternius rigs are stylised (large heads): scaled to 1.75 m overall their shoulders were
   * at 1.32 (casual), 1.25 (punk: its hair spikes count as height) and 1.34 m (woman), eyes ≈ 1.6 m. A
   * real 1.75 m adult's are ≈ 1.42 m, but raising these rigs' shoulders to 1.42 would make them 1.87 m
   * tall with eyes at ≈ 1.72 m, so the model keeps 1.34 m (crowns then at ≈ 1.75–1.77 m, punk's hair
   * tips 1.88 m) and meets the reach numbers below, which are what the engine's rules check.
   */
  shoulderHeight: 1.34,
  /** Shoulder joint → elbow → palm centre, arm straight (people.ts lengthens UpperArm / LowerArm to it). */
  armLength: 0.62,
  /** The elbow never locks: a palm reaches at most this fraction of armLength from its shoulder. */
  maxExtension: 0.97,
  /** Shoulder rise (clavicle turn, then the girdle) when the hand goes ≥ 0.5 m above the shoulder (m). */
  shrug: 0.05,
  /** Highest palm centre, standing flat, arm straight up: shoulderHeight + shrug + maxExtension × armLength. */
  overheadReach: 2.0,
  /** Heels up (toes down) to reach higher still: overheadReach + heelRise. */
  heelRise: 0.06,
  /**
   * Deepest palm centre below the feet that EVERY rig reaches, kneeling on one knee at a deck / beam
   * edge and bending over it (to bendMax.kneel), with the hands reachDownOut ahead of the feet. Measured:
   * casual / punk 0.525, woman 0.35 (longer legs, shorter torso). NOT the 1.0 m the engine's hand-up
   * currently allows (construction/handup.ts REACH_DOWN, POSTURE.reach_down lo −0.15 m): a kneeling
   * body's shoulders stay above the deck, and 0.62 m of arm below them ends ≈ 0.35–0.55 m down.
   */
  reachDown: 0.35,
  /** Horizontal distance from the feet (body point) to the hands for that reach-down. */
  reachDownOut: 0.45,
  /** Hip joints above the floor kneeling on one knee (thigh vertical, knee on the floor): 0.46 (casual, punk) – 0.51 m (woman). */
  kneelHip: 0.47,
  /** Deepest squat: hip joints above the floor. */
  squatHip: 0.42,
  /** Torso bend limits (rad) at the hips: lifting from the knees, bending at the hips standing, kneeling. */
  bendMax: { knees: (80 * Math.PI) / 180, hips: (100 * Math.PI) / 180, kneel: (150 * Math.PI) / 180 },
} as const;

export type Arm = {
  upper: THREE.Object3D;
  lower: THREE.Object3D;
  hand: THREE.Object3D;
  /** Palm centre in the wrist's frame (midway wrist → middle-finger base, from the clip pose at rig creation). */
  palmLocal: THREE.Vector3;
  shoulder?: THREE.Object3D;
  side: number;
  /** Index / Middle / Ring / Pinky joints 1–4 (4 per finger), thumb joints 1–3. */
  fingers: THREE.Object3D[];
  thumb: THREE.Object3D[];
  /** Natural curl axes of the fingers / thumb in the wrist's frame (curlHand); null = no curl. */
  curlAxis: THREE.Vector3 | null;
  thumbAxis: THREE.Vector3 | null;
  /** #8856: the wrist, the fingers and the thumb as they were when the palm point was measured (restHand). */
  rest: { o: THREE.Object3D; q: THREE.Quaternion }[];
};
/** Leg chain. The Foot bones are children of Root (baked IK targets), not of LowerLeg. */
export type Leg = { upper: THREE.Object3D; lower: THREE.Object3D; foot: THREE.Object3D; side: number };
export type Spine = { body: THREE.Object3D; hips?: THREE.Object3D; abdomen: THREE.Object3D; torso: THREE.Object3D; head?: THREE.Object3D };

export function bone(rig: Rig, name: string) {
  let out: THREE.Object3D | undefined;
  rig.model.traverse((o) => {
    if (!out && (o as THREE.Bone).isBone && o.name === name) out = o;
  });
  return out;
}

/** Arms, left (side +1 = the person's left) first. */
export function armsOf(rig: Rig): Arm[] {
  const out: Arm[] = [];
  for (const [k, side] of [['L', 1], ['R', -1]] as const) {
    const upper = bone(rig, `UpperArm${k}`), lower = bone(rig, `LowerArm${k}`), hand = bone(rig, `Wrist${k}`);
    if (!(upper && lower && hand)) continue;
    // Finger bones 1–4: 1 is the metacarpal inside the palm (Middle2 is the knuckle, see palm below)
    const fingers = ['Index', 'Middle', 'Ring', 'Pinky'].flatMap((f) => [1, 2, 3, 4].map((j) => bone(rig, `${f}${j}${k}`))).filter((o): o is THREE.Object3D => !!o);
    const thumb = [1, 2, 3].map((j) => bone(rig, `Thumb${j}${k}`)).filter((o): o is THREE.Object3D => !!o);
    rig.model.updateMatrixWorld(true);
    // the palm point is fixed in the wrist frame, so closing the fingers (curlHand) never moves it
    const knuckle = bone(rig, `Middle2${k}`), p = hand.getWorldPosition(V());
    if (knuckle) p.lerp(knuckle.getWorldPosition(V()), 0.5);
    const hq = hand.getWorldQuaternion(new THREE.Quaternion()).invert();
    out.push({ upper, lower, hand, palmLocal: hand.worldToLocal(p), rest: [hand, ...fingers, ...thumb].map(o => ({ o, q: o.quaternion.clone() })), shoulder: bone(rig, `Shoulder${k}`), side, fingers, thumb, curlAxis: fingers.length === 16 ? bendAxis(fingers.slice(4, 8), hq) : null, thumbAxis: thumb.length === 3 ? bendAxis(thumb, hq) : null });
  }
  return out;
}

/**
 * The axis a finger chain already bends about in the clip pose (its natural curl toward the palm):
 * (b − a) × (c − b) over its joints, the most bent pair; in the hand's frame (`hq` = inverse wrist
 * world rotation), so it follows the hand. A positive turn about it closes the finger further.
 */
function bendAxis(chain: THREE.Object3D[], hq: THREE.Quaternion) {
  const p = chain.map((o) => o.getWorldPosition(V()));
  let best: THREE.Vector3 | null = null;
  for (let i = 0; i + 2 < p.length; i++) {
    const n = V().subVectors(p[i + 1], p[i]).normalize().cross(V().subVectors(p[i + 2], p[i + 1]).normalize());
    if (!best || n.lengthSq() > best.lengthSq()) best = n;
  }
  return best && best.lengthSq() > 1e-6 ? best.normalize().applyQuaternion(hq) : null;
}

/** Closed grip: curl (rad) of finger joints 1 (metacarpal), 2 (knuckle), 3, 4; thumb joints 1, 2, 3. */
const CURL = [0.1, 1.0, 1.15, 0.7], THUMB = [0.15, 0.35, 0.45];

/**
 * Close the hand around a grip by `w` (0 = the clip's open hand, 1 = closed): each finger joint turns
 * about the axis its finger already bends about in the clip pose (bendAxis: toward the palm), the thumb
 * likewise about its own. One world axis per chain, so turning a parent joint leaves its children's
 * axis unchanged. World-space rotations on top of the clip; composes with the arm IK.
 */
export function curlHand(arm: Arm, w: number) {
  if (w <= 0 || !arm.curlAxis || arm.fingers.length < 16) return;
  const hq = arm.hand.getWorldQuaternion(_qh); // (turn() uses the other scratch quaternions)
  const axis = _ca.copy(arm.curlAxis).applyQuaternion(hq), ta = arm.thumbAxis ? _ta.copy(arm.thumbAxis).applyQuaternion(hq) : null;
  for (let f = 0; f < 4; f++)
    for (let j = 0; j < 4; j++) turn(arm.fingers[f * 4 + j], axis, CURL[j] * w);
  if (ta) arm.thumb.forEach((t, j) => turn(t, ta, THUMB[j] * w));
}
const _qh = new THREE.Quaternion(), _ca = new THREE.Vector3(), _ta = new THREE.Vector3();

/**
 * #8856: the hand, by `w`, in the shape its palm point was measured in. A clip that folds the arms turns the bones inside the
 * hand: the drawn palm was up to 77 mm from that point, so a held thing hung beside a hand that pointed back at the body.
 */
export function restHand(arm: Arm, w: number) {
  if (w <= 0) return;
  for (const { o, q } of arm.rest) o.quaternion.slerp(q, w);
  arm.hand.updateMatrixWorld(true);
}

/** Legs, left first. */
export function legsOf(rig: Rig): Leg[] {
  const out: Leg[] = [];
  for (const [k, side] of [['L', 1], ['R', -1]] as const) {
    const upper = bone(rig, `UpperLeg${k}`), lower = bone(rig, `LowerLeg${k}`), foot = bone(rig, `Foot${k}`);
    if (upper && lower && foot) out.push({ upper, lower, foot, side });
  }
  return out;
}

export function spineOf(rig: Rig): Spine | undefined {
  const body = bone(rig, 'Body'), abdomen = bone(rig, 'Abdomen'), torso = bone(rig, 'Torso');
  return body && abdomen && torso ? { body, hips: bone(rig, 'Hips'), abdomen, torso, head: bone(rig, 'Head') } : undefined;
}

const V = () => new THREE.Vector3();
export const UP = new THREE.Vector3(0, 1, 0);
const _s = V(), _e = V(), _w = V(), _t = V(), _d = V(), _n = V(), _pole = V(), _c = V(), _elbow = V(), _end = V(), _goal = V(), _tmp = V();
const _scale = V(), _qm = new THREE.Quaternion(), _ql = new THREE.Quaternion(), _inv = new THREE.Matrix4(), _q = new THREE.Quaternion(), _qs = new THREE.Quaternion(), _qw = new THREE.Quaternion(), _qp = new THREE.Quaternion(), _qa = new THREE.Quaternion(), _id = new THREE.Quaternion();
export const clamp01 = (x: number) => Math.max(0, Math.min(1, x));
export const smooth = (k: number) => (k <= 0 ? 0 : k >= 1 ? 1 : k * k * (3 - 2 * k));

/** Rotate `bone` (world space) so the direction from its origin to `from` turns toward `to`, by `weight`. */
export function swing(bone: THREE.Object3D, from: THREE.Vector3, to: THREE.Vector3, weight: number) {
  bone.updateWorldMatrix(true, false); _c.setFromMatrixPosition(bone.matrixWorld);
  swung(_c, from, to, weight);
  applyWorld(bone, _qs);
}

/** Pre-multiply a world-space rotation onto `bone`. Without `below`, what hangs on it is brought along by a later call. */
export function applyWorld(bone: THREE.Object3D, q: THREE.Quaternion, below = true) {
  bone.updateWorldMatrix(true, false); // (once for both: each of three's own readers walks up to the root)
  bone.matrixWorld.decompose(_tmp, _qw, _scale); bone.parent!.matrixWorld.decompose(_tmp, _qp, _scale);
  bone.quaternion.copy(_qp.invert().multiply(_qa.copy(q).multiply(_qw)));
  if (below) bone.updateMatrixWorld(true);
}

/** Rotate `bone` by `angle` about a world axis (`below`: applyWorld). */
export function turn(bone: THREE.Object3D, axis: THREE.Vector3, angle: number, below = true) {
  applyWorld(bone, _qs.setFromAxisAngle(axis, angle), below);
}

/**
 * #11159: the palm turned by `w` toward the world direction `to` about the forearm, as an arm does it: half in the forearm, half
 * at the wrist, which stays where it is. A forearm that points along `to` leaves the palm as it is.
 */
export function palmToward(arm: Arm, to: THREE.Vector3, w: number) {
  if (w <= 0 || !arm.curlAxis) return;
  const along = arm.hand.getWorldPosition(V()).sub(arm.lower.getWorldPosition(V())).normalize();
  const palm = V().crossVectors(arm.curlAxis, arm.palmLocal).applyQuaternion(arm.hand.getWorldQuaternion(new THREE.Quaternion())).projectOnPlane(along), goal = V().copy(to).projectOnPlane(along);
  if (palm.lengthSq() < 1e-8 || goal.lengthSq() < 0.04) return;
  // the less the forearm stands across `to`, the less there is to turn to: nothing where it points along it
  const angle = Math.atan2(V().crossVectors(palm, goal).dot(along), palm.dot(goal)) * w * smooth((goal.length() - 0.2) / 0.5) * 0.5;
  turn(arm.lower, along, angle); turn(arm.hand, along, angle);
}

/**
 * #11159: where a palm is at share `k` of its way from `from` to `to`, by its shoulder: the straight line; but from an
 * arm (`reach` long) stretched one way to one stretched the other (a hand held up goes down to hang) that line passes close by the
 * shoulder, the arm would fold up and the elbow flip over, so the hand goes around, by the side the arm is on (`out`, a unit
 * vector), as far from the shoulder as it is at either end.
 */
export function palmWay(from: THREE.Vector3, to: THREE.Vector3, shoulder: THREE.Vector3, out: THREE.Vector3, reach: number, k: number): THREE.Vector3 {
  const line = V().copy(from).lerp(to, k), a = V().subVectors(from, shoulder), b = V().subVectors(to, shoulder), la = a.length(), lb = b.length(), chord = V().subVectors(b, a);
  const near = V().copy(a).addScaledVector(chord, clamp01(-a.dot(chord) / Math.max(1e-9, chord.lengthSq()))).length(), ends = Math.min(la, lb);
  const around = smooth((ends / reach - 0.5) / 0.2) * (1 - smooth((near / Math.max(1e-9, ends) - 0.35) / 0.35));
  if (around <= 0) return line;
  a.divideScalar(la); b.divideScalar(lb);
  // two arcs over the middle, at one speed all the way
  const mid = V().addVectors(a, b), far = a.angleTo(mid.addScaledVector(out, 0.5 * (1 - mid.length() / 2)).normalize()), rest = mid.angleTo(b), at = k * (far + rest);
  const arc = (from: THREE.Vector3, to: THREE.Vector3, whole: number, part: number) => whole < 1e-4 ? V().copy(to) : V().copy(from).multiplyScalar(Math.sin(whole - part) / Math.sin(whole)).addScaledVector(to, Math.sin(part) / Math.sin(whole));
  const way = at < far ? arc(a, mid, far, at) : arc(mid, b, rest, at - far);
  return line.lerp(way.multiplyScalar(la + (lb - la) * k).add(shoulder), around);
}

/** Which way the upper arm points, a unit vector (world). */
export const armWay = (arm: Arm) => arm.lower.getWorldPosition(V()).sub(arm.upper.getWorldPosition(V())).normalize();
/**
 * An arm blended `w` of the way from `rest` to `held` (the ways its upper arm points in each) that has far to go, as from hanging to
 * over the head: bone by bone it comes round by the side, stretched out. It goes by the `front`, the elbow bent on the way. Nothing at
 * either end, nothing for a short way, and nothing for a thing held low, whichever way a bent body's arm hangs.
 */
export function byTheFront(arm: Arm, rest: THREE.Vector3, held: THREE.Vector3, front: THREE.Vector3, w: number) {
  const far = smooth(Math.min(rest.angleTo(held), Math.PI - held.angleTo(UP)) / 0.9 - 1.8), mid = 3 * w * (1 - w); if (!(mid * far > 0)) return;
  const at = arm.upper.getWorldPosition(V()), way = V().copy(rest).multiplyScalar((1 - w) ** 2).addScaledVector(held, w * w).addScaledVector(front, mid).addScaledVector(UP, -mid / 2);
  swing(arm.upper, arm.lower.getWorldPosition(V()), at.add(way), far);
  turn(arm.lower, way.crossVectors(front, UP), 1.6 * w * mid * far);
}

/** Set `bone`'s world rotation (its parent stays). */
export function setWorldQuat(bone: THREE.Object3D, q: THREE.Quaternion) {
  bone.parent!.getWorldQuaternion(_qp);
  bone.quaternion.copy(_qp.invert().multiply(q));
  bone.updateMatrixWorld(true);
}

/** Move `bone`'s origin to a world point (keeps its world rotation: its parent does not change). */
export function place(bone: THREE.Object3D, world: THREE.Vector3) {
  _tmp.copy(world);
  bone.parent!.worldToLocal(_tmp);
  bone.position.copy(_tmp);
  bone.updateMatrixWorld(true);
}

/**
 * Two-bone IK: rotate `upper` then `lower` so `end` (a world point rigidly attached to `lower`)
 * moves onto `goal`, the middle joint bending toward `poleDir`. Reach is clamped to `maxExt` of the
 * chain length (no locked-straight joint); bone lengths never change. Leaves the achieved end in `end`.
 */
export function ik(upper: THREE.Object3D, lower: THREE.Object3D, end: THREE.Vector3, goal: THREE.Vector3, poleDir: THREE.Vector3, weight: number, maxExt: number) {
  lower.updateWorldMatrix(true, false);
  const endLocal = _tmp.copy(end).applyMatrix4(_inv.copy(lower.matrixWorld).invert()).clone();
  _s.setFromMatrixPosition(upper.matrixWorld);
  _e.setFromMatrixPosition(lower.matrixWorld);
  elbowAt(_s, _s.distanceTo(_e), _e.distanceTo(end), goal, poleDir, maxExt, _elbow, _goal);
  // both turns are worked out first, and the chain is brought along once
  upper.parent!.matrixWorld.decompose(_tmp, _qp, _scale); upper.matrixWorld.decompose(_tmp, _qw, _scale); lower.parent!.matrixWorld.decompose(_tmp, _qm, _scale); lower.matrixWorld.decompose(_tmp, _ql, _scale);
  const half = swung(_s, _e, _elbow, weight);
  _qw.premultiply(half); _qm.premultiply(half); _ql.premultiply(half); end.sub(_e).applyQuaternion(half); _e.sub(_s).applyQuaternion(half).add(_s); end.add(_e);
  _ql.premultiply(swung(_e, end, _goal, weight));
  upper.quaternion.copy(_qp.invert().multiply(_qw)); lower.quaternion.copy(_qm.invert().multiply(_ql));
  upper.updateMatrixWorld(true);
  end.copy(endLocal).applyMatrix4(lower.matrixWorld);
}
/** The turn by `weight` of what points from `from` to `a` toward `b`. */
function swung(from: THREE.Vector3, a: THREE.Vector3, b: THREE.Vector3, weight: number) {
  _d.subVectors(a, from).normalize(); _n.subVectors(b, from).normalize();
  return _d.lengthSq() < 1e-8 || _n.lengthSq() < 1e-8 ? _qs.identity() : _qs.slerpQuaternions(_id, _q.setFromUnitVectors(_d, _n), weight);
}

/** Where the middle joint (`elbow`) and the end (`to`) of a two-bone chain come, from its root `s`, its lengths `a` and `b`. */
function elbowAt(s: THREE.Vector3, a: number, b: number, goal: THREE.Vector3, poleDir: THREE.Vector3, maxExt: number, elbow: THREE.Vector3, to: THREE.Vector3) {
  const c = Math.max(Math.abs(a - b) + 0.02, Math.min((a + b) * maxExt, s.distanceTo(goal)));
  _t.subVectors(goal, s).normalize();
  const cosA = Math.max(-1, Math.min(1, (a * a + c * c - b * b) / (2 * a * c)));
  _pole.copy(poleDir).addScaledVector(_t, -poleDir.dot(_t));
  if (_pole.lengthSq() < 1e-6) _pole.set(0, -1, 0).addScaledVector(_t, _t.y);
  _pole.normalize();
  elbow.copy(s).addScaledVector(_t, a * cosA).addScaledVector(_pole, a * Math.sqrt(1 - cosA * cosA));
  to.copy(s).addScaledVector(_t, c);
}

/**
 * Palm centre (midway wrist → finger base): the point that touches a part. It rides rigidly on the
 * forearm (the wrist keeps its clip rotation), so the IK end effector is the palm, not the wrist.
 */
export function palm(arm: Arm, out: THREE.Vector3) {
  return arm.hand.localToWorld(out.copy(arm.palmLocal));
}

/** Arm chain length (shoulder→elbow→palm) in world metres. */
export function armLen(arm: Arm) {
  palm(arm, _w); // (brings the bones above the hand up to date)
  _s.setFromMatrixPosition(arm.upper.matrixWorld);
  _e.setFromMatrixPosition(arm.lower.matrixWorld);
  return _s.distanceTo(_e) + _e.distanceTo(_w);
}

/** Elbow pole: down plus outward from the body centre (plus `back` × the person's backward direction). */
export function elbowPole(arm: Arm, body: THREE.Object3D, out: THREE.Vector3, fwd?: THREE.Vector3, back = 0) {
  downAndOut(arm.upper.getWorldPosition(_s), body, out);
  if (fwd && back) out.addScaledVector(fwd, -back);
  return out;
}

/**
 * `armTo` in full `rounds` times over, each time for the hand's turn (world) and the palm's goal that `ask` gives for the way the forearm
 * then points (a unit vector; null ends it). The arm's matrices are up to date, as `armTo` leaves them; the fingers' are left to the caller. Worked out from the arm's three joints alone, and written once at the end, where
 * each turn of a joint by itself walks up to the root and down to every finger.
 */
export function foldArm(arm: Arm, maxExt: number, body: THREE.Object3D, pole: THREE.Vector3 | undefined, rounds: number, ask: (fore: THREE.Vector3) => { q: THREE.Quaternion; goal: THREE.Vector3 } | null) {
  const { upper, lower, hand } = arm, [root, qu, ql, qh, by] = [0, 1, 2, 3, 4].map(() => new THREE.Quaternion()), [s, e, w, end, to, bendTo, way, fore] = [0, 1, 2, 3, 4, 5, 6, 7].map(V);
  upper.parent!.matrixWorld.decompose(w, root, e); upper.matrixWorld.decompose(s, qu, e); lower.matrixWorld.decompose(e, ql, to); hand.matrixWorld.decompose(w, qh, way);
  const size = way.x, below = to.x, long = s.distanceTo(e), out = pole ?? downAndOut(s, body, V());
  for (let i = 0; i < rounds; i++) {
    const next = ask(fore.subVectors(w, e).normalize()); if (!next) break;
    end.copy(arm.palmLocal).multiplyScalar(size).applyQuaternion(qh.copy(next.q)).add(w);
    elbowAt(s, long, e.distanceTo(end), next.goal, out, maxExt, bendTo, to);
    by.copy(swung(s, e, bendTo, 1)); qu.premultiply(by); ql.premultiply(by); end.sub(e).applyQuaternion(by); e.sub(s).applyQuaternion(by).add(s); end.add(e);
    ql.premultiply(swung(e, end, to, 1)); w.copy(hand.position).multiplyScalar(below).applyQuaternion(ql).add(e);
  }
  upper.quaternion.copy(root.invert().multiply(qu)); lower.quaternion.copy(qu.invert().multiply(ql)); hand.quaternion.copy(ql.invert().multiply(qh));
  for (const o of [upper, lower, hand]) o.updateWorldMatrix(false, false);
}

function downAndOut(shoulder: THREE.Vector3, body: THREE.Object3D, out: THREE.Vector3) {
  body.getWorldPosition(_c);
  out.set(shoulder.x - _c.x, 0, shoulder.z - _c.z).normalize().multiplyScalar(0.5);
  out.y = -1;
  return out;
}

/** Arm IK onto `goal` by `weight` (palm = end effector). */
export function armTo(arm: Arm, goal: THREE.Vector3, weight: number, maxExt: number, body: THREE.Object3D, pole?: THREE.Vector3) {
  palm(arm, _end);
  ik(arm.upper, arm.lower, _end, goal, pole ?? downAndOut(_s.setFromMatrixPosition(arm.upper.matrixWorld), body, V()), weight, maxExt);
}

/**
 * Contact weight for a gripped point at `dist` from the shoulder: full within 1.02 arm lengths (the
 * hand lands within a few cm, reach clamped below full extension), fading to none by 1.25 — beyond
 * that the part is out of reach and the arm hangs as the clip has it (no reaching toward it).
 */
export const contact = (dist: number, len: number) => clamp01((len * 1.25 - dist) / (len * 0.23));

/**
 * Leg IK: put the ankle (Foot bone origin, carried rigidly on the shin) on `goal`, knee toward `pole`,
 * then move the Foot bone there (it is not a child of the shin) and optionally set its world rotation.
 */
export function legTo(leg: Leg, ankleLocal: THREE.Vector3, goal: THREE.Vector3, pole: THREE.Vector3, maxExt: number, footQuat?: THREE.Quaternion) {
  leg.lower.updateMatrixWorld(true);
  const end = leg.lower.localToWorld(ankleLocal.clone());
  ik(leg.upper, leg.lower, end, goal, pole, 1, maxExt);
  place(leg.foot, end);
  if (footQuat) setWorldQuat(leg.foot, footQuat);
  return end;
}

/** The ankle (Foot bone origin) in the shin's frame, from the current pose (call before moving the pelvis). */
export function ankleLocal(leg: Leg, out = V()) {
  leg.foot.getWorldPosition(out);
  leg.lower.updateMatrixWorld(true);
  return leg.lower.worldToLocal(out);
}
