// What flat piece a hand is on: read from the shape a thing's entry draws (as round-thing.ts reads the round ones), so that a hand
// which holds the thing up from below can lie flat under it (hands-under.ts). No kind is named.

type P3 = [number, number, number];
/** A flat piece at a hand, in the thing's frame, mm: the middle of its thickness where a whole palm has room, the way out of its broad face
 *  (length 1; the other face is the opposite way), and half its thickness. */
export type Plate = { at: P3; out: P3; half: number };
/** The underside of a flat piece at a hand, in the world, m: where a palm has room on it, the way down out of it, and how much of the
 *  hand's place it says (0 to 1: less while a hand comes over from another load). */
export type Under = { at: P3; down: P3; k: number };
export type Unders = { left?: Under | null; right?: Under | null };
type Shape = { kind?: unknown; at?: unknown; size?: unknown; pitch?: unknown; yaw?: unknown; roll?: unknown; scale?: unknown };

/** The thickest flat piece, and the narrowest: a hand closes round anything narrower, mm. */
const THICKEST = 60, NARROWEST = 200;
/** How far the hand's point may be from the piece, and how far in from its edge the middle of a palm has room, mm. */
const NEAR = 20, IN = 90;
/** Half a hand's thickness, mm: that much under the piece has to be free. */
const PALM = 20;
const three = (v: unknown): v is P3 => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const clamp = (v: number, to: number) => Math.max(-to, Math.min(to, v));

/** A box's middle, half sizes and own axes in the thing's frame, as the page turns it (gen-mesh/kit.mesh.ts: yaw, then pitch, then roll). */
function boxOf(s: Shape | null): { c: P3; half: P3; axes: [P3, P3, P3] } | null {
  if (!s || s.kind !== 'box' && s.kind !== 'rbox' || s.scale !== undefined || !three(s.at) || !three(s.size)) return null;
  const [p, y, l] = [s.pitch, s.yaw, s.roll].map((v) => num(v) / 180_000 * Math.PI), [cp, sp, cy, sy, cl, sl] = [Math.cos(p), Math.sin(p), Math.cos(y), Math.sin(y), Math.cos(l), Math.sin(l)];
  return { c: s.at, half: s.size.map((v) => v / 2) as P3, axes: [[cy * cl + sy * sp * sl, cp * sl, cy * sp * sl - sy * cl], [sy * sp * cl - cy * sl, cp * cl, cy * sp * cl + sy * sl], [sy * cp, -sp, cy * cp]] };
}
const into = (b: NonNullable<ReturnType<typeof boxOf>>, p: readonly number[]) => b.axes.map((a) => a[0] * (p[0] - b.c[0]) + a[1] * (p[1] - b.c[1]) + a[2] * (p[2] - b.c[2])) as P3;

/** The flat piece of an entry's shape that a hand at `at` (mm, the thing's frame) is on, at its place nearest to there with room for a palm;
 *  null where the hand is on anything else, or where something is in the way on either of its faces. */
export function plateAt(shapes: unknown, at: readonly number[]): Plate | null {
  const boxes = (Array.isArray(shapes) ? shapes as (Shape | null)[] : []).flatMap((s) => boxOf(s) ?? []);
  let on: (typeof boxes)[number] | null = null, far = NEAR;
  for (const b of boxes) { const d = into(b, at), off = Math.hypot(...d.map((v, i) => v - clamp(v, b.half[i]))); if (off < far || off === far && !on) { far = off; on = b; } }
  if (!on) return null;
  const { c, half, axes } = on, thin = half.indexOf(Math.min(...half));
  if (half[thin] * 2 > THICKEST || half.some((h, i) => i !== thin && h * 2 < NARROWEST)) return null;
  const d = into(on, at).map((v, i) => i === thin ? 0 : clamp(v, half[i] - IN)), mid = c.map((v, k) => v + axes[0][k] * d[0] + axes[1][k] * d[1] + axes[2][k] * d[2]) as P3, out = axes[thin];
  const free = (way: number) => { const p = mid.map((v, k) => v + out[k] * way * (half[thin] + PALM)); return !boxes.some((b) => b !== on && into(b, p).every((v, i) => Math.abs(v) < b.half[i])); };
  return free(1) && free(-1) ? { at: mid, out, half: half[thin] } : null;
}

/** That piece's underside where the thing is now: `place` puts a point of the thing's frame (mm) in the world (m). */
export function underOf(plate: Plate, place: (p: P3) => readonly number[], k = 1): Under {
  const mid = place(plate.at), end = place(plate.at.map((v, i) => v + plate.out[i] * 1000) as P3), n = end.map((v, i) => v - mid[i]), way = n[1] > 0 ? -1 : 1, long = Math.hypot(...n) || 1;
  const down = n.map((v) => v / long * way) as P3;
  return { at: mid.map((v, i) => v + down[i] * plate.half / 1000) as P3, down, k };
}

/** A hand on its way from one load to the next, `u` of the way there. */
export function underBetween(a: Under | null, b: Under | null, u: number): Under | null {
  if (!a || !b) return a ? { ...a, k: a.k * (1 - u) } : b && { ...b, k: b.k * u };
  const mix = (p: P3, q: P3) => p.map((v, i) => v + (q[i] - v) * u) as P3, down = mix(a.down, b.down), long = Math.hypot(...down) || 1;
  return { at: mix(a.at, b.at), down: down.map((v) => v / long) as P3, k: a.k + (b.k - a.k) * u };
}
