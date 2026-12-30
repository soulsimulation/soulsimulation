// #12026: where on a thing whoever plays it by hand has its hands: the place the thing's entry names, from where the body is.
import { instrumentOf, type Plays } from './take-bodies.ts';

/** #12026: a place a thing's entry names to be touched at: in the world, mm like the samples; how many times its kind's size the thing is; and
 *  the way its width runs (radians, atan2(dz, dx)). */
export type PlayedAt = { at: readonly [number, number, number]; size: number; along: number };
/** #12026: where a thing `size` times its kind's is touched by its entry's `points`, as it stands in the world (`w`: mm times 1000; `rotate`: a
 *  place about it, turned as it is). Of a thing that is not there, nowhere. */
export function placesOf<Q>(w: { p: readonly number[]; q: Q } | null | undefined, rotate: (q: Q, at: [number, number, number]) => number[], size: number, points: Iterable<{ role: string; at: readonly number[] }>): PlayedAt[] {
  if (!w) return [];
  const [x, , z] = rotate(w.q, [1, 0, 0]), along = Math.atan2(z, x), k = 1000 * size;
  return [...points].filter((p) => p.role === 'contact').map(({ at: [a, b, c] }) => { const [i, j, l] = rotate(w.q, [a * k, b * k, c * k]); return { at: [(w.p[0] + i) / 1000, (w.p[1] + j) / 1000, (w.p[2] + l) / 1000], size, along }; });
}
/** How far before a body, and to its side, a place it plays at can be, m; and how far askew to the thing it can stand and still play along it. */
const BEFORE = 1.2, BESIDE = 0.8, ASKEW = 0.6;
/** #12026: where whoever stands or sits at `p` (mm), facing `heading`, plays: the nearest such place before it, looked at square to the thing's width,
 *  m from its ground point: how far ahead, how high, how far to its right; the thing's size; and how far square is from `heading`, to the right. Null
 *  with none in reach. */
export function handsAt(places: readonly PlayedAt[], p: readonly number[], heading: number): [number, number, number, number, number] | null {
  const mil = (x: number) => Math.round(x * 1000) / 1000;
  const near = places.map(({ at, size, along }): [number, number, number, number, number] => {
    const off = along + Math.PI / 2 - heading, turn = off - Math.PI * Math.round(off / Math.PI), askew = Math.abs(turn) > ASKEW ? 0 : turn;
    const [c, n] = [Math.cos(heading + askew), Math.sin(heading + askew)], [x, y, z] = at.map((q, i) => (q - p[i]) / 1000);
    return [mil(c * x + n * z), mil(y), mil(c * z - n * x), size, mil(askew)];
  }).filter(([ahead, up, right]) => ahead > 0 && ahead < BEFORE && up > 0 && Math.abs(right) < BESIDE);
  return near.sort((a, b) => Math.hypot(a[0], a[2]) - Math.hypot(b[0], b[2]))[0] ?? null;
}
/** How long after the last note its place is still said, µs: a little more than the hands take to come away (PIANO_FADE). */
const LETS_GO = 1_000_000;
/** #12026: where the hands of whoever plays by the record at `t`, or did until just before, go (`handsAt`). */
export function playedAt(plays: readonly Plays[] | undefined, t: number, p: readonly number[], heading: number): ReturnType<typeof handsAt> {
  let last: Plays | undefined, over = Infinity;
  for (const q of plays ?? []) { if (q.at > t) break; if (q.hands) [last, over] = [q, Infinity]; else if (over === Infinity) over = q.at; }
  return last && t - over < LETS_GO ? handsAt(last.hands!(t), p, heading) : null;
}
/** The instrument the body plays by the world's record at `t`, or null. What is in its hand comes first (takes.ts): that is drawn there
 *  (#11483). One the page has no pose for (a creator's harp) is played with both hands at it, as keys are (#12009). */
export function soloAt(plays: readonly Plays[] | undefined, t: number): string | null {
  let kind: string | null = null;
  for (const p of plays ?? []) { if (p.at > t) break; kind = p.kind; }
  return kind && (instrumentOf(kind) ?? 'piano');
}
