// #11059: a hand at a place of the Soul's own body, told by a word in a creator's movement: where the palm goes, which way the
// fingers run and which way the palm faces. One rule for every place: the palm to the body, the fingers along it.
import * as THREE from 'three';
import type { OwnPlace } from '../things/own-drawings.ts';
import { armTo, setWorldQuat, type Arm } from './rig.ts';

/** A way in the body's frame: ahead, up and to the hand's own side. */
export type Way = readonly [number, number, number];
/** The place, m, from the head's bone, from the middle between the shoulders (`chest`: how high and how deep a chest is follows them on every
 *  visitor, and not the torso's bone) or from the hips. `out`: the elbow goes out to the side and not down.
 *  `round`: how far the way there bows forward in its middle, m: straight up from the hip to the head it would go through the shoulder. */
export const OWN_HAND: Record<OwnPlace, { on: 'head' | 'chest' | 'hips'; at: Way; fingers: Way; faces: Way; out?: 1; round?: number }> = {
  brow: { on: 'head', at: [0.05, 0.075, 0.176], fingers: [0.45, 0.41, -0.66], faces: [-0.64, -0.45, -0.41], out: 1, round: 0.2 },
  mouth: { on: 'head', at: [0.123, 0.004, 0.04], fingers: [-0.2, 0.25, -0.94], faces: [-0.48, 0, 0.42], round: 0.1 },
  heart: { on: 'chest', at: [0.118, -0.09, 0.02], fingers: [-0.1, 0.29, -1.16], faces: [-0.99, 0.1, -0.2] },
  hip: { on: 'hips', at: [0, 0.176, 0.155], fingers: [0.58, -0.42, -0.46], faces: [-0.4, -0.1, -1.05], out: 1 },
};

/** How far a forearm is turned about its own length against the upper arm before the upper arm turns with it. By about 110 degrees the
 *  elbow's skin begins to fold in on every visitor, by 130 one looks into the arm, however far the elbow is bent; at 80 it is closed. */
export const ELBOW_TURN = 80 * Math.PI / 180;
/** The turn of the forearm `lower` about its own length, to the wrist `hand`, against its upper arm, rad: 0 as it was modelled. */
export function elbowTurn(lower: THREE.Object3D, hand: THREE.Object3D): number {
  const a = lower.worldToLocal(hand.getWorldPosition(new THREE.Vector3())).normalize(), q = lower.quaternion, t = 2 * Math.atan2(q.x * a.x + q.y * a.y + q.z * a.z, q.w);
  return Math.atan2(Math.sin(t), Math.cos(t));
}
/** Turns the upper arm about its own length by what the forearm's turn is over ELBOW_TURN, by `w`: neither elbow, forearm nor hand moves. */
function shareTurn(arm: Arm, w: number): void {
  arm.upper.updateWorldMatrix(true, true);
  const t = elbowTurn(arm.lower, arm.hand), over = Math.sign(t) * Math.max(0, Math.abs(t) - ELBOW_TURN) * w; if (!over) return;
  const along = arm.lower.getWorldPosition(new THREE.Vector3()).sub(arm.upper.getWorldPosition(new THREE.Vector3())).normalize(), lower = arm.lower.getWorldQuaternion(new THREE.Quaternion());
  setWorldQuat(arm.upper, arm.upper.getWorldQuaternion(new THREE.Quaternion()).premultiply(new THREE.Quaternion().setFromAxisAngle(along, over)));
  arm.upper.updateMatrixWorld(true); setWorldQuat(arm.lower, lower); arm.lower.updateMatrixWorld(true);
}

/** Turns the hand of `arm` by `w` so that its fingers run along `fingers` and its palm faces `faces` (world), the palm staying on `t`. */
export function layHand(arm: Arm, t: THREE.Vector3, fingers: THREE.Vector3, faces: THREE.Vector3, w: number, body: THREE.Object3D, pole: THREE.Vector3): void {
  if (!arm.curlAxis || w <= 0) return;
  const basis = (along: THREE.Vector3, down: THREE.Vector3) => { const f = along.clone().normalize(), n = down.clone().addScaledVector(f, -down.dot(f)).normalize(); return new THREE.Matrix4().makeBasis(f, n, new THREE.Vector3().crossVectors(f, n)); };
  const own = basis(arm.palmLocal, new THREE.Vector3().crossVectors(arm.curlAxis, arm.palmLocal));
  const laid = new THREE.Quaternion().setFromRotationMatrix(basis(fingers, faces).multiply(own.transpose())), from = arm.hand.quaternion.clone();
  for (let k = 0; k < 4; k++) {
    arm.hand.quaternion.copy(from); arm.hand.updateMatrixWorld(true);
    setWorldQuat(arm.hand, arm.hand.getWorldQuaternion(new THREE.Quaternion()).slerp(laid, Math.min(1, w)));
    if (k < 3) armTo(arm, t, 1, 0.98, body, pole);
  }
  shareTurn(arm, Math.min(1, w));
}
