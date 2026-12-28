// A hand that holds a flat thing up from below: the palm lies flat on the underside, the fingers open, in place of a fist about an edge that
// may lie against the next board. The world names one point for a hand, on the thing's edge at half its thickness, and neither the face the hand
// is on nor which way the palm looks. So both are the page's: a listed stand-in (docs/architecture/camera-and-page.md). It goes by the
// thing and the hand together: a flat piece (plate-thing.ts) that lies about level, with this arm's shoulder under it. A board at
// the hip or one that stands is held as before. No kind is named.

import * as THREE from 'three';
import { axesOf } from './hand-round.ts';
import type { Under } from './plate-thing.ts';
import { elbowPole, ik, palm, setWorldQuat, type Arm } from './rig.ts';

/** How level the piece lies, as the upright part of the way out of its face: none of it under the first (45 degrees), all from the second (25). */
const TILTED = 0.71, LEVEL = 0.91;
/** How far the underside is over the shoulder, m: none of it at the first, all from the second. */
const SHOULDER = 0.05, OVER = 0.25;
/** How far the middle of a palm is under what it lies on (half a hand's thickness and a little), and the most a hand is lowered for a thumb or a finger that stands up from it, m. */
const PALM = 0.025, LOWER = 0.04;
/** How far to the side of the body's front the fingers point at most, rad. */
const ASIDE = Math.PI / 3;
const V = () => new THREE.Vector3();
const smooth = (x: number) => { const t = Math.max(0, Math.min(1, x)); return t * t * (3 - 2 * t); };

/** How far a hand lies flat under `under` (`w`, 0 to 1), and how it lies there: the middle of the palm, the way the fingers point (`F`)
 *  and the way the palm looks (`N`). `shoulder`: this arm's, world m; `front`: the way the body faces. Null for a hand that is not under it. */
export function handUnder(under: Under, shoulder: THREE.Vector3, front: THREE.Vector3): { w: number; at: THREE.Vector3; F: THREE.Vector3; N: THREE.Vector3 } | null {
  const N = V().set(...under.down).negate(), at = V().set(...under.at);
  const w = under.k * smooth((N.y - TILTED) / (LEVEL - TILTED)) * smooth((at.y - shoulder.y - SHOULDER) / (OVER - SHOULDER));
  if (!(w > 0)) return null;
  // the fingers point the way the arm goes, seen from above, and to the front where it goes straight up
  const side = V().set(-front.z, 0, front.x), out = V().subVectors(at, shoulder), ahead = out.dot(front) + 0.1, turn = Math.max(-ASIDE, Math.min(ASIDE, Math.atan2(out.dot(side), Math.max(0.05, ahead))));
  const F = front.clone().multiplyScalar(Math.cos(turn)).addScaledVector(side, Math.sin(turn)); F.addScaledVector(N, -F.dot(N)).normalize();
  return { w, at: at.addScaledVector(N, -PALM), F, N };
}

/** Lay the hand of `arm`, which is at `held`, under the thing as `u` says. `skin`: how far up along `N` the hand as drawn reaches (its dot
 *  product, world m). `by`: how far the arm is held there at all; it goes for the fingers only, the caller blends the arm back itself.
 *  Returns how far it lies there: none for a hand without fingers of its own. */
export function layUnder(arm: Arm, held: THREE.Vector3, u: NonNullable<ReturnType<typeof handUnder>>, maxExt: number, body: THREE.Object3D, skin: (N: THREE.Vector3) => number, by = 1): number {
  const own = axesOf(arm); if (!own) return 0;
  const T = V().crossVectors(u.F, u.N).multiplyScalar(-arm.side), local = new THREE.Matrix4().makeBasis(own.ahead, own.out, own.thumb).transpose();
  const q = arm.hand.getWorldQuaternion(new THREE.Quaternion()).slerp(new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(u.F, u.N, T).multiply(local)), u.w), goal = held.clone().lerp(u.at, u.w);
  for (const { o, q: open } of arm.rest) if (o !== arm.hand) o.quaternion.slerp(open, u.w * by);
  // the hand keeps its turn, so the arm brings the wrist to where the palm is on its place
  const bring = () => { setWorldQuat(arm.hand, q); const wrist = arm.hand.getWorldPosition(V()); ik(arm.upper, arm.lower, wrist, goal.clone().sub(palm(arm, V())).add(wrist), elbowPole(arm, body, V()), 1, maxExt); setWorldQuat(arm.hand, q); };
  bring();
  const into = Math.min(LOWER, skin(u.N) - u.at.dot(u.N) - PALM);
  if (into > 0) { goal.addScaledVector(u.N, -into * u.w); bring(); }
  return u.w;
}
