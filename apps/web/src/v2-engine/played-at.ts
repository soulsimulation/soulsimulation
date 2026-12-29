// #12026: where on a thing whoever plays it by hand has its hands: the place the thing's entry names, from where the body is.
import type { Plays } from './take-bodies.ts';

/** #12026: a place a thing's entry names to be touched at: in the world, mm like the samples, and how many times its kind's size the thing is. */
export type PlayedAt = { at: readonly [number, number, number]; size: number };
/** How far before a body, and to its side, a place it plays at can be, m. */
const BEFORE = 1.2, BESIDE = 0.8;
/** #12026: where whoever stands or sits at `p` (mm), facing `heading`, plays: the nearest such place before it, m from its ground point: how far
 *  ahead, how high, how far to its right, and the thing's size; null with none in reach. */
export function handsAt(places: readonly PlayedAt[], p: readonly number[], heading: number): [number, number, number, number] | null {
  const [c, n] = [Math.cos(heading), Math.sin(heading)], mm = (x: number) => Math.round(x) / 1000;
  const near = places.map(({ at, size }) => { const [x, y, z] = at.map((q, i) => q - p[i]); return [mm(c * x + n * z), mm(y), mm(c * z - n * x), size] as [number, number, number, number]; })
    .filter(([ahead, up, right]) => ahead > 0 && ahead < BEFORE && up > 0 && Math.abs(right) < BESIDE);
  return near.sort((a, b) => Math.hypot(a[0], a[2]) - Math.hypot(b[0], b[2]))[0] ?? null;
}
/** #12026: where the hands of whoever plays by the record at `t` go (`handsAt`). */
export function playedAt(plays: readonly Plays[] | undefined, t: number, p: readonly number[], heading: number): ReturnType<typeof handsAt> {
  let now: Plays | undefined;
  for (const q of plays ?? []) { if (q.at > t) break; now = q; }
  return handsAt(now?.hands?.(t) ?? [], p, heading);
}
