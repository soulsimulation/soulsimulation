// #11164: Broadcast in a room films from a place that stands. A Soul that settles near the camera, cut off at the edge of the
// picture, is turned to: a little to the side and a little down, until its head, arms and hands are in and nobody who was in falls
// out; where that can't be done the picture stays. One soft move, then still. It turns the view of broadcast-page.ts, nothing else.
import { softTurn, type Point } from '../soft-turn.ts';

/** `near`: so close to the camera a cut-off Soul is turned to (m); `still`: settled after so long (s) within `stir` m
 *  (who is about to sit down stands before the seat for a second first); `again`: at
 *  least so long between two turns (s); `tries`: how long after it settled, or after that,
 *  a way is looked for (s), every `ask` s; `down`: the camera
 *  looks no lower than this, `up`: nor so much higher than it did, `round`: nor turns farther (degrees); `edge`: how far out in the
 *  picture (1: its edge) the Soul turned to may reach, `kept`: and one that was in; `spring`: softTurn's; `steady`: the shot's own
 *  look turns slower than this (degrees a second), and `stands` its place moves slower (m/s), before a turn begins. */
export const TURN = { near: 3.5, still: 1.5, stir: 0.15, again: 8, tries: 3, ask: 0.5, down: 12, up: 6, round: 30, edge: 0.94, kept: 0.98, spring: 3, steady: 2, stands: 0.2 } as const;
/** A body in the room: its feet, which way it faces (front = cos, sin in x, z), and whether it sits. */
export type RoomBody = { id: string; p: readonly number[]; yaw: number; sits: boolean };
type View = { eye: readonly number[]; look: readonly number[]; fov: number; aspect: number };
type Aim = { yaw: number; pitch: number };
const DEG = Math.PI / 180;

/** The crown, the temples, the elbows and the hands of a body: forward, to the side, up from its feet (m). */
const STANDS = [[0, 0, 1.75], [0, 0.2, 1.6], [0, -0.2, 1.6], [0, 0.3, 1.1], [0, -0.3, 1.1], [0.4, 0.2, 0.9], [0.4, -0.2, 0.9]] as const;
const SITS = [[0, 0, 1.35], [0, 0.2, 1.2], [0, -0.2, 1.2], [0, 0.3, 0.8], [0, -0.3, 0.8], [0.4, 0.2, 0.75], [0.4, -0.2, 0.75]] as const;
const points = (b: RoomBody): Point[] => { const c = Math.cos(b.yaw), s = Math.sin(b.yaw); return (b.sits ? SITS : STANDS).map(([f, r, h]) => [b.p[0] + f * c - r * s, b.p[1] + h, b.p[2] + f * s + r * c]); };
const aimOf = (v: View): Aim => { const x = v.look[0] - v.eye[0], y = v.look[1] - v.eye[1], z = v.look[2] - v.eye[2]; return { yaw: Math.atan2(z, x), pitch: Math.atan2(y, Math.hypot(x, z)) }; };
/** How far out in the picture `q` lies (0: its middle, 1: its edge; Infinity: behind the camera). */
function reach(v: View, a: Aim, q: Point): number {
  const x = q[0] - v.eye[0], y = q[1] - v.eye[1], z = q[2] - v.eye[2], cy = Math.cos(a.yaw), sy = Math.sin(a.yaw), cp = Math.cos(a.pitch), sp = Math.sin(a.pitch);
  const on = x * cy + z * sy, deep = on * cp + y * sp, half = Math.tan((v.fov * DEG) / 2);
  return deep < 0.2 ? Infinity : Math.max(Math.abs(z * cy - x * sy) / (deep * half * v.aspect), Math.abs(y * cp - on * sp) / (deep * half));
}
const angle = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

/** The ways to turn, the smallest first (degrees to the side, and up or down). */
let ways: [number, number][] | null = null;
const smallest = () => { if (!ways) { ways = []; for (let y = -TURN.round; y <= TURN.round; y++) for (let p = -30; p <= TURN.up; p++) ways.push([y, p]); ways.sort((a, b) => Math.hypot(...a) - Math.hypot(...b)); } return ways; };

/** The smallest turn from `v` that has the whole of `b` in (its legs aside) and loses nothing of the others that is in: how much
 *  farther to the side and up the camera looks than now (rad); null when there is none. */
export function turnFor(v: View, b: RoomBody, others: readonly RoomBody[]): Aim | null {
  const a = aimOf(v), mine = points(b), kept = [...others.flatMap(points), ...mine].filter((q) => reach(v, a, q) <= 1);
  const least = Math.min(a.pitch, -TURN.down * DEG);
  for (const [y, p] of smallest()) {
    const to = { yaw: a.yaw + y * DEG, pitch: a.pitch + p * DEG };
    if (to.pitch < least - 1e-9) continue;
    if (mine.every((q) => reach(v, to, q) <= TURN.edge) && kept.every((q) => reach(v, to, q) <= TURN.kept)) return { yaw: y * DEG, pitch: p * DEG };
  }
  return null;
}
/** Whether a part of `b` is in the picture and another is not. */
export function cutOffIn(v: View, b: RoomBody): boolean { const a = aimOf(v), n = points(b).map((q) => reach(v, a, q)); return n.some((x) => x <= 1) && n.some((x) => x > 1); }

export class RoomTurn {
  /** How much farther to the side and up the picture looks than the shot (rad), where that goes, and how fast. */
  private at: Point = [0, 0, 0]; private goal: Point = [0, 0, 0]; private v: Point = [0, 0, 0];
  private last = NaN; private turnedAt = -Infinity; private askedAt = -Infinity; private lead = ''; private way: Aim & { eye: readonly number[] } | null = null;
  /** Where each body came to rest and when, and whether it has been turned to (or can't be). */
  private rest = new Map<string, { p: readonly number[]; since: number; done: boolean }>();
  /** Turns begun since the start (for tests and for counting). */
  turns = 0;
  reset(): void { this.at = this.goal = this.v = [0, 0, 0]; this.last = NaN; this.turnedAt = this.askedAt = -Infinity; this.lead = ''; this.way = null; this.rest.clear(); }

  /** Where the picture looks now, for the shot `v` of `lead` (`cut`: its first frame); `bodies`: who is in the camera's room (none:
   *  the camera is in no room); `sees`: whether the camera's place sees that far. */
  look(now: number, v: View, cut: boolean, lead: string, bodies: readonly RoomBody[], sees: (q: Point) => boolean): [number, number, number] {
    const T = TURN, dt = this.last === this.last ? Math.max(0, Math.min(0.1, now - this.last)) : 0, own = aimOf(v); this.last = now;
    for (const id of this.rest.keys()) if (!bodies.some((b) => b.id === id)) this.rest.delete(id);
    for (const b of bodies) {
      const r = this.rest.get(b.id);
      if (!r || Math.hypot(b.p[0] - r.p[0], b.p[2] - r.p[2]) > T.stir) this.rest.set(b.id, { p: [b.p[0], b.p[1], b.p[2]], since: now, done: false });
    }
    const w = this.way, quick = !!w && dt > 0 && (Math.hypot(angle(own.yaw - w.yaw), own.pitch - w.pitch) > T.steady * DEG * dt || Math.hypot(v.eye[0] - w.eye[0], v.eye[1] - w.eye[1], v.eye[2] - w.eye[2]) > T.stands * dt);
    this.way = { ...own, eye: [...v.eye] };
    const drawn = (o: Point): View => ({ ...v, look: turned(v, own, o) });
    if (cut) { this.at = this.goal = this.v = [0, 0, 0]; this.turnedAt = -Infinity; for (const r of this.rest.values()) r.done = false; }
    else if (lead !== this.lead && this.lead) this.goal = [0, 0, 0];
    this.lead = lead;
    const first = bodies.find((b) => b.id === lead), out = (o: Point) => !!first && reach(v, aimOf(drawn(o)), points(first)[0]) > 1;
    // (the shot's own Soul has gone out of the turned picture, or the camera has left the room: back to the shot's own look)
    if ((this.goal[0] || this.goal[1]) && (!bodies.length || (out(this.goal) && !out([0, 0, 0])))) this.goal = [0, 0, 0];
    const moving = Math.hypot(this.at[0] - this.goal[0], this.at[1] - this.goal[1]) > 0.2 * DEG;
    if (cut || (now - this.turnedAt >= T.again && now - this.askedAt >= T.ask && !moving && !quick)) {
      this.askedAt = now;
      const near = bodies.map((b) => ({ b, d: Math.hypot(b.p[0] - v.eye[0], b.p[2] - v.eye[2]), r: this.rest.get(b.id)! })).sort((x, y) => x.d - y.d), view = drawn(this.goal);
      for (const { b, d, r } of near) {
        if (r.done || d > T.near || now - r.since < T.still) continue;
        const cutOff = cutOffIn(view, b), late = now - Math.max(r.since + T.still, this.turnedAt + T.again) > T.tries;
        if (!cutOff && !cut) { r.done ||= late; continue; }
        const by = cutOff && sees(points(b)[0]) ? turnFor(view, b, bodies.filter((o) => o !== b)) : null;
        if (by) {
          this.goal = [this.goal[0] + by.yaw, this.goal[1] + by.pitch, 0]; r.done = true;
          // (on a cut the shot opens so; else it turns)
          if (cut) this.at = this.goal; else { this.turnedAt = now; this.turns++; }
          break;
        }
        r.done ||= cut || late;
      }
    }
    const s = softTurn(this.at, this.goal, this.v, T.spring, dt); this.at = s.at; this.v = s.v;
    return this.at[0] || this.at[1] ? turned(v, own, this.at) : [v.look[0], v.look[1], v.look[2]];
  }
}
/** The point `v` looks at, turned about its eye by `o`. */
function turned(v: View, own: Aim, o: Point): [number, number, number] {
  const far = Math.hypot(v.look[0] - v.eye[0], v.look[1] - v.eye[1], v.look[2] - v.eye[2]), yaw = own.yaw + o[0], pitch = own.pitch + o[1];
  return [v.eye[0] + far * Math.cos(pitch) * Math.cos(yaw), v.eye[1] + far * Math.sin(pitch), v.eye[2] + far * Math.cos(pitch) * Math.sin(yaw)];
}
