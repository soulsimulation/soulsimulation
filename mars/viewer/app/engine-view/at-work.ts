// Where a hand at work goes: about the point the world names for the move, never past the arm. A pose (activity-poses.ts `work`) says
// how each hand lies about that point (a tool's strokes, two hands on a bar); humans.ts asks for each arm. No kind is named here.

import * as THREE from 'three';
import type { HandGoal } from './activity-poses.ts';
import type { Place } from './humans.ts';

/** `off`: [left, right], from the named point: forward, outward (to that arm's own side) and up, metres; null: that hand lies by the work,
 *  or hangs where the work is too high for that.
 *  `k`: how far (0–1) the hands are there. `reach`: how much of its length the arm goes out to; less than all of it leaves the elbow bent. */
export type Work = { off: [HandGoal | null, HandGoal | null]; k: number; reach?: number };
const REACH = 0.94;
/** How far above the point a hand lies that is only by the work, m: half a hand's thickness and a little. */
const BY = 0.05;
/** So far above where the pose has it, m, such a hand is still laid by the work (on a table); from the second on it hangs (at a wall). */
const LIES = 0.2, HANGS = 0.35;
/** Up to here, of the arm's length, a hand keeps its height where the point is too far; a steeper way it goes straight. */
const STEEP = 0.9;

/** Moves goal `t` (world m) of the arm on `side` (0 left, 1 right) to its place at `point`. Out of reach it keeps that height and goes as far
 *  out as the arm does: the body does not stretch after it. Returns how far the hand stays off its place, m (0: it is there). */
export function handAtWork(t: THREE.Vector3, work: Work, side: 0 | 1, point: readonly number[] | Place, shoulder: THREE.Vector3, arm: number, forward: THREE.Vector3, right: THREE.Vector3): number {
  const off = work.off[side];
  if (!off) {
    const up = point[1] + BY - t.y, hang = Math.max(0, Math.min(1, (up - LIES) / (HANGS - LIES)));
    const by = t.clone(); by.y += Math.min(up, LIES);
    const down = shoulder.clone().addScaledVector(forward, 0.06).addScaledVector(right, side ? 0.08 : -0.08); down.y -= 0.96 * arm;
    t.lerp(by.lerp(down, hang * hang * (3 - 2 * hang)), work.k);
    return 0;
  }
  const way = new THREE.Vector3(point[0], point[1] + off[2], point[2]).addScaledVector(forward, off[0]).addScaledVector(right, side ? off[1] : -off[1]).sub(shoulder), long = arm * (work.reach ?? REACH);
  let short = 0;
  if (way.length() > long) {
    const steep = Math.max(STEEP, Math.abs(way.y) / way.length()) * long, up = Math.max(-steep, Math.min(steep, way.y)), out = Math.sqrt(long * long - up * up), flat = Math.hypot(way.x, way.z), far = Math.min(1, out / (flat || 1));
    const held = new THREE.Vector3(way.x * far, up, way.z * far); short = held.distanceTo(way); way.copy(held);
  }
  t.lerp(way.add(shoulder), work.k);
  return short;
}
