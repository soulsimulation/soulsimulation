// Body landmarks for hand points (ITEMS.md "Hand points"). A person's frame is their ground point
// `pose.p` (body axis, level height), forward f = (cos yaw, sin yaw) and right r = (−sin yaw, cos yaw)
// in (x, z); heights are above the ground point, lowered by `drop` while seated (SEAT_DROP). The numbers
// are engine/body/model.ts (BODY_MODEL, the one body model; BODY_MODEL.md) — this file only names the
// landmarks the item verbs use.

export { otherHand, sideOf, at, restHand, carryHand, type Hand, type BodyFrame } from '../body/model.ts';

/** Cubic ease (smoothstep). */
export const smooth = (k: number) => (k <= 0 ? 0 : k >= 1 ? 1 : k * k * (3 - 2 * k));
