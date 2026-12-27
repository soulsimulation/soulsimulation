import { Quaternion, Vector3 } from 'three';
import { activityFrame } from './activity-poses.ts';
import { HELD_ARM_EASE } from './held-arm-origin.ts';
import type { HeldEntry, HeldSet } from './held-entry.ts';
import { heldProjections, type HeldPicture, type NativeHands } from './held-projection.ts';
import { smooth } from './rig.ts';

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

/** Fit the music pose to the actual picture. Its declared grip stays in the named palm.
 *  The long axis goes across the player and the broad face points forward (+x).
 *  The strumming hand follows the existing pose's stroke over the broad end. */
export function strumPose(play: Strum, picture: HeldPicture, actor: string) {
  const { grip, bounds, pair, turn } = picture;
  if (!bounds || pair || turn !== undefined) return;
  const width = bounds.max[0] - bounds.min[0], length = grip[1] - bounds.min[1] - width / 2;
  if (length <= width || width <= 0) return;
  const hands = activityFrame('play-music', 'idle', play.seconds, actor)!.hands!;
  const neck = hands[0]!, stroke = hands[1]!, side = play.hand === 'left' ? -1 : 1;
  const up = Math.min(-neck[2], length), across = Math.sqrt(length * length - up * up);
  const turnTo = new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), side * Math.atan2(across, up))
    .multiply(new Quaternion().setFromAxisAngle(new Vector3(0, 1, 0), Math.PI / 2));
  const q = new Quaternion().slerp(turnTo, play.weight);
  return { rotation: [q.w, q.x, q.y, q.z] as const, forward: neck[0], up: neck[2], side: side * across / 2,
    stroke: stroke[2], face: bounds.max[2] - grip[2] };
}
