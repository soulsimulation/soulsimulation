// #11076: what is round where a hand is: read from the shape a thing's entry draws, so that a hand on it can lie across it and
// close (hand-round.ts). No kind is named.

type P3 = [number, number, number];
/** A round thing where a hand is on it: the point of its middle line, the way it runs there (length 1), and how thick it is
 *  (radius). */
export type Round = { at: P3; along: P3; r: number };
type Shape = { kind?: unknown; at?: unknown; r?: unknown; r2?: unknown; h?: unknown; pitch?: unknown; yaw?: unknown; roll?: unknown; scale?: unknown; arc?: unknown };

/** #4932: how far a driver's hands are apart on what it steers by, m. A listed stand-in: an entry names one point for both. */
export const STEERING_HANDS = 0.4;
/** The thickest thing a hand closes round, and how far from the hand's point it may be, both mm (radius; to the middle line). */
const THICKEST = 40, NEAR = 80;
const three = (v: unknown): v is P3 => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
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
