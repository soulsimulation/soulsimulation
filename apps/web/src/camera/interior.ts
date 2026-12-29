// Camera C11 (#5351) and C16 (#5356), tracking #5340 §4.9: going indoors. When the followed Soul goes into a room the
// camera is set down inside it, by a cut, at one steady place (a vantage), and turns to follow from there; it never
// passes through a wall to get in. When the Soul leaves, the planner cuts back to an outdoor shot.
// Plain data over the space map's room table and cells: no page, no three.js, no clock.
//
// Vantages (C16), computed once per room and cached (`RoomPlans`; a room is planned again when the map's tiles under it
// are rebuilt, as an edit of its building does):
// - **corners**: each corner of the room's own outline, set in from both walls, under the ceiling;
// - **doors**: the room's doorways (the map's DOOR cells along its outline), and a spot just outside each, looking in.
//   (Windows are not on the map, so there are no window spots.)
// Each is scored once on the share of the room's floor it sees within a lens's width (`Spot.floor`).
//
// Which vantage (`RoomPlans.choose`): the one that sees where the Soul is going (the thing it has reserved, when the
// page says and that thing is in the room: `Interior.goal`; else the farthest point of its forecast in the room) and
// the door it comes in by, from the side it will face, with the floor share, the distance and no door leaf or furniture
// at the lens. Entering cuts to it before the Soul is in, so the Soul walks into the shot. Inside, the camera only turns
// and changes its lens slowly; it is set down somewhere else only by a cut, and only when the Soul has stayed hidden
// (or too far, or too near) for `lost` seconds, or once when it settles (below).
//
// **A closer indoor view** (the owner's notes at Gate A): when the Soul settles in a room (still for `settle` s: it
// sits, or uses a thing), the camera is cut once to `closeView`: about 2 m from the Soul, at eye level, on its face side
// (within 45° of the way it faces), with a tighter lens (`fill` `close`), and held there steadily until the Soul moves
// out of its sight. `closeView(map, room, feet, front)` is exported: C15 and C17 may offer the same shot elsewhere.
//
// Sizes of room (by the shorter side of its outline and its floor area, measured on Eden: see the PR):
// - a **hall** (`hall`): the entry vantage is cut to as in any room, and once it loses the Soul the ordinary shots
//   take over inside (the planner's own scoring, with the walls on the map);
// - a **small** room (no corner stands far enough from the Soul to see it: a kitchen 2.2 m by 2.7 m, a stair tower
//   whose corners its flights fill). The owner's notes at Gate A and after it:
//   - when the Soul **settles** there (sits, uses a thing), `nearView`: a close, steady hold at eye level on its face
//     side (three-quarter front first), as far off as the room gives between 0.8 and 1.4 m, with a wider lens (to
//     75°), and held: the camera only turns. A Soul that goes into a small room for a thing in it is not cut to on
//     the way: one cut, when it has settled, to that view;
//   - while it **moves about** there, in order: `doorwayView` (from just outside a door, where the drawn scene shows
//     the Soul through it), `insideView` (an eye-level hold from the best place inside, however near), and last
//     `highView` (from just over the room's ceiling with the roof hidden), which is never taken looking down more than
//     45°, under another storey, or past a thing hung from the ceiling. `?camera-small=high` on the page puts the high
//     view first, for a reel variant. Where none stands, the camera keeps the shot it has.
//   The map's half-metre cells (one span each, a thin wall a whole cell) leave almost nothing of such a room free, so
//   here a place is tested against the room's own outline and the drawn scene (`RoomPlans.look`, the planner's probe)
//   where the page gives one, and against the map only away from the walls.
//
// **Storeys.** The map holds no floor between storeys (a cell has one span), so a look up a stairwell reads clear on
// it. A room's floor between the camera and the Soul hides it here (`floorBetween`). On a flight up the Soul's room
// is the upper one once its head is through that floor (`midUp`), on a flight down the lower one once its legs are
// under it (`midDown`): the floor it goes to is cut to as the Soul comes into its sight (not as the flight starts:
// the camera then stood upstairs for seconds with nobody in sight).
//
// **Broadcast** (`Interior.direct`; Follow never sets it). A room is filmed from about eye height, from the place in it
// that stands far from its Souls on their face side and shows their bodies in the drawn scene with nothing large near
// the lens (`RoomPlans.bodyView`), through a lens of at most `INTERIOR.direct.fov`; that is asked again while the camera
// stands there, and a place the stage says is covered (planner.ts `screened`, `avoiding`) is given up for another in the
// same room, under the same spacing of cuts. Where no such place stands the views above are taken.
//
// Which room: the room that holds the subject's centre on the map (space-map.ts `roomAt`, the rooms' own outlines: so
// imported buildings with room data are covered as generated ones are), and, a little before it is in, the room its
// forecast enters and stays in.
import { ownRect } from '@souls/ground/cells';
import { BLOCKED, CELL, DOOR, inRing, N, TILE, type Rooms, type Tile, type TileUpdate } from './space-map/space-map.ts';
import { DEG, type Shot, type Space } from './planner/shots.ts';
import { STEP, type Subject, type Vec3 } from './planner/subject.ts';
import { bodyPoints, EMPTY } from '../broadcast-empty.ts';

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
   *  smaller costs up to `cost`. `low`: what a thing on the map before the lead's feet or knees costs, each.
   *  `other` (#10945): several who are at something are shown from another side once the picture has stood `after` s, or `soon` s, once, when the Soul counts as covered or things near the
   *  lens take more than `much` of it (`before`: asked along `rows` by `columns` of the picture). The other side is `apart` or more round them; of `tries` places, `step` m from each other,
   *  that show the lead the one with the most faces (`faces`) and the least before it (`cost` for a whole picture of it); one with more than `much`
   *  before it, and no less than now, is none, and the camera stays. A new lead in the picture already is not cut to for a place less than `like`
   *  round them and less than `size` times as far or as near: that would be the same picture again.
   *  Lines of sight: a look at the lead asks at most `lead`, at another body `body`; a search asks at most `lines` a
   *  frame, `first` in the one frame that has no shot to keep, and one that found nothing is made again after `rest` s. */
  direct: { fov: 58, walker: 0.3, gone: 3, close: 1, tight: 2.5, long: 4, twice: 60, calm: 10, stay: 20, aside: 0.5, steep: { aim: 1.05, from: 15 * DEG, over: 5 * DEG, cost: 1 }, lead: 24, body: 9, lines: 30, first: 72, rest: 5, back: 100 * DEG, eyes: [1.55, 1.9], far: 5, tries: 10, apart: 0.8, large: { near: 1.6, share: 0.25, radius: 0.3, height: 1.75, wait: 1.5, again: 6, ahead: 2.5, gain: 0.4, pass: 1.4, rest: 0.3, behind: 1, apart: 10 * DEG }, size: { few: 0.4, many: 0.3, fill: 0.02, cost: 6, low: 0.4 }, cover: 0.2, coverTurns: [-20 * DEG, -10 * DEG, 0, 10 * DEG, 20 * DEG], coverTilts: [-10 * DEG, 0, 10 * DEG],
    other: { after: 20, soon: 8, much: 0.12, apart: 60 * DEG, faces: 1.5, cost: 8, tries: 8, step: 1.5, rows: [-0.7, 0, 0.7], columns: [-0.9, -0.6, -0.3, 0, 0.3, 0.6, 0.9], like: 30 * DEG, size: 1.4 } },
};
/** Broadcast's subject this frame: where its bodies stand (feet, the lead first), the places it is not filmed from, and the
 *  lens on screen (degrees tall) with the frame's width over its height. */
export type Direct = { bodies: readonly Vec3[]; avoid: readonly { x: number; y: number; z: number; r: number }[]; lens?: number; aspect?: number; /** #11216: the picture from this place has gone bad (planner.ts `KEEP`). */ stray?: boolean;
  /** #10945: how long the picture has stood, where several are at something; and which way they face (flat x, z, yaw, weight). */ stood?: number; faces?: readonly number[] };

/** The room table, its lookup and its cells (space-map.ts SpaceMap has them all). */
export type RoomMap = Space & {
  rooms: Rooms; roomAt(x: number, y: number, z: number): number; tileAt(tx: number, tz: number): Tile | undefined;
  watchers?: ((u: TileUpdate) => void)[];
};
/** Whether the drawn scene has a clear line between two points (the planner's probe: the page casts a ray). */
export type Look = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => boolean;
/** A doorway of a room: its middle and the way into the room. */
export type Door = { x: number; z: number; nx: number; nz: number };
/** A vantage: where (x, z; its height is set for the Soul when chosen), of what kind, the share of floor it sees, the
 *  room round it and how near a doorway it stands. */
export type Spot = { x: number; z: number; kind: 'corner' | 'door'; floor: number; clear: number; leaf: number };
/** #10945: another side is looked for than the one the camera at `from` films those round `mid` (x, z) from, whose `faces` (flat x, z, yaw, weight)
 *  count; `much`: how much things near the lens take of the picture there. */
export type Side = { from: Vec3; mid: readonly [number, number]; faces: readonly number[]; much: number; hidden: boolean };
export type RoomPlan = {
  ring: Float64Array; y0: number; y1: number; roof: number;
  /** Middle, area (m²), shorter side of the outline's box (m). */
  cx: number; cz: number; area: number; short: number;
  size: 'tiny' | 'room' | 'hall';
  doors: Door[]; spots: Spot[];
};
/** What a chosen vantage is: the shot, the lens's fill and (a close hold in a small room) its widest lens. `near` is
 *  the eye-level hold in a small room, close or as far as it gives. */
export type Vantage = { shot: Shot; fill: number; wide?: number; kind: 'corner' | 'door' | 'close' | 'near' | 'doorway' | 'high' };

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

/** Metres across the floor from `e` to the nearest of `bodies` (flat x, y, z) on the storey at `y`. */
const apartFrom = (e: Vec3, bodies: readonly number[], y: number): number => {
  let d = Infinity;
  for (let k = 0; k < bodies.length; k += 3) if (Math.abs(bodies[k + 1] - y) < 1) d = Math.min(d, Math.hypot(e[0] - bodies[k], e[2] - bodies[k + 2]));
  return d;
};
const hold = (p: Vec3, at: Vec3, fill: number, kind: Vantage['kind'], wide?: number): Vantage => {
  const dist = Math.max(wide ? 0.6 : 1, Math.hypot(p[0] - at[0], p[2] - at[2]));
  return { shot: { kind: 'hold', az: 0, frame: 0, dist, height: p[1] - at[1], fov: lensFor(Math.hypot(p[0] - at[0], p[1] - at[1] - 1, p[2] - at[2]), fill, wide), anchor: p }, fill, kind, ...(wide ? { wide } : {}) };
};
/** Broadcast: heights of the lead's legs (m) that a table or a bench before it hides. */
const LOW = [0.2, 0.7];
const sees = (m: Space, p: Vec3, x: number, y: number, z: number) => m.sight(p[0], p[1], p[2], x, y, z) !== BLOCKED;

/** Planned rooms, cached by room index; a room's plan is dropped when the tiles under it are rebuilt. */
export class RoomPlans {
  private readonly cache = new Map<number, RoomPlan | null>();
  readonly map: RoomMap;
  /** The drawn scene's word on a line of sight, where the page gives one (the planner hands its probe over). */
  look: Look | null = null;
  constructor(map: RoomMap) {
    this.map = map;
    map.watchers?.push((u) => {
      if (u.rooms) { this.cache.clear(); return; }
      for (const [i, p] of this.cache) if (!p || u.tiles.some((t) => p.ring.length && overlaps(p.ring, t.tx, t.tz))) this.cache.delete(i);
    });
  }
  /** The plan of room `i` (null without a usable outline). */
  of(i: number): RoomPlan | null {
    let p = this.cache.get(i);
    if (p === undefined || (p && p.ring !== this.map.rooms.rings[i])) { p = planRoom(this.map, i); this.cache.set(i, p); }
    return p;
  }

  /** The best vantage in room `i` for a Soul headed for `target` (feet), coming in by `entry` (or null), facing `front`
   *  (radians, or null). Null when no corner or door spot of the room sees it from far enough (a tiny room). */
  choose(i: number, target: Vec3, entry: Vec3 | null, front: number | null): Vantage | null {
    const p = this.of(i);
    if (!p) return null;
    const I = INTERIOR, m = this.map, most = Math.min(I.height, p.y1 - p.y0 - I.under);
    const least = p.short < I.smallSide ? I.leastSmall : I.least, ideal = Math.max(least, Math.min(I.ideal, 0.6 * Math.hypot(p.short, p.area / Math.max(1, p.short))));
    const list: { e: Vec3; score: number; seen: boolean }[] = [];
    for (const s of p.spots) {
      if (s.kind !== 'corner') continue;
      let x = s.x, z = s.z;
      const d0 = Math.hypot(x - target[0], z - target[2]);
      if (d0 > I.far) { x = target[0] + ((x - target[0]) * I.far) / d0; z = target[2] + ((z - target[2]) * I.far) / d0; }
      const d = Math.min(d0, I.far);
      if (d < least || !inRing(p.ring, x, z)) continue;
      const e: Vec3 = [x, p.y0 + Math.max(I.low, Math.min(most, I.aim + Math.tan(I.down) * d)), z];
      // (the map's word on the line to the Soul's head; where the page gives the drawn scene's, that decides below: a
      // stair's or a lamp's cell, one span from floor to top, closes lines on the map that are open)
      const seen = sees(m, e, target[0], target[1] + 1.5, target[2]);
      if (m.clearance(e[0], e[1], e[2], 1) < I.room || (!seen && !this.look)) continue;
      let score = s.floor + (sees(m, e, target[0], target[1] + 0.8, target[2]) ? 0.3 : 0) - 0.12 * Math.abs(d - ideal);
      if (entry) score += sees(m, e, entry[0], entry[1] + 1.5, entry[2]) ? 0.6 : 0;
      if (front !== null) score += 0.5 * Math.cos(Math.atan2(z - target[2], x - target[0]) - front);
      if (s.leaf < I.leaf) score -= 0.6;
      if (s.clear < I.clutter) score -= 0.4;
      list.push({ e, score, seen });
    }
    if (!list.length) return null;
    list.sort((a, b) => b.score - a.score);
    // the best corner the drawn scene agrees with, where the page gives its word (an open door leaf is not on the map:
    // one stood before a corner's lens and hid a Soul for 3 s); where it agrees with none, the map's best
    const dx = (e: Vec3) => target[0] - e[0], dz = (e: Vec3) => target[2] - e[2];
    const clear = (e: Vec3) => { const u = Math.max(0.1, 1 - 0.3 / (Math.hypot(dx(e), dz(e)) || 1)); return this.look!(e[0], e[1], e[2], e[0] + dx(e) * u, e[1] + (target[1] + 1.5 - e[1]) * u, e[2] + dz(e) * u); };
    const pick = (this.look ? list.slice(0, 6).find((c) => clear(c.e)) : null) ?? list.find((c) => c.seen);
    return pick ? hold(pick.e, target, I.fill, 'corner') : null;
  }

  /** Whether a room's floor lies between the camera at `e` and the point (x, y, z): another storey's, which the map
   *  does not hold (one span a cell), so a look up or down a stairwell reads clear on it. */
  floorBetween(e: Vec3, x: number, y: number, z: number): boolean {
    const m = this.map, t = m.tileAt(Math.floor(x / TILE), Math.floor(z / TILE));
    if (!t || Math.abs(y - e[1]) < 0.4) return false;
    const lo = Math.min(e[1], y) + 0.2, hi = Math.max(e[1], y) - 0.2;
    for (let n = 0; n < t.rooms.length; n++) {
      const i = t.rooms[n], f = m.rooms.y0[i];
      if (f <= lo || f >= hi) continue;
      const u = (f - e[1]) / (y - e[1]);
      if (inRing(m.rooms.rings[i], e[0] + (x - e[0]) * u, e[2] + (z - e[2]) * u)) return true;
    }
    return false;
  }

  /** Whether a camera at `e` shows a Soul standing at `feet`, at each of `heights` over them: no floor between, and
   *  the drawn scene's word where the page gives one (to a point `shy` short of the Soul, which is in that scene
   *  itself), else the map's. */
  shows(e: Vec3, feet: Vec3, heights: readonly number[] = [1.5]): boolean {
    const dx = feet[0] - e[0], dz = feet[2] - e[2], flat = Math.hypot(dx, dz), u = flat > 1e-6 ? Math.max(0.1, 1 - 0.3 / flat) : 0;
    for (const h of heights) {
      const y = feet[1] + h;
      if (this.floorBetween(e, feet[0], y, feet[2])) return false;
      if (this.look ? !this.look(e[0], e[1], e[2], e[0] + dx * u, e[1] + (y - e[1]) * u, e[2] + dz * u) : !sees(this.map, e, feet[0], y, feet[2])) return false;
    }
    return true;
  }

  /** Broadcast: the lines of sight asked this frame, and the most a search may bring them to (`Interior.update` sets both). */
  spent = 0; most = Infinity;
  private line(e: Vec3, x: number, y: number, z: number): boolean { this.spent++; return this.look ? this.look(e[0], e[1], e[2], x, y, z) : sees(this.map, e, x, y, z); }

  /** Broadcast: how large the Souls at `bodies` (flat x, y, z) stand before a camera at `e` that looks at `to` (feet): the
   *  most of the picture one of them takes, whether one is too large (`large`), and the nearest that is nearer than `near`. */
  large(e: Vec3, to: Vec3, bodies: readonly number[], lens = INTERIOR.direct.fov, aspect = 1.78, near = INTERIOR.direct.large.near): { share: number; too: boolean; by: Vec3 | null } {
    const L = INTERIOR.direct.large, half = Math.tan((lens * DEG) / 2), turn = Math.atan2(to[2] - e[2], to[0] - e[0]), tilt = Math.atan2(to[1] + 1.2 - e[1], Math.hypot(to[0] - e[0], to[2] - e[2]) || 1e-6);
    let share = 0, too = false, by: Vec3 | null = null, least = near;
    for (let k = 0; k < bodies.length; k += 3) {
      if (Math.abs(bodies[k + 1] - to[1]) > 1.5) continue;
      const d = Math.hypot(bodies[k] - e[0], bodies[k + 2] - e[2]), a = Math.atan2(bodies[k + 2] - e[2], bodies[k] - e[0]) - turn, along = d * Math.cos(a), side = d * Math.sin(a);
      if (along < 0.1) continue;
      const clip = (lo: number, hi: number) => Math.max(0, Math.min(1, hi) - Math.max(-1, lo)) / 2, up = (y: number) => Math.tan(Math.atan2(y - e[1], along) - tilt) / half;
      const n = clip((side - L.radius) / (along * half * aspect), (side + L.radius) / (along * half * aspect)) * clip(up(bodies[k + 1]), up(bodies[k + 1] + L.height));
      share = Math.max(share, n);
      // (a close from farther off is large by its lens, as asked: no other place is needed for that)
      if (n > L.share && d < L.near + L.gain || n > 0 && d < near) too = true;
      if (n > 0 && d < least) { least = d; by = [bodies[k], bodies[k + 1], bodies[k + 2]]; }
    }
    return { share, too, by };
  }

  /** Broadcast: whether a camera at `e` in room plan `p` shows the body at `b` (feet): `least` of its points in clear
   *  sight (broadcast-empty.ts `bodyPoints`; a point is looked at to just short of the body, as `shows` does), and
   *  (`near`) no large thing of the room near the lens before it. It stops asking once it knows. */
  open(p: RoomPlan, e: Vec3, b: Vec3, least = EMPTY.clear, near = true): boolean {
    if (this.floorBetween(e, b[0], b[1] + 1.5, b[2])) return false;
    const u = Math.max(0.1, 1 - 0.3 / (Math.hypot(b[0] - e[0], b[2] - e[2]) || 1)), points = bodyPoints(b, 1.75, e);
    let need = Math.ceil(least * points.length - 1e-9);
    for (const [k, [x, y, z]] of points.entries()) {
      if (need <= 0) break;
      if (need > points.length - k) return false;
      if (this.line(e, e[0] + (x - e[0]) * u, e[1] + (y - e[1]) * u, e[2] + (z - e[2]) * u)) need--;
    }
    return need <= 0 && !(near && this.covered(p, e, b));
  }
  /** Whether a thing of the room stands large before the lens at `e`, in the nearer part of the way to a body at `b`
   *  (the room's own walls, floor and ceiling are none: a line ends short of them). */
  private covered(p: RoomPlan, e: Vec3, b: Vec3): boolean {
    const I = INTERIOR.direct, d = Math.hypot(b[0] - e[0], b[2] - e[2]), turn = Math.atan2(b[2] - e[2], b[0] - e[0]), tilt = Math.atan2(b[1] + 1.2 - e[1], d);
    let hit = 0;
    for (const a of I.coverTurns) for (const c of I.coverTilts) for (let r = Math.min(EMPTY.short * d, d - 0.4); r > 0.2; r -= 0.2) {
      const x = e[0] + Math.cos(turn + a) * r, y = e[1] + Math.tan(tilt + c) * r, z = e[2] + Math.sin(turn + a) * r;
      if (y < p.y0 + 0.1 || y > p.y1 - 0.1 || !inRing(p.ring, x, z) || toEdge(p.ring, x, z).d < 0.15) continue;
      if (!this.line(e, x, y, z) && ++hit > I.cover * I.coverTurns.length * I.coverTilts.length) return true;
      break;
    }
    return false;
  }

  /** Broadcast (#10945): of those `faces` (flat x, z, yaw, weight; feet at `y`) the share a camera at `e` sees from three-quarter front on, one in profile a half, one hidden not at all. */
  private facesSeen(e: Vec3, y: number, faces: readonly number[]): number {
    let n = 0;
    for (let k = 0; k < faces.length; k += 4) {
      const x = faces[k], z = faces[k + 1], u = Math.max(0.1, 1 - 0.3 / (Math.hypot(x - e[0], z - e[2]) || 1)), on = Math.max(0, Math.min(1, 0.5 + 0.8 * Math.cos(Math.atan2(e[2] - z, e[0] - x) - faces[k + 2])));
      if (on && this.line(e, e[0] + (x - e[0]) * u, e[1] + (y + 1.5 - e[1]) * u, e[2] + (z - e[2]) * u)) n += on;
    }
    return (4 * n) / faces.length;
  }
  /** Broadcast (#10945): how much of the picture from `e` to `b` (feet) through a lens of `lens` degrees things of room `p` take that stand in the nearer half of the way. */
  before(p: RoomPlan, e: Vec3, b: Vec3, lens: number, aspect: number): number {
    const O = INTERIOR.direct.other, d = Math.hypot(b[0] - e[0], b[2] - e[2]), turn = Math.atan2(b[2] - e[2], b[0] - e[0]), tilt = Math.atan2(b[1] + 1.2 - e[1], d), half = Math.tan((lens * DEG) / 2);
    let hit = 0;
    for (const v of O.rows) for (const h of O.columns) {
      const a = turn + Math.atan(h * half * aspect), c = Math.tan(tilt + Math.atan(v * half)), ca = Math.cos(a), sa = Math.sin(a);
      for (let r = d / 2; r > 0.2; r -= 0.2) {
        const x = e[0] + ca * r, y = e[1] + c * r, z = e[2] + sa * r;
        if (y < p.y0 + 0.1 || y > p.y1 - 0.1 || !inRing(p.ring, x, z) || toEdge(p.ring, x, z).d < 0.15) continue;
        if (!this.line(e, x, y, z)) hit++;
        break;
      }
    }
    return hit / (O.rows.length * O.columns.length);
  }

  /** Broadcast: the place at about eye height in room `i` for Souls at `bodies` (feet, the lead first): far from the
   *  lead but not so far that they stand small (`size`), on its face side (`front`, or null), in sight of where it comes in (`entry`, or null) and out of its way,
   *  clear of door leaves and furniture, of `others` (flat x, y, z) and of the places to `avoid`; the best that shows
   *  every body, else the lead with the most of them, left in `out.best` (null when no place shows the lead). For a lead
   *  hidden from the camera at `from` (or null), where no such place is, any that shows it: nearer, or beside a thing.
   *  A place where a Soul fills the picture (`large`) comes after all others, and with `clear`
   *  (the lead's way ahead) not at all, nor one it is about to fill.
   *  With `side` only places on another side than the one filmed from now, and of several that show the lead the best (INTERIOR.direct.other).
   *  It stops (`yield`) before a body whose lines would pass `most` this frame, and goes on from there when asked again. */
  *bodyView(i: number, bodies: readonly Vec3[], entry: Vec3 | null, front: number | null, avoid: Direct['avoid'], others: readonly number[], out: { best: Vantage | null }, from: Vec3 | null = null, clear: readonly number[] | null = null, aspect = 1.78, side: Side | null = null): Generator<undefined, void, unknown> {
    const p = this.of(i), I = INTERIOR, D = I.direct, lead = bodies[0], all = [...bodies.flat(), ...others];
    if (!p) return;
    const least = p.size === 'tiny' ? I.nearMin : I.leastSmall, spots: [number, number, number][] = p.spots.filter((s) => s.kind === 'corner').map((s) => [s.x, s.z, 0.25]);
    let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity;
    for (let k = 0; k < p.ring.length; k += 2) { x0 = Math.min(x0, p.ring[k]); x1 = Math.max(x1, p.ring[k]); z0 = Math.min(z0, p.ring[k + 1]); z1 = Math.max(z1, p.ring[k + 1]); }
    const step = Math.max(0.4, Math.sqrt(p.area / 200)), S = D.size, tall = sizeFor(bodies.length), fill = tall + S.fill;
    for (let x = x0 + step / 2; x < x1; x += step) for (let z = z0 + step / 2; z < z1; z += step) spots.push([x, z, 0]);
    for (const [eye, any] of [...D.eyes.map((h) => [h, false] as const), ...(from ? D.eyes.map((h) => [h, true] as const) : [])]) {
      const y = Math.min(p.y0 + eye, p.y1 - I.under), nearest = any ? I.nearMin : least;
      if (any) {
        // (the camera's own place shows it, past a thing by the lens: no worse place instead)
        while (this.spent + D.lead > this.most) yield;
        if (this.open(p, from!, lead, EMPTY.clear, false)) return;
      }
      const list: { e: Vec3; score: number; share: number }[] = [];
      for (const [x, z, bonus] of spots) {
        const d = Math.hypot(x - lead[0], z - lead[2]);
        if (d < nearest || bodies.some((b) => Math.hypot(x - b[0], z - b[2]) < nearest) || !this.stands(p, x, y, z)) continue;
        if (from && Math.hypot(x - from[0], z - from[2]) < (any ? D.aside : 1.01)) continue;
        if (!any && avoid.some((a) => Math.hypot(x - a.x, y - a.y, z - a.z) < a.r)) continue;
        if (side && Math.cos(Math.atan2(z - side.mid[1], x - side.mid[0]) - Math.atan2(side.from[2] - side.mid[1], side.from[0] - side.mid[0])) > Math.cos(D.other.apart)) continue;
        let near = false;
        for (let k = 0; k < others.length; k += 3) near ||= Math.hypot(x - others[k], z - others[k + 2]) < 0.9 && Math.abs(others[k + 1] - p.y0) < 1;
        if (near) continue;
        const e: Vec3 = [x, y, z], apart = apartFrom(e, all, p.y0);
        // (with `clear`: a place `gain` farther than `near` from everybody first, then, in a small room, one at `pass`)
        const close = clear ? D.large.pass : D.large.near, big = this.large(e, lead, all, D.fov, 1.78, close), share = big.too || apart < D.large.near + (clear ? D.large.gain : 0) ? 0.01 + big.share : 0;
        if (clear && (big.too || apart < close || this.large(e, lead, clear, D.fov, 1.78, share ? close : D.large.near).too)) continue;
        let score = bonus + 0.3 * Math.min(d, D.far) - D.steep.cost * Math.min(1, Math.max(0, Math.atan2(y - p.y0 - D.steep.aim, d) - D.steep.from) / D.steep.over);
        // (how large the farthest of them stands, through the lens that holds them all; what stands before their legs)
        const span = spanLens(e, bodies, aspect), lens = Math.min(D.fov, Math.max(lensFor(d, fill, D.fov), span)), far = Math.max(...bodies.map((b) => Math.hypot(x - b[0], z - b[2])));
        score -= S.cost * Math.max(0, 1 - 1.75 / (2 * far * Math.tan((lens * DEG) / 2)) / tall);
        for (const h of LOW) if (!sees(this.map, e, lead[0], lead[1] + h, lead[2])) score -= S.low;
        // (from three-quarter front on, no face is better than another; profile and back lose to it)
        if (front !== null) score += 1.2 * Math.min(0.64, Math.cos(Math.atan2(z - lead[2], x - lead[0]) - front));
        if (clear && span > D.fov) score -= D.large.behind;
        if (clear) for (let k = 3; k < all.length; k += 3) {
          const turn = Math.atan2(all[k + 2] - z, all[k] - x) - Math.atan2(lead[2] - z, lead[0] - x);
          if (Math.abs(all[k + 1] - p.y0) < 1 && Math.cos(turn) > Math.cos(D.large.apart)) { score -= D.large.behind; break; }
        }
        if (entry) {
          const wx = lead[0] - entry[0], wz = lead[2] - entry[2], u = Math.max(0, Math.min(1, ((x - entry[0]) * wx + (z - entry[2]) * wz) / (wx * wx + wz * wz || 1)));
          if (Math.hypot(entry[0] + wx * u - x, entry[2] + wz * u - z) < 0.8) continue;
          if (sees(this.map, e, entry[0], entry[1] + 1.5, entry[2])) score += 0.4;
        }
        if (p.doors.some((o) => Math.hypot(o.x - x, o.z - z) < I.leaf)) score -= 0.6;
        if (this.map.clearance(x, p.y0 + 0.9, z, 1) < I.room) score -= 0.3;
        list.push({ e, score, share });
      }
      list.sort((a, b) => a.share - b.share || b.score - a.score);
      let failed: Vec3[] = [], most = 0, last = 0, tried = 0, top = -Infinity;
      for (const { e, share, score } of side ? list : []) {
        // (one a Soul fills is no other side; each place looked from is `step` from the last ones)
        if (share || tried >= D.other.tries) break;
        if (failed.some((f) => Math.hypot(f[0] - e[0], f[2] - e[2]) < D.other.step)) continue;
        failed.push(e); tried++;
        while (this.spent + D.lead > this.most) yield;
        // (a covered place only in exchange for another: from a clear one it would be left again as hidden)
        if (!this.open(p, e, lead, EMPTY.clear, !side!.hidden)) continue;
        while (this.spent + D.other.rows.length * D.other.columns.length + side!.faces.length / 4 > this.most) yield;
        const d = Math.hypot(e[0] - lead[0], e[2] - lead[2]), much = this.before(p, e, lead, Math.min(D.fov, Math.max(lensFor(d, fill, D.fov), spanLens(e, bodies, aspect))), aspect), worth = score + D.other.faces * this.facesSeen(e, lead[1], side!.faces) - D.other.cost * much;
        if (much > D.other.much && much >= side!.much || worth <= top) continue;
        top = worth; out.best = hold(e, lead, fill, 'corner');
      }
      if (side) { if (out.best) return; continue; }
      for (const { e, share } of list) {
        // (the places a Soul fills come last, with tries of their own)
        if (share && !last) { if (most) break; failed = []; last = share; }
        if (!any && failed.length >= D.tries) { if (share) break; continue; }
        if (failed.some((f) => Math.hypot(f[0] - e[0], f[2] - e[2]) < (any ? D.aside : D.apart))) continue;
        let n = 0;
        for (const [k, b] of bodies.entries()) {
          while (this.spent + (k ? D.body : D.lead) > this.most) yield;
          if (this.open(p, e, b, EMPTY.clear, !k && !any)) n++; else if (!k) break;
          if (n > most) { most = n; out.best = p.size === 'tiny' ? hold(e, lead, I.fill, 'near', I.nearFov) : hold(e, lead, fill, 'corner'); }
        }
        if (n === bodies.length) return;
        failed.push(e);
      }
      if (most) return;
    }
  }

  /** The best corner for `target`; where none sees it (a place under a stair, behind a thing) and the room is not a
   *  small one, the best for the room's middle. */
  corner(i: number, target: Vec3, entry: Vec3 | null, front: number | null): Vantage | null {
    const p = this.of(i);
    return this.choose(i, target, entry, front) ?? (p && p.size !== 'tiny' ? this.choose(i, [p.cx, p.y0, p.cz], entry, null) : null);
  }

  /** Whether a lens may stand at (x, y, z) in room plan `p`: inside its outline, `nearWall` from its walls, and
   *  `nearClear` from what the map holds in the room at that height. */
  private stands(p: RoomPlan, x: number, y: number, z: number): boolean {
    const I = INTERIOR;
    if (!inRing(p.ring, x, z)) return false;
    if (toEdge(p.ring, x, z).d < I.nearWall) return false;
    if (this.map.clearance(x, y, z, 0.5) >= I.nearClear) return true;
    // something on the map at the lens: a wall's own cell (a thin wall is a whole cell there: the cell that holds the
    // room's outline) is no thing in the room; a stair, a cupboard is
    for (const [ox, oz] of [[0, 0], [I.nearClear, 0], [-I.nearClear, 0], [0, I.nearClear], [0, -I.nearClear]]) {
      const cx = (Math.floor((x + ox) / CELL) + 0.5) * CELL, cz = (Math.floor((z + oz) / CELL) + 0.5) * CELL;
      if (this.map.clearance(cx, y, cz, 0.1) <= 0 && toEdge(p.ring, cx, cz).d > CELL * 0.75) return false;
    }
    return true;
  }

  /** A small room's view of a Soul on the move there, by `INTERIOR.small`'s order (or `order`). */
  small(i: number, target: Vec3, entry: Vec3 | null, front: number | null, order = INTERIOR.small, central = false, soul: Vec3 | null = null): Vantage | null {
    for (const k of order) {
      const v = k === 'doorway' ? this.doorwayView(i, target, entry, front) : k === 'inside' ? this.insideView(i, target, entry, front, central) : this.highView(i, target, front, soul);
      if (v) return v;
    }
    return null;
  }

  /** A close, steady hold at eye level on a Soul settled at `feet` facing `front` in room `i`: on its face side
   *  (three-quarter front first, profile last), as far as the room gives between the last and the first of `nearDists`.
   *  `seated`: its head is a seated one. `from`: where the camera is now: of two like places, the one on its side of
   *  the Soul's front (a cut that stays on one side of the way it faces; and a Soul sat by a table turns its head to
   *  it, which the camera that watched it sit down is likelier to be on the side of). Null where no such place shows it. */
  nearView(i: number, feet: Vec3, front: number, seated = false, from: Vec3 | null = null): Vantage | null {
    const p = this.of(i), I = INTERIOR;
    if (!p) return null;
    const y = Math.min(feet[1] + I.closeEye, p.y1 - 0.25), list: { e: Vec3; score: number }[] = [];
    const side = from ? Math.sin(Math.atan2(from[2] - feet[2], from[0] - feet[0]) - front) : 0;
    for (const turn of I.nearTurns) for (const d of I.nearDists) {
      const x = feet[0] + Math.cos(front + turn) * d, z = feet[2] + Math.sin(front + turn) * d;
      if (!this.stands(p, x, y, z)) continue;
      const off = Math.abs(turn);
      list.push({ e: [x, y, z], score: -1.2 * Math.abs(off - I.nearTurns[0]) - 0.6 * Math.max(0, off - 50 * DEG) - 0.6 * Math.abs(d - I.nearDists[0]) + 0.3 * Math.min(0.6, toEdge(p.ring, x, z).d) + (side * turn > 0 ? 0.15 : 0) });
    }
    list.sort((a, b) => b.score - a.score);
    for (const c of list.slice(0, 14)) if (this.shows(c.e, feet, seated ? [1.2, 0.95] : [1.5, 1.15])) return hold(c.e, feet, I.nearFill, 'near', I.nearFov);
    return null;
  }

  /** An eye-level hold from the best place inside room `i` for a Soul on the move at (or headed for) `target`: as far
   *  from it as the room gives (however near, down to `nearMin`), ahead of it as it comes from `entry` or on its face
   *  side (`front`), so it comes toward the lens. `central`: the place nearest the room's middle first (a floor the
   *  Soul comes up or down to: where on it is not known). */
  insideView(i: number, target: Vec3, entry: Vec3 | null, front: number | null, central = false): Vantage | null {
    const p = this.of(i), I = INTERIOR;
    if (!p) return null;
    const y = Math.min(p.y0 + I.doorEye - 0.1, p.y1 - 0.25), list: { e: Vec3; score: number }[] = [];
    let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity;
    for (let k = 0; k < p.ring.length; k += 2) { x0 = Math.min(x0, p.ring[k]); x1 = Math.max(x1, p.ring[k]); z0 = Math.min(z0, p.ring[k + 1]); z1 = Math.max(z1, p.ring[k + 1]); }
    const step = Math.max(0.25, Math.sqrt(p.area / 300)), way = entry ? Math.atan2(target[2] - entry[2], target[0] - entry[0]) : null;
    for (let x = x0 + step / 2; x < x1; x += step) for (let z = z0 + step / 2; z < z1; z += step) {
      const d = Math.hypot(x - target[0], z - target[2]);
      if (d < I.nearMin || !this.stands(p, x, y, z)) continue;
      const b = Math.atan2(z - target[2], x - target[0]);
      let score = Math.min(d, 2.5) / 2.5 - (central ? 0.5 * Math.hypot(x - p.cx, z - p.cz) : 0);
      // (far counts for more than dead ahead: the Soul goes on past where its forecast ends, and a place that was ahead
      // of it and 1.2 m off stood 0.8 m behind its head once it sat down)
      if (way !== null && Math.hypot(target[0] - entry![0], target[2] - entry![2]) > 0.5) score += 0.15 * Math.cos(b - way);
      else if (front !== null) score += 0.15 * Math.cos(b - front);
      list.push({ e: [x, y, z], score });
    }
    list.sort((a, b) => b.score - a.score);
    for (const c of list.slice(0, 14)) if (this.shows(c.e, target, [1.5, 1.1])) return hold(c.e, target, I.fill, 'near', I.nearFov);
    return null;
  }

  /** From just outside a doorway of room `i`, on the line from the Soul through the door, as near as shows it. Not
   *  the door it comes in by (`entry`), nor one behind the way it goes or faces (`front`): from there it is seen from
   *  behind, walking away. */
  doorwayView(i: number, target: Vec3, entry: Vec3 | null = null, front: number | null = null): Vantage | null {
    const p = this.of(i), m = this.map, I = INTERIOR;
    if (!p) return null;
    const doors = [...p.doors].sort((a, b) => Math.hypot(a.x - target[0], a.z - target[2]) - Math.hypot(b.x - target[0], b.z - target[2]));
    for (const d of doors) {
      if (entry && Math.hypot(d.x - entry[0], d.z - entry[2]) < 1.5) continue;
      if (front !== null && Math.cos(Math.atan2(d.z - target[2], d.x - target[0]) - front) < Math.cos(100 * DEG)) continue;
      let ux = d.x - target[0], uz = d.z - target[2];
      const l = Math.hypot(ux, uz);
      // the line from the Soul through the door, bent toward the door's own way out when it meets it at a slant
      ux = l > 1e-6 ? ux / l : -d.nx; uz = l > 1e-6 ? uz / l : -d.nz;
      if (ux * -d.nx + uz * -d.nz < 0.5) { ux = (ux - d.nx) / 2; uz = (uz - d.nz) / 2; const k = Math.hypot(ux, uz) || 1; ux /= k; uz /= k; }
      for (const out of I.doorOut) {
        const x = d.x + ux * out, z = d.z + uz * out;
        if (inRing(p.ring, x, z)) continue;
        const r = m.roomAt(x, p.y0 + 1, z), g = r ? m.rooms.y0[r] : m.groundAt(x, z), e: Vec3 = [x, g + I.doorEye, z];
        // (a doorway is marked on the map through every storey: only where the ground outside is at this room's floor)
        if (Math.abs(g - p.y0) > 0.6 || m.clearance(e[0], e[1], e[2], 1) < I.room) continue;
        // (the drawn scene's word where there is one: a door the page draws shut, or its open leaf, is not on the map)
        if (this.shows(e, target, [1.5, 0.9])) return hold(e, target, I.doorFill, 'doorway');
      }
    }
    return null;
  }

  /** From just over room `i`'s ceiling and under its roof, off the Soul across the floor (face side first). The last
   *  resort: never looking down on the Soul's middle by more than `highDown`, never under another storey (its floor
   *  would stand between), never past a thing hung from the ceiling (the drawn scene's word, from under the ceiling). */
  highView(i: number, target: Vec3, front: number | null, soul: Vec3 | null = null): Vantage | null {
    const p = this.of(i), m = this.map, I = INTERIOR;
    if (!p || p.roof - p.y1 < 2 * I.over) return null;
    const y = p.y1 + I.over, f = front ?? Math.atan2(p.cz - target[2], p.cx - target[0]), off = (y - target[1] - I.aim) / Math.tan(I.highDown);
    const t = m.tileAt(Math.floor(target[0] / TILE), Math.floor(target[2] / TILE));
    const under = (x: number, z: number) => { if (t) for (let n = 0; n < t.rooms.length; n++) { const r = t.rooms[n], f0 = m.rooms.y0[r]; if (f0 > p.y1 - 0.3 && f0 < p.roof + 0.3 && r !== i && inRing(m.rooms.rings[r], x, z)) return true; } return false; };
    if (under(target[0], target[2])) return null;
    for (const turn of [0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, Math.PI]) {
      const x = target[0] + Math.cos(f + turn) * off, z = target[2] + Math.sin(f + turn) * off;
      if (!inRing(p.ring, x, z) || under(x, z)) continue;
      // (nor steeply on the Soul where it is now, when that is elsewhere in the room)
      if (soul && Math.abs(soul[1] - target[1]) < 0.5 && Math.hypot(x - soul[0], z - soul[2]) < off - 0.05) continue;
      // the roof and the ceiling over the camera are not drawn: the look from just under the ceiling stands in (to a
      // seated head: lower, a chair's own cell blocks the line on the map)
      const u = (y - (p.y1 - 0.1)) / (y - target[1] - 1.3), e: Vec3 = [x + (target[0] - x) * u, p.y1 - 0.1, z + (target[2] - z) * u];
      if (sees(m, e, target[0], target[1] + 1.3, target[2]) && (!this.look || this.shows(e, target, [1.3]))) return hold([x, y, z], target, I.doorFill, 'high');
    }
    return null;
  }
}

/** A close, steady view of a Soul at `feet` in room `i` facing `front`: about 2 m off, at eye level, on its face side,
 *  inside the room with room round it, seeing its head and middle. Null where none stands (a crowded or tiny corner). */
export function closeView(map: RoomMap, i: number, feet: Vec3, front: number, doors: readonly Door[] = []): Vantage | null {
  const I = INTERIOR, ring = map.rooms.rings[i];
  if (!ring || ring.length < 6) return null;
  const y = Math.min(feet[1] + I.closeEye, map.rooms.y1[i] - 0.25);
  let best: Vantage | null = null, top = -Infinity;
  for (const turn of I.closeTurns) for (const d of I.closeDists) {
    const x = feet[0] + Math.cos(front + turn) * d, z = feet[2] + Math.sin(front + turn) * d, e: Vec3 = [x, y, z];
    if (!inRing(ring, x, z) || doors.some((o) => Math.hypot(o.x - x, o.z - z) < I.leaf)) continue;
    const gap = map.clearance(x, y, z, 1);
    if (gap < 0.35 || map.clearance(x, feet[1] + 0.8, z, 1) < 0.25) continue;
    if (!sees(map, e, feet[0], feet[1] + 1.2, feet[2]) || !sees(map, e, feet[0], feet[1] + 0.7, feet[2])) continue;
    const score = -Math.abs(turn) - 0.5 * Math.abs(d - I.closeDists[0]) + Math.min(gap, 0.6);
    if (score > top) { top = score; best = hold(e, feet, I.closeFill, 'close'); }
  }
  return best;
}

function overlaps(ring: Float64Array, tx: number, tz: number): boolean {
  let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity;
  for (let k = 0; k < ring.length; k += 2) { x0 = Math.min(x0, ring[k]); x1 = Math.max(x1, ring[k]); z0 = Math.min(z0, ring[k + 1]); z1 = Math.max(z1, ring[k + 1]); }
  return x1 >= tx * TILE - 1 && x0 <= (tx + 1) * TILE + 1 && z1 >= tz * TILE - 1 && z0 <= (tz + 1) * TILE + 1;
}

/** Distance from (x, z) to the ring's outline. */
function toEdge(ring: Float64Array, x: number, z: number): { d: number; k: number } {
  let d = Infinity, at = 0;
  for (let k = 0, n = ring.length; k < n; k += 2) {
    const ax = ring[k], az = ring[k + 1], bx = ring[(k + 2) % n], bz = ring[(k + 3) % n], dx = bx - ax, dz = bz - az, l2 = dx * dx + dz * dz;
    const u = l2 > 0 ? Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / l2)) : 0, e = Math.hypot(ax + dx * u - x, az + dz * u - z);
    if (e < d) { d = e; at = k; }
  }
  return { d, k: at };
}

/** Plans room `i`: its doorways, its corner and door spots, and the share of floor each sees. */
export function planRoom(m: RoomMap, i: number): RoomPlan | null {
  const I = INTERIOR, ring = m.rooms.rings[i], n = ring ? ring.length / 2 : 0;
  if (n < 3) return null;
  const y0 = m.rooms.y0[i], y1 = m.rooms.y1[i], roof = m.rooms.roof[i], most = Math.min(I.height, y1 - y0 - I.under);
  let x0 = Infinity, x1 = -Infinity, z0 = Infinity, z1 = -Infinity, area = 0;
  for (let k = 0; k < n; k++) {
    const x = ring[2 * k], z = ring[2 * k + 1], nx = ring[(2 * k + 2) % (2 * n)], nz = ring[(2 * k + 3) % (2 * n)];
    x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z); area += x * nz - nx * z;
  }
  area = Math.abs(area) / 2;
  const short = Math.min(x1 - x0, z1 - z0);
  // the floor, sampled
  const step = Math.max(I.sample, Math.sqrt(area / I.samples)), floor: number[] = [];
  for (let x = x0 + step / 2; x < x1; x += step) for (let z = z0 + step / 2; z < z1; z += step) if (inRing(ring, x, z)) floor.push(x, z);
  let cx = 0, cz = 0;
  for (let k = 0; k < floor.length; k += 2) { cx += floor[k]; cz += floor[k + 1]; }
  if (floor.length) { cx /= floor.length / 2; cz /= floor.length / 2; } else { cx = (x0 + x1) / 2; cz = (z0 + z1) / 2; }
  // doorways: the map's DOOR cells within a cell of the outline, gathered into doors
  const cells: number[] = [];
  const [u0, v0, u1, v1] = ownRect([x0 - 1, z0 - 1, x1 + 1, z1 + 1]);
  for (let x = Math.floor(u0 / CELL) * CELL + CELL / 2; x < u1; x += CELL) for (let z = Math.floor(v0 / CELL) * CELL + CELL / 2; z < v1; z += CELL) {
    const tx = Math.floor(x / TILE), tz = Math.floor(z / TILE), t = m.tileAt(tx, tz);
    if (!t) continue;
    const ci = Math.floor((x - tx * TILE) / CELL), cj = Math.floor((z - tz * TILE) / CELL);
    if (t.flags[cj * N + ci] & DOOR && toEdge(ring, x, z).d <= CELL * 1.5) cells.push(x, z);
  }
  const doors: Door[] = [], used = new Uint8Array(cells.length / 2);
  for (let a = 0; a < cells.length / 2; a++) {
    if (used[a]) continue;
    let sx = 0, sz = 0, c = 0;
    for (let b = a; b < cells.length / 2; b++) if (!used[b] && Math.hypot(cells[2 * b] - cells[2 * a], cells[2 * b + 1] - cells[2 * a + 1]) < 1.6) { used[b] = 1; sx += cells[2 * b]; sz += cells[2 * b + 1]; c++; }
    const x = sx / c, z = sz / c, k = toEdge(ring, x, z).k, ex = ring[(k + 2) % (2 * n)] - ring[k], ez = ring[(k + 3) % (2 * n)] - ring[k + 1], l = Math.hypot(ex, ez) || 1;
    let nx = -ez / l, nz = ex / l;
    if (!inRing(ring, x + nx * 0.6, z + nz * 0.6)) { nx = -nx; nz = -nz; }
    if (inRing(ring, x + nx * 0.6, z + nz * 0.6)) doors.push({ x, z, nx, nz });
  }
  // spots: inset corners, then a spot outside each door
  const spots: Spot[] = [], first = Math.max(I.tight, Math.min(I.inset, 0.2 * short));
  const leafOf = (x: number, z: number) => doors.reduce((d, o) => Math.min(d, Math.hypot(o.x - x, o.z - z)), Infinity);
  for (let k = 0; k < n; k++) {
    const vx = ring[2 * k], vz = ring[2 * k + 1];
    const ax = ring[2 * ((k + n - 1) % n)] - vx, az = ring[2 * ((k + n - 1) % n) + 1] - vz, bx = ring[2 * ((k + 1) % n)] - vx, bz = ring[2 * ((k + 1) % n) + 1] - vz;
    const la = Math.hypot(ax, az), lb = Math.hypot(bx, bz);
    if (la < 1e-6 || lb < 1e-6) continue;
    const ux = ax / la + bx / lb, uz = az / la + bz / lb;
    for (const inset of [first, first + I.more]) {
      const x = vx + ux * inset, z = vz + uz * inset, y = y0 + Math.max(I.low, most);
      if (!inRing(ring, x, z)) continue;
      const clear = m.clearance(x, y, z, 1);
      if (clear < I.room) continue;
      spots.push({ x, z, kind: 'corner', floor: seen(m, floor, x, y, z, cx - x, cz - z, y0), clear: Math.min(clear, m.clearance(x, y0 + 0.9, z, 1)), leaf: leafOf(x, z) });
      break;
    }
  }
  for (const d of doors) {
    for (const out of I.doorOut) {
      const x = d.x - d.nx * out, z = d.z - d.nz * out, y = y0 + I.doorEye;
      if (inRing(ring, x, z) || m.clearance(x, y, z, 1) < I.room) continue;
      spots.push({ x, z, kind: 'door', floor: seen(m, floor, x, y, z, d.nx, d.nz, y0), clear: m.clearance(x, y0 + 0.9, z, 1), leaf: out });
      break;
    }
  }
  const size = short >= I.hallSide && area >= I.hallArea ? 'hall' : 'room';
  const plan: RoomPlan = { ring, y0, y1, roof, cx, cz, area, short, size, doors, spots };
  // tiny: no corner stands `leastSmall` from the room's middle (where a Soul sits or stands in it)
  if (!spots.some((s) => s.kind === 'corner' && Math.hypot(s.x - cx, s.z - cz) >= I.leastSmall)) plan.size = 'tiny';
  return plan;
}

/** The share of the floor samples seen from (x, y, z) within `half` of the direction (ax, az), at a Soul's middle height. */
function seen(m: Space, floor: number[], x: number, y: number, z: number, ax: number, az: number, y0: number): number {
  const n = floor.length / 2;
  if (!n) return 0;
  const aim = Math.atan2(az, ax);
  let c = 0;
  for (let k = 0; k < floor.length; k += 2) {
    const dx = floor[k] - x, dz = floor[k + 1] - z;
    if (Math.hypot(dx, dz) < 0.8) continue;
    let a = Math.atan2(dz, dx) - aim;
    a = Math.atan2(Math.sin(a), Math.cos(a));
    if (Math.abs(a) <= INTERIOR.half && m.sight(x, y, z, floor[k], y0 + 0.9, floor[k + 1]) !== BLOCKED) c++;
  }
  return c / n;
}

/** Says, each frame, which vantage the camera should be at: the same shot object while one stands, another when the
 *  camera is to be set down somewhere new, null when the Soul is out of doors (or its room gives no vantage, or a hall
 *  has handed over to the ordinary shots). */
export class Interior {
  /** The vantage in hand and its room (kept until the planner says it has left: `left`). */
  held: Shot | null = null;
  room = 0;
  /** The held vantage's kind, lens fill and widest lens (the planner sizes the lens with them). */
  kind: Vantage['kind'] | null = null;
  fill = INTERIOR.fill;
  wide = INTERIOR.fov;
  /** Whether the held vantage needs only the limiter's spacing, not its count a minute: the close views (one a
   *  settle) and a small room's views (the camera in the room before cannot show a Soul in a pantry). */
  get spacedOnly(): boolean { return this.kind === 'close' || this.kind === 'near' || this.kind === 'doorway' || this.kind === 'high'; }
  /** Whether the held vantage is cut to at once, like going in: a small room's view taken as the Soul went into that
   *  room (from the room before, door leaves the map does not hold hid a Soul in a kitchen for 16 s), and a vantage
   *  set down again in the same room, which has waited its turn here (a second wait at the planner cut to a corner
   *  9 s late, as the Soul left). */
  atOnce = false;
  /** Where the Soul is headed: the thing it has reserved (world-facts.ts), set by the page each frame; null for none. */
  goal: Vec3 | null = null;
  /** Broadcast: the search for a place in hand (`why`: what for), when one last found nothing, and the places left because
   *  they were blocked. */
  private search: { room: number; why: string; at: number; lead: Vec3; run: Generator<undefined, void, unknown>; out: { best: Vantage | null } } | null = null;
  private noneAt = -Infinity; private blockedAt = -Infinity; private leftPlaces: { x: number; y: number; z: number; r: number; until: number }[] = [];
  /** Broadcast's subject this frame (the planner sets it, with `SubjectIn.direct`); null in Follow, whose views and cuts
   *  are then as they were. */
  direct: Direct | null = null;
  /** The order of a small room's views of a Soul on the move (the page may put the high view first: `?camera-small=high`). */
  small = INTERIOR.small;
  readonly plans: RoomPlans;
  private readonly map: RoomMap;
  private at = -Infinity; private outSince: number | null = null; private lostSince: number | null = null; private tried = -Infinity;
  private stillSince: number | null = null; private settled = false;
  /** On a flight of stairs: 1 going up, -1 going down, 0 off one. */
  private climbing = 0;
  /** The room wanted and since when (a Soul headed for a thing in a small room is waited for from then). */
  private wanted = 0; private wantedAt = 0;
  /** The drawn scene's last word on whether the held vantage shows the Soul, and when it was asked. */
  private seen = true; private askedAt = -Infinity;
  /** A hall whose ordinary shots have taken over (until the Soul is in another room). */
  private released = 0;
  /** Whether the hall the Soul is in has been handed to the ordinary shots (the planner may then leave its vantage
   *  with the Soul still indoors: everywhere else a room's vantage is left only once the Soul is out of every room). */
  get handed(): boolean { return this.released !== 0; }
  /** Whether the camera stands at `held` yet (C12: the planner may make it wait its turn at the cut limiter). */
  private used = false;

  constructor(map: RoomMap) { this.map = map; this.plans = new RoomPlans(map); }

  reset(): void { this.set(null); this.room = this.released = this.wanted = 0; this.at = this.tried = this.askedAt = -Infinity; this.outSince = this.lostSince = this.stillSince = null; this.used = this.settled = false; this.seen = true; this.climbing = 0; this.search = null; this.noneAt = this.blockedAt = -Infinity; this.leftPlaces.length = 0; this.largeSince = this.beforeIt = null; }
  /** The planner set the camera down at `held`. */
  took(t: number): void { this.used = true; this.at = t; }
  /** The planner took an outdoor shot (or an ordinary one in a hall). */
  left(): void { this.set(null); this.room = 0; this.outSince = this.lostSince = null; }

  private set(v: Vantage | null, atOnce = false): void {
    this.held = v?.shot ?? null; this.kind = v?.kind ?? null; this.fill = v?.fill ?? INTERIOR.fill; this.wide = v?.wide ?? INTERIOR.fov; this.atOnce = !!v && atOnce;
    this.seen = true; this.shown = false; this.askedAt = -Infinity;
  }

  /** Where the Soul is headed in room `want`: its reserved thing when that is in the room, else the farthest point of
   *  its forecast in the room, else `door`. */
  private target(s: Subject, want: number, door: Vec3): Vec3 {
    const m = this.map, g = this.goal, p = s.path;
    if (g && m.roomAt(g[0], g[1] + 1, g[2]) === want) return [g[0], m.rooms.y0[want], g[2]];
    for (let k = Math.round(Math.min(s.known, 4) / STEP) * 3; k > 0; k -= 3) if (m.roomAt(p[k], p[k + 1] + INTERIOR.mid, p[k + 2]) === want) return [p[k], Math.max(p[k + 1], m.rooms.y0[want]), p[k + 2]];
    return door;
  }

  /** Broadcast: the place for `bodies` in room `room` (`RoomPlans.bodyView`), looked for over as many frames as its lines
   *  need (again from the start when the lead has moved a metre): 'pending' until then, or, with no shot to keep (`now`), the best one frame finds. Null when there is none. */
  private place(t: number, room: number, why: string, now: boolean, bodies: readonly Vec3[], entry: Vec3 | null, front: number | null, others: readonly number[], from: Vec3 | null, clear: readonly number[] | null = null, side: Side | null = null): Vantage | null | 'pending' {
    const D = INTERIOR.direct, P = this.plans;
    if (this.search && (this.search.room !== room || this.search.why !== why || t - this.search.at > 4 || Math.hypot(this.search.lead[0] - bodies[0][0], this.search.lead[2] - bodies[0][2]) > 1)) this.search = null;
    if (!this.search) {
      if (t - this.noneAt < D.rest && this.noneFor === `${room} ${why}`) return null;
      const out = { best: null as Vantage | null }, avoid = [...this.direct!.avoid, ...this.leftPlaces.filter((a) => a.until > t)];
      this.search = { room, why, at: t, lead: [bodies[0][0], bodies[0][1], bodies[0][2]], run: P.bodyView(room, bodies.map((b): Vec3 => [b[0], b[1], b[2]]), entry, front, avoid, others, out, from, clear, this.direct!.aspect, side), out };
    }
    P.most = now ? D.first : D.lines;
    const { run, out } = this.search, done = run.next().done;
    if (!done && !now) return 'pending';
    this.search = null;
    if (done && !out.best) { this.noneAt = t; this.noneFor = `${room} ${why}`; }
    return out.best;
  }
  private noneFor = '';
  /** Broadcast: since when a Soul has filled the picture (`large`), and when the camera last left a place for that. */
  private largeSince: number | null = null; private largeAt = -Infinity; private nearBy: Vec3 | null = null; private nearSince = 0;
  /** Broadcast (#10945): how much of the picture things near the lens take (null: not asked yet), and when another side was last looked for. */
  private beforeIt: number | null = null; private sideAt = -Infinity;
  /** Broadcast: who came so near that the camera left its place this frame (feet), until the stage has read it. */
  beside: Vec3 | null = null;
  /** Whether the place held has shown the Soul at all (one that never did was not blocked by a thing that came). */
  private shown = false;

  /** `fov`: the lens outdoors, degrees (unused: kept for the planner's call). `free`: whether the cut limiter has a cut
   *  to give (going in and out do not ask); `spaced`: whether its spacing allows one (the close view asks only that:
   *  going in and a room's vantage have often spent the minute's two). */
  update(t: number, s: Subject, space: Space, _fov: number, free: boolean, spaced = free): Shot | null {
    const I = INTERIOR, m = this.map, P = this.plans, c = s.centre, p = s.path;
    if (s.kind === 'ride') return null;
    const k1 = Math.round(I.lead / STEP) * 3, k2 = Math.round(I.stay / STEP) * 3;
    const rise = s.known >= I.lead ? p[k2 + 1] - c[1] : 0, flight = Math.abs(rise) >= I.climb;
    // which way it climbs, from the flight's start until it stands on a room's floor again
    const on = m.roomAt(c[0], c[1] + I.mid, c[2]);
    if (flight) this.climbing = Math.sign(rise); else if (!on || Math.abs(c[1] - m.rooms.y0[on]) < 0.3) this.climbing = 0;
    // the Soul's room: on a flight up, the floor above once its head is through; on a flight down, the floor below
    // once its legs are
    const now = this.climbing ? m.roomAt(c[0], c[1] + (this.climbing > 0 ? I.midUp : I.midDown), c[2]) : on;
    // ahead of it: the room its forecast has it in at `stay`, once it has left this one at `lead` (a room it only
    // crosses on the way between is passed over: one cut, to where it will be). Not on a flight of stairs: the floor it
    // goes to is cut to as it comes to it, never before (the camera stood there with nobody in sight)
    const a1 = m.roomAt(p[k1], p[k1 + 1] + I.mid, p[k1 + 2]), a2 = m.roomAt(p[k2], p[k2 + 1] + I.mid, p[k2 + 2]);
    const ahead = !flight && a1 && a2 && s.known >= I.lead && (a1 === a2 || a1 !== now) ? a2 : 0;
    const want = ahead || now;
    this.stillSince = s.moving ? null : this.stillSince ?? t;
    if (want !== this.wanted) { this.wanted = want; this.wantedAt = t; }
    if (want !== this.released) this.released = 0;
    if (!want || this.released) {
      if (!this.held) return null;
      this.outSince ??= t;
      return t - this.outSince < I.out ? this.held : null;
    }
    this.outSince = null;
    const feet: Vec3 = [c[0], c[1], c[2]], g = this.goal, uses = !!g && Math.hypot(g[0] - c[0], g[2] - c[2]) < I.uses;
    const still = !s.moving && now === want && this.stillSince !== null && t - this.stillSince >= (uses ? I.settle : I.idle);
    // Broadcast: the place the camera takes in this room (a settled or lost Soul: from where it stands)
    const D = this.direct, turned = s.moving ? null : s.front;
    P.spent = 0;
    const view = (why: string, bodies: readonly Vec3[], entry: Vec3 | null, now = false, from: Vec3 | null = null, clear: readonly number[] | null = null, side: Side | null = null) => this.place(t, want, why, now, bodies, entry, entry ? null : turned, s.others, from, clear, side);
    if (this.held && want === this.room && !this.used) return this.held;
    if (this.held && want === this.room) {
      // how far the Soul is: across the floor, or from a high view to its head (a Soul that stands up under it is near)
      const e = this.held.anchor!, off = (q: Vec3) => this.kind === 'high' ? Math.hypot(q[0] - c[0], q[1] - c[1] - 1.5, q[2] - c[2]) : Math.hypot(q[0] - c[0], q[2] - c[2]);
      const flat = off(e), near = this.kind === 'near', small = near || this.kind === 'doorway' || this.kind === 'high';
      // what the camera sees of it from there: in a small room the drawn scene's word, asked now and then (the map's
      // cells close most lines there); elsewhere the map's, never through another storey's floor, and where the map
      // says hidden the drawn scene is asked too (a stair's cell, one span, closes open lines)
      const blocked = !small && (space.sight(e[0], e[1], e[2], c[0], c[1] + 1.5, c[2]) === BLOCKED || P.floorBetween(e, c[0], c[1] + 1.5, c[2]));
      // (Broadcast: the lead's body, and what stands near the lens, whatever the map says, and the stage's word on the
      // place; of a Soul on the move, which walks out from behind a thing, only that some of it shows)
      if ((small || blocked || D) && P.look && t - this.askedAt >= I.ask) { this.askedAt = t; this.seen = D ? !D.avoid.some((a) => Math.hypot(e[0] - a.x, e[1] - a.y, e[2] - a.z) < a.r) && P.open(P.of(want)!, e, D.bodies[0], s.moving ? I.direct.walker : undefined, !s.moving) : P.shows(e, feet, [uses ? 1.2 : 1.5]); this.shown ||= this.seen; }
      const hidden = P.look ? (small || blocked || !!D) && !this.seen : blocked;
      const b = Math.atan2(e[2] - c[2], e[0] - c[0]) - s.front, face = Math.abs(Math.atan2(Math.sin(b), Math.cos(b)));
      // Broadcast: a Soul that has come so near the lens that it fills the picture, and stays: another place, at once
      if (D) {
        const L = I.direct.large;
        const all = [...D.bodies.flat(), ...s.others], beside = P.large(e, feet, all.slice(3), D.lens, D.aspect).by;
        // (between `pass` and `near` only one who stays counts, not one who walks by; nor the lead, whom the picture is centred on)
        if (!beside || !this.nearBy || Math.hypot(beside[0] - this.nearBy[0], beside[2] - this.nearBy[2]) > L.rest) { this.nearBy = beside; this.nearSince = t; }
        this.largeSince = P.large(e, feet, all, D.lens, D.aspect, L.pass).too ? this.largeSince ?? t : null;
        const since = Math.min(this.largeSince ?? Infinity, beside ? this.nearSince : Infinity);
        if ((D.stray || t - since > (free ? L.wait : I.direct.long) && t - this.largeAt >= L.again && t - this.at >= I.gap) && !flight) {
          // (the one who came so near, if not the lead, is in the scene: a place that shows both, #11164)
          let by: Vec3 | null = null;
          for (let k = 0; k < s.others.length; k += 3) if (Math.abs(s.others[k + 1] - c[1]) < 1 && Math.hypot(s.others[k] - e[0], s.others[k + 2] - e[2]) < Math.min(L.near, by ? Math.hypot(by[0] - e[0], by[2] - e[2]) : Infinity)) by = [s.others[k], s.others[k + 1], s.others[k + 2]];
          const other = view('large', by ? [...D.bodies, by] : D.bodies, null, false, null, Array.from(p.slice(0, (Math.round(Math.min(s.known, L.ahead) / STEP) + 1) * 3)));
          if (other === 'pending') return this.held;
          // (#11216: the same place once more is no other place, nor is one as near to somebody: the camera stays, and there is no cut)
          if (other && (Math.hypot(other.shot.anchor![0] - e[0], other.shot.anchor![2] - e[2]) <= I.direct.aside || !D.stray && apartFrom(other.shot.anchor! as Vec3, all, c[1]) < Math.min(L.near, apartFrom(e, all, c[1]) + L.rest))) { this.largeAt = t; this.largeSince = this.nearBy = null; return this.held; }
          if (other) { this.set(other, true); this.beside = by; this.at = this.largeAt = t; this.largeSince = this.lostSince = this.nearBy = null; return this.held; }
        }
      }
      // settled: once, a close steady view from the face side (when the limiter's spacing has a cut, or the Soul is hidden)
      // (Broadcast: only for a face it sees from behind; a hidden Soul waits its turn below, as one on the move does)
      if (still && !this.settled && (D ? free && !hidden && (uses || t - this.stillSince! >= I.direct.calm) : spaced || hidden) && t - this.at >= I.gap) {
        const other = D && face > I.direct.back ? view('settled', D.bodies, null) : null;
        if (other === 'pending') return this.held;
        this.settled = true;
        // (a hold that is already close on its face side stays: no cut for a like view. A room with a corner vantage
        // gets the close view about 2 m off; where that has no place, the nearer hold)
        // (Broadcast: a clear view of its face stays; else one place that has it)
        const v = D ? other : small ? (near && !hidden && flat >= I.nearMin && flat <= 2 && face <= 75 * DEG ? null : P.nearView(want, feet, s.front, uses, e)) : closeView(m, want, feet, s.front, P.of(want)?.doors) ?? (P.of(want)?.size === 'tiny' ? P.nearView(want, feet, s.front, uses, e) : null);
        // (where the near hold would stand beside the camera, at about its height: no cut, the hold in hand is it, and
        // its lens closes)
        const beside = !!v && Math.hypot(v.shot.anchor![0] - e[0], v.shot.anchor![2] - e[2]) <= (small ? 0.4 : 0.8);
        if (v && beside && v.kind === 'near' && !near && e[1] - c[1] <= 1.75) { this.kind = 'near'; this.wide = I.nearFov; return this.held; }
        if (v && (!beside || v.kind === 'near' && !near)) { this.set(v, true); this.at = t; this.lostSince = null; return this.held; }
      }
      // Broadcast (#10945): several who are at something, the same picture for long, or a thing near the lens over much of it: once more from another side
      if (D && D.stood !== undefined && D.faces?.length && !s.moving && !flight) {
        const O = I.direct.other, plan = P.of(want)!;
        if (D.stood < 1) this.beforeIt = null;
        if (D.stood >= O.soon && this.beforeIt === null && P.spent === 0) this.beforeIt = P.before(plan, e, D.bodies[0], Math.min(D.lens ?? I.direct.fov, Math.max(lensFor(flat, this.fill, I.direct.fov), spanLens(e, D.bodies, D.aspect ?? 1.78))), D.aspect ?? 1.78);
        else if (this.beforeIt !== null && D.stood >= (hidden || this.beforeIt > O.much ? O.soon : O.after) && spaced && t - this.at >= I.gap && t - this.sideAt >= O.after) {
          let x = 0, z = 0; const n = D.faces.length / 4; for (let k = 0; k < D.faces.length; k += 4) { x += D.faces[k] / n; z += D.faces[k + 1] / n; }
          const other = view('side', D.bodies, null, false, null, null, { from: [e[0], e[1], e[2]], mid: [x, z], faces: D.faces, much: this.beforeIt, hidden });
          if (other === 'pending') return this.held;
          this.sideAt = t;
          if (other) { this.set(other, true); this.at = t; this.settled = true; this.lostSince = this.beforeIt = null; return this.held; }
        }
      }
      if (s.moving && this.stillSince === null) this.settled = this.settled && flat < I.away && (this.kind === 'close' || near);
      // a small room's hold closes its lens on a settled Soul, slowly, and opens it again when the Soul moves off
      if (near) this.fill = still && face <= 90 * DEG ? I.nearFill : s.moving ? I.fill : this.fill;
      // (Broadcast: how long before that is so; a place blocked soon after another has a thing passing by, for as long as it does)
      if (D && hidden && t - this.blockedAt < I.direct.twice) this.blockedAt = t;
      const wait = !D ? I.lost : hidden && t - this.blockedAt < I.direct.twice ? I.again : s.moving && flat >= I.direct.close ? I.direct.gone : I.lost;
      // the same room: set down again only when the Soul is far off, too near or out of sight, and a cut is to be had
      // (Broadcast: a Soul that walks by the lens is no reason to leave a place that shows it)
      const tight = D ? flat < (P.of(want)?.size === 'tiny' ? I.nearMin : I.direct.close) : flat < (near ? I.nearMin : I.near), poor = flat > I.away || tight || hidden;
      this.lostSince = poor ? this.lostSince ?? t : null;
      // (Broadcast: past the limiter's count only for a Soul hidden or too near for long.)
      // (not on a flight of stairs: the Soul is leaving by it, and the floor it goes to is cut to in a moment)
      if (this.lostSince !== null && t - this.lostSince >= wait && (free || !D || t - this.lostSince >= (hidden ? I.direct.long : I.direct.tight)) && t - this.at >= (free ? I.gap : I.again) && !flight) {
        // (Broadcast: another place in the room first, in a hall too)
        const other = D ? view(hidden ? 'hidden' : 'lost', D.bodies, null, false, hidden ? e : null) : null;
        if (other === 'pending') return this.held;
        this.lostSince = null;
        // a hall hands over to the ordinary shots (Broadcast: where it has no place left to show a hidden or far Soul from)
        if (P.of(want)?.size === 'hall' && (!D || !other && !tight && !this.leftPlaces.some((a) => a.until > t))) { this.released = want; this.set(null); return null; }
        const front = s.moving ? null : s.front;
        const again = D ? other : P.choose(want, feet, null, front) ?? (!s.moving ? P.nearView(want, feet, s.front, uses, e) : null) ?? P.small(want, feet, null, s.front, this.small, false, feet);
        if (again && Math.hypot(again.shot.anchor![0] - e[0], again.shot.anchor![2] - e[2]) > (D && hidden ? I.direct.aside - 0.01 : small ? 0.4 : 1) && (hidden || flat >= I.near || near || off(again.shot.anchor!) >= flat + I.step)) {
          if (D && hidden) { if (this.shown) this.blockedAt = t; this.leftPlaces = this.leftPlaces.filter((a) => a.until > t); this.leftPlaces.push({ x: e[0], y: e[1], z: e[2], r: I.direct.apart, until: t + I.direct.stay }); }
          this.set(again, true); this.at = t; this.settled = !s.moving && (!!D || again.kind === 'near');
        }
      }
      return this.held;
    }
    // another room (or the first): its vantage for where the Soul is going, seen from the door it comes in by
    if (this.held && this.used && t - this.at < I.gap) return this.held;
    // (the shot it has: a vantage the camera stands at; one it never took, for a room the Soul has left, is dropped)
    const keep = () => { if (this.held && !this.used && now !== this.room) { this.set(null); this.room = 0; } return this.held; };
    if (t - this.tried < I.retry) return keep();
    const y0 = m.rooms.y0[want];
    // where it is, on that room's floor (on a flight its feet are still under, or over, the floor it goes to)
    let door: Vec3 = [c[0], Math.abs(c[1] - y0) > 0.3 ? y0 : c[1], c[2]];
    const storey = Math.abs(c[1] - y0) > 0.3;
    // the forecast's first place in the room
    if (now !== want) { door = [p[k2], y0, p[k2 + 2]]; for (let k = 3; k <= k2; k += 3) if (m.roomAt(p[k], p[k + 1] + I.mid, p[k + 2]) === want) { door = [p[k], Math.max(p[k + 1], y0), p[k + 2]]; break; } }
    const target = this.target(s, want, door), entry = now !== want ? door : null;
    // (Broadcast: Souls at rest in it where they are; one on its way where it goes, and where it is)
    const bodies = !D ? [] : now === want && !s.moving ? D.bodies : now === want ? [target, feet] : [target];
    let v = P.corner(want, target, entry, null), once = false;
    // (with no shot of a room to keep, what one frame finds; else the shot in hand stays until the search is done)
    const at1 = !(this.held && this.used), look = (why: string, bs: readonly Vec3[], from: Vec3 | null) => view(why, bs, from, at1);
    if (D && (v || P.of(want)?.size !== 'tiny')) { const o = look('in', bodies, entry); if (o === 'pending') return keep(); v = o ?? v; }
    if (!v) {
      // a small room (no corner vantage). Settled there: the close hold on its face side. Headed for a thing in it: no
      // cut on the way in, one when it has settled (while the camera has a view to keep). Else a view on the move.
      once = true;
      const inRoom = !!g && m.roomAt(g[0], g[1] + 1, g[2]) === want;
      if (D && still && !storey) { const o = look('still', bodies, null); if (o === 'pending') return keep(); v = o; }
      else if (still && !storey) v = P.nearView(want, feet, s.front, uses, this.held && this.used ? this.held.anchor! : null);
      else if (inRoom && t - this.wantedAt < I.settleWait) return keep();
      // (Broadcast: through the doorway where that shows the body, else from inside)
      if (D && !v) { const o = P.doorwayView(want, target, entry, s.front), w = o && P.open(P.of(want)!, o.shot.anchor!, bodies[0]) ? o : look('small', bodies, entry); if (w === 'pending') return keep(); v = w; }
      v ??= P.small(want, target, entry, s.front, this.small, storey, now === want ? feet : null);
    }
    // nothing stands: the camera keeps the shot it has
    if (!v) { this.tried = t; return keep(); }
    this.set(v, once); this.room = want; this.at = t; this.lostSince = null; this.used = false; this.settled = still && v.kind === 'near';
    return this.held;
  }

  /** Broadcast: whether a cut from `was` to `to` for a lead at `c` would give nearly the same picture (#10945: `other`), and `was` shows the lead. */
  likes(was: Vec3, to: Vec3, c: readonly number[]): boolean {
    const D = INTERIOR.direct, O = D.other, p = this.plans.of(this.room);
    if (Math.hypot(to[0] - was[0], to[2] - was[2]) < D.aside) return true;
    const a = Math.hypot(was[0] - c[0], was[2] - c[2]), b = Math.hypot(to[0] - c[0], to[2] - c[2]), turn = Math.cos(Math.atan2(was[2] - c[2], was[0] - c[0]) - Math.atan2(to[2] - c[2], to[0] - c[0]));
    return !!p && this.direct?.stood !== undefined && a > D.large.near && turn > Math.cos(O.like) && Math.max(a / b, b / a) < O.size && this.plans.open(p, was, [c[0], c[1], c[2]]);
  }

  /** For a check or a proof: each room on the map, its size, and whether it has a corner vantage that sees half its
   *  floor or more (`usable`), else which fallback stands for a Soul at its middle. */
  survey() {
    const out = { rooms: 0, usable: 0, tiny: 0, halls: 0, doors: 0, fallback: { doorway: 0, high: 0, none: 0 }, none: [] as { id: string; area: number; short: number }[], detail: [] as unknown[] };
    for (let i = 1; i < this.map.rooms.rings.length; i++) {
      const p = this.plans.of(i);
      if (!p) continue;
      out.rooms++; out.doors += p.doors.length;
      if (p.size === 'hall') out.halls++;
      if (p.size === 'tiny') out.tiny++;
      const mid: Vec3 = [p.cx, p.y0, p.cz];
      if (p.size !== 'tiny' && this.plans.choose(i, mid, null, null)) { out.usable++; continue; }
      const d = this.plans.doorwayView(i, mid), h = this.plans.insideView(i, mid, null, null) ?? this.plans.highView(i, mid, null);
      if (d) out.fallback.doorway++;
      if (h) out.fallback.high++;
      if (out.detail.length < 8) out.detail.push({ id: this.map.rooms.ids[i], short: Math.round(p.short * 10) / 10, area: Math.round(p.area * 10) / 10, doors: p.doors.map((o) => [+o.x.toFixed(2), +o.z.toFixed(2), +o.nx.toFixed(2), +o.nz.toFixed(2)]), spots: p.spots.map((o) => [o.kind, +o.x.toFixed(2), +o.z.toFixed(2)]), doorway: !!d, high: !!h });
      if (!d && !h) { out.fallback.none++; if (out.none.length < 12) out.none.push({ id: this.map.rooms.ids[i], area: Math.round(p.area * 10) / 10, short: Math.round(p.short * 10) / 10 }); }
    }
    return out;
  }
}
