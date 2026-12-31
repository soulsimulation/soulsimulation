// Points of a carried or laid thing in the world, from its pose.
import { dcos, dsin, rot2, type Vec3 } from '../../../../../packages/protocol/src/math.ts';
import type { Pose } from '../../things/catalog/types.ts';

/** Sustained two-handed carrying load per person (kg); provisional, spec §7 "no absurd carries". */
export const MAX_KG_PER_CARRIER = 30;

export type Orientation = { pitch: number; roll: number };

/** Rotate a local vector by roll (about Z) then pitch (about X) — same order as `entityCorners`. */
export function rotRP(v: Vec3, o: Orientation): Vec3 {
  const cr = dcos(o.roll), sr = dsin(o.roll), cp = dcos(o.pitch), sp = dsin(o.pitch);
  const X = v[0] * cr - v[1] * sr, Y = v[0] * sr + v[1] * cr, Z = v[2];
  return [X, Y * cp - Z * sp, Y * sp + Z * cp];
}

/** Local point → world point for an entity pose (yaw about +Y after roll/pitch). */
export function toWorld(pose: Pose, v: Vec3): Vec3 {
  const [X, Y, Z] = rotRP(v, { pitch: pose.pitch ?? 0, roll: pose.roll ?? 0 });
  const w = rot2([X, Z], pose.yaw);
  return [pose.p[0] + w[0], pose.p[1] + Y, pose.p[2] + w[1]];
}

