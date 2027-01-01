// #11076: what is round where a hand is: read from the shape a thing's entry draws, so that a hand on it can lie across it and
// close (hand-round.ts). No kind is named.

type P3 = [number, number, number];
/** A round thing where a hand is on it: the point of its middle line, the way it runs there (length 1), and how thick it is
 *  (radius). */
export type Round = { at: P3; along: P3; r: number };
type Shape = { kind?: unknown; role?: unknown; at?: unknown; r?: unknown; r2?: unknown; h?: unknown; pitch?: unknown; yaw?: unknown; roll?: unknown; scale?: unknown; arc?: unknown };

/** #4932: how far a driver's hands are apart on what it steers by, m. A listed stand-in: an entry names one point for both. */
export const STEERING_HANDS = 0.4;
/** The thickest thing a hand closes round, and how far from the hand's point it may be, both mm (radius; to the middle line). */
const THICKEST = 40, NEAR = 80;
export const three = (v: unknown): v is P3 => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

/** The round piece of an entry's shape at `at` (mm, the thing's frame): the nearest bar (`cyl`) or rim (`torus`, `ring`) that a
 *  hand closes round, at its point nearest to there; null where there is none. */
export function roundAt(shapes: unknown, at: readonly number[]): Round | null {
  let best: Round | null = null, far = NEAR;
  for (const s of Array.isArray(shapes) ? shapes as (Shape | null)[] : []) {
    if (!s || !three(s.at) || s.scale !== undefined || typeof s.r !== 'number') continue;
    const rim = s.kind === 'torus' || s.kind === 'ring'; if (s.arc !== undefined && !rim) continue;
    const r = rim ? s.r2 : s.kind === 'cyl' && (s.r2 === undefined || s.r2 === s.r) ? s.r : null;
    if (typeof r !== 'number' || !(r > 0) || r > THICKEST) continue;
    // the piece's own axes in the thing's frame, as the page turns it (gen-mesh/kit.mesh.ts: yaw, then pitch, then roll)
    const [p, y, l] = [s.pitch, s.yaw, s.roll].map((v) => num(v) / 180_000 * Math.PI), [cp, sp, cy, sy, cl, sl] = [Math.cos(p), Math.sin(p), Math.cos(y), Math.sin(y), Math.cos(l), Math.sin(l)];
    const X: P3 = [cy * cl + sy * sp * sl, cp * sl, cy * sp * sl - sy * cl], Y: P3 = [sy * sp * cl - cy * sl, cp * cl, cy * sp * cl + sy * sl], Z: P3 = [sy * cp, -sp, cy * cp];
    const d = at.map((v, i) => v - (s.at as P3)[i]), dot = (a: P3) => a[0] * d[0] + a[1] * d[1] + a[2] * d[2], mix = (a: P3, u: number, b: P3, v: number) => [0, 1, 2].map((i) => a[i] * u + b[i] * v) as P3;
    let on: P3, along: P3;
    if (rim) {
      // a torus stands as it is built, a ring lies flat
      const [A, B] = s.kind === 'torus' ? [X, Y] : s.arc === undefined ? [Z, X] : [X, Z], u = dot(A), v = dot(B), n = Math.hypot(u, v); if (n < 1) continue;
      let [c, t] = [u / n, v / n];
      if (s.arc !== undefined) { // #12300: part of a rim (a handle's loop) is round as far as it is drawn: from its first end, `arc` on
        const arc = num(s.arc) / 180_000 * Math.PI, a = (Math.atan2(v, u) + 2 * Math.PI) % (2 * Math.PI), by = a <= arc ? a : a - arc < 2 * Math.PI - a ? arc : 0;
        c = Math.cos(by); t = Math.sin(by);
      }
      on = mix(A, c * s.r, B, t * s.r); along = mix(A, -t, B, c);
    } else { const h = num(s.h) / 2; along = Y; on = mix(Y, Math.max(-h, Math.min(h, dot(Y))), Y, 0); }
    const off = Math.hypot(...on.map((v, i) => v - d[i])); if (off >= far) continue;
    far = off; best = { at: on.map((v, i) => v + (s.at as P3)[i]) as P3, along, r };
  }
  return best;
}

// #12300: where whoever sits in a place holds on: a merry-go-round's pole, a see-saw's handle, a swing's ropes. The entry says
// it: two `contact` points, one to each side of the sitter's middle as they face out of that place, over the seat and within
// an arm of it, each on something round that its shape draws and a hand closes round. No kind is named. What is rowed has its
// hands' points on its levers (people/levers.ts) and is left to them.
type Hold = { role?: unknown; at_mm?: unknown; plays?: unknown };
type Holds = { /** the middle between the two, mm in the thing's own frame */ holds: number[]; /** the left hand's and the right's */ rounds: [Round, Round]; rider: true };
/** How far before the seat's middle and to its side a hold may be, mm; and how near a lever's middle a point is that lever's. */
const AHEAD = 750, ASIDE = 500, HIGH = 1000, ON_LEVER = 60;

/** The two holds of a place to sit for one (an entry's slot); null where the entry names none. */
export function seatHolds(entry: unknown, slot: { posture?: unknown; most?: unknown; at_mm?: unknown; yaw_mdeg?: unknown }): Holds | null {
  const at = slot.at_mm; if (slot.posture !== 'sit' || (slot.most ?? 1) !== 1 || !three(at)) return null;
  const e = entry as { points?: Record<string, Hold>; looks?: { shape?: { shapes?: unknown } } }, shapes = e.looks?.shape?.shapes;
  if (!Array.isArray(shapes) || !e.points) return null;
  const a = num(slot.yaw_mdeg) / 180_000 * Math.PI, c = Math.cos(a), n = Math.sin(a), left: number[][] = [], right: number[][] = [];
  for (const p of Object.values(e.points)) {
    if (p?.role !== 'contact' || p.plays || !three(p.at_mm)) continue;
    const x = p.at_mm[0] - at[0], z = p.at_mm[2] - at[2], up = p.at_mm[1] - at[1], ahead = x * n + z * c, aside = x * c - z * n;
    if (up <= 0 || up > HIGH || ahead < 0 || ahead > AHEAD || Math.abs(aside) > ASIDE || Math.abs(aside) < 1) continue;
    if (shapes.some((s: Shape | null) => s?.role === 'lever' && three(s.at) && Math.hypot(...s.at.map((v, i) => v - (p.at_mm as number[])[i])) <= ON_LEVER)) continue;
    (aside > 0 ? left : right).push(p.at_mm);
  }
  if (left.length !== 1 || right.length !== 1) return null;
  const on = [roundAt(shapes, left[0]), roundAt(shapes, right[0])];
  return on[0] && on[1] ? { holds: left[0].map((v, i) => (v + right[0][i]) / 2), rounds: [on[0], on[1]], rider: true } : null;
}
