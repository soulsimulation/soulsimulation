import { Matrix4, Quaternion, Vector3, type Object3D } from 'three';
import { activityFrame } from './activity-poses.ts';
import { HELD_ARM_EASE } from './held-arm-origin.ts';
import type { HeldEntry, HeldSet } from './held-entry.ts';
import { heldProjections, type HeldPicture, type NativeHands } from './held-projection.ts';
import { layHand } from './own-hand.ts';
import { UP, armTo, palm, smooth, type Arm } from './rig.ts';

export type Strum = { id: string; hand: 'left' | 'right'; weight: number; seconds: number };
const active = (entry: HeldEntry) => ['calm', 'happy', 'sad'].includes(String(entry.state?.music));

/** A held instrument's solo changes its public state directly, with no band move.
 *  Only the recorded hand and an otherwise free pair of arms can show it. */
export function strumAt(set: HeldSet | undefined, body: NativeHands | undefined, prop: string | undefined,
  us: number, before: (at: number) => HeldSet | undefined): Strum | undefined {
  // The two rig props that share the strumming pose. A seat, a stand, or a mood on a different thing says nothing.
  if (!set || set.entries.length !== 1 || prop !== 'guitar' && prop !== 'bass') return;
  const entry = set.entries[0], playing = active(entry), age = (us - set.observedAt) / 1e6;
  if (age < 0 || !playing && (age >= HELD_ARM_EASE || entry.state?.music !== 'silent')) return;
  const held = heldProjections(set, body)[0];
  if (!held || entry.pos.some(Boolean) || entry.rot.slice(1).some(Boolean)) return;
  let weight = playing ? 1 : 0;
  if (age < HELD_ARM_EASE) {
    const was = before(set.observedAt), prev = was?.entries.length === 1 ? was.entries[0] : undefined;
    if (prev && prev.id === entry.id && prev.kind === entry.kind && prev.parent === entry.parent && prev.slot === entry.slot) {
      const from = active(prev) ? 1 : 0;
      weight = from + (weight - from) * smooth(age / HELD_ARM_EASE);
    }
  }
  // On stop the stroke ends immediately. Only the return to carrying is eased.
  if (weight > 0) return { id: entry.id, hand: held.hand, weight, seconds: (playing ? us : set.observedAt) / 1e6 };
}

// Listed stand-ins (AGENTS.md; docs/architecture/people.md#stand-ins): the world says who holds the instrument, in which
// hand, and from when to when it is played, not how it lies against the player. These are the page's own, for a player
// of any side: ahead, up, and out to the side of the hand that strums.
/** `down`, `out`: the middle of the instrument's broad end from the middle of the shoulders, m, down and out to the strumming
 *  side. `neckUp`: how much higher the neck's hand is than that, m. `turn`, `lean`: its broad face, turned from straight ahead
 *  to the strumming side's hip (the neck comes forward), and leant back, rad. So the elbow has its place beside the player,
 *  not before them. Seated it lies on the thighs, not in them: higher, further in, flatter. */
const STANDS = { down: .44, out: .14, neckUp: .28, turn: .7, lean: .45 }, SITS = { down: .22, out: .1, neckUp: .18, turn: .8, lean: .75 };
/** The longest reach from the broad end to the neck's hand, m: a longer instrument goes on past the hip, both hands stay. */
const REACH = .71;
/** The strumming palm: how far from the broad end's middle toward the neck, and over the instrument's face (a hand's own depth), m. */
const TO_NECK = .08, OVER_FACE = .05;
/** The height the pose's own stroke goes about, m. */
const STROKE_MIDDLE = -.36;

/** Fit the music pose to the actual picture. Its declared grip stays in the named palm.
 *  The long axis goes across the player, the back of the broad end against the trunk (`chest`: how far the front of the
 *  chest is ahead of the shoulders, m). The strumming arm comes from the side over the upper edge, its elbow led out and
 *  down (`elbow`), and the hand goes across the strings with the pose's own stroke, turning with it at the wrist.
 *  Every direction and place is [ahead, up, right] of the player, places from the middle of the shoulders. */
export function strumPose(play: Strum, picture: HeldPicture, actor: string, chest: number, sits = false) {
  const { grip, bounds, pair, turn } = picture;
  if (!bounds || pair || turn !== undefined) return;
  const width = bounds.max[0] - bounds.min[0], length = grip[1] - bounds.min[1] - width / 2;
  if (length <= width || width <= 0) return;
  const at = sits ? SITS : STANDS;
  const stroke = activityFrame('play-music', 'idle', play.seconds, actor)!.hands![1]![2] - STROKE_MIDDLE, right = play.hand === 'left' ? 1 : -1, rise = Math.min(at.neckUp, length * .6);
  const lean = new Quaternion().setFromAxisAngle(new Vector3(0, 0, 1), at.lean).premultiply(new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), -right * at.turn));
  const neck = new Vector3(0, rise, -right * Math.sqrt(length * length - rise * rise)).divideScalar(length).applyQuaternion(lean), face = new Vector3(1, 0, 0).applyQuaternion(lean);
  const wide = new Vector3().crossVectors(neck, face), down = wide.clone().multiplyScalar(-Math.sign(wide.y));
  const q = new Quaternion().slerp(new Quaternion().setFromRotationMatrix(new Matrix4().makeBasis(wide, neck, face)), play.weight);
  const past = Math.max(0, length - REACH);
  const body = new Vector3(chest + grip[2] - bounds.min[2], -at.down, right * at.out).addScaledVector(neck, -past);
  return { rotation: [q.w, q.x, q.y, q.z] as const, neck: body.clone().addScaledVector(neck, length),
    palm: body.clone().addScaledVector(neck, TO_NECK + past).addScaledVector(face, bounds.max[2] - grip[2] + OVER_FACE).addScaledVector(down, -stroke),
    fingers: down.clone().addScaledVector(neck, .6 + stroke * 5), faces: face.negate(), elbow: new Vector3(0, -.8, right) };
}

/** Bring both arms of body `h` to the pose by the playing's weight; says where each hand goes. `fwd`, `right`: the player's own. */
export function strumArms(play: Strum, pose: NonNullable<ReturnType<typeof strumPose>>, arms: Arm[], side: (i: number) => 'left' | 'right', h: Object3D,
  fwd: Vector3, right: Vector3, openFingers: (arm: Arm, w: number) => void): Vector3[] {
  const V = () => new Vector3(), middle = arms.reduce((p, arm) => p.add(arm.upper.getWorldPosition(V())), V()).multiplyScalar(.5);
  const way = (d: Vector3) => V().addScaledVector(fwd, d.x).addScaledVector(UP, d.y).addScaledVector(right, d.z);
  const targets = arms.map((arm, i) => {
    const grips = side(i) === play.hand, target = way(grips ? pose.neck : pose.palm).add(middle);
    if (grips) { armTo(arm, target, play.weight, .98, h); return target; }
    // the palm on the strings, the fingers down and across them, not through the wood; each joint comes there from where it
    // was by the weight, so the elbow does not flip as the playing begins or ends
    const pole = way(pose.elbow), joints = [arm.upper, arm.lower, arm.hand], was = joints.map((joint) => joint.quaternion.clone());
    armTo(arm, target, 1, .98, h, pole);
    layHand(arm, palm(arm, V()), way(pose.fingers), way(pose.faces), 1, h, pole);
    joints.forEach((joint, k) => joint.quaternion.copy(was[k].slerp(joint.quaternion, play.weight)));
    arm.upper.updateMatrixWorld(true);
    openFingers(arm, play.weight * .8);
    return target;
  });
  h.updateMatrixWorld(true);
  return targets;
}
