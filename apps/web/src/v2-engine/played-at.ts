// #12026: where on a thing whoever plays it by hand has its hands: the place the thing's entry names, from where the body is.
import type { Does, PlayedHand, PlayedHands } from '../../../../mars/viewer/app/engine-view/played-hands.ts';
import { instrumentOf, type Plays } from './take-bodies.ts';

/** #12026: a place a thing's entry names to be touched at: in the world, mm like the samples; how many times its kind's size the thing is; and
 *  the way its width runs (radians, atan2(dz, dx)). */
export type PlayedAt = { at: readonly [number, number, number]; size: number; along: number; /** #12041: what the entry says a hand does there */ plays?: string };
/** #12026: where a thing `size` times its kind's is touched by its entry's `points`, as it stands in the world (`w`: mm times 1000; `rotate`: a
 *  place about it, turned as it is). Of a thing that is not there, nowhere. */
export function placesOf<Q>(w: { p: readonly number[]; q: Q } | null | undefined, rotate: (q: Q, at: [number, number, number]) => number[], size: number, points: Iterable<{ role: string; at: readonly number[]; plays?: string }>): PlayedAt[] {
  if (!w) return [];
  const [x, , z] = rotate(w.q, [1, 0, 0]), along = Math.atan2(z, x), k = 1000 * size;
  return [...points].filter((p) => p.role === 'contact').map(({ at: [a, b, c], plays }) => { const [i, j, l] = rotate(w.q, [a * k, b * k, c * k]); return { at: [(w.p[0] + i) / 1000, (w.p[1] + j) / 1000, (w.p[2] + l) / 1000], size, along, ...(plays && { plays }) }; });
}
const mil = (x: number) => Math.round(x * 1000) / 1000;
/** Two hands at one place are this far to its sides, at the thing's own size, m; and how far behind its own middle a hand still plays. */
const APART = 0.09, BEHIND = -0.2;
/** #12041: where the left and the right hand of whoever is at `p` (mm), facing `heading`, go, m from its ground point, and what each does there, as the thing's
 *  entry says it (`plays`): the nearest two such places in reach, the left hand at the one further left, or both at the only one. Null with none. */
function ownHands(places: readonly PlayedAt[], p: readonly number[], heading: number): PlayedHands | null {
  const [c, n] = [Math.cos(heading), Math.sin(heading)], near = places.filter((q) => q.plays).map((q): PlayedHand => {
    const [x, y, z] = q.at.map((v, k) => (v - p[k]) / 1000);
    return [mil(c * x + n * z), mil(y), mil(c * z - n * x), q.plays as Does];
  }).filter(([ahead, up, right]) => ahead > BEHIND && ahead < BEFORE && up > 0 && Math.abs(right) < BESIDE).sort((a, b) => Math.hypot(a[0], a[2]) - Math.hypot(b[0], b[2]));
  const [a, b] = near; if (!a) return null;
  if (!b) { const [ahead, up, right, plays] = a, off = APART * places[0].size; return [[ahead, up, mil(right - off), plays], [ahead, up, mil(right + off), plays]]; }
  return (Math.abs(a[2] - b[2]) < 0.03 ? a[3] === 'hold' : a[2] < b[2]) ? [a, b] : [b, a]; // (of two one above the other the left hand has the neck)
}
/** How far before a body, and to its side, a place it plays at can be, m; and how far askew to the thing it can stand and still play along it. */
const BEFORE = 1.2, BESIDE = 0.8, ASKEW = 0.6;
/** #12026: where whoever stands or sits at `p` (mm), facing `heading`, plays: the nearest such place before it, looked at square to the thing's width,
 *  m from its ground point: how far ahead, how high, how far to its right; the thing's size; and how far square is from `heading`, to the right. Null
 *  with none in reach. #12041: where the entry says what each hand does, that instead (`ownHands`). */
export function handsAt(places: readonly PlayedAt[], p: readonly number[], heading: number): [number, number, number, number, number, PlayedHands?] | null {
  const own = ownHands(places, p, heading); if (own) return [0, 0, 0, places[0].size, 0, own];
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
