// The floor the world lays along the line of a thing that is walked above the ground (#11070, `sim::decks`: a bridge, a
// pier, a raised path), as the page draws it: the planks a body stands on, not a deck reckoned here a second time.
import type { Plank } from '../gen-mesh/planks.ts';

/** The field that marks such a floor (`sim::decks::F_LAID`). */
const F_LAID = 171;
type Floor = { fields?: Record<number, unknown>; surfaces?: [number, number[][]][] };

/** Whether a node is such a floor. */
export const isLaid = (n: Floor | undefined): boolean => !!n?.surfaces?.length && !!n.fields?.[F_LAID];

/** Its planks in the world's metres, whole mm, in turn from the first end, from where the floor lies (`placedOf`). One
 *  that is tilted has none: the world lays none for a tilted thing. */
export function planksOf(n: Floor, to: { p: readonly number[]; yaw: number; tilt?: unknown } | null): Plank[] | undefined {
  if (!to || to.tilt || !isLaid(n)) return undefined;
  const [px, py, pz] = to.p, c = Math.cos(to.yaw), s = Math.sin(to.yaw), mm = (v: number) => Math.round(v * 1000) / 1000;
  const planks = n.surfaces!.map(([y, ring]): Plank => ({ y: mm(py + y / 1000), ring: ring.map(([x, z]) => [mm(px + (x * c + z * s) / 1000), mm(pz + (z * c - x * s) / 1000)]) }));
  return planks.every((k) => k.ring.length === 4) ? planks : undefined;
}
