// The indoor camera's numbers, and the small sums over them that the planner, Broadcast and its sequences do at every
// picture. The camera itself (interior.ts: which place in which room) is a file of its own and comes later
// (interior-load.ts): only types of it are imported here and by them, never the code.
import { DEG } from './planner/shots.ts';
import type { Vec3 } from './planner/subject.ts';

export const INTERIOR = {
  /** The cut inside is made when the forecast has the Soul in the room in `lead` seconds and still at `stay`. */
  lead: 0.75, stay: 1.25,
  /** A corner vantage: metres in from each wall (a fifth of the room's shorter side, between `tight` and `inset`; then
   *  `more` again where that has no room), under the ceiling by `under`, at most `height` over the floor and at least
   *  `low`; and no higher than looks down on the Soul's middle (`aim` over its feet) by `down`. */
  inset: 0.7, tight: 0.45, more: 0.5, under: 0.35, height: 2.3, low: 1.5, aim: 1.1, down: 20 * DEG,
  /** The camera needs `room` metres round it on the map, and stands at least `least` from the Soul (`leastSmall` in a
   *  room whose shorter side is under `smallSide` m), ideally `ideal` (at most a share of the room's diagonal). */
  room: 0.3, least: 1.8, leastSmall: 1.4, smallSide: 3.2, ideal: 4.5,
  /** A corner within `leaf` m of a doorway has the door's leaf in its foreground; `clutter`: less room than this at a
   *  Soul's middle height at the lens is furniture in the foreground. */
  leaf: 1.1, clutter: 0.45,
  /** The lens widens to at most `fov` degrees, so that a Soul takes about `fill` of the frame's height (`closeFill` in a
   *  close view, `doorFill` through a doorway); never tighter than `tightFov`, at most `zoom` degrees a second. */
  fov: 70, fill: 0.3, closeFill: 0.6, doorFill: 0.5, tightFov: 24, zoom: 5,
  /** In a large room the camera stands at most this far from the door. It is set down again in the same room when the
   *  Soul has been more than `away` from it, nearer than `near`, or out of its sight, for `lost` seconds: when the
   *  limiter has a cut, or the vantage has stood for `again` seconds. A Soul too near is answered only by a place at
   *  least `step` farther from it. */
  far: 8, away: 12, near: 1.4, step: 0.5, lost: 1.5, again: 8,
  /** Seconds a vantage stands before another room's takes over (so a hall, a stair and a landing crossed in a few
   *  seconds are not a cut each), and seconds the Soul is outside before the camera leaves. */
  gap: 3, out: 0.4,
  /** A room that gave no vantage is tried again after this long. */
  retry: 0.5,
  /** Stairs: a forecast that rises or falls `climb` m in `stay` seconds is on a flight (no cut ahead of it then). The
   *  Soul's room is the one that holds the point `mid` m over its feet; on a flight up `midUp`, down `midDown`: between
   *  two storeys 2.8 m apart it is upstairs from 1.25 m up (its head is through the floor above: later, the camera below
   *  looked up at that floor's underside for 2 s with nobody in sight) and downstairs from 1.9 m up on the way down
   *  (its legs are under that floor: later, the camera upstairs looked down at its own floor for 2 s). `climb` is
   *  under a slow stair's rise (a spiral's 0.32 m a second read as no flight at 0.4). */
  climb: 0.25, mid: 1, midUp: 1.25, midDown: 0.6,
  /** Settled: still `settle` s within `uses` m of the thing it has reserved (it sits, it uses it), or still `idle` s
   *  without one. The close view is cut to once then (keeping the limiter's spacing). It stands about `closeDists[0]` m
   *  from the Soul (tried in `closeDists`, nearer in a small room), at `closeTurns` from its front (profile only as a
   *  last resort), at `closeEye` over its feet, `leaf` from any doorway. */
  settle: 1.2, uses: 1.5, idle: 4, closeDists: [2.1, 1.8, 2.5, 1.6], closeTurns: [0, 25 * DEG, -25 * DEG, 45 * DEG, -45 * DEG, 70 * DEG, -70 * DEG], closeEye: 1.35,
  /** A hall: shorter side at least `hallSide` m and floor at least `hallArea` m². */
  hallSide: 7, hallArea: 70,
  /** A small room's views of a Soul on the move, in order of preference (C17 chooses by the reel). Doorway: stand-offs
   *  tried from the door, eye height. High: over the ceiling by `over`, as far off the Soul across the floor as looks
   *  down on its middle by `highDown` at most. */
  small: ['doorway', 'inside', 'high'] as ('doorway' | 'inside' | 'high')[], doorOut: [1.4, 2, 2.6, 3.2], doorEye: 1.55, over: 0.35, highDown: 45 * DEG,
  /** A small room's close hold: `nearDists` m from the Soul (the first is the liking, the last the least), at
   *  `nearTurns` from its front (three-quarter front first, profile last), `closeEye` over its feet, `nearWall` in from
   *  the room's walls and `nearClear` from what the map holds in the room at the lens. The Soul takes `nearFill` of the frame's height (more than all of it: head
   *  to knees), through a lens of at most `nearFov`. Nearer than `nearMin` the hold is too near and is set down again.
   *  A Soul headed for a thing in a small room is waited for `settleWait` seconds before a view on the move is taken. */
  nearDists: [1.2, 1.4, 1, 0.8], nearTurns: [35 * DEG, -35 * DEG, 15 * DEG, -15 * DEG, 55 * DEG, -55 * DEG, 0, 75 * DEG, -75 * DEG],
  nearWall: 0.3, nearClear: 0.12, nearFill: 1.3, nearFov: 75, nearMin: 0.8, settleWait: 6,
  /** The drawn scene is asked whether the camera still sees the Soul at most this often, seconds. */
  ask: 0.3,
  /** Floor sampled every `sample` m (coarser in big rooms, at most `samples` points), seen within `half` of the aim. */
  sample: 0.5, samples: 400, half: 50 * DEG,
  /** Broadcast indoors: the widest lens drawn (degrees tall); the lens's heights over the floor, in order; the distance
   *  past which farther is no better; at most `tries` places are looked from, each `apart` m from those that failed. A
   *  thing near the lens covers the shot when it stops more than `cover` of the lines to `coverTurns` by `coverTilts`
   *  round the lead.
   *  When the place is left: a walking Soul (`walker`: the share of its body in sight that is enough) out of sight for
   *  `gone` s, a still one for `lost`; a Soul nearer than `close` m (not in a tiny room) for `lost`; and with the
   *  limiter's count spent only one hidden for `long` s or too near for `tight`. A place left because it was blocked is
   *  not taken again for `stay` s, and one blocked within `twice` s of another is kept until the Soul has been hidden
   *  for `again` s (a thing moves to and fro there). A hidden Soul is then shown from a metre or more away from there,
   *  else from any place that shows it, tried `aside` m apart. A Soul seen from more than `back` off its front is given
   *  one place that shows its face when it has been still for `calm` s, or uses a thing.
   *  `steep`: a place from which it looks down more than `from` (at `aim` m over the floor) costs up to `cost`, all of it
   *  `over` that: doors and windows lean in such a view. A preference: the Soul's face counts for as much (a cost of 3 left
   *  more Souls half covered by a thing beside them).
   *  `large`: a Soul, the filmed one or another, fills the picture when it is nearer the lens than `near` m or takes more
   *  than `share` of the frame from under `near` + `gain` (a standing body, `radius` and `height` m). No place is taken where one does while another
   *  shows the lead, else the one with the least of it; and one that comes so near for over `wait` s (`long` with the
   *  limiter's count spent) is cut away from, at most once in `again` s, to a place it does not come near in the next `ahead` s of its known way.
   *  (`near`: at 1.45 m somebody seated is a head and a shoulder, #11164.) Such a place is `gain` m farther from
   *  everybody than that, so that no cut is made for a step to the side; in a room too small for it, `pass` m from
   *  everybody. Between `pass` and `near` only another than the lead who stays within `rest` m counts, not one who walks by. `behind`: what it costs there that somebody
   *  stands right before or behind the lead, the two within `apart` of each other as the camera sees them,
   *  or that no lens allowed indoors holds both.
   *  `size`: a standing person is meant to take at least `few` of the frame's height with one or two filmed, `many` with
   *  more (`fill` over that is what the lens is set for); a place where the lens that holds them all leaves the farthest
   *  smaller costs up to `cost`. `low`: what a thing on the map before the lead's feet or knees costs, each. */
  direct: { fov: 58, walker: 0.3, gone: 3, close: 1, tight: 2.5, long: 4, twice: 60, calm: 10, stay: 20, aside: 0.5, steep: { aim: 1.05, from: 15 * DEG, over: 5 * DEG, cost: 1 }, lead: 24, body: 9, lines: 30, first: 72, rest: 5, back: 100 * DEG, eyes: [1.55, 1.9], far: 5, tries: 10, apart: 0.8, large: { near: 1.6, share: 0.25, radius: 0.3, height: 1.75, wait: 1.5, again: 6, ahead: 2.5, gain: 0.4, pass: 1.4, rest: 0.3, behind: 1, apart: 10 * DEG }, size: { few: 0.4, many: 0.3, fill: 0.02, cost: 6, low: 0.4 }, cover: 0.2, coverTurns: [-20 * DEG, -10 * DEG, 0, 10 * DEG, 20 * DEG], coverTilts: [-10 * DEG, 0, 10 * DEG] },
};

/** What a place in a room costs when a picture was taken there a short while ago (used-places.ts), at least. */
export const OLD = 50;
/** #12126: what a face counts in a picture of several: whose line is on the screen now (`now`), who had one less than `turn` s ago (`last`: of two who talk by turns a side that shows both
 *  is worth more than one that shows the speaker alone), everybody else 1. */
export const VOICE = { now: 3, last: 2, turn: 20 };
/** The lens for a Soul `dist` metres away (degrees): it takes `fill` of the frame's height, between `tightFov` and
 *  `most` (`fov` without). */
export const lensFor = (dist: number, fill = INTERIOR.fill, most = INTERIOR.fov) => Math.max(INTERIOR.tightFov, Math.min(most, (2 * Math.atan(1.75 / (2 * fill * Math.max(0.6, dist)))) / DEG));

/** Broadcast: the share of the frame's height a standing person is meant to take, with `n` of them filmed. */
export const sizeFor = (n: number) => n > 2 ? INTERIOR.direct.size.many : INTERIOR.direct.size.few;
/** Broadcast: the lens (degrees tall) that holds `bodies` side by side from `e`, looking at their middle. */
export function spanLens(e: Vec3, bodies: readonly Vec3[], aspect: number): number {
  if (bodies.length < 2) return 0;
  let x = 0, z = 0, wide = 0;
  for (const b of bodies) { x += b[0] / bodies.length; z += b[2] / bodies.length; }
  const mid = Math.atan2(z - e[2], x - e[0]);
  for (const b of bodies) { const a = Math.atan2(b[2] - e[2], b[0] - e[0]) - mid, d = Math.hypot(b[0] - e[0], b[2] - e[2]); wide = Math.max(wide, Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) + Math.atan(0.35 / Math.max(0.6, d))); }
  return wide > 1.4 ? 170 : (2 * Math.atan(Math.tan(wide) / (aspect * 0.95))) / DEG;
}

/** Distance from (x, z) to the ring's outline. */
export function toEdge(ring: Float64Array, x: number, z: number): { d: number; k: number } {
  let d = Infinity, at = 0;
  for (let k = 0, n = ring.length; k < n; k += 2) {
    const ax = ring[k], az = ring[k + 1], bx = ring[(k + 2) % n], bz = ring[(k + 3) % n], dx = bx - ax, dz = bz - az, l2 = dx * dx + dz * dz;
    const u = l2 > 0 ? Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / l2)) : 0, e = Math.hypot(ax + dx * u - x, az + dz * u - z);
    if (e < d) { d = e; at = k; }
  }
  return { d, k: at };
}
