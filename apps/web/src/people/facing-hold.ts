// #12068: two who stand face to face and hold a hand: the hands meet beside the line between them, palm on palm, and while the
// two dance they go with the beat and both bodies turn. hand-games.ts draws a pair side by side. A file of its own,
// fetched when a record first names such a pair (take-replay.ts); until it is here their arms do what their pose does.
import * as THREE from 'three';
import { UP, palm, restHand, type Arm } from './rig.ts';
import { GRIP, OPEN, PALM_HALF, bonesOf, blendArm, facing, fingerCurls, handQuat, holdWeight, mixShape, placeHand, shapeFingers, type HandGameDiag, type HandGameView } from './hand-games.ts';

/** Where the joined hands are, m: how high over the feet, and how far to the side of the line between the two. Two who dance stand
 *  farther apart, so that no foot is in the other's: their hands are higher and nearer that line, where every arm reaches them bent. */
const HELD = [1.12, 0.27], DANCED = [1.18, 0.22];
/** What the hands go up and down and to the side on the beat (s a cycle: one beat, and two) while the two dance. */
const BOB = 0.035, SWAY = 0.06, BEAT = 0.5;
/** How far short of the middle between them the free hand of one who dances stays, m. */
const OWN_HALF = 0.06;
/** How far each hand points outward for what it points at the other body: at 1 the two lie square across each other, palm on palm, and the fingers of
 *  each close round the other hand. (Pointed at each other, the fingers of each lay along the other's wrist.) */
const ACROSS = 1;
/** How far the fingers close there (1: round a hand held side by side). */
const FACE_CURL = 0.7;
/** How far short of the middle between the two each palm stays, m: the fingers then close on the other's hand, not on its wrist. */
const BACK = 0.018;
/** Two who dance hand in hand open towards their joined hands and close again, each by this much either way (rad), eight beats a turn there and back. */
const OPENS = 0.5;
const V = () => new THREE.Vector3();

/** How far (rad) a body that dances hand in hand, face to face, is turned about its own place now, from the clock alone: both turn to the
 *  side their hands are joined on, and back past each other. 0 for any other body. */
function danceTurn(v: HandGameView): number {
  const hh = v.handHold, tick = v.hgTick, dt = v.hgDt ?? 0.05; if (!hh?.facing || !hh.moves || tick === undefined) return 0;
  return (hh.hand === 'left' ? -1 : 1) * OPENS * holdWeight(hh, tick, dt).w * Math.sin(2 * Math.PI * tick * dt / (8 * BEAT));
}

/** Draws such a body's turn and its held hand over the pose it has, the fade from the pose before included: both come and go
 *  by the hold's own weight. The read-out is `poseHandGames`'s, which draws a pair side by side. */
export function facingHold(v: HandGameView, arms: Arm[], holder: THREE.Object3D, side: (i: number) => 'left' | 'right'): HandGameDiag | null {
  holder.rotateOnWorldAxis(UP, -danceTurn(v)); holder.updateMatrixWorld(true);
  const tick = v.hgTick, dt = v.hgDt ?? 0.05, P = holder.position, hh = v.handHold, Q = v.holdP; if (tick === undefined || !hh || !Q) return null;
  const i = arms.findIndex((_, k) => side(k) === hh.hand), arm = arms[i]; if (!arm || arm.fingers.length < 16) return null;
  const { w, grip } = holdWeight(hh, tick, dt); if (w <= 1e-4) return null;
  const u = V().set(Q.x - P.x, 0, Q.z - P.z); if (u.lengthSq() < 1e-6) return null; u.normalize();
  // the side the hands are joined on, the same for both; the palms lie on each other, the left hand's under the right's
  const fp = V().set(u.z, 0, -u.x).multiplyScalar(hh.hand === 'left' ? 1 : -1), N = V().copy(UP).multiplyScalar(hh.hand === 'right' ? -1 : 1);
  const s = tick * dt * Math.PI / BEAT, bob = hh.moves ? BOB * Math.sin(2 * s) : 0, sway = hh.moves ? SWAY * Math.sin(s) : 0, [high, aside] = hh.moves ? DANCED : HELD;
  // (between the two feet in height too: one of them may stand a step up)
  const goal = V().set((P.x + Q.x) / 2, (P.y + Q.y) / 2 + high + bob, (P.z + Q.z) / 2).addScaledVector(fp, aside + sway).addScaledVector(N, -PALM_HALF);
  const from = bonesOf(arm);
  if (hh.moves) restHand(arm, 1);   // the hand it holds is open first, whatever its pose does with it (a dance closes both)
  placeHand(arm, holder, goal.addScaledVector(u, -BACK), handQuat(arm, V().copy(u).addScaledVector(fp, ACROSS), N), V().copy(fp).multiplyScalar(0.5).addScaledVector(UP, -0.8));
  shapeFingers(arm, mixShape(OPEN, GRIP, grip * FACE_CURL));
  blendArm(arm, from, w, holder);
  // the other hand keeps to its own half: a dance's free arm went into the partner's chest
  const other = hh.moves ? arms[1 - i] : undefined;
  if (other) {
    const at = palm(other, V()), over = V().subVectors(at, P).dot(u) - (Math.hypot(Q.x - P.x, Q.z - P.z) / 2 - OWN_HALF);
    if (over > 0) { const q = other.hand.getWorldQuaternion(new THREE.Quaternion()); placeHand(other, holder, at.addScaledVector(u, -over * w), q, V().copy(fp).multiplyScalar(-0.7).addScaledVector(UP, -0.6)); }
  }
  return { kind: 'hold', w: +w.toFixed(3), side: hh.hand, curl: fingerCurls(arm), palm: palm(arm, V()).toArray().map((x) => +x.toFixed(4)), ...facing(arm) };
}
