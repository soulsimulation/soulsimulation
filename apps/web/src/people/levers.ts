// #11068: two levers a driver swings to and fro by hand to drive a thing: a boat's oars, a hand car's bars. Each is a part of
// the thing with the role `lever` and a pivot of its own; the entry's contact point on it is where its hand goes. The part
// (apps/web/src/gen-mesh/rolling.ts) and the hand on it (`leverHands`) are turned by the one stroke worked out here, so a hand
// is where its grip is drawn. A listed stand-in (docs/architecture/people.md#stand-ins): the world says who drives, from where
// and whether the thing goes, not the stroke.
//
// The beat is the world's clock, and how far into the stroke the levers are follows from when the thing began to go and
// stopped: a replay, a seek and a page opened late draw the same stroke at the same moment. While the thing stands, the levers
// lie as they are built and the hands are free.

import type { Round } from '../things/round-thing.ts';

type P3 = readonly [number, number, number];
type Pair<T> = readonly [T, T];
/** The two levers of a thing, as built, in its own frame (m, its front +z): each its pivot and its hand's point; and whoever
 *  drives it, in the same frame: the ground point (x, height, z) and the way it faces, radians from +z toward +x. */
export type Levers = { at: Pair<Pair<P3>>; seat: readonly [number, number, number, number]; /** #11076: how thick the levers are where the hands hold them (radius, m) */ r?: number };
/** When the thing set out and, once it stands again, when it stopped, world µs; `from` 0: before anything known. */
export type Pulls = { from: number; to?: number };

/** One stroke, s; how long the thing goes before the hands go to the levers, s (a boat is a boat's width off its jetty before
 *  its oars go out); how long the hands take to them, and off, s; how long the levers then take from where they lie into the
 *  stroke, and back, s. */
const STROKE = 2, OFF = 0.5, HANDS_ON = 0.4, SWING = 1;
/** The middle of a grip's way, from straight in toward where the driver faces, how far it goes to either side of that, and how
 *  high it is (rad about the pivot) as it drives and on the way back: the far end is as much lower, in the water and over it. */
const MIDDLE = .5, REACH = .34, PULL = 0.42, BACK = 0.2;
/** #11169: a creator's levers may be longer, or turn further from the seat, than the library's: a grip goes at most this far to either
 *  side of the middle of its way, and this far before where the driver sits (or as far as it is built), m, so that the hands stay on it. */
const AMPLE = .16, FAR = .55;
const ease = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/** How far into the stroke the levers are at `timeUs`, and how far the hands have come to them (each 0 to 1): the hands go
 *  first and bring the levers in, and as the thing stands they lay them down and let go. */
export function strokeAt(pulls: Pulls, timeUs: number): { swing: number; hands: number } {
  const on = ((pulls.to ?? timeUs) - pulls.from) / 1e6, off = pulls.to === undefined ? 0 : (timeUs - pulls.to) / 1e6;
  return { swing: ease((on - OFF - HANDS_ON) / SWING) * (1 - ease(off / SWING)), hands: ease((on - OFF) / HANDS_ON) * (1 - ease((off - SWING) / HANDS_ON)) };
}

/** A turn, as the rows of its matrix. */
export type Turn3 = readonly [P3, P3, P3];
/** The turn of each lever about its pivot from where it is built, `swing` of the way into the stroke at world time `timeUs`;
 *  null for two whose pivots are not on either side of the middle. `faces`: which way the driver faces, 1 the thing's front, -1
 *  its back; the far ends go back through the water either way, so whoever faces the back pulls and the thing goes front first.
 *  `seat`: where along the thing the driver sits, when that bounds the stroke (m, its front +). */
export function leverTurns(at: Levers['at'], swing: number, timeUs: number, faces: 1 | -1 = 1, seat?: number): [Turn3, Turn3] | null {
  const across = at[1][0][0] - at[0][0][0]; if (Math.abs(across) < 0.01) return null;
  const beat = (timeUs / 1e6 % STROKE) / STROKE * Math.PI * 2;
  // forward in the first half, with the grips high: the far ends go back through the water
  const long = Math.max(...at.map(([p, g]) => Math.hypot(g[0] - p[0], g[2] - p[2]))), reach = Math.min(REACH, AMPLE / long);
  const most = seat === undefined ? 1 : Math.min(...at.map(([p, g]) => (Math.max(FAR, (g[2] - seat) * faces) - (p[2] - seat) * faces) / long)), middle = Math.min(MIDDLE, Math.max(-1.2, Math.asin(Math.max(-1, Math.min(1, most)))) - reach);
  const side = faces * middle - reach * Math.cos(beat), high = (PULL + BACK) / 2 + (PULL - BACK) / 2 * Math.tanh(3 * Math.sin(beat)) / Math.tanh(3);
  const turn = ([pivot, grip]: Pair<P3>, to: number): Turn3 => {
    const x = grip[0] - pivot[0], y = grip[1] - pivot[1], z = grip[2] - pivot[2], a0 = Math.atan2(z, x * to), h0 = Math.atan2(y, Math.hypot(x, z));
    // the frame of a lever whose grip is `a` round from straight in toward the front, and `h` up
    const frame = (a: number, h: number): Turn3 => { const [ca, sa, ch, sh] = [Math.cos(a), Math.sin(a), Math.cos(h), Math.sin(h)];
      return [[to * ca * ch, sh, sa * ch], [-to * sa, 0, ca], [-to * ca * sh, ch, -sa * sh]]; };
    const was = frame(a0, h0), is = frame(a0 + (side - a0) * swing, h0 + (high - h0) * swing);
    const row = (i: 0 | 1 | 2): P3 => { const e = (j: 0 | 1 | 2) => is[0][i] * was[0][j] + is[1][i] * was[1][j] + is[2][i] * was[2][j]; return [e(0), e(1), e(2)]; };
    return [row(0), row(1), row(2)];
  };
  const to = Math.sign(across);
  return [turn(at[0], to), turn(at[1], -to)];
}

/** The levers somebody swings now, by the page's id of their thing: written as its driver is posed, which is before the thing is
 *  drawn in the same frame, and read there; empty at the start of each frame. */
export const swungLevers = new Map<string, { pivots: Pair<P3>; turns: Pair<Turn3> }>();

/** The two hand targets (world m) of a body that drives a thing by its levers (`state.levers`), where the stroke has their grips,
 *  and how far the hands have come to them. Null for a body that swings none now. */
export function leverHands(state: Readonly<Record<string, unknown>>, timeUs: number, p: readonly number[], yaw: number, swung = swungLevers):
  { hands: { left: [number, number, number]; right: [number, number, number] }; carryWeight: number; rounds?: { left: Round; right: Round } } | null {
  const s = state.levers as (Levers & { pulls?: Pulls; until?: unknown }) | null | undefined;
  if (!s || !finite(s.pulls?.from) || !Array.isArray(s.at) || s.at.length !== 2 || !Array.isArray(s.seat) || s.seat.length !== 4 || !s.at.flat(2).every(finite) || !s.seat.every(finite)) return null;
  const { swing, hands } = strokeAt(s.pulls!, timeUs), up = finite(s.until) ? 1 - ease((timeUs - s.until) / 1e6 / HANDS_ON) : 1;
  const [x0, y0, z0, faces] = s.seat, [cf, sf, c, n] = [Math.cos(faces), Math.sin(faces), Math.cos(yaw), Math.sin(yaw)];
  // whoever sits with their back to the levers does not reach for them (a boat placed before its seat was turned)
  if (s.at.some(([, grip]) => (grip[0] - x0) * sf + (grip[2] - z0) * cf <= 0)) return null;
  const turns = leverTurns(s.at, swing * up, timeUs, cf < 0 ? -1 : 1, z0); if (!turns || hands * up <= 0) return null;
  if (typeof state.seatIn === 'string') swung.set(state.seatIn, { pivots: [s.at[0][0], s.at[1][0]], turns });
  const grips = s.at.map(([pivot, grip], i) => {
    const arm = [grip[0] - pivot[0], grip[1] - pivot[1], grip[2] - pivot[2]], of = (k: 0 | 1 | 2) => pivot[k] + turns[i][k][0] * arm[0] + turns[i][k][1] * arm[1] + turns[i][k][2] * arm[2];
    const x = of(0) - x0, z = of(2) - z0, ahead = x * sf + z * cf, right = z * sf - x * cf, at = [p[0] + c * ahead - n * right, p[1] + of(1) - y0, p[2] + n * ahead + c * right] as [number, number, number];
    // the lever runs from its grip to its pivot
    const dx = pivot[0] - of(0), dz = pivot[2] - of(2), da = dx * sf + dz * cf, dr = dz * sf - dx * cf, far = Math.hypot(...arm) || 1;
    return { right, at, round: { at, along: [(c * da - n * dr) / far, (pivot[1] - of(1)) / far, (n * da + c * dr) / far] as [number, number, number], r: s.r! } };
  }).sort((a, b) => a.right - b.right);
  return { hands: { left: grips[0].at, right: grips[1].at }, carryWeight: hands * up, ...(finite(s.r) ? { rounds: { left: grips[0].round, right: grips[1].round } } : {}) };
}
