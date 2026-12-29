// #11377: the first move of a world. Once an opening, the camera travels from the overview (camera/broadcast-opening.ts)
// to the first scene, slowly, in one gesture; every change of scene after that is a cut.
// - Both ends are live: the overview's own picture and the scene's (which the stage films behind it from the start). At the end
//   of the move its picture is the scene's, so the scene goes on with no cut and no stop. A scene that walks on takes the end of
//   the way with it; one that is taken from elsewhere meanwhile (the planner's own change of place) is faded over to.
// - The lens stands. The eye goes one bow round what the scene looks at, setting off and arriving softly, slower the nearer it is. The
//   aim leads: it turns to the Souls evenly, never forth and back, and the height goes first, so that they are in the picture early and
//   the camera comes in low behind its own aim, with the horizon over them.
// - The way is looked at in the drawn scene before it sets off, a few ms a picture, and what is left of it again meanwhile. Not
//   clear: another bow (wider, higher, round the other side). None: no move, a cut.
// Plain numbers: no page, no three.js, no clock of its own.

type V3 = readonly [number, number, number];
export type Look = { position: readonly number[]; target: readonly number[]; fov: number };
/** What is drawn round a point: nothing within `radius`; and nothing on the line. */
export type Drawn = { clear(p: readonly number[], radius: number): boolean; open(a: readonly number[], b: readonly number[]): boolean };

export const FIRST_MOVE = {
  /** Its length by the distance, seconds; and the distances (m) of the two. */
  seconds: [8, 15] as const, metres: [30, 170] as const,
  /** A scene farther than this (m) from what the overview looks at is not in its picture's town: no travelling, it would be a flight over the land. */
  farthest: 200,
  /** The most it may turn (degrees a second), and move for each metre to what it looks at (a second): a longer move is taken
   *  for them, and past `most` times them there is no move; nor one that is anywhere faster than `fastest` (m a second). */
  turn: 14, pace: .5, most: 1.5, fastest: 45,
  /** The parts of the time in which it sets off and arrives. */
  off: .25, on: .35,
  /** How much slower it goes the nearer it is (the power of the distance to what it looks at). */
  near: .6,
  /** By this part of the time the aim is on the Souls: the first that turns slowly enough, and never back. While the camera is high it looks
   *  up to `lift` degrees over them. */
  aim: [.45, .6, .8, 1] as const, lift: 9,
  /** Nothing within this of the eye (m): at most, and where it arrives. */
  room: 3, arrive: .6,
  /** A Soul's body is no nearer to the way than this (m), but for its last metres. */
  body: 2,
  /** From picture to picture no more of the move than this (s): a page that stood still goes on from where it was. */
  step: .1,
  /** Another place for the same scene is faded over to in at least this long (s); and with less than this left, only once it is there. */
  fade: 4,
} as const;

const D = Math.PI / 180, SAMPLES = 96;
const sub = (a: readonly number[], b: readonly number[]): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: readonly number[], b: readonly number[], k = 1): V3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const mix = (a: readonly number[], b: readonly number[], k: number): V3 => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
const len = (a: readonly number[]) => Math.hypot(a[0], a[1], a[2]);
const clamp = (x: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, x));
/** 0 to 1 with no speed and no push at either end. */
const soft = (x: number) => { const k = clamp(x); return k * k * k * (k * (k * 6 - 15) + 10); };
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const yawOf = (d: readonly number[]) => Math.atan2(d[0], d[2]), pitchOf = (d: readonly number[]) => Math.atan2(d[1], Math.hypot(d[0], d[2]));
/** How far it has come (0 to 1) at the part `x` of its time: it gathers way over `off`, goes evenly, and lets go over `on`. */
export function gone(x: number, off: number = FIRST_MOVE.off, on: number = FIRST_MOVE.on): number {
  const top = 1 / (1 - (off + on) / 2), k = clamp(x);
  // (the way made while the speed rises as a smoothstep over a part `w`: its integral)
  const rise = (q: number, w: number) => w * (q * q * q - q * q * q * q / 2);
  return k < off ? top * rise(k / off, off) : k <= 1 - on ? top * (off / 2 + k - off) : 1 - top * rise((1 - k) / on, on);
}

/** A bow from `a` to `b`, flown round what `b` looks at: its bearing, distance and height there each go their own way. `dip`: how much
 *  sooner the height goes than the distance (1: with it), so that the camera comes in low behind its own aim, with the horizon in its
 *  picture; `wide`: how far out it swings meanwhile; `up`: how far over what stands there; `other`: round the other side. */
export type Bow = { dip: number; wide?: number; up?: number; other?: true };
/** An even turn: by the part `x` of its time, with soft ends. */
const even = (x: number) => gone(x, .25, .25);
export const BOWS: readonly Bow[] = [{ dip: 2 }, { dip: 1.5 }, { dip: 3 }, { dip: 3, wide: .4 }, { dip: 2, wide: .3 }, { dip: 1.5, wide: .3 }, { dip: 1.2, up: .12 }, { dip: 1.5, wide: .6 }, { dip: 2, other: true }, { dip: 1.4, other: true }, { dip: 1.2, wide: .3, up: .15 }, { dip: 1.2, up: .15, other: true }, { dip: 1, up: .3 }, { dip: 1, up: .3, other: true }];
/** (Where it is at the part `u` of its path; the bearing goes evenly by the part `x` of the time, for it turns the picture.) */
function bowOf(a: Look, b: Look, o: Bow): (u: number, x: number) => V3 {
  const g = b.target, p = sub(a.position, g), q = sub(b.position, g), r0 = Math.hypot(p[0], p[2]), r1 = Math.hypot(q[0], q[2]), d = len(sub(a.position, b.position));
  const end = r1 > .1 ? yawOf(q) : yawOf(p), start = r0 > 1 ? yawOf(p) : end; let turn = wrap(end - start); if (o.other && turn) turn -= Math.sign(turn) * 2 * Math.PI;
  return (u, x) => {
    const w = 1 - u, t = start + turn * even(x), r = r1 + (r0 - r1) * w + (o.wide ?? 0) * d * 4 * u * w * w, h = q[1] + (p[1] - q[1]) * w ** o.dip + (o.up ?? 0) * d * 4 * u * w;
    return [g[0] + Math.sin(t) * r, g[1] + h, g[2] + Math.cos(t) * r];
  };
}

export type Measures = { seconds: number; metres: number; /** m a second */ speed: number; /** a second, for each metre to what it looks at */ pace: number; /** degrees a second */ turn: number; /** degrees turned back again */ swing: number; /** seconds without the horizon in the picture */ down: number };

/** One way from `a` to `b`. */
export class Way {
  readonly seconds: number; readonly metres: number; readonly from: Look; readonly to: Look;
  private readonly at: (u: number, x: number) => V3; /** By this part of the time the aim is on the Souls. */ readonly aim: number;
  /** The curve's own parameter at even parts of the move. */
  private readonly table: number[] = [];
  constructor(from: Look, to: Look, bow: Bow, seconds?: number, aim: number = FIRST_MOVE.aim[0]) {
    this.from = from; this.to = to; this.aim = aim; this.at = bowOf(from, to, bow);
    let p = this.at(0, 0), metres = 0; const cost = [0], end = len(sub(to.position, to.target)), first = Math.max(end, len(sub(from.position, to.target)), .1);
    for (let i = 1; i <= SAMPLES; i++) { const q = this.at(i / SAMPLES, i / SAMPLES), ds = len(sub(q, p)), r = Math.max(end, len(sub(q, to.target)), 2); metres += ds; cost.push(cost[i - 1] + ds / clamp((r / first) ** FIRST_MOVE.near, .12, 1)); p = q; }
    const all = cost[SAMPLES] || 1; let j = 0;
    for (let i = 0; i <= SAMPLES; i++) { const c = all * i / SAMPLES; while (j < SAMPLES - 1 && cost[j + 1] < c) j++; this.table.push(clamp((j + (c - cost[j]) / (cost[j + 1] - cost[j] || 1)) / SAMPLES)); }
    this.metres = metres;
    const [lo, hi] = FIRST_MOVE.seconds, [near, far] = FIRST_MOVE.metres;
    this.seconds = seconds ?? lo + (hi - lo) * clamp((metres - near) / (far - near));
  }
  /** Where the eye is at the part `x` of the time. */
  eye(x: number): V3 { const g = gone(x) * SAMPLES, i = Math.min(SAMPLES - 1, Math.floor(g)); return this.at(this.table[i] + (this.table[i + 1] - this.table[i]) * (g - i), clamp(x)); }
}

/** How far over its goal the camera looks (radians) from `steep` over it: what is gone to stands in the lower part of the picture as
 *  long as the camera is high, so that the horizon stays in the upper. */
const lift = (steep: number, x: number) => FIRST_MOVE.lift * D * soft((steep / D - 6) / 16) * (1 - soft((x - .5) / .5));

/** The aim's part of a move. It follows what the scene looks at from the start, and what lies between that and where the overview looked
 *  goes away by even turns until `by`: so the goal comes into the picture early and never leaves it. It keeps count of whole turns, so it is
 *  asked picture by picture. */
export class Aim {
  private yaw: number | null = null; private off = 0; private readonly by: number;
  constructor(by: number) { this.by = by; }
  /** The target seen from `eye` at the part `x` of the time, `from` and `to` being the two pictures now. */
  at(x: number, eye: readonly number[], from: Look, to: Look): V3 {
    const a = sub(from.target, from.position), b = sub(to.target, eye), left = 1 - even(x / this.by), ya = yawOf(a);
    // (straight down there is no bearing: the last one stands)
    const flat = Math.hypot(b[0], b[2]) > .02 * len(b); if (this.yaw === null) { this.off = wrap(yawOf(b) - ya); this.yaw = ya + this.off; } else if (flat) this.yaw += wrap(yawOf(b) - this.yaw);
    if (x >= 1) return [to.target[0], to.target[1], to.target[2]];
    const down = -pitchOf(b), yaw = this.yaw - this.off * left, pitch = lift(down, x) * (1 - left) - down - (-down - pitchOf(a)) * left, d = len(b) + (len(a) - len(b)) * left, c = Math.cos(pitch) * d;
    return [eye[0] + Math.sin(yaw) * c, eye[1] + Math.sin(pitch) * d, eye[2] + Math.cos(yaw) * c];
  }
}

/** How far one picture looks from another (degrees). */
const turnOf = (a: Look, b: Look): number => { const u = sub(a.target, a.position), v = sub(b.target, b.position); return Math.acos(clamp((u[0] * v[0] + u[1] * v[1] + u[2] * v[2]) / (len(u) * len(v) || 1), -1, 1)) / D; };

/** What a move does from picture to picture, both ends standing still. */
export function measure(way: Way, fps = 30): Measures {
  const aim = new Aim(way.aim), n = Math.ceil(way.seconds * fps), m: Measures = { seconds: way.seconds, metres: way.metres, speed: 0, pace: 0, turn: 0, swing: 0, down: 0 };
  let eye: V3 | null = null, dir: V3 | null = null, yaw = 0, path = 0, net = 0;
  for (let i = 0; i <= n; i++) {
    const x = i / n, e = way.eye(x), t = aim.at(x, e, way.from, way.to), v = sub(t, e), l = len(v) || 1, u: V3 = [v[0] / l, v[1] / l, v[2] / l], y = yawOf(u); if (-pitchOf(u) > way.from.fov / 2 * D) m.down += 1 / fps;
    if (eye && dir) {
      const speed = len(sub(e, eye)) * fps, turn = Math.acos(clamp(u[0] * dir[0] + u[1] * dir[1] + u[2] * dir[2], -1, 1)) / D * fps, dy = wrap(y - yaw);
      m.speed = Math.max(m.speed, speed); m.pace = Math.max(m.pace, speed / Math.max(2, len(sub(e, way.to.target)))); m.turn = Math.max(m.turn, turn); path += Math.abs(dy); net += dy;
    }
    eye = e; dir = u; yaw = y;
  }
  m.swing = (path - Math.abs(net)) / D;
  return m;
}

/** Pictures a second at which ways are compared (one after the other between two pictures of the page). */
const COARSE = 8;
/** A way by `bow` as long as it must be to be slow enough (`seconds`), its aim on the Souls as early as it can be for that, or null
 *  when it can't be. */
export function wayBy(from: Look, to: Look, bow: Bow): { way: Way; m: Measures } | null {
  const { seconds: [, longest], turn, pace, most, aim } = FIRST_MOVE; let last: { way: Way; m: Measures } | null = null;
  for (const by of aim) {
    let way = new Way(from, to, bow, undefined, by), m = measure(way, COARSE);
    const slow = Math.max(m.turn / turn, m.pace / pace);
    if (slow > 1 && way.seconds < longest) { way = new Way(from, to, bow, Math.min(longest, way.seconds * slow), by); m = measure(way, COARSE); }
    if (Math.max(m.turn / turn, m.pace / pace) > most || m.swing > 25 || m.speed > FIRST_MOVE.fastest) continue;
    if (m.turn <= turn * 1.1) return { way, m };
    if (!last || m.turn < last.m.turn * .9) last = { way, m };
  }
  return last;
}

/** Whether the piece of a way between two places is free: the line, and the lines beside, above and under it. */
function pieceFree(p: V3, q: V3, room: number, drawn: Drawn, bodies: readonly (readonly number[])[], last: boolean): boolean {
  if (!last) for (const b of bodies) for (const s of [p, mix(p, q, .5), q]) if (Math.hypot(s[0] - b[0], s[1] - b[1] - 1, s[2] - b[2]) < FIRST_MOVE.body) return false;
  const v = sub(q, p), f = Math.hypot(v[0], v[2]) || 1, r: V3 = f > .01 ? [-v[2] / f, 0, v[0] / f] : [1, 0, 0];
  if (!drawn.open(p, q)) return false;
  for (const o of [[r[0] * room, 0, r[2] * room], [-r[0] * room, 0, -r[2] * room], [0, -room, 0], [0, room, 0]] as const) if (!drawn.open(add(p, o), add(q, o))) return false;
  return drawn.clear(q, room);
}

/** Looks at the ways one after the other, a piece at a time (`go` until `over`): the first that is free, or none. */
export class Search {
  found: { way: Way; m: Measures } | null = null; done = false;
  private readonly list: { way: Way; m: Measures; cost: number }[] = []; private bows = 0; private readonly ends: readonly [Look, Look]; private i = 0; private x = 0;
  private readonly bodies: readonly (readonly number[])[];
  constructor(from: Look, to: Look, bodies: readonly (readonly number[])[] = []) {
    this.bodies = bodies; this.ends = [from, to];
  }
  go(drawn: Drawn, over: () => boolean): void {
    // (the one that turns least and keeps the horizon comes first, the plain bow before one much like it)
    while (this.bows < BOWS.length) {
      const i = this.bows++, w = wayBy(...this.ends, BOWS[i]); if (w) this.list.push({ ...w, cost: w.m.turn / FIRST_MOVE.turn + w.m.pace / FIRST_MOVE.pace + w.m.swing / 20 + w.m.down / 8 + i * .04 });
      if (this.bows === BOWS.length) { this.list.sort((a, b) => a.cost - b.cost); this.done = !this.list.length; } if (over()) return;
    }
    while (!this.done) {
      const w = this.list[this.i], step = free(w.way, this.x, drawn, this.bodies);
      if (step === null) { this.i++; this.x = 0; if (this.i >= this.list.length) this.done = true; }
      else if ((this.x = step) >= 1) { this.found = w; this.done = true; }
      if (over()) return;
    }
  }
}
/** The next piece of `way` from the part `x` of its time on: where it ends, or null when it isn't free. */
function free(way: Way, x: number, drawn: Drawn, bodies: readonly (readonly number[])[], place: (x: number) => V3 = at => way.eye(at)): number | null {
  const p = way.eye(x); let y = x, q = p;
  do { y = Math.min(1, y + .01); q = way.eye(y); } while (y < 1 && len(sub(q, p)) < 5);
  // (the room it asks for shrinks toward the two ends: they are where the overview and the scene stand anyway)
  const ends = Math.min(len(sub(q, way.to.position)), len(sub(p, way.from.position)) + 2), room = clamp(FIRST_MOVE.arrive + ends * .15, FIRST_MOVE.arrive, FIRST_MOVE.room);
  return pieceFree(place(x), place(y), room, drawn, bodies, len(sub(q, way.to.position)) < 6) ? y : null;
}

/** A way round what has come into the way since: `by` (m) more at the part `peak` of what is left from `at` on, softly there and back. */
type Detour = { at: number; peak: number; by: V3 };
const round = (d: Detour, x: number): number => { const u = clamp((x - d.at) / (1 - d.at)); return Math.sin(Math.PI * u ** (Math.log(.5) / Math.log(d.peak))) ** 2; };
/** The ones looked at, the least first: how high over the way, how far to its side, where the most of it is. */
const DETOURS = [1.5, 3, 5].flatMap(m => [.5, .7, .85].flatMap(peak => [[m, 0], [m * .5, m], [m * .5, -m]].map(([up, side]) => ({ up, side, peak }))));

/** A move under way. */
export class FirstMove {
  readonly way: Way; readonly m: Measures;
  /** Seconds into it, and into fading over to another place of the scene. */
  t = 0; private readonly aim: Aim;
  private last: Look | null = null;
  /** What is still between the scene's place now and the one the move goes to: `eye` and `look`, let go over `seconds` from `at`. */
  private rest: { eye: V3; look: V3; at: number; seconds: number } | null = null;
  /** The scene was filmed from elsewhere with little of the way left: the move ends where it was going, and that change is a cut after it. */
  waits = false;
  private looked = 0; private bodies: readonly (readonly number[])[] = [];
  /** What it goes round, and the one looked at now; where the way was found shut (the part of its time, and the place). */
  readonly rounds: Detour[] = []; private trial: { i: number; d: Detour } | null = null; shut: { x: number; p: V3 } | null = null; /** The last such place, for who looks into it. */ met: { x: number; p: V3 } | null = null;
  /** The camera's place at `x`, between the scene's and the overview's places as they are. */
  private place(x: number, shift: V3, also: Detour | null = null): V3 { let p = add(this.way.eye(x), shift); for (const d of also ? [...this.rounds, also] : this.rounds) p = add(p, d.by, round(d, x)); return p; }
  constructor(found: { way: Way; m: Measures }) { this.way = found.way; this.m = found.m; this.aim = new Aim(this.way.aim); }
  private off(): { eye: V3; look: V3 } {
    const r = this.rest; if (!r) return { eye: [0, 0, 0], look: [0, 0, 0] };
    const k = this.waits ? 1 : 1 - soft((this.t - r.at) / r.seconds); return { eye: [r.eye[0] * k, r.eye[1] * k, r.eye[2] * k], look: [r.look[0] * k, r.look[1] * k, r.look[2] * k] };
  }
  get arrived(): boolean { return this.t >= this.way.seconds; }
  /** The picture `dt` s on, between the overview's `from` and the scene's `to` as they are now. */
  picture(dt: number, from: Look, to: Look): Look {
    this.t += Math.min(FIRST_MOVE.step, Math.max(0, dt));
    // the scene filmed from elsewhere at once: the way still ends where it did, and what is between fades
    const was = this.last; this.last = to;
    if (was) { const de = sub(was.position, to.position), dl = sub(was.target, to.target);
      if (len(de) > 1.5 + 12 * dt || len(dl) > 1.5 + 12 * dt) { const o = this.off(), left = this.way.seconds - this.t; this.waits ||= left < FIRST_MOVE.fade; this.rest = { eye: add(o.eye, de), look: add(o.look, dl), at: this.t, seconds: Math.max(.1, left) }; } }
    const x = clamp(this.t / this.way.seconds), o = this.off(), end: Look = { position: add(to.position, o.eye), target: add(to.target, o.look), fov: to.fov };
    if (x >= 1) return { ...end, fov: from.fov };
    // (each end takes its part of the way with it as it moves)
    const k = soft(x), eye = this.place(x, add(add([0, 0, 0], sub(from.position, this.way.from.position), 1 - k), sub(end.position, this.way.to.position), k));
    return { position: eye, target: this.aim.at(x, eye, from, end), fov: from.fov };
  }
  private swings(c: { up: number; side: number; peak: number }, x: number, left: number, end: Look | null): boolean {
    const far = len(sub(this.way.eye(x + (1 - x) * c.peak), (end ?? this.way.to).target)); return Math.hypot(c.up, c.side) * 1.6 / (far * left * (1 - c.peak)) / D > FIRST_MOVE.turn * .7;
  }
  /** Whether what is left of the way is still free, a piece at a time. What has come into it (the page draws small things only from near) is gone
   *  round where that can be done softly; false: it can't, or there is no time left for it. */
  ahead(drawn: Drawn, bodies: readonly (readonly number[])[], over: () => boolean): boolean {
    const x = clamp(this.t / this.way.seconds), end = this.last; if (this.looked < x || this.looked >= 1) { this.looked = x; this.bodies = bodies; }
    const o = this.off(), shift = (at: number): V3 => end ? add([0, 0, 0], sub(add(end.position, o.eye), this.way.to.position), soft(at)) : [0, 0, 0];
    while (this.looked < 1) {
      const d = this.trial?.d ?? null, y = free(this.way, this.looked, drawn, this.bodies, at => this.place(at, shift(at), d));
      if (y !== null) {
        this.looked = y; if (y >= 1 && this.trial) { if (x < this.trial.d.at) this.rounds.push(this.trial.d); else this.looked = x; this.trial = this.shut = null; }
      } else {
        if (!this.trial) this.met = this.shut = { x: this.looked, p: this.place(this.looked, shift(this.looked)) };
        const left = this.way.seconds * (1 - x); let next = this.trial ? this.trial.i + 1 : 0;
        // (one that would swing the picture round near its goal is none)
        while (next < DETOURS.length && this.swings(DETOURS[next], x, left, end)) next++;
        const c = DETOURS[next]; if (!c || left < 3) { this.looked = 1; return false; }
        const a = this.place(x, shift(x)), b = this.place(1, shift(1)), f = Math.hypot(b[0] - a[0], b[2] - a[2]) || 1;
        this.trial = { i: next, d: { at: Math.min(.9, x + .5 / this.way.seconds), peak: c.peak, by: [-(b[2] - a[2]) / f * c.side, c.up, (b[0] - a[0]) / f * c.side] } }; this.looked = x;
      }
      // (what is in the way is near by now)
      if (this.shut && (this.shut.x - x) * this.way.seconds < 1) return false;
      if (over()) return true;
    }
    return true;
  }
}

/** What the opening does with the overview and the scene: how long the overview stands at least (seconds since somebody sees
 *  it), and at least before a cut, where whoever is awake can't be travelled to; how long at most when no move can be made, and while figures are still to come, and before a cut for who asked for less motion; how long the scene has been
 *  filmed before a way to it is looked for; how many scenes are tried; what a page's pictures may take (s) for a move to set off, and to go on;
 *  how long the overview stands where nobody is awake, and a scene whose picture must change after the arrival; ms of rays a picture. */
export const OPENS = { stands: 2.5, far: 3, most: 10, figure: 20, still: 4, settle: .4, tries: 3, sets: 1 / 15, goes: 1 / 8, alone: 15, waits: 6, rays: 2.5 } as const;
export type OpenerIn = {
  now: number; /** The overview's picture now, and since when somebody sees it. */ over: Look; since: number | null;
  /** The scene of Souls that is filmed behind it; null: none (yet). */
  scene: { key: string; pose: Look } | null; /** Nobody is awake: there is nobody to go to. */ alone?: boolean;
  /** Somebody is awake, and none of them can be travelled to: in a room, aboard, afloat. */ none?: boolean;
  /** Less motion is asked for, or there is no way out of where the overview stands. */
  still: boolean; /** Somebody's figure is still to come. */ awaits?: boolean; bodies: readonly (readonly number[])[];
  /** Rays in the drawn scene; `anew`: as it is now, not as it was listed. */
  rays: <T>(anew: boolean, run: (d: Drawn) => T) => T;
};
/** `over`: the overview; `move`; `scene`: the scene's own picture from here on; `cut`: the picture stands, and the next one is a cut to
 *  the same scene (`kept`) or to whatever is chosen. */
const tooFar = (from: Look, to: Look) => Math.hypot(to.target[0] - from.target[0], to.target[2] - from.target[2]) > FIRST_MOVE.farthest;
export type Opened = { on: 'over' | 'move' | 'scene' | 'cut'; pose: Look; kept?: boolean; refuse?: string };
export class Opener {
  move: FirstMove | null = null; why = '';
  private key: string | null = null; private at = 0; private search: Search | null = null; private tried = 0; private goneFor = 0;
  private times: number[] = []; private then: number | null = null; private dt = 0; private last: { key: string; pose: Look } | null = null; private some: number | null = null; private came: number | null = null; private seen: Look | null = null; private listed = -Infinity;
  /** Half of the page's last pictures took no longer than this (s). */
  private get pace(): number { const s = [...this.times].sort((a, b) => a - b); return s.length < 5 ? 0 : s[s.length >> 1]; }
  private cut(i: OpenerIn, why: string, kept = false): Opened { this.why = why; return { on: 'cut', pose: this.seen ?? i.over, kept }; }
  step(i: OpenerIn): Opened {
    this.dt = this.then === null ? 0 : Math.max(0, i.now - this.then); this.then = i.now; this.times.push(this.dt); if (this.times.length > 12) this.times.shift();
    const until = performance.now() + OPENS.rays, over = () => performance.now() >= until;
    if (this.move) return this.go(i, over);
    const seen = i.since === null ? -Infinity : i.now - i.since;
    // (nobody there: it stands for a good while, and whoever comes meanwhile is gone to from here)
    if (i.alone) { this.some = this.key = this.search = null; return seen >= OPENS.alone ? this.cut(i, 'nobody is awake') : { on: 'over', pose: i.over }; }
    this.some ??= i.now; const waited = Math.min(seen, i.now - this.some);
    if (i.still) return seen >= OPENS.still ? this.cut(i, 'less motion') : { on: 'over', pose: i.over };
    if (waited >= (i.awaits && !i.scene ? OPENS.figure : OPENS.most)) return this.cut(i, this.why || 'nothing to go to');
    const s = this.last = i.scene, wait = { on: 'over' as const, pose: i.over };
    if (!s) { this.key = null; return i.none && !i.awaits && seen >= OPENS.far ? this.cut(i, 'nobody it can travel to') : wait; }
    if (s.key !== this.key) { this.key = s.key; this.at = i.now; this.search = null; }
    if (i.now - this.at < OPENS.settle) return wait;
    if (tooFar(i.over, s.pose)) { this.why = 'too far'; this.search = null; return seen < OPENS.far ? wait : this.cut(i, this.why, true); }
    const anew = !this.search; this.search ??= new Search(i.over, s.pose, i.bodies);
    if (!this.search.done) { i.rays(anew, d => this.search!.go(d, over)); if (!this.search.done) return wait; }
    if (!this.search.found) { this.why = 'no clear way'; this.search = null; this.key = null; return ++this.tried >= OPENS.tries && seen >= OPENS.stands ? this.cut(i, this.why) : { ...wait, refuse: s.key }; }
    // (the scene has gone far from where the way was looked for: looked for again)
    if (len(sub(s.pose.position, this.search.found.way.to.position)) > 6) { this.search = null; return wait; }
    if (seen < OPENS.stands) return wait;
    if (this.pace > OPENS.sets) { this.why = 'slow pictures'; return wait; }
    this.move = new FirstMove(this.search.found); this.why = 'moved'; return this.go(i, over);
  }
  private go(i: OpenerIn, over: () => boolean): Opened {
    const m = this.move!, s = i.scene && i.scene.key === this.key ? i.scene : null;
    // (a Soul between two parts of the stream is not gone)
    this.goneFor = s ? 0 : this.goneFor + this.dt; if (s) this.last = s; else if (this.goneFor > .5) return this.cut(i, 'the scene is gone');
    if (s && tooFar(i.over, s.pose)) return this.cut(i, 'too far', true);
    const to = this.last!, was = this.seen, pose = m.picture(this.dt, i.over, to.pose);
    // (its Soul comes toward the camera, which would turn round after it: every way was measured with the scene standing still)
    if (was && turnOf(was, pose) > 2 * FIRST_MOVE.turn * clamp(this.dt, 1 / 60, FIRST_MOVE.step)) return this.cut(i, 'it would swing round', true);
    this.seen = pose;
    if (m.arrived) {
      this.came ??= i.now; const shown = i.now - this.came;
      return !m.waits ? { on: 'scene', pose } : shown < OPENS.waits ? { on: 'move', pose } : this.cut(i, 'the scene was taken from elsewhere', true);
    }
    if (this.pace > OPENS.goes) return this.cut(i, 'slow pictures', true);
    const anew = i.now - this.listed >= 2; if (anew) this.listed = i.now;
    return i.rays(anew, d => m.ahead(d, i.bodies, over)) ? { on: 'move', pose } : this.cut(i, 'something stands in the way', true);
  }
}
