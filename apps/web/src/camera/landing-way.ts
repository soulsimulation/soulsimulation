// #10950: the way of a landing's eye and view through the air. Apart from the choice of the place (landing.ts), which loads later (#11039).
import type { V3 } from './place-shot.ts';
export type Mut3 = [number, number, number];

export const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
export const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

/** Seconds in the air, for `metres` of way. */
export const flightSeconds = (metres: number) => 0.8 + 0.8 * clamp((metres - 15) / 105, 0, 1);
const ease = (t: number) => { const k = clamp(t, 0, 1); return k * k * (3 - 2 * k); };
/** Where the eye is at `t` (0..1) of its way: the height first by `lead` (1: a straight line). */
export function along(from: V3, to: V3, t: number, lead: number): Mut3 {
  const k = ease(t), y = ease(t * lead); return [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * y, from[2] + (to[2] - from[2]) * k];
}
/** The view at `t`: the heading turns all the way, the pitch comes up in the second half. */
export function viewAlong(from: { yaw: number; pitch: number }, to: { yaw: number; pitch: number }, t: number) {
  return { yaw: from.yaw + wrap(to.yaw - from.yaw) * ease(t), pitch: from.pitch + (to.pitch - from.pitch) * ease((t - 0.35) / 0.65) };
}
