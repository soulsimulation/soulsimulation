// Stage 3 of the 0.131 recovery plan (#4153): the old page draws a world the new engine runs. The page does not run an
// engine: it samples recorded take chunks (apps/web/src/replay/take/replay.ts). This module turns the new engine's public
// body samples (source/'s reader: world time in µs, positions in µm) into those chunks, so LiveWorld, its
// renderer and its camera stay as they are. Pure: no page, no socket, no clock.
//
// A chunk is TICKS ticks of DT seconds, aligned to whole multiples of TICKS of world time, as the old server's are. Each
// body is sampled at every tick between its own samples (never past its newest, as the v2 page draws it: no
// extrapolation), faces the way it moves (the old take's yaw: atan2(dz, dx)), and walks while it moves.

import { playedAt, soloAt } from './played-at.ts';
import { heldAt, heldEntriesAt, instrumentOf, postureOf, type Held, type Plays, type Seat } from './take-bodies.ts';
import type { LieIn } from '../people/lie-in.ts';
import { feetTimes } from '../people/foot-points.ts';
import { STAYS, type Hangs } from '../people/hanging.ts';
import { LYING } from '../people/activity-poses.ts';
import { HANGS_BY_HANDS } from '../people/one-hand-gestures.ts';
import type { Levers, Pulls } from '../people/levers.ts';
import type { HeldSet, ConsumeMove } from '../people/held-entry.ts';
import { DRINK_AT } from '../people/at-a-thing.ts';
import { GESTURES, LOOPS, SEATED_GESTURES, riseLand, consumeAt, glideOf, gestureHandAt, loopHandAt, moveHandAt, juggleAt, pointAimAt, gestureNow, pressAt, touchAt, otherTouchAt, takenAt, reachesAt, reachesCut, REACH, REACH_IN, REACH_HOLD, REACH_OUT, type Gesture, type SeatMove } from './take-gestures.ts';
import { juggleBallsOut } from '../things/items/juggle-pattern.ts';
import { markOf, type Talk } from './take-speech.ts';
import type { HoldLineTake } from '../people/hold-line-pose.ts';
import { standsAfter, holdLineAt, ladderClimbs, onLineAt, type HoldClimb } from './take-holds.ts';

import { DT, TICK_US } from './tick.ts';
export { DT, TICK_US };
/** Ticks a chunk: one second, as the old server streams them. */
export const TICKS = 20;
/** The take's quanta (apps/web/src/replay/take/types.ts): mm, mrad, cm/s. */
const POS_Q = 1000, ANG_Q = 1000, SPEED_Q = 100;
/** Slower than this (m/s) a body stands. */
const WALKING = 0.05;

/** A body sample in the world frame: world time µs, position mm; `seat` while it is in a seat or bed (take-bodies.ts),
 *  its position then the floor under the seat. #7796, #7821: `atSlot` while the world holds it at a slot's point, a
 *  standing place's and a ride's too: its position is then the slot's, with no hover. K4 (0.135): `on` while its frame moves
 *  on a course (a balloon's rider): its world position (mm) at a later time, until its next sample; `p` is where it was
 *  at `at`. */
export type WorldSample = { at: number; p: [number, number, number]; seat?: Seat; atSlot?: true; on?: (t: number) => [number, number, number] | null };
/** The world turned a standing body at world time `at` (µs), from one heading to another (radians, atan2(dz, dx)). */
export type Turn = { at: number; from: number; to: number };
/** A declared standing slot's front in its native parent frame at world time µs; null releases that authority. */
export type StandingFacing = { at: number; heading: number | null; from: number };
/** One Soul's body as the chunks need it. */
export type Body = {
  exchanges?: { at: number; host: string; other: string; ready: boolean; count: number; yaw: number; contact?: number; arriving?: number }[];
  /** The take's entity id. */
  entity: string;
  /** The v2 body node it draws (an aimed gesture names its target by it). */
  node?: string;
  /** The public Soul id the page lists. */
  soul: string;
  /** Nobody's: the world has it as a thing, no Soul has it for its body. It is drawn, and Broadcast films nobody in it. */
  empty?: true;
  name: string;
  /** In time order. */
  samples: WorldSample[];
  /** Heading (radians, atan2(dz, dx)) before it first moves: from its placed orientation. */
  heading: number;
  /** Each time the world turned it where it stood (its record's orientation changed in place), in time order. */
  turns?: Turn[];
  standing?: StandingFacing[];
  /** World time (µs) from which it is not drawn: the public copy can no longer place it (a frame that is not public, or
   *  it left); absent while it is drawn. */
  until?: number;
  /** What it holds, in time order (take-bodies.ts). */
  held?: Held[];
  /** #11931: the thing whose music it makes, in time order. */
  plays?: readonly Plays[];
  /** Actual public held records, independent of the legacy generic prop timeline. */
  heldEntries?: readonly HeldSet[];
  /** Last begun consume observations; independent of activities and contact owners. */
  consumes?: readonly ConsumeMove[];
  /** Its gesture moves (take-gestures.ts), in start order. */
  gestures?: BeatGesture[];
  /** P5d: its sits, lies and rises as the world records them (take-gestures.ts `SeatMove`), in start order. */
  seatMoves?: readonly SeatMove[];
  /** #7453: its climbs along lines of holds, as the world records them (take-holds.ts), in start order. */
  holdClimbs?: readonly HoldClimb[];
  /** What it said, as talk lines in time order (take-speech.ts). */
  said?: Talk[];
  /** Its look as the old page records a body (BODY-v1, take-bodies.ts legacyBodyOf); absent: the default person. */
  look?: Record<string, unknown>;
  /** #9194: its size class, as its body's catalogue row gives it; absent: standard. */
  size?: string;
  /** #11275: when it sat on the ground by its own posture, in no seat (asleep-ground.ts), in time order. */
  onGround?: OnGround[];
  /** #11075: when it slept on open ground, and whether it sat down for it (asleep-ground.ts), in time order. */
  rests?: readonly Rest[];
};

/** K4 (0.135): a thing the take carries beside the bodies, so the camera can follow it and the page can frame a ride with
 *  it: a thing on a course (a balloon) today. `at`: its place (mm) and heading at world time t µs, null where the copy
 *  cannot place it. Drawn by the page's own layers, not by the take: its record is a `vehicle` (never a stand-in box), or
 *  a `fixture` the take draws for a kind no layer has (FIXTURES). */
export type Thing = { entity: string; label: string; def: string; at: (t: number) => { p: [number, number, number]; yaw: number } | null;
  /** Whether it is a ride (its record has a `carrier`: the page frames a rider with it). */
  carrier?: boolean };

/** A thing on a course no page library draws, by its kind's plain name: drawn by the take's own fixture views under
 *  today's def name (mars engine-view fixtures.ts: a rowing punt, its hull and oars). */
const FIXTURES: Record<string, string> = { rowing_punt: 'rowing-punt' };

export type RecordedChunk = { fromTick: number; toTick: number; take: Record<string, unknown> };

/** E205: a face's ladder the world climbs (a floor's `eden:ladder` row whose foot is given twice, `NodeRec.ways`), world
 *  mm: its link, its foot (x, z), the face it is climbed against (x, z, its last point) and its bottom and top heights.
 *  The world carries a climber straight up at the foot, then across to the face and onto the floor there. */
export type Ladder = { link: string; foot: [number, number]; face: [number, number]; y0: number; y1: number };

/** E205: the take's `on` for a climb (apps/web/src/people/frame-gait.ts `ladderOf` reads it; kept here so the
 *  take's chunk does not load the renderer's pose code): `ladder:<link>|ax,az,hx,hz,ground,top,ex,ez`, metres, world. */
export function ladderOn(link: string, l: { axis: [number, number]; hold: [number, number]; ground: number; top: number; exit: [number, number] }): string {
  const f = (v: number) => (Math.round(v * 1000) / 1000).toString();
  return `ladder:${link}|${[...l.axis, ...l.hold, l.ground, l.top, ...l.exit].map(f).join(',')}`;
}

/** How far (mm) a body's place may be from a ladder's line and still be on it: the world writes its place on the line. */
const ON_LINE = 60;
/** How far above the row's top (mm) the climb may still rise at the foot: to the floor it lands on (a deck 0.21 m over
 *  a frame's beam level, `sim::links` `up_rungs`). */
const LAND_RISE = 400;
/** How far past the face (mm) the step across may go onto that floor. */
const PAST_FACE = 600;

/** E205: the ladders of these nodes' floors, in world mm. `world(id)`: a node's world transform (µm, [w, x, y, z]), null
 *  where the copy cannot place it. A row whose foot is not given twice (a ladder leaning along its run) is not drawn as
 *  one here. */
export function laddersOf(nodes: Iterable<{ id: string; ways?: readonly { link: string; kind: string; y0: number; y1: number; points: readonly (readonly [number, number])[] }[] }>,
  world: (id: string) => { p: readonly number[]; q: readonly number[] } | null): Ladder[] {
  const out: Ladder[] = [];
  for (const n of nodes) {
    for (const r of n.ways ?? []) {
      const pts = r.points;
      if (r.kind.split('@')[0] !== 'eden:ladder' || pts.length < 3 || pts[0][0] !== pts[1][0] || pts[0][1] !== pts[1][1]) continue;
      const w = world(n.id);
      if (!w) continue;
      const at = (x: number, y: number, z: number) => { const v = turn(w.q, [x * 1000, y * 1000, z * 1000]); return [(w.p[0] + v[0]) / 1000, (w.p[1] + v[1]) / 1000, (w.p[2] + v[2]) / 1000]; };
      const foot = at(pts[0][0], r.y0, pts[0][1]), face = at(pts[pts.length - 1][0], r.y1, pts[pts.length - 1][1]);
      out.push({ link: r.link, foot: [foot[0], foot[2]], face: [face[0], face[2]], y0: foot[1], y1: face[1] });
    }
  }
  return out;
}

/** Vector `v` turned by unit quaternion `q` ([w, x, y, z]). */
function turn(q: readonly number[], v: readonly number[]): number[] {
  const [w, x, y, z] = q, [a, b, c] = v;
  const tx = 2 * (y * c - z * b), ty = 2 * (z * a - x * c), tz = 2 * (x * b - y * a);
  return [a + w * tx + (y * tz - z * ty), b + w * ty + (z * tx - x * tz), c + w * tz + (x * ty - y * tx)];
}

/** E205: where a place (mm) is on a ladder's line, or null when it is not on it (ON_LINE): `up` how far it has climbed
 *  (mm up the foot, then across toward the face), `across` how far from the foot across, `y` its height. */
function onLine(l: Ladder, p: readonly number[]): { up: number; across: number } | null {
  const fx = l.face[0] - l.foot[0], fz = l.face[1] - l.foot[1], run = Math.hypot(fx, fz) || 1;
  const dx = p[0] - l.foot[0], dz = p[2] - l.foot[1];
  const along = (dx * fx + dz * fz) / run, off = Math.abs(dx * fz - dz * fx) / run;
  const rise = l.y1 - l.y0;
  // up the rungs at the foot
  if (Math.hypot(dx, dz) <= ON_LINE && p[1] >= l.y0 - ON_LINE && p[1] <= l.y1 + LAND_RISE) return { up: p[1] - l.y0, across: 0 };
  // across at the top, from the foot to the face and onto the floor past it
  if (off <= ON_LINE && along >= 0 && along <= run + PAST_FACE && p[1] >= l.y1 - ON_LINE && p[1] <= l.y1 + LAND_RISE) return { up: rise + along, across: along };
  return null;
}

/** E205: the link a body's place is on and how far along it, in millionths of its line (foot, up to its top, across to
 *  the face), as the world's row says it (#5304), or null when the place is on no ladder's line. */
export function ladderAt(ladders: readonly Ladder[], p: readonly number[]): { link: string; along: number } | null {
  for (const l of ladders) {
    const o = onLine(l, p);
    if (!o) continue;
    const all = l.y1 - l.y0 + Math.hypot(l.face[0] - l.foot[0], l.face[1] - l.foot[1]);
    return { link: l.link, along: Math.round(Math.max(0, Math.min(1, o.up / all)) * 1_000_000) };
  }
  return null;
}

/** One climb: a run of a body's samples on one ladder's line that went up its rungs, with what the drawing needs:
 *  `facing` the way the ladder faces (foot to face, radians, atan2(dz, dx)), `off` its last sample on the ladder (off
 *  the foot, not past the face). */
type Climb = { ladder: Ladder; from: number; to: number; off: number; facing: number; on: string };

/** A climb as its heading is drawn: from when to when the body is on the ladder, and the way it faces. */
type Turned = Pick<Climb, 'from' | 'off' | 'facing'>;

/** How high (mm) off the ladder's bottom a body is before it is drawn on the rungs: at its foot it stands. */
const OFF_FOOT = 20;

/** Whether a place on a ladder's line is on the ladder itself: off its foot, and not past its face (on the floor). */
const onLadder = (l: Ladder, o: { up: number; across: number }) => o.up > OFF_FOOT && o.across <= Math.hypot(l.face[0] - l.foot[0], l.face[1] - l.foot[1]);

/** E205: the climbs in a body's samples. A run of samples on one ladder's line is a climb only when one of them is on
 *  its rungs (at the foot, clear of its bottom and its top): a body that walks past a foot, or stands on the floor at
 *  the face, is not climbing. The climb's top is the highest it rose at the foot; it is left at the face.
 *  #5563: only the fallback for a stream whose world gives no line of holds: where it does (`held`), nothing is inferred. */
function climbsOf(s: readonly WorldSample[], ladders: readonly Ladder[], held: readonly { from: number; off: number }[] = []): Climb[] {
  const out: Climb[] = [];
  if (!ladders.length) return out;
  let run: { l: Ladder; from: number; to: number; off: number; rungs: boolean; top: number } | null = null;
  const close = () => {
    if (run?.rungs) {
      const l = run.l;
      out.push({ ladder: l, from: run.from, to: run.to, off: run.off, facing: Math.atan2(l.face[1] - l.foot[1], l.face[0] - l.foot[0]),
        on: ladderOn(l.link, { axis: [l.foot[0] / 1000, l.foot[1] / 1000], hold: [l.face[0] / 1000, l.face[1] / 1000],
          ground: l.y0 / 1000, top: Math.max(l.y1, run.top) / 1000, exit: [l.face[0] / 1000, l.face[1] / 1000] }) });
    }
    run = null;
  };
  for (const x of s) {
    if (x.seat || held.some((h) => h.from <= x.at && x.at <= h.off)) { close(); continue; }
    const l: Ladder | undefined = run && onLine(run.l, x.p) ? run.l : ladders.find((c) => onLine(c, x.p));
    if (!l) { close(); continue; }
    if (run && run.l !== l) close();
    const o = onLine(l, x.p)!;
    run ??= { l, from: x.at, to: x.at, off: x.at, rungs: false, top: l.y0 };
    run.to = x.at;
    if (onLadder(l, o)) run.off = x.at;
    if (o.across === 0) { run.top = Math.max(run.top, x.p[1]); if (x.p[1] > l.y0 + 150 && x.p[1] < l.y1 - 150) run.rungs = true; }
  }
  close();
  return out;
}

/** The climb drawn at world time t, and which way it goes (+1 up, -1 down, 0 still): the body's place on its line now
 *  and how it moves along it. A place off the ladder's line (ON_LINE) is never drawn climbing: the drawing follows the
 *  world. */
function climbAt(climbs: readonly Climb[], s: readonly WorldSample[], t: number): { on: string; way: number } | null {
  const c = climbs.find((x) => x.from <= t && t <= x.to);
  if (!c) return null;
  const here = positionAt(s, t), o = here && onLine(c.ladder, here);
  if (!o || !onLadder(c.ladder, o)) return null;
  const was = positionAt(s, t - 100_000), next = positionAt(s, t + 100_000);
  const a = was && onLine(c.ladder, was), b = next && onLine(c.ladder, next);
  return { on: c.on, way: Math.sign((b?.up ?? o.up) - (a?.up ?? o.up)) };
}

/** The heading a climb draws at t, or null: from the run's start the body turns to face the ladder (at TURN_RATE, as a
 *  standing body turns to the world's facing), and once off it turns from there to `ordinary`, its heading as drawn
 *  without the climb, so neither stepping onto the rungs nor off them turns it in one picture. */
function climbHeading(climbs: readonly Turned[], s: readonly WorldSample[], t: number, heading: number, ordinary: number): number | null {
  let c: Turned | undefined;
  for (const x of climbs) if (x.from <= t) c = x;
  if (!c) return null;
  if (t <= c.off) {
    const from = motionAt(s, c.from, heading).heading;
    return turnFrom({ at: c.from, from, to: c.facing }, from, t);
  }
  const d = apart(ordinary, c.facing);
  if ((t - c.off) / 1e6 * TURN_RATE >= d) return null;
  return turnFrom({ at: c.off, from: c.facing, to: ordinary }, c.facing, t);
}

/** Position (mm) at world time t, between the samples around it; the first before any, the newest after all. */
export function positionAt(s: readonly WorldSample[], t: number): [number, number, number] | null {
  if (!s.length) return null;
  if (t <= s[0].at) return s[0].p;
  const last = s[s.length - 1];
  if (t >= last.at) return last.on?.(t) ?? last.p;
  const i = newestAt(s, t), a = s[i], b = s[i + 1], f = (t - a.at) / (b.at - a.at);
  // In a frame on a course the body goes where its frame goes until its next sample.
  if (a.on) return a.on(t) ?? a.p;
  // Into or out of a seat the body changes frame: it is never slid between the two (as the v2 page keeps a track a frame).
  if (a.seat || b.seat) return a.p;
  return [a.p[0] + (b.p[0] - a.p[0]) * f, a.p[1] + (b.p[1] - a.p[1]) * f, a.p[2] + (b.p[2] - a.p[2]) * f];
}

import { downThere, groundAt, restAt, type OnGround, type Rest } from './asleep-ground.ts';
import { DOING } from './doing.ts';
import { KNEELS } from '../people/kneels.ts';
import { carryHeadings, type CarryHeading } from './carry-heading.ts'; // a native carry's facing; here, beside its one use

/** Ground speed (m/s) and heading at t: of the segment around t; heading of the last segment that moved before it.
 *  `carried`: the world's own turn for a body holding a native carry (carry-heading.ts). It is the heading, walking or
 *  standing: the world keeps a carrier turned to its hold, so a carrier drawn facing its travel lets go of the load. */
export function motionAt(s: readonly WorldSample[], t: number, heading: number, turns: readonly Turn[] = [], carried: number | null = null, moves?: readonly SeatMove[]): { speed: number; heading: number } {
  // seated, it faces out of its seat: never the way it walked up to it (its back to the seat's back)
  const on = seatAt(s, t), sat = on?.turns?.(t) ?? on?.heading;
  if (sat !== undefined) return { speed: 0, heading: sat };
  const glides = glidesOf(moves);
  if (s.length < 2 || t < s[0].at || t >= s[s.length - 1].at) return { speed: 0, heading: carried ?? turnedAt(turns, t, lastHeading(s, s.length - 1, t, heading, glides)) };
  const i = newestAt(s, t), a = s[i], b = s[i + 1];
  if (a.seat || b.seat) return { speed: 0, heading: lastHeading(s, i, t, heading, glides).heading };
  // P5d D1a: the world gliding a body onto or off a seat carries it; it does not walk, and its travel is no heading
  if (gliding(glides, t)) return { speed: 0, heading: carried ?? turnedAt(turns, t, lastHeading(s, i + 1, t, heading, glides)) };
  const d = Math.hypot(b.p[0] - a.p[0], b.p[2] - a.p[2]) / POS_Q, secs = (b.at - a.at) / 1e6;
  const speed = secs > 0 ? d / secs : 0;
  if (carried !== null) return { speed, heading: carried };
  const h = lastHeading(s, i + 1, t, heading, glides);
  return { speed, heading: speed < WALKING ? turnedAt(turns, t, h) : h.heading };
}

/** The glides of a body's seat moves (take-gestures.ts `glideOf`), world µs. */
function glidesOf(moves: readonly SeatMove[] | undefined): [number, number][] {
  const out: [number, number][] = [];
  for (const m of moves ?? []) { const g = glideOf(m); if (g) out.push(g); }
  return out;
}
/** Whether world time t is inside one of these glides. */
const gliding = (glides: readonly [number, number][], t: number) => glides.some(([a, b]) => a <= t && t < b);
/** Whether the step between samples at times a and b is a glide's (its middle inside one). */
const glided = (glides: readonly [number, number][], a: number, b: number) => gliding(glides, (a + b) / 2);

/** #11440: the sleep on open ground a floating body is drawn by at world time t, world µs: it sinks down from `from` and rises again from
 *  `to`, which is there once it has woken (floaters.ts `asleepShare`). From the same choice that sits those with legs down (asleep-ground.ts). */
export function floatsDown(b: Body, t: number): { from: number; to?: number } | null {
  if (b.look?.family !== 'floater') return null;
  const r = b.rests?.filter((x) => x.sits && x.from <= t).at(-1);
  return !r || t >= r.to + RISEN_US ? null : { from: r.from, ...(t >= r.to ? { to: r.to } : {}) };
}
/** #11883: its sleep at world time t, for the eyes that are shut then, and whether it sleeps on its feet; null: awake. */
export function dozesAt(b: Body, t: number, stands: boolean): { from: number; to?: number; stands: boolean } | null {
  if (b.look?.family === 'floater') return null;
  const r = b.rests?.filter((x) => x.from <= t).at(-1);
  return !r || t >= r.to + RISEN_US ? null : { from: r.from, ...(t >= r.to ? { to: r.to } : {}), stands: !r.sits && stands };
}
/** By then it is up again, µs. */
const RISEN_US = 2_000_000;

/** The gestures with each in which the body hangs by its hands ended where the body begins to walk. */
function walkedOff(list: Body['gestures'], s: Body['samples']): Body['gestures'] {
  if (!list?.some((g) => g.activity && HANGS_BY_HANDS.has(g.activity))) return list;
  return list.map((g) => {
    if (!g.activity || !HANGS_BY_HANDS.has(g.activity)) return g;
    const i = s.findIndex((a, k) => k + 1 < s.length && a.at > g.start + TICK_US && a.at < g.end && Math.hypot(s[k + 1].p[0] - a.p[0], s[k + 1].p[2] - a.p[2]) / POS_Q >= WALKING * (s[k + 1].at - a.at) / 1e6);
    return i < 0 ? g : { ...g, end: s[i].at };
  });
}

/** The body's gestures as they are drawn, each ended where the body's own moves end it: a reach (`reachesCut`), and a move made lying as the
 *  same run gets up from the place. A move repeated for a while is recorded to the latest it can end, a whole move past its time, and it
 *  would go on on the ground beside the place. The same list when none is. #12300: and one who hangs by its hands lets go as it walks off: the
 *  world writes that move's end only at its next phase, seconds later. */
function drawnGestures(b: Pick<Body, 'gestures' | 'seatMoves' | 'samples'>): Body['gestures'] {
  const list = walkedOff(reachesCut(b.gestures, b.seatMoves) as Body['gestures'], b.samples), rises = b.seatMoves?.filter((m) => m.kind === 'rise');
  if (!rises?.length || !list?.some((g) => g.activity && LYING.has(g.activity))) return list;
  let cut = false;
  const out = list.map((g) => {
    const up = g.activity && LYING.has(g.activity) ? rises.find((m) => g.start < m.start && m.start < g.end && (g.run === undefined || m.run === undefined || g.run === m.run)) : undefined;
    if (!up) return g;
    cut = true;
    return { ...g, end: up.start };
  });
  return cut ? out : list;
}

/** #12035: an act planned for this long is something a body is at, µs; a nod or a look is over before anybody turns to it. */
const ACT_LASTS = 5_000_000;
/** The activity the body is drawn with at world time t, by `chunkOf`'s rule: climbing on a line of holds (or up it,
 *  holding on), walking, its seat's posture (sit, lie, ride), the pose of the gesture playing (dance, read, jumping-jacks, …), else idle.
 *  The card's words go by it (doing.ts): a gesture in the seat that has no word there (a clap) is the posture, so nobody who sits is said to stand. */
export function activityAt(b: Body, t: number): string {
  // #8013: on a line of holds, or up it holding on, the body climbs (what the card says is the climb's word)
  const line = onLineAt(b.holdClimbs, t);
  if (line) return line.up ? 'climb-up' : 'climb-down';
  if (motionAt(b.samples, t, b.heading, b.turns, null, b.seatMoves).speed >= WALKING) return 'walk';
  const seat = seatNow(b, t), rest = groundRest(b, t, !!seat), posture = postureOf(seat) ?? restPosture(rest);
  const drawn = inPosture(posture, gestureNow(drawnGestures(b), t)?.activity) ?? rest ?? 'idle';
  return posture && !(drawn in DOING) ? posture : drawn;
}

/** #11075, #11275: what a body in no slot does on the ground: it sleeps there, sits or lies, or gets up from it. */
const groundRest = (b: Body, t: number, seated: boolean) => { if (seated || atSlotAt(b.samples, t)) return null; const r = restAt(b.rests, t), on = groundAt(b.onGround, t); return r && (r === 'sleep' ? on !== 'lie-ground' && on !== 'lay-down' : on !== null && !downThere(on)) ? r : on ?? r; }; // (#11290: who lies there sleeps as it lies)
/** The posture that is; who gets up is in none. */
const restPosture = (r: ReturnType<typeof groundRest>) => (r === 'get-up' || r === 'lay-up' ? null : r);
/** The postures in which the arms are free: a gesture made for one who sits plays over them. */
const ARMS_FREE: ReadonlySet<string> = new Set(['sit', 'sit-ground', KNEELS]);
/** What a body in `posture` is drawn doing: seated or kneeling, on the ground too, a gesture made for it plays; lying, one made lying on the back (sit-ups on a bench); standing, any; as it sits down there, none. */
const inPosture = (posture: string | null, gesture: string | null | undefined) => (posture !== null && ARMS_FREE.has(posture) ? gesture && SEATED_GESTURES.has(gesture) ? gesture : posture : posture === 'lie' && gesture && LYING.has(gesture) ? gesture : posture ?? gesture);

/** The heading of the last step that moved before t, and when that step ended (µs; -Infinity: none, `fallback`). */
function lastHeading(s: readonly WorldSample[], upTo: number, t: number, fallback: number, glides: readonly [number, number][] = []): { heading: number; at: number } {
  for (let k = Math.min(upTo, s.length - 1); k > 0; k--) {
    if (s[k - 1].at > t) continue;
    if (glided(glides, s[k - 1].at, s[k].at)) continue;
    // risen from a seat it faced out of: it stands facing that way, never back the way it walked up to the seat
    const from = s[k].seat ? undefined : s[k - 1].seat?.left ?? s[k - 1].seat?.heading;
    if (from !== undefined) return { heading: from, at: s[k].at };
    if (s[k - 1].seat || s[k].seat) continue;
    const dx = s[k].p[0] - s[k - 1].p[0], dz = s[k].p[2] - s[k - 1].p[2];
    if (Math.hypot(dx, dz) >= 1) return { heading: Math.atan2(dz, dx), at: s[k].at };
  }
  return { heading: fallback, at: -Infinity };
}

/** How fast the drawing turns a standing body to the facing the world set it (rad/s): half a turn in 0.6 s. */
export const TURN_RATE = Math.PI / 0.6;
/** How long the longest turn lasts, half round, µs. */
const TURN_MOST = 600_000;
/** P5d D3: a walk from rest whose travel differs from the standing facing by more than this (rad) turns into it. */
const WALK_START_TURN = 0.35;
/** #11618: a walk's corner sharper than this (rad) is turned over ROUND_US, µs; any other in one tick, as the walk goes. */
const ROUND_TURN = 1, ROUND_US = 300_000;

/**
 * A standing body's heading at t: the world's facing for it once the world turned it after its last step (a walk to a
 * thing ends facing it, worldd `Bodies::face`), else the way that step went. The drawing eases from the one to the other
 * at [TURN_RATE]; the world's body turned at once.
 */
function turnedAt(turns: readonly Turn[], t: number, last: { heading: number; at: number }): number {
  let from = last.heading, to: Turn | null = null;
  for (const r of turns) {
    if (r.at > t) { if (!to && last.at === -Infinity) from = r.from; break; }
    if (r.at < last.at) continue;
    if (to) from = turnFrom(to, from, r.at);
    else if (last.at === -Infinity) from = r.from;
    to = r;
  }
  if (!to) return from;
  return turnFrom(to, from, t);
}

/** A retarget starts from the heading already drawn, including an unfinished earlier turn. `by`: over by then at the latest.
 *  #9799: one with less time than it takes keeps the page's top speed (that of its ease's middle, 1.5 times TURN_RATE) for longer,
 *  up to it and down from it in a tick at the least; it goes faster only where that is not enough. */
function turnFrom(to: Turn & { by?: number }, from: number, t: number): number {
  const d = ((to.to - from) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI;
  const takes = Math.abs(d) / TURN_RATE, has = to.by === undefined ? Infinity : (to.by - to.at) / 1e6, gone = Math.max(0, (t - to.at) / 1e6);
  if (has < takes) {
    if (gone >= has) return from + d;
    const ramp = Math.min(has / 2, Math.max(TICK_US / 1e6, has - takes / 1.5)), rise = (s: number) => s * s / (2 * ramp * (has - ramp));
    return from + d * (gone < ramp ? rise(gone) : gone > has - ramp ? 1 - rise(has - gone) : (gone - ramp / 2) / (has - ramp));
  }
  const u = Math.min(1, gone * TURN_RATE / Math.max(Math.abs(d), 1e-9));
  return from + d * u * u * (3 - 2 * u);
}

/** #11307: turns a body into what its move is aimed at and back out of it as fast as any other turn of a standing body, never in one
 *  tick. Asked tick by tick: `aim` names the aim it has there (null for none), `to` the heading that goes with it; over `by` the hand's contact. */
function aimTurns(): (t: number, aim: number | null, to: number, by?: number) => number {
  let was: { aim: number | null; drawn: number } | null = null, turn: Turn & { by?: number } | null = null;
  return (t, aim, to, by) => {
    if (was && was.aim !== aim) turn = { at: t - TICK_US, from: was.drawn - to, to: 0, by: by !== undefined && by > t ? by : undefined };
    const off = turn ? turnFrom(turn, turn.from, t) : 0;
    if (apart(off, 0) < 1e-9) turn = null;
    was = { aim, drawn: turn ? to + off : to };
    return was.drawn;
  };
}

/** How far apart two headings are (radians, 0 to half round). */
const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));

/** Recorded standing-slot authority, including its deterministic turn-in, independent of sampling order. */
export function standingFacingAt(records: readonly StandingFacing[] | undefined, t: number, ordinary?: number, stationary = true): number | null {
  let last: StandingFacing | undefined;
  for (const r of records ?? []) { if (r.at > t) break; last = r; }
  if (!last || last.heading !== null && !stationary) return null;
  const target = last.heading ?? ordinary;
  if (target === undefined) return null;
  const facing = turnFrom({ at: last.at, from: last.from, to: target }, last.from, t);
  // Leaving hands facing back to the ordinary motion/gesture through the same turn interpolation.
  return last.heading === null && apart(facing, target) < 1e-9 ? null : facing;
}

/** #9637: a walk that ends where the body takes or puts a thing. The world stands it there, turns it to the thing and hands
 *  the thing over at once (the walk's last sample is dated one tick after that). The page draws an arm on its way out
 *  before the moment (REACH_IN), so here it goes out over the walk's last steps, and the turn to the thing ends at the moment
 *  too, as the arm does (a turn too wide for that time, a little after). `from`: the reach begins; `stop`: the walk's end;
 *  `turn`: the turn the world makes there, begun early. facingHandoffs draws it, and whatever comes next from it. */
export type Arrival = { from: number; stop: number; turn?: { at: number; to: number; by?: number } };
export function arrivals(b: Pick<Body, 'samples' | 'gestures' | 'seatMoves' | 'turns'>): Arrival[] {
  const out: Arrival[] = [], s = b.samples, glides = glidesOf(b.seatMoves);
  for (const g of b.gestures ?? []) {
    if (g.activity !== REACH) continue;
    // the last step it walked before the moment
    const at = g.start + REACH_IN, last = firstFrom(s, at + TICK_US + 1) - 1;
    let n = last, way: number | undefined;
    while (n > 0 && s[n].at > g.start && (way = walkedAt(s, glides, n - 1)) === undefined) n--;
    if (way === undefined) continue;
    const stop = s[n].at, turned = b.turns?.find((r) => r.at >= stop && r.at <= stop + TICK_US);
    // (one that walks on past the moment and was not turned there has not arrived)
    if (!turned && last + 1 < s.length && walkedAt(s, glides, last) !== undefined) continue;
    const start = turned ? Math.max(g.start, at - apart(way, turned.to) / TURN_RATE * 1e6) : at;
    out.push({ from: g.start, stop, ...(turned && start < turned.at ? { turn: { at: start, to: turned.to } } : {}) });
  }
  return out;
}

/** #9319: a body that stands and takes hold of a load with others: the world turns it to its hold in that very tick. Here the
 *  turn is over by then, so the hands go out to the load from a body that faces it. It begins as long before as it takes from the
 *  way the body is drawn (a step just taken may still be turning it), and no longer: a page in a still world may know 0.3 s past
 *  the chunk it makes and no more. #9799: where it had drawn past that moment before it knew of the hold (`drawnTo`), the turn
 *  begins where the drawn part ends, or it would start there with a jump, and is over by the hold all the same.
 *  #9733: a body that let go and stands there still does the same for its next hold, from the moment it let go on (where the
 *  world leaves it less time than the turn takes, the turn is over by the hold all the same).
 *  And where the world's carry says its facing no more, `held` is the one it was last drawn at: what comes next turns from there,
 *  and while it `stays` where it let go it keeps that facing until the world turns it or it walks.
 *  Read from the carry feed, for the holds that begin in or after the chunk [from, to] and those that ended up to a turn's length
 *  before it. */
type LetGo = { at: number; held: number; stays: boolean; /** until when what it does is no walk, world µs (#11400) */ climbs?: number };
function carryTurns(b: Pick<Body, 'entity' | 'samples' | 'heading' | 'turns' | 'standing' | 'seatMoves'>, carryHeading: ReturnType<typeof carryHeadings>, arriving: readonly Arrival[], from: number, to: number, drawnTo: Frame['drawnTo']): { begun: Arrival[]; ended: LetGo[] } {
  const begun: Arrival[] = [], ended: LetGo[] = [];
  let before = carryHeading(b.entity, from - TURN_MOST), free = -Infinity;
  if (before !== null && typeof before !== 'number') ended.push({ at: from - TURN_MOST, held: before.stands, stays: true });
  for (let t = from - TURN_MOST + TICK_US; t <= to + TURN_MOST; t += TICK_US) {
    const now = carryHeading(b.entity, t);
    if (typeof now === 'number' && typeof before !== 'number' && motionAt(b.samples, t - TICK_US, b.heading).speed < WALKING) {
      const plan = facingHandoffs(b.samples, b.heading, b.turns, b.standing, b.seatMoves, t - TURN_MOST, arriving, ended);
      const faces = (at: number) => { const own = plan(at) ?? motionAt(b.samples, at, b.heading, b.turns, null, b.seatMoves).heading; return standingFacingAt(b.standing, at, own) ?? own; };
      let at = t; // the latest tick from which the turn still fits
      while (at > Math.max(free, t - TURN_MOST) && apart(faces(at), now) / TURN_RATE * 1e6 > t - at + 1) at -= TICK_US;
      if (drawnTo) at = Math.max(at, Math.min(t - TICK_US, drawnTo(t)));
      begun.push({ from: t, stop: t, turn: { at, to: now, by: t } });
    }
    if (typeof before === 'number' && typeof now !== 'number') { ended.push({ at: t - TICK_US, held: before, stays: now !== null }); free = t; }
    before = now;
  }
  return { begun, ended };
}

/** The newest sample at or before t (its index; -1 where there is none). Some 80 s of samples are kept of a body, and each tick of
 *  a chunk asks this several times: found by halves, never by going through them. */
export function newestAt(samples: readonly { at: number }[], t: number): number {
  let lo = 0, hi = samples.length;
  while (lo < hi) { const mid = (lo + hi) >> 1; if (samples[mid].at <= t) lo = mid + 1; else hi = mid; }
  return lo - 1;
}

/** The first sample at or after `at` (its index; the samples' count where there is none). */
function firstFrom(samples: readonly WorldSample[], at: number): number {
  let lo = 0, hi = samples.length;
  while (lo < hi) { const mid = (lo + hi) >> 1; if (samples[mid].at < at) lo = mid + 1; else hi = mid; }
  return lo;
}

/** The way of the walked step from sample i to the next (atan2(dz, dx)); undefined where the body does not walk it: too
 *  slow, in a seat, or in a glide onto or off one, which is not a walk and has no travel heading (P5d D1a). */
function walkedAt(samples: readonly WorldSample[], glides: readonly [number, number][], i: number): number | undefined {
  const a = samples[i], b = samples[i + 1], dx = b.p[0] - a.p[0], dz = b.p[2] - a.p[2], seconds = (b.at - a.at) / 1e6;
  return !(a.seat || b.seat) && !glided(glides, a.at, b.at) && seconds > 0 && Math.hypot(dx, dz) / POS_Q / seconds >= WALKING ? Math.atan2(dz, dx) : undefined;
}

/** #9507: the newest sample at or before `since` at which the body faces its travel whatever it did before: it has walked
 *  long enough for any turn it could have been in to be over. The plan may start there, so its cost does not grow with the
 *  past that is kept. -1 where there is none. */
function facesTravel(samples: readonly WorldSample[], glides: readonly [number, number][], standing: readonly StandingFacing[], moves: readonly SeatMove[], since: number, arriving: readonly Arrival[]): number {
  const last = Math.min(firstFrom(samples, since + 1), samples.length - 1) - 1;
  for (let span = 8; last >= 0; span *= 4) {
    const first = Math.max(0, last - span);
    let found = -1, from = 0, to = 0, most = -1; // a turn to `to`, begun at `from` or before, of at most `most`; -1: not known
    for (let i = first; i <= last; i++) {
      const at = samples[i].at, toward = walkedAt(samples, glides, i);
      // a standing slot's front owns the body here, or the turn out of it (0.6 s at most); a sit's turn starts between two samples
      if (toward === undefined || standing.some((r, j) => r.at <= at && !(standing[j + 1]?.at <= at) && (r.heading !== null || at - r.at < 1e6))
        || moves.some(m => m.kind === 'sit' && m.start <= at && !(samples[i - 1]?.at >= m.start))
        || arriving.some(a => a.turn && a.turn.at <= at && at < a.stop)) { // (it turns to the thing it takes)
        most = -1; continue; }
      if (most < 0) most = Math.PI;
      else if (at - from > most / TURN_RATE * 1e6 + 1) { most = apart(toward, to); if (most <= ROUND_TURN) { found = i; most = 0; } } // (#11618: a sharp corner it goes round)
      else {
        const change = apart(toward, to); if (change <= 1e-9) continue; // the same turn runs on
        most = Math.min(Math.PI, most - Math.abs(turnFrom({ at: from, from: 0, to: most }, 0, at)) + change);
      }
      from = at; to = toward;
    }
    if (found >= 0 || !first) return found;
  }
  return -1;
}

/** A native standing turn or slot release keeps its attained facing when walking starts. Compile from public
 * timestamps once per chunk; sampling this plan never depends on an earlier draw or the chunk's loop fallback.
 * `since`: the earliest time it will be asked for (µs); the plan is then made from no further back than it must be. */
export function facingHandoffs(samples: readonly WorldSample[], heading: number, turns: readonly Turn[] = [], standing: readonly StandingFacing[] = [], moves: readonly SeatMove[] = [], since = -Infinity, arriving: readonly Arrival[] = [], ended: readonly LetGo[] = []): (t: number) => number | null {
  type Event = { at: number; held?: number; stays?: boolean; native?: Pick<Turn, 'at' | 'to'> & { by?: number }; until?: number; toward?: number; walking?: boolean; seat?: Seat; left?: number; sit?: number; back?: boolean };
  const glides = [...glidesOf(moves), ...ended.flatMap((e): [number, number][] => e.climbs === undefined ? [] : [[e.at, e.climbs]])], start = facesTravel(samples, glides, standing, moves, since, arriving);
  const after = samples[start]?.at ?? -Infinity;
  const events: Event[] = [];
  // #11366: the world turns whoever lies down to the place, not to the way it lies, and the page dates that by the part it came in: from the start
  // until it is handed in, or broken off, the way it goes to lie is the drawing's. Broken off, it turns to where the world has it, or back
  for (const native of turns) {
    const m = moves.find(m => m.faces !== undefined && native.at > m.start && native.at <= Math.min(m.cut ?? Infinity, m.contact + TICK_US));
    const at = !m ? native.at : neverIn(m, sitSeat(samples, m)) ? m.cut! + 1 : -Infinity; if (at > after) events.push({ at, native });
  }
  // #9637: the turn a walk to a thing ends with, begun over its last steps; they turn it no more, nor does the world's record of it
  for (const { turn, stop } of arriving) if (turn && turn.at > after) events.push({ at: turn.at, native: turn, until: stop });
  for (const e of ended) if (e.at > after) events.push(e);
  for (let i = start + 1; i + 1 < samples.length; i++) {
    const toward = walkedAt(samples, glides, i);
    events.push({ at: samples[i].at, walking: toward !== undefined, seat: samples[i].seat, left: samples[i - 1]?.seat?.left, toward });
  }
  const newest = samples.at(-1);
  if (newest) events.push({ at: newest.at, walking: false, seat: newest.seat, left: samples.at(-2)?.seat?.left });
  // P5d D2: a recorded sit, or lie, turns the drawing to its seat's facing from its start, not at the hand-over
  const sits = new Set<number>();
  for (const m of moves) {
    if (m.kind === 'rise') continue;
    const seat = sitSeat(samples, m);
    // #11366: the page has drawn half of a lying down before the world hands the body in, so it turns to the way the place it goes to lies; handed
    // into another, it turns on from there
    const to = m.faces ?? seat?.seat?.heading; if (to === undefined || seat?.seat?.ride) continue;
    if (m.start > after) events.push({ at: m.start, sit: to });
    if (neverIn(m, seat)) { if (m.cut! > after) events.push({ at: m.cut!, back: true, stays: !!m.climbed }); continue; } // (back onto a line of holds: that says how it faces)
    if (seat) sits.add(seat.at);
  }
  // Native facing at a movement's start is the standing left limit, before that new segment owns travel direction.
  const order = (e: Event) => e.native || e.held !== undefined ? 0 : e.sit !== undefined || e.back ? 1 : 2;
  events.sort((a, b) => a.at - b.at || order(a) - order(b));
  const movingAfter = new Map(events.filter(e => order(e) > 1).map(e => [e.at, e.walking]));
  const plan: { at: number; turn: Turn & { by?: number } | null }[] = [];
  let moving = false, ordinary = turns[0]?.from ?? heading, turn: Turn & { by?: number } | null = null, seated = false, seen = false, arrival: { turn: Turn; until: number } | null = null, stood = ordinary; // (`stood`: how it faced before it went to lie)
  if (start >= 0) { moving = seen = true; ordinary = walkedAt(samples, glides, start)!; plan.push({ at: after, turn: null }); }
  const differ = (a: number, b: number, by = 1e-9) => apart(a, b) > by;
  for (const e of events) {
    if (e.left !== undefined) { ordinary = e.left; turn = null; plan.push({ at: e.at, turn }); } // #4932: up from what was driven since they sat down
    const attained: number = turn ? turnFrom(turn, turn.from, e.at) : ordinary;
    if (e.held !== undefined) {
      if (e.stays) ordinary = e.held;
      turn = { at: e.at, from: e.held, to: ordinary };
    } else if (e.until !== undefined) {
      turn = { at: e.at, from: attained, to: e.native!.to, by: e.native!.by }; ordinary = turn.to; arrival = { turn, until: e.until };
    } else if (e.native) {
      if (arrival?.turn === turn && (e.at < arrival!.until || !differ(e.native.to, arrival!.turn.to))) continue; // (what it turns to is what comes)
      if (moving && movingAfter.get(e.at) !== false) continue; // travel owns a turn made during its ongoing segment
      const from: number = standingFacingAt(standing, e.at, attained) ?? attained;
      turn = { at: e.at, from, to: e.native.to }; ordinary = turn.to;
    } else if (e.back) {
      ordinary = e.stays ? attained : stood; turn = { at: e.at, from: attained, to: ordinary };
    } else if (e.sit !== undefined) {
      stood = ordinary;
      if (!turn || differ(turn.to, e.sit)) turn = { at: e.at, from: standingFacingAt(standing, e.at, attained) ?? attained, to: e.sit };
      ordinary = e.sit;
    } else {
      const wasMoving = moving && !(arrival?.turn === turn && e.at >= arrival!.until), wasSeen = seen;
      moving = e.walking!; seen = true;
      if (arrival?.turn === turn && e.at < arrival!.until) continue;
      if (e.seat) {
        const into = !seated; seated = true;
        const to = e.seat.heading;
        // A ride follows its vehicle; a body first seen seated is not turned. With no record, the turn into the seat
        // starts at the hand-over (D2); a recorded sit's began at its start and runs on.
        if (e.seat.ride || to === undefined || into && !wasSeen) turn = null;
        else if (!(turn && !differ(turn.to, to) && (!into || sits.has(e.at)))) turn = into ? { at: e.at, from: standingFacingAt(standing, e.at, attained) ?? attained, to } : null;
        ordinary = to ?? ordinary; plan.push({ at: e.at, turn }); continue;
      }
      seated = false;
      if (e.toward === undefined) continue;
      const owned = standingFacingAt(standing, e.at, attained);
      const pending = turn && differ(attained, turn.to);
      if (owned === null && pending && turn!.by! > e.at && wasMoving && !differ(e.toward, turn!.to, ROUND_TURN)) {
        // #11618: a way that bends on while it goes round a corner takes the rest of that turn with it: it is round as soon
        const on = Math.atan2(Math.sin(e.toward - turn!.to), Math.cos(e.toward - turn!.to));
        turn = { ...turn!, from: turn!.from + on, to: turn!.to + on };
      } else if (owned !== null || pending) {
        // A matching native target already turning before the first step retains that original phase.
        if (!turn || !pending || owned !== null && differ(owned, attained) || differ(e.toward, turn.to))
          turn = { at: e.at, from: owned ?? attained, to: e.toward };
      } else if (!wasMoving && wasSeen && differ(e.toward, attained, WALK_START_TURN)) {
        // P5d D3: a walk from rest turns into its travel over the drawing's turn, not in one tick
        turn = { at: e.at, from: attained, to: e.toward };
      } else if (wasMoving && differ(e.toward, attained, ROUND_TURN)) {
        // #11618: who walks back the way it came, or off to its side, goes round; it was turned about between two pictures
        // (a hair off, so that a turn of exactly half round goes on to the same side)
        turn = { at: e.at, from: attained + 1e-6, to: e.toward, by: e.at + ROUND_US };
      } else turn = null;
      ordinary = e.toward;
    }
    plan.push({ at: e.at, turn });
  }
  return t => {
    let last: Turn & { by?: number } | null = null;
    for (const e of plan) { if (e.at > t) break; last = e.turn; }
    return last ? turnFrom(last, last.from, t) : null;
  };
}

/** How long a let-go hand hold stays in the take after it ends, µs: the old renderer lowers both arms over it
 *  (apps/web/src/people/social/hand-hold.ts RELEASE_SECONDS), and an idle gesture held off meanwhile is back in full (hand-games.ts
 *  HOLD_OFF, FADE): 0.9 + 1 + 1.4 s. At 2.6 s a hand jumped by half that gesture (#12068). */
const HOLD_TAIL = 3_300_000;

/**
 * 0.134 T2 on the old page: body `b`'s hand hold at world time `t`, as the old renderer's `human.handHold` (entry 35),
 * or null. Its hands join from the held move's start (`since`, an absolute take tick) and part from its end (`release`).
 * The pair stand side by side facing one way: the one on the left holds with its right hand, the other with its left. Two who
 * stand face to face hold on one side of the line between them: one its left hand, the other its right, by their names, so
 * that both make the same choice.
 */
export function holdState(b: Body, byNode: ReadonlyMap<string, Body>, t: number): { with: string; hand: 'left' | 'right'; since: number; release?: number; facing?: true; moves?: true } | null {
  let h: Gesture | undefined;
  for (const g of b.gestures ?? []) if (g.hold && g.target && g.start <= t && t < g.end + HOLD_TAIL) h = g;
  const other = h?.target ? byNode.get(h.target) : undefined;
  if (!h || !other) return null;
  const p = positionAt(b.samples, h.start), q = positionAt(other.samples, h.start);
  if (!p || !q) return null;
  const f = motionAt(b.samples, h.start, b.heading, b.turns).heading;
  // The partner to the right of the way the body faces (+z of a body facing +x) is held with the right hand.
  const aside = Math.cos(f) * (q[2] - p[2]) - Math.sin(f) * (q[0] - p[0]), ahead = Math.cos(f) * (q[0] - p[0]) + Math.sin(f) * (q[2] - p[2]);
  const facing = ahead > Math.abs(aside), right = facing ? b.entity > other.entity : aside >= 0;
  const tick = (us: number) => Math.round(us / TICK_US);
  return { with: other.entity, hand: right ? 'right' : 'left', since: tick(h.start), ...(t >= h.end ? { release: tick(h.end) } : {}), ...(facing ? { facing } : {}), ...(h.activity ? { moves: true } : {}) };
}

/** The last whole chunk's end tick at or before world time `t` µs. */
export const chunkEnd = (t: number, ticks = TICKS) => Math.floor(t / TICK_US / ticks) * ticks;

/** The static part of every chunk's final state: the world clock and anything else the page reads beside entities.
 *  `drawnTo` (#9799) is not in it: the live page's answer to how far (world µs) it had drawn when it first knew of moment t, so
 *  that nothing drawn ahead of that moment begins in a chunk made without it. Unset: every chunk is made knowing all.
 *  `carries`: how a window of the past has its carriers turned, from the holds of its own time. Unset: the page's (carry-heading.ts). */
export type Frame = { rulesVersion: string; datetime: string | null; renderSceneRef?: unknown; drawnTo?: (t: number) => number; carries?: () => CarryHeading };

/** #9788: a reach for which a body may have to go down: the hand, where its thing is from the body as it stands at the world's moment
 *  (m ahead, to its right, up), that moment (world µs), how long the body has to go down and how much of that it stands (s), and when it
 *  leaves, once it does (world µs). How low it goes is the drawing's: the world says where the hand is, and when. */
type Low = readonly ['left' | 'right', ahead: number, aside: number, up: number, at: number, has: number, stood: number, off?: number];
/** How long before the moment a body may begin to go down, and when after it it is up again at the latest, µs; and the height (mm)
 *  above which nothing asks for it. */
const LOW_BEFORE = 700_000, LOW_AFTER = 1_300_000, LOW_UP = 700;
/** The reaches of a chunk (world µs) for low things. A body begins at most LOW_BEFORE ahead, and never in a part the page had drawn
 *  before it knew (`Frame.drawnTo`); of one that walks up to it only the time it stands counts as such, the arm's own at least. */
function lowsOf(b: Body, from: number, to: number, drawnTo: Frame['drawnTo']): Low[] {
  const out: Low[] = [], s = b.samples, mm = (n: number) => Math.round(n) / 1000;
  for (const g of b.gestures ?? []) {
    const at = g.start + REACH_IN, p = g.activity === REACH && g.hand && g.touch && at - LOW_BEFORE < to && at + LOW_AFTER > from ? positionAt(s, at) : null;
    if (!p || g.touch![2] - p[1] > LOW_UP || seatNow(b, at)) continue;
    let stands = -Infinity, off = g.end < at + REACH_HOLD + REACH_OUT ? g.end : Infinity;
    for (let i = 0; i + 1 < s.length; i++) {
      const d = Math.hypot(s[i + 1].p[0] - s[i].p[0], s[i + 1].p[2] - s[i].p[2]) / POS_Q;
      if (!d || d < WALKING * (s[i + 1].at - s[i].at) / 1e6) continue;
      if (s[i].at >= at + TICK_US) { off = Math.min(off, s[i].at); break; } // (a walk up to it may end the tick after)
      stands = Math.min(at, s[i + 1].at);
    }
    const turn = b.turns?.filter((x) => x.at <= at + TICK_US).at(-1), h = turn && turn.at >= stands - TICK_US ? turn.to : motionAt(s, at, b.heading, b.turns, null, b.seatMoves).heading;
    const x = g.touch![0] - p[0], z = g.touch![1] - p[2], c = Math.cos(h), n = Math.sin(h);
    const has = Math.min(LOW_BEFORE, Math.max(TICK_US, at - (drawnTo?.(at) ?? -Infinity))), stood = Math.min(has, Math.max(REACH_IN, at - stands));
    out.push([g.hand!, mm(x * c + z * n), mm(z * c - x * n), mm(g.touch![2] - p[1]), at, has / 1e6, stood / 1e6, ...(off < Infinity ? [off] : []) as [number?]]);
  }
  return out;
}

/**
 * The recorded chunk [fromTick, fromTick + ticks] (TICKS unless given) for these bodies, in the shape the old server streams (mars-take/4).
 * A body with no sample at or before the chunk's end is not in it, nor one the copy stopped placing before it began.
 */
export function chunkOf(bodies: readonly Body[], fromTick: number, frame: Frame, ticks = TICKS, things: readonly Thing[] = [], ladders: readonly Ladder[] = []): RecordedChunk {
  const tracks: Record<string, number[][]> = {}, changes: [number, string, string, unknown][] = [], entities: Record<string, unknown> = {};
  const events: ReturnType<typeof markOf>[] = [];
  const endUs = (fromTick + ticks) * TICK_US;
  const byNode = new Map(bodies.flatMap((b) => (b.node ? [[b.node, b] as const] : []))), carryHeading = (frame.carries ?? carryHeadings)();
  for (const body of bodies) {
    const gestures = drawnGestures(body), b = gestures === body.gestures ? body : { ...body, gestures };
    if (!b.samples.length || b.samples[0].at > endUs || (b.until !== undefined && fromTick * TICK_US >= b.until)) continue;
    const track: number[][] = [];
    const own = arrivals(b), carry = carryTurns(b, carryHeading, own, fromTick * TICK_US, endUs, frame.drawnTo), arriving = carry.begun.length ? [...own, ...carry.begun] : own;
    const handoffAt = facingHandoffs(b.samples, b.heading, b.turns, b.standing, b.seatMoves, fromTick * TICK_US, arriving, b.holdClimbs ? [...carry.ended, ...standsAfter(b.holdClimbs)] : carry.ended);
    const lows = lowsOf(b, fromTick * TICK_US, endUs, frame.drawnTo); let lowKey = 'null';
    let exchangeAt: number | undefined;
    let baseActivity: string | null | undefined;
    let activity = '', speedQ: number | null = -1, heading = b.heading, p: [number, number, number] = b.samples[0].p;
    let pressKey: string | undefined, pointKey: string | undefined, touchKey: string | undefined, otherKey: string | undefined, takenKey: string | undefined, reachKey: string | undefined, seatMoveKey: string | undefined, spanKey: string | undefined, gestureHand: 'left' | 'right' | null | undefined, loopHand: 'left' | 'right' | null | undefined, moveHand: 'left' | 'right' | null | undefined;
    let steersKey: string | undefined, pedalsKey: string | undefined, leversKey: string | undefined, hangsKey: string | undefined, juggleKey: string | undefined, acts = false, onBeat: string | null | undefined, instrument: string | null | undefined, heardAtThing = false, playedKey: string | undefined;
    let heldSet: HeldSet | undefined;
    let consume: ConsumeMove | undefined;
    let seatH: number | null | undefined, beside: string | null | undefined, prop: string | null | undefined, partner: string | null | undefined, hold: string | null | undefined, layIn: LieIn | null | undefined, seatIn: string | null | undefined, inSlot: number | undefined, dozesKey: string | undefined, downKey: string | undefined;
    // E205: its climbs, drawn on the rungs (frame-gait.ts) while its place is on a ladder's line
    // #5563: where the world gives the ladder's rungs and what is on them, they are drawn as every line of holds is; the
    // body turns to the ladder and back the same way in both.
    const held = ladderClimbs(b.holdClimbs), climbs = climbsOf(b.samples, ladders, held);
    const turned: Turned[] = [...climbs, ...held.flatMap((h) => h.facing === null ? [] : [{ from: h.from, off: h.off, facing: h.facing }])].sort((a, c) => a.from - c.from);
    let on: string | null | undefined, way = 1, holdKey: string | undefined;
    // (a turn to an aim, or back from one, may have begun up to two turns' length before this chunk)
    const eased = aimTurns(), before = b.gestures?.some((x) => (x.target || x.toward) && x.start < endUs && x.end > fromTick * TICK_US - 2 * TURN_MOST) ? -2 * TURN_MOST / TICK_US : 0;
    for (let k = before; k <= ticks; k++) {
      const t = (fromTick + k) * TICK_US;
      if (k < 0 && t < b.samples[0].at) continue;
      // #5585: the body's last chunk says so: the page beams it up from where it was last drawn (WorldFading's
      // leavingBeams). Only a body that leaves the stream has `until`; one that walks away, sits or sleeps has none.
      if (k === 0 && b.until !== undefined && b.until <= endUs) changes.push([0, b.entity, 'leaving', true]);
      p = positionAt(b.samples, t)!; const up = onItsFloor(b, t); if (up) p = [p[0], p[1] + up, p[2]];
      const said = carryHeading(b.entity, t), carried = typeof said === 'number' ? said : null, m = motionAt(b.samples, t, heading, b.turns, carried, b.seatMoves);
      const seatHere = seatNow(b, t);
      heading = m.heading;
      const walking = m.speed >= WALKING, reaching = walking && arriving.some((a) => a.from <= t && t < a.stop);
      // 0.134 B4: a gesture aimed at another body faces it and names it the partner (the old paired poses meet it); a
      // held hand is the old renderer's hand hold with it. An aimed gesture at a thing (B1) turns the standing body
      // toward where its target stood, unless a declared standing slot owns its front. The drawing turns; the body
      // in the world does not. A fixed slot front alone does not establish target-directed arm depiction.
      const g = walking && !reaching ? null : gestureNow(b.gestures, t), other = g?.target && g.target !== b.node ? byNode.get(g.target) : undefined;
      const op = other ? positionAt(other.samples, t) : null;
      const aim: [number, number] | null = op && !g?.hold ? [op[0], op[2]] : g?.toward && !g.hold && !seatHere ? [g.toward[0], g.toward[1]] : null;
      // #11302: who sits keeps the way their seat faces: their trunk and head turn to whom their act is aimed at (`aside`, activity-poses.ts)
      const aimed = aim !== null && !seatHere && Math.hypot(aim[0] - p[0], aim[1] - p[2]) > 1, ordinary = aimed ? Math.atan2(aim![1] - p[2], aim![0] - p[0]) : heading;
      // #4932: in a thing that was driven, whatever way they turn in the seat turns with it, until they have left it
      const under = seatAt(b.samples, t), by = under && !under.ride && under.heading !== undefined ? under.turns?.(t) ?? null : null;
      const plan = aimed && by === null ? null : handoffAt(t);
      const handoff = by === null || plan === null ? plan ?? by : Math.atan2(Math.sin(plan + by - under!.heading!), Math.cos(plan + by - under!.heading!));
      const standing = !seatHere && carried === null
        ? standingFacingAt(b.standing, t, handoff ?? ordinary, !walking) ?? handoff : null;
      // P5d D2: seated, the drawing still eases into the seat's facing
      const drawn = eased(t, aimed ? g!.start : null, standing ?? (seatHere && !seatHere.ride ? handoff ?? ordinary : ordinary), g?.press?.contact ?? g?.point?.ends[0] ?? g?.meets?.contact);
      if (k < 0) continue;
      // #6491: the partner is the world's: the body its move is aimed at (in pairs, the activity node's partner),
      // never a guess from ids. Dancers on one beat need none to stay in step: each is drawn on the world's beat (`onBeat`).
      const nextPartner = g && !g.hold && other ? other.entity : null;
      if (k < ticks && nextPartner !== (partner ?? null)) { changes.push([k, b.entity, 'partner', nextPartner]); partner = nextPartner; }
      const rec = b.exchanges?.[newestAt(b.exchanges, t)];
      const exchange = rec?.other && atSlotAt(b.samples,t) && !walking && !holdLineAt(b.holdClimbs,t) ? rec : undefined;
      // A swing without a fixed hand target uses the recorded stroke. Other presses
      // and any explicit world contacts retain ownership of the arm.
      const presses = pressAt(b.gestures, t);
      const keep = exchange ? presses?.filter(p => p.at || !b.gestures?.some(m => m.swing && m.start === p.start)) : presses;
      const press = keep?.length ? keep : null, nextPress = JSON.stringify(press);
      const point = pointAimAt(b.gestures, t), nextPoint = JSON.stringify(point);
      if (k < ticks && nextPoint !== pointKey) { changes.push([k, b.entity, 'pointAim', point]); pointKey = nextPoint; }
      if (k < ticks && nextPress !== pressKey) { changes.push([k, b.entity, 'formPress', press]); pressKey = nextPress; }
      // #8301: where the world says the moving hand touches (a diner's bowl), world metres, for the page to put it there
      const touch = touchAt(b.gestures, t), nextTouch = JSON.stringify(touch);
      if (k < ticks && nextTouch !== (touchKey ?? 'null')) { changes.push([k, b.entity, 'handAt', touch]); touchKey = nextTouch; }
      // #8653: and, while a hand reaches for a thing, where the body's other move has its hand
      const otherTouch = otherTouchAt(b.gestures, t), nextOther = JSON.stringify(otherTouch);
      if (k < ticks && nextOther !== (otherKey ?? 'null')) { changes.push([k, b.entity, 'otherAt', otherTouch]); otherKey = nextOther; }
      const taken = takenAt(b.gestures, t), nextTaken = JSON.stringify(taken);
      if (k < ticks && nextTaken !== (takenKey ?? 'null')) { changes.push([k, b.entity, 'takenAt', taken]); takenKey = nextTaken; }
      // #9788: and what it goes down for, from before the arm goes out until it is up again
      const low = lows.filter((l) => l[4] - l[5] * 1e6 <= t && t < l[4] + LOW_AFTER), nextLow = low.length ? JSON.stringify(low) : 'null';
      if (k < ticks && nextLow !== lowKey) { changes.push([k, b.entity, 'lows', low.length ? low : null]); lowKey = nextLow; }
      // #6028: a one-hand gesture is drawn on the arm its record names; a take whose records name none never names it.
      const hand = gestureHandAt(b.gestures, t);
      if (k < ticks && hand !== (gestureHand ?? null)) { changes.push([k, b.entity, 'gestureHand', hand]); gestureHand = hand; }
      const loops = loopHandAt(b.gestures, t);
      if (k < ticks && loops !== (loopHand ?? null)) { changes.push([k, b.entity, 'loopHand', loops]); loopHand = loops; }
      const moves = moveHandAt(b.gestures, t);
      if (k < ticks && moves !== (moveHand ?? null)) { changes.push([k, b.entity, 'moveHand', moves]); moveHand = moves; }
      // #8127: as a member of an activity, the move is drawn on the world's beat and not the body's own phase.
      const beat = walking ? null : onBeatAt(b.gestures, t);
      if (k < ticks && beat !== (onBeat ?? null)) { changes.push([k, b.entity, 'onBeat', beat]); onBeat = beat; }
      // #7453: on a line of holds the page draws each hand and foot where the world's record says (hold-line-pose.ts), and
      // no seat clip plays over the climb
      const holdLine = holdLineAt(b.holdClimbs, t), nextLine = holdLine ? JSON.stringify(holdLine) : null;
      if (k < ticks && nextLine !== (holdKey ?? null) && (holdLine !== null || holdKey !== undefined)) { changes.push([k, b.entity, 'holdLine', holdLine]); holdKey = nextLine ?? undefined; }
      // #8013: on the holds, and up the line holding on once climbed: the climb's activity, never its place's posture
      const onHolds = onLineAt(b.holdClimbs, t);
      // P5d D1b: the sit or rise being drawn, so the page plays its clip over the world's record (take-replay.ts)
      const own = seatMoveRec(b.seatMoves, t), move = holdLine && !own?.climbed ? null : seatOf(b, own), nextMove = JSON.stringify(move);
      if (k < ticks && nextMove !== seatMoveKey && (move !== null || seatMoveKey !== undefined)) { changes.push([k, b.entity, 'seatMove', move]); seatMoveKey = nextMove; }
      // #5624: the newest one-off gesture, so the page draws its age and its return from the record and the clock only
      const span = gestureSpanRec(exchange ? b.gestures?.filter((x) => !x.swing || x.press?.at) : b.gestures, t, (node) => byNode.get(node)?.entity), nextSpan = JSON.stringify(span);
      if (k < ticks && nextSpan !== spanKey && (span !== null || spanKey !== undefined)) { changes.push([k, b.entity, 'gestureSpan', span]); spanKey = nextSpan; }
      const held = holdState(b, byNode, t), nextHold = held ? JSON.stringify(held) : null;
      if (k < ticks && nextHold !== (hold ?? null)) { changes.push([k, b.entity, 'handHold', held]); hold = nextHold; }
      // E205: on a ladder and just off it, the drawing turns to face it and back (climbHeading)
      const climbed = turned.length && !seatHere ? climbHeading(turned, b.samples, t, b.heading, drawn) : null;
      if (k < ticks && exchangeAt !== exchange?.at) {
        exchangeAt = exchange?.at;
        changes.push([k, b.entity, 'exchange', exchange ? { host: exchange.host, count: exchange.count, ready: exchange.ready, contact: exchange.contact ?? null, arriving: exchange.arriving ?? null } : null]);
      }
      track.push([k, Math.round(p[0]), Math.round(p[1]), Math.round(p[2]), Math.round((climbed ?? exchange?.yaw ?? drawn) * ANG_Q)]);
      if (k === 0) { changes.push([0, b.entity, 'present', true], [0, b.entity, 'level', 0]); if (b.look) changes.push([0, b.entity, 'body', b.look]); if (b.size) changes.push([0, b.entity, 'bodySize', b.size]); }
      // #5064: a juggle is one record on the body from its start until its hands are down (juggle.ts draws the balls
      // and the hands from it and the clock); while its balls are in the air the set is not also drawn in the hand.
      const juggle = walking ? null : juggleAt(b.gestures, t), nextJuggle = juggle ? JSON.stringify(juggle) : null;
      if (k < ticks && nextJuggle !== (juggleKey ?? null) && (juggle !== null || juggleKey !== undefined)) { changes.push([k, b.entity, 'juggleV1', juggle]); juggleKey = nextJuggle ?? undefined; }
      const seat = walking ? null : seatHere, nextSeat = seat && !seat.ride ? seat.height / POS_Q : null;
      const nextProp = juggle && juggleBallsOut(juggle, fromTick + k) ? null : heldAt(b.held, t);
      if (k < ticks && nextSeat !== (seatH ?? null)) { changes.push([k, b.entity, 'seatHeight', nextSeat]); seatH = nextSeat; }
      const nextBeside = seat?.beside ?? null, saysBeside = nextBeside && nextBeside.join(); if (k < ticks && saysBeside !== (beside ?? null)) { changes.push([k, b.entity, 'layBeside', nextBeside]); beside = saysBeside; } // #11303
      const lain = seat?.within ?? null; if (k < ticks && lain !== (layIn ?? null)) { changes.push([k, b.entity, 'layIn', lain]); layIn = lain; } // #11741
      // #6812: the thing whose slot holds the body (the world's newest sample's), by the page's id: the page draws the body
      // in that thing's drawn frame (its bob and roll), so a boat does not rock through its rider
      const nextSeatIn = seatAt(b.samples, t)?.in ?? null;
      if (k < ticks && nextSeatIn !== (seatIn ?? null) && (nextSeatIn !== null || seatIn !== undefined)) { changes.push([k, b.entity, 'seatIn', nextSeatIn]); seatIn = nextSeatIn; }
      // #5979, #7796: whether the world's newest sample holds the body at a slot's point, a seat's or a standing place's
      // (a ride's place too, #7821), which says which height its pose carries (recorded-body.ts poseLift): the slot's,
      // not its hover. The world moves it into or out of the slot in one tick and
      // the page blends the track between ticks, so this is a keyframe of 0 or 1 that the page blends the same way
      // (INTERP_FIELDS): the tick before a change holds the old value, and the drawn ground point never steps.
      const nowIn = atSlotAt(b.samples, t), nextIn = atSlotAt(b.samples, t + TICK_US);
      if (k < ticks && (nowIn !== inSlot || nextIn !== nowIn)) { changes.push([k, b.entity, 'inSlot', nowIn]); inSlot = nowIn; }
      const down = floatsDown(b, t), nextDown = JSON.stringify(down);
      if (k < ticks && nextDown !== (downKey ?? 'null')) { changes.push([k, b.entity, 'floatsDown', down]); downKey = nextDown; }
      const dozes = dozesAt(b, t, !seatHere), nextDozes = JSON.stringify(dozes);
      if (k < ticks && nextDozes !== (dozesKey ?? 'null')) { changes.push([k, b.entity, 'dozes', dozes]); dozesKey = nextDozes; }
      if (k < ticks && nextProp !== prop && (nextProp !== null || prop !== undefined)) { changes.push([k, b.entity, 'prop', nextProp]); prop = nextProp; }
      const nextConsume = consumeAt(b.consumes, t);
      if (k < ticks && nextConsume !== consume) { changes.push([k, b.entity, 'consumeMove', nextConsume]); consume = nextConsume; }
      const nextHeldSet = heldEntriesAt(b.heldEntries, t);
      if (k < ticks && nextHeldSet !== heldSet) { changes.push([k, b.entity, 'heldEntries', nextHeldSet]); heldSet = nextHeldSet; }
      // A gesture plays where the body stands; seated or lying it keeps its posture (the old poses are standing ones).
      const rest = walking ? null : groundRest(b, t, !!seatHere), posture = postureOf(seat) ?? restPosture(rest);
      const nextBase = posture !== null && ARMS_FREE.has(posture) ? posture : null;
      if (k < ticks && nextBase !== baseActivity) { changes.push([k, b.entity, 'baseActivity', nextBase]); baseActivity = nextBase; }
      // #4932: the hands of whoever drives a thing are on what it is steered by once the body sits; a move of its own or a
      // thing in a hand takes them from it, until that is over
      const steers = posture === 'sit' && seat?.holds && !(move && (move.kind !== 'sit' || t < move.land)) && !g && !nextProp && !nextHeldSet?.entries.length ? seat.holds : null, rounds = steers && seat!.rounds;
      const nextSteers = steers ? { at: steers, ...(rounds ? { rounds } : {}), ...(steers && seat!.rider ? { rider: true } : {}), since: (b.gestures ?? []).reduce((s, x) => x.end <= t ? Math.max(s, x.end) : s, move?.land ?? 0) } : null, steersNow = JSON.stringify(nextSteers);
      if (k < ticks && steersNow !== (steersKey ?? 'null')) { changes.push([k, b.entity, 'steersBy', nextSteers]); steersKey = steersNow; }
      // #10414: and its feet on the pedals, whatever its hands do: from when it sits there until it begins to get up
      const pedalled = pedalledBy(b, t), pedalsNow = JSON.stringify(pedalled);
      if (k < ticks && pedalsNow !== (pedalsKey ?? 'null')) { changes.push([k, b.entity, 'pedals', pedalled]); pedalsKey = pedalsNow; }
      // #11068: or its hands on the levers it drives its thing by, while that goes
      const pulled = nextProp || nextHeldSet?.entries.length ? null : leveredBy(b, t), leversNow = JSON.stringify(pulled);
      if (k < ticks && leversNow !== (leversKey ?? 'null')) { changes.push([k, b.entity, 'levers', pulled]); leversKey = leversNow; }
      // #11134: or goes to and fro in a place that hangs
      const hung = hungIn(b, t), hungNow = JSON.stringify(hung);
      if (k < ticks && hungNow !== (hangsKey ?? 'null')) { changes.push([k, b.entity, 'hangs', hung]); hangsKey = hungNow; }
      const climb = climbs.length ? climbAt(climbs, b.samples, t) : null;
      if (climb?.way) way = climb.way;
      const nextOn = climb?.on ?? null;
      if (k < ticks && nextOn !== (on ?? null)) { changes.push([k, b.entity, 'on', nextOn]); on = nextOn; }
      // #11931: whoever plays an instrument alone has no move for it: the thing says that it sounds, and who plays it. A move of
      // its own, a thing in the hand, a step, or getting on or off the seat comes first
      const solo = walking || g || rest || nextProp || nextHeldSet?.entries.length || posture && posture !== 'sit' || move && (move.kind !== 'sit' || t < move.land) ? null : soloAt(b.plays, t);
      const nextActivity = exchange && g?.swing && !g.press?.at ? 'idle' : climb ? way > 0 ? 'climb-up' : 'climb-down' : onHolds ? onHolds.up ? 'climb-up' : 'climb-down' : walking && !reaching ? 'walk' : inPosture(posture, solo ? 'play-music' : g?.activity) ?? rest ?? 'idle';
      if (nextActivity !== activity && k < ticks) { changes.push([k, b.entity, 'activity', nextActivity]); activity = nextActivity; }
      // #12035: whether the world has an act under way on it that lasts and that is drawn: for the camera, whatever the act is called
      const nextActs = !walking && (!!juggle || nextActivity === 'play-music' || !!g?.activity && g.activity === nextActivity && g.end - g.start >= ACT_LASTS);
      if (k < ticks && nextActs !== acts) { changes.push([k, b.entity, 'acts', nextActs]); acts = nextActs; }
      // #9685: a body that reaches with both hands: each hand's own place and start
      const reaches = nextActivity === REACH ? reachesAt(b.gestures, t) : null, nextReach = JSON.stringify(reaches);
      if (k < ticks && nextReach !== (reachKey ?? 'null')) { changes.push([k, b.entity, 'reaches', reaches]); reachKey = nextReach; }
      // #8134: playing music, the instrument is the one it sits at, or the one in its hand (the music pose draws it).
      // A card player's cards are the hand the world puts in its hand (#8219), drawn from heldEntries like any held thing.
      const nextInstrument = nextActivity === 'play-music' ? solo ?? instrumentOf(seat?.of) ?? instrumentOf(prop ?? undefined) : null;
      if (k < ticks && nextInstrument !== (instrument ?? null) && (nextInstrument !== null || instrument !== undefined)) { changes.push([k, b.entity, 'instrument', nextInstrument]); instrument = nextInstrument; }
      // #12026: and where its hands go on that thing. It is still said just after the playing: the hands come away from there
      const at = nextActivity !== 'play-music' ? playedAt(b.plays, t, p, heading) ?? undefined : solo ? playedAt(b.plays, t, p, heading) : null, playedNow = JSON.stringify(at ?? null);
      if (k < ticks && at !== undefined && playedNow !== (playedKey ?? 'null')) { changes.push([k, b.entity, 'playedAt', at]); playedKey = playedNow; }
      const nextHeard = !!solo && nextActivity === 'play-music'; // #11931: that music is the thing's own: the page adds none (sound-plan.ts `scoredFor`)
      if (k < ticks && nextHeard !== heardAtThing) { changes.push([k, b.entity, 'heardAtThing', nextHeard]); heardAtThing = nextHeard; }
      const q = walking ? Math.round(m.speed * SPEED_Q) : null;
      if (k < ticks && (q === null ? speedQ !== null : speedQ === null || Math.abs(q - speedQ) > 2)) { changes.push([k, b.entity, 'speed', q]); speedQ = q; }
    }
    tracks[b.entity] = thin(track);
    for (const l of b.said ?? []) if (l.tick >= fromTick && l.tick < fromTick + ticks) events.push(markOf(l, fromTick));
    entities[b.entity] = {
      id: b.entity, def: 'human', kind: 'human', label: b.name, ...(b.look ? { body: b.look } : {}),
      pose: { p: [p[0] / POS_Q, p[1] / POS_Q, p[2] / POS_Q], yaw: heading },
      provenance: { origin: 'simulation', confidence: 'hypothetical' },
      human: { activity: activity || 'idle', level: 0, soul: b.soul, ...(b.empty ? { empty: true } : {}), ...(speedQ !== null && speedQ >= 0 ? { speed: speedQ / SPEED_Q } : {}),
        ...(seatH ? { seatHeight: seatH } : {}), ...(prop ? { prop } : {}), ...(on ? { on } : {}) },
    };
  }
  for (const th of things) {
    const track: number[][] = [];
    let last: { p: [number, number, number]; yaw: number } | null = null;
    for (let k = 0; k <= ticks; k++) {
      const here = th.at((fromTick + k) * TICK_US);
      if (!here) continue;
      last = here;
      track.push([k, Math.round(here.p[0]), Math.round(here.p[1]), Math.round(here.p[2]), Math.round(here.yaw * ANG_Q)]);
    }
    if (!last) continue;
    tracks[th.entity] = thin(track);
    changes.push([0, th.entity, 'present', true]);
    const p: [number, number, number] = [last.p[0] / POS_Q, last.p[1] / POS_Q, last.p[2] / POS_Q];
    const fixture = FIXTURES[th.def];
    entities[th.entity] = { id: th.entity, def: fixture ?? th.def, kind: fixture ? 'fixture' : 'vehicle', label: th.label, pose: { p, yaw: last.yaw },
      provenance: { origin: 'simulation', confidence: 'hypothetical' }, ...(th.carrier ? { carrier: { contract: 'carrier-state/1', home: p } } : {}) };
  }
  changes.sort((a, b) => a[0] - b[0]);
  events.sort((a, b) => a.t - b.t);
  const id = `v2-${fromTick}`;
  return {
    fromTick, toTick: fromTick + ticks,
    take: {
      schema: 'mars-take/4', id, baselineStateHash: `v2-state-${fromTick}`, finalStateHash: `v2-state-${fromTick + ticks}`,
      rulesVersion: frame.rulesVersion, ...(frame.renderSceneRef ? { renderSceneRef: frame.renderSceneRef } : {}),
      dt: DT, startTick: fromTick, ticks: ticks, keyframeEvery: ticks,
      tracks, changes, events, removed: [], entities0: {},
      finalState: { tick: fromTick + ticks, entities, regions: {}, env: { datetime: frame.datetime } },
    },
  };
}

/** Whether `m` ended before the world had the body in its place, or at that very moment: refused into it. `seat`: `sitSeat` of it. */
const neverIn = (m: SeatMove, seat: WorldSample | null) => (!seat || seat === m.goes) && m.cut !== undefined && m.cut <= m.contact;
/** P5d: a recorded sit's seat, the body's first seated sample from its start to a tick after its contact. */
function sitSeat(s: readonly WorldSample[], m: SeatMove): WorldSample | null {
  for (let i = firstFrom(s, m.start); i < s.length; i++) {
    const x = s[i];
    if (x.at > m.contact + TICK_US) break;
    if (x.seat) return x;
  }
  return m.goes ?? null;
}

/** #11662: how far over the world's own place of its feet a body is drawn at t on its way into a seat or out of it, mm. The world takes it to the bottom of
 *  the thing it sits in; where the feet rest there (`seatOf` in take-bodies.ts: a boat's boards, a car's floor) may be higher, and seated it is drawn on
 *  that. So whoever comes down into a boat stands on its boards from when they reach them; whoever gets up into a car comes up onto its floor as they
 *  sit down; and out the same way back. Pure. */
export function onItsFloor(b: Pick<Body, 'samples' | 'seatMoves'>, t: number): number {
  let m: SeatMove | undefined;
  for (const x of b.seatMoves ?? []) { if ((x.from ?? x.start) > t) break; m = x; }
  if (!m || m.kind === 'lie' || m.climbed || seatAt(b.samples, t)) return 0;
  const s = b.samples, y = positionAt(s, t)?.[1], sits = m.kind === 'sit', off = Math.min(riseLand(m), m.contact + 600_000);
  if (y === undefined || (sits ? t > (m.cut === undefined || m.cut >= m.contact ? m.contact + TICK_US : 2 * m.cut - (m.from ?? m.start) + TICK_US) : t < m.contact || t > riseLand(m) || m.cut !== undefined && m.cut < m.contact)) return 0;
  const floor = sits ? sitSeat(s, m)?.p[1] ?? m.floor : s[newestAt(s, m.contact - 1)]?.seat ? s[newestAt(s, m.contact - 1)].p[1] : undefined;
  const beside = sits ? positionAt(s, m.from ?? m.start)?.[1] : m.lands ? m.lands[1] * POS_Q : positionAt(s, riseLand(m))?.[1];
  if (floor === undefined || beside === undefined || floor <= y) return 0;
  if (beside >= floor) return floor - y; // down into it, and up out of it
  const share = (at: number, from: number, to: number) => { const u = Math.min(1, Math.max(0, (at - from) / Math.max(1, to - from))); return u * u * (3 - 2 * u); };
  const up = !sits ? 1 - share(t, m.contact, off) : m.cut !== undefined && m.cut < t ? share(m.cut, m.start, m.contact) * (1 - share(t, m.cut, Math.max(m.cut + TICK_US, 2 * m.cut - m.start))) : share(t, m.start, m.contact);
  return up * (floor - y);
}

/**
 * The seat the body is drawn in at t (P5d D1b): its sample's, except that a recorded sit is drawn seated (its clip
 * playing) from the sit's start, in the seat it reaches, once that seat's sample is here, and a recorded lying down over an edge (#11264) from its start; and a recorded rise is drawn
 * risen (its clip playing) from the rise's start, while the body is still in its seat.
 */
function seatNow(b: Pick<Body, 'samples' | 'seatMoves'>, t: number): Seat | null {
  let m: SeatMove | undefined;
  for (const x of b.seatMoves ?? []) { if (x.start > t) break; m = x; }
  // a move stays live to a tick past its contact: the world's hand-over sample (into the seat, or onto the floor) may
  // come a tick after the record's contact, and the drawing must not flicker back for that tick
  // (#11367: its place may be told a part later still: whoever has lain down lies there until the world says anything else of them)
  const late = m?.kind === 'lie' && m.goes && t > m.contact && !b.samples.some((x) => x.at > m!.contact && x.at <= t);
  const live = m && (late || t <= m.contact + TICK_US) && (m.cut === undefined || t < m.cut);
  const seat = seatAt(b.samples, t);
  // a rise out of a bed (a lying slot) keeps today's timing: the early change is for the seat clips (D1b)
  if (live && m!.kind === 'rise') return seat?.lie ? seat : null;
  if (seat || !live || m!.kind !== 'sit' && !m!.goes) return seat;
  return sitSeat(b.samples, m!)?.seat ?? null;
}

/** #10414, #12076: the points the feet of a body that sits go to, and when (foot-points.ts `feetTimes`). Pure. */
function pedalledBy(b: Pick<Body, 'samples' | 'seatMoves'>, t: number) {
  const seat = seatAt(b.samples, t); return seat?.pedals && !seat.ride && !seat.lie ? feetTimes(seat.pedals, seatMoveRec(b.seatMoves, t), t) : null;
}

/** #11068: the levers of a body that sits where its thing is driven from by two, from when the thing sets out (levers.ts). A
 *  move of its own with a hand (a wave), but for the one it steers its thing by, takes the hands off them until it is over, as
 *  a stop does; `until`: they go off because it gets up. Pure. */
function leveredBy(b: Pick<Body, 'samples' | 'seatMoves' | 'gestures'>, t: number): { at: Levers['at']; seat: Levers['seat']; pulls: Pulls; until?: number; r?: number } | null {
  const seat = seatAt(b.samples, t), own = seat?.levers && !seat.ride && !seat.lie ? seat.levers : null, goes = own?.pulls(t); if (!own || !goes) return null;
  const pulls = { ...goes };
  for (const g of b.gestures ?? []) if (g.start <= t && g.target !== own.thing && g.start < (pulls.to ?? Infinity)) { if (g.end <= t) pulls.from = Math.max(pulls.from, g.end); else pulls.to = g.start; }
  if (pulls.to !== undefined && pulls.to <= pulls.from) return null;
  const m = seatMoveRec(b.seatMoves, t);
  return { at: own.at, seat: own.seat, ...(own.r ? { r: own.r } : {}), pulls, ...(m?.kind === 'rise' && m.cut === undefined && t < m.land ? { until: m.start } : {}) };
}

/** #11134: the hanging place a body is in, from when it sat down there (0: before anything known) and, as it gets up, from when until it is
 *  out of it (hanging.ts). Pure. */
function hungIn(b: Pick<Body, 'samples' | 'seatMoves'>, t: number): Hangs | null {
  const hang = seatAt(b.samples, t)?.hang; if (!hang) return null;
  const { most, ...own } = hang, m = seatMoveRec(b.seatMoves, t), up = m?.kind === 'rise' && (m.cut === undefined || t < m.cut + STAYS) ? m : null; if (up && up.cut === undefined && t >= up.contact) return null;
  const sat = (b.seatMoves ?? []).filter((x) => x.kind === 'sit' && x.cut === undefined && x.contact <= t).at(-1), room = most(t);
  return { ...own, ...(Number.isFinite(room) ? { most: +room.toFixed(4) } : {}), since: sat?.contact ?? 0, ...(up ? { until: up.start, off: up.contact, ...(up.cut !== undefined ? { back: up.cut } : {}) } : {}) };
}

/** P5d: the newest seat move begun by t as the take records it (world µs): `land` is where its clip ends, the rise's
 *  landing (the world's, else C + RISE_GLIDE) or the sit's end. */
function seatMoveRec(moves: readonly SeatMove[] | undefined, t: number): { kind: SeatMove['kind']; start: number; contact: number; land: number; cut?: number; by?: SeatMove['by']; climbed?: true } | null {
  let m: SeatMove | undefined;
  for (const x of moves ?? []) { if (x.start > t) break; m = x; }
  if (!m) return null;
  return { kind: m.kind, start: m.start, contact: m.contact, land: m.kind === 'rise' ? riseLand(m) : m.end, ...(m.cut !== undefined && m.cut <= t ? { cut: m.cut } : {}), ...(m.by ? { by: m.by } : {}), ...(m.climbed ? { climbed: true as const } : {}) };
}

/** #11149: a sit's, a lie's or a rise's record with the seat it goes to or leaves: the page's id of its thing, the seat's point, world m, and
 *  how high that is over the body's own point as it sits (carried-body.ts `rideOf`); `heading`: which way one lies there, radians. Pure. */
function seatOf<M extends NonNullable<ReturnType<typeof seatMoveRec>>>(b: Pick<Body, 'samples' | 'seatMoves' | 'holdClimbs'>, m: M | null): (M & { line?: HoldLineTake; in?: string; at?: [number, number, number]; up?: number; heading?: number; within?: LieIn; edge?: number }) | null {
  if (!m) return null;
  const { start, kind } = m, own = b.seatMoves!.find((x) => x.start === start && x.kind === kind)!, s = m.kind === 'rise' ? b.samples[newestAt(b.samples, m.start)] as WorldSample | undefined : sitSeat(b.samples, own);
  // ended at the very moment of its contact: refused into the place, and it glides back; unless the world has the body in it
  if (m.kind !== 'rise' && m.cut === m.contact && s && s !== own.goes) { const { cut: _, ...rest } = m; m = rest as M; }
  const line = m.climbed && m.kind === 'lie' ? holdLineAt(b.holdClimbs, m.start) : null; // (how it stood on the top hold)
  return s?.seat?.in ? { ...m, in: s.seat.in, at: [s.p[0] / POS_Q, (s.p[1] + s.seat.height) / POS_Q, s.p[2] / POS_Q], up: s.seat.height / POS_Q, ...(s.seat.within ? { within: s.seat.within } : {}), ...(s.seat.edge ? { edge: s.seat.edge / POS_Q } : {}), ...(m.by && s.seat.heading !== undefined ? { heading: s.seat.heading } : {}), ...(line ? { line } : {}) } : m;
}

/** #5624: how long a one-off gesture's record stays in the take after its end, µs: its return to rest
 *  (activity-poses.ts GESTURE_RETURN, 0.5 s). */
export const GESTURE_SPAN_TAIL = 500_000;
const ONE_OFF: ReadonlySet<string> = new Set([...Object.values(GESTURES).filter((a) => !LOOPS.has(a)), DRINK_AT]);
/** #5624: the newest one-off gesture begun by t (a drawn move that does not loop), world µs: its activity, its start and
 *  its end (cut where it was interrupted), from its start until GESTURE_SPAN_TAIL after its end; else null. Pure. */
export function gestureSpanRec(gestures: readonly Gesture[] | undefined, t: number, who?: (node: string) => string | undefined): { activity: string; start: number; end: number; meets?: Gesture['meets']; with?: string } | null {
  let g: Gesture | undefined;
  for (const x of gestures ?? []) if (x.start <= t && x.activity && !x.hold && ONE_OFF.has(x.activity)) g = x;
  return g && t < g.end + GESTURE_SPAN_TAIL ? { activity: g.activity!, start: g.start, end: g.end, ...(g.meets ? { meets: g.meets } : {}), ...(g.target && who?.(g.target) ? { with: who(g.target) } : {}) } : null;
}

/** #8127: a gesture the world starts on its own beat, because the body does it as a member of an activity (`onBeat`);
 *  `recorded`: the end its record gave, before it was held to the beat (`heldToBeat`). */
export type BeatGesture = Gesture & { onBeat?: true; recorded?: number };
/** #8127: the world's beat in world µs: 120 a minute from world time 0 (`Tempo::per_minute(0, 0, 120)`, replica). The
 *  stream names no tempo; a member's move starts only on a tick that crossed a whole beat (worldd `answers.rs`). */
export const BEAT_US = 500_000;
/** #8127: a member's move held to the next whole beat after its record's end, the soonest the world can start it again:
 *  so a member between two repeats (jumping jacks: 4.2 s a set, one every 4.5 s) goes on in step with the others instead
 *  of dropping to rest for the rest of the beat. The record's own end is kept: a run that ends before it (the body
 *  left) cuts the move there, as for any other. */
export function heldToBeat(g: Gesture): BeatGesture {
  return { ...g, onBeat: true, recorded: g.end, end: Math.ceil(g.end / BEAT_US) * BEAT_US };
}
/** #8127: how long past its end a member's move is still said to be on the beat, µs: past the crossfade out of it, and
 *  the beat at most until the world repeats it. */
const ON_BEAT_TAIL = 1_000_000;
/** #8127: the activity of the newest move begun by t, when the body does it on the world's beat as a member of an
 *  activity (bridge.ts marks it), until ON_BEAT_TAIL after its end; else null. Pure. */
export function onBeatAt(gestures: readonly BeatGesture[] | undefined, t: number): string | null {
  let g: BeatGesture | undefined;
  // #8653: a reach (the page's own, around a take or a put) is no move of the world's: the other hand goes on with its own,
  // on the beat as before. Named for the reach, that hand's motion was drawn at another moment of its turn, and jumped
  for (const x of gestures ?? []) if (x.start <= t && x.activity && x.activity !== REACH) g = x;
  return g?.onBeat && t < g.end + ON_BEAT_TAIL ? g.activity : null;
}

/** #5979, #7796, #7821: 1 when the newest sample at or before t holds the body at a slot's point (a seat's, a bed's, a
 *  standing place's or a ride's), else 0. */
function atSlotAt(s: readonly WorldSample[], t: number): number {
  const x = s[newestAt(s, t)] as WorldSample | undefined;
  return x && (x.atSlot || x.seat) ? 1 : 0;
}

/** The seat of the newest sample at or before t (none before the first). */
function seatAt(s: readonly WorldSample[], t: number): Seat | null {
  return (s[newestAt(s, t)] as WorldSample | undefined)?.seat ?? null;
}

/** Drops samples equal to both neighbours (a body standing still), keeping the first and the last. */
function thin(track: number[][]): number[][] {
  const same = (a: number[], b: number[]) => a[1] === b[1] && a[2] === b[2] && a[3] === b[3] && a[4] === b[4];
  return track.filter((x, i) => i === 0 || i === track.length - 1 || !same(track[i - 1], x) || !same(x, track[i + 1]));
}
