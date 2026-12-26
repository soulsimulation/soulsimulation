// #11231: a rung thing is seen to move. What hangs on its rope (a part with the role `rope`: a wind chime's pendant) swings from the
// moment its sound is heard and comes to rest: a function of the world time shown, so live and looking back show the same.
import { v2History } from '../v2-engine/history.ts';
import { linkEnds } from './link-ends.ts';
import type { Struck } from './struck.ts';

/** The first swing's height (rad), one swing to and fro (s: what hangs 45 cm down), how fast it dies (s), and when it hangs still. */
const HIGH = .4, PERIOD = 1.35, DIES = 1.4, STILL = 5;
/** How far the rope is turned, `s` seconds after the stroke: away from the hand first. */
export function ropeSwing(s: number): number {
  return s <= 0 || s >= STILL ? 0 : HIGH * Math.sin(s / PERIOD * Math.PI * 2) * Math.exp(-s / DIES) * Math.min(1, STILL - s);
}

/** The strokes whose swing is under way at world time `now` (µs), the earlier first: the past's own and the live ones, since a kept
 *  window of the past may reach past a ring it was read before (struck.ts). */
export function swinging(now: number): Struck[] {
  const on = (s: Struck) => s.at < now && now - s.at < STILL * 1e6;
  return [...v2History()?.struck?.(now) ?? [], ...linkEnds()?.struck?.() ?? []].filter(on).sort((a, b) => a.at - b.at);
}
