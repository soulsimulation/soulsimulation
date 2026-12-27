// #11377: the first move of a world. Once an opening, the camera travels from the overview (camera/broadcast-opening.ts)
// to the first scene, slowly, in one gesture; every change of scene after that is a cut.
// - Both ends are live: the overview's own picture and the scene's (which the stage films behind it from the start). At the end
//   of the move its picture is the scene's, so the scene goes on with no cut and no stop. A scene that walks on takes the end of
//   the way with it; one that is taken from elsewhere meanwhile (the planner's own change of place) is faded over to.
// - The lens stands. The eye goes one bow, setting off and arriving softly, slower the nearer it is to what it looks at. The
//   aim turns evenly from the heart to the Souls.
// - The way is looked at in the drawn scene before it sets off, a few ms a picture, and what is left of it again meanwhile. Not
//   clear: another bow (higher, from a side, steeper). None: no move, a cut.
// Plain numbers: no page, no three.js, no clock of its own.

type V3 = readonly [number, number, number];
export type Look = { position: readonly number[]; target: readonly number[]; fov: number };
/** What is drawn round a point: nothing within `radius`; and nothing on the line. */
export type Drawn = { clear(p: readonly number[], radius: number): boolean; open(a: readonly number[], b: readonly number[]): boolean };

export const FIRST_MOVE = {
  /** Its length by the distance, seconds; and the distances (m) of the two. */
  seconds: [8, 14] as const, metres: [30, 170] as const,
  /** The most it may turn (degrees a second), and move for each metre to what it looks at (a second): a longer move is taken
   *  for them, and past `most` times them there is no move. */
  turn: 14, pace: .5, most: 1.5,
  /** The parts of the time in which it sets off and arrives. */
  off: .25, on: .35,
  /** How much slower it goes the nearer it is (the power of the distance to what it looks at). */
  near: .6,
  /** By this part of the time the aim is on the Souls. */
  aim: .8,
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
export function gone(x: number): number {
  const { off, on } = FIRST_MOVE, top = 1 / (1 - (off + on) / 2), k = clamp(x);
  // (the way made while the speed rises as a smoothstep over a part `w`: its integral)
  const rise = (q: number, w: number) => w * (q * q * q - q * q * q * q / 2);
  return k < off ? top * rise(k / off, off) : k <= 1 - on ? top * (off / 2 + k - off) : 1 - top * rise((1 - k) / on, on);
}

/** A bow from `a` to `b`: how it leaves and comes in (`side` to the left or right, `up`, and how far `back` of the scene it comes down). */
export type Bow = { side: number; up: number; back: number };
export const BOWS: readonly Bow[] = [{ side: 0, up: 0, back: .35 }, { side: 0, up: .3, back: .3 }, { side: .35, up: .1, back: .35 }, { side: -.35, up: .1, back: .35 }, { side: 0, up: .35, back: .08 }, { side: .3, up: .35, back: .15 }, { side: -.3, up: .35, back: .15 }];
function bowOf(a: Look, b: Look, o: Bow): (u: number) => V3 {
  const way = sub(b.position, a.position), d = len(way) || 1, flat = Math.hypot(way[0], way[2]) || 1;
  const right: V3 = [-way[2] / flat, 0, way[0] / flat], v = sub(b.target, b.position), vf = Math.hypot(v[0], v[2]) || 1, fall = a.position[1] - b.position[1];
  // it leaves keeping most of its height, and comes in along the line the scene is looked at
  const p1 = add(add(add(a.position, [way[0], 0, way[2]], .35), right, o.side * d), [0, 1, 0], o.up * d - .12 * Math.max(0, fall));
  const back = o.back * d, p2 = add(add(add(b.position, [-v[0] / vf, 0, -v[2] / vf], back), right, o.side * d * .6), [0, 1, 0], Math.max(back * .45, o.up * d * .9));
  return (u) => { const w = 1 - u, c = [w * w * w, 3 * w * w * u, 3 * w * u * u, u * u * u]; return [0, 1, 2].map(i => c[0] * a.position[i] + c[1] * p1[i] + c[2] * p2[i] + c[3] * b.position[i]) as unknown as V3; };
}

export type Measures = { seconds: number; metres: number; /** m a second */ speed: number; /** a second, for each metre to what it looks at */ pace: number; /** degrees a second */ turn: number; /** degrees turned back again */ swing: number };

/** One way from `a` to `b`. */
export class Way {
  readonly seconds: number; readonly metres: number; readonly from: Look; readonly to: Look;
  private readonly at: (u: number) => V3;
  /** The curve's own parameter at even parts of the move. */
  private readonly table: number[] = [];
  constructor(from: Look, to: Look, bow: Bow, seconds?: number) {
    this.from = from; this.to = to; this.at = bowOf(from, to, bow);
    let p = this.at(0), metres = 0; const cost = [0], end = len(sub(to.position, to.target)), first = Math.max(end, len(sub(from.position, to.target)), .1);
    for (let i = 1; i <= SAMPLES; i++) { const q = this.at(i / SAMPLES), ds = len(sub(q, p)), r = Math.max(end, len(sub(q, to.target)), 2); metres += ds; cost.push(cost[i - 1] + ds / clamp((r / first) ** FIRST_MOVE.near, .12, 1)); p = q; }
    const all = cost[SAMPLES] || 1; let j = 0;
    for (let i = 0; i <= SAMPLES; i++) { const c = all * i / SAMPLES; while (j < SAMPLES - 1 && cost[j + 1] < c) j++; this.table.push(clamp((j + (c - cost[j]) / (cost[j + 1] - cost[j] || 1)) / SAMPLES)); }
    this.metres = metres;
    const [lo, hi] = FIRST_MOVE.seconds, [near, far] = FIRST_MOVE.metres;
    this.seconds = seconds ?? lo + (hi - lo) * clamp((metres - near) / (far - near));
  }
  /** Where the eye is at the part `x` of the time. */
  eye(x: number): V3 { const g = gone(x) * SAMPLES, i = Math.min(SAMPLES - 1, Math.floor(g)); return this.at(this.table[i] + (this.table[i + 1] - this.table[i]) * (g - i)); }
}

/** The aim's part of a move: from where it looked to what the scene looks at, by even turns. It keeps count of whole turns, so it
 *  is asked picture by picture. */
export class Aim {
  private yaw: number | null = null;
  /** The target seen from `eye` at the part `x` of the time, `from` and `to` being the two pictures now. */
  at(x: number, eye: readonly number[], from: Look, to: Look): V3 {
    const a = sub(from.target, from.position), b = sub(to.target, eye), k = soft(x / FIRST_MOVE.aim), ya = yawOf(a);
    // (straight down there is no bearing: the last one stands)
    const flat = Math.hypot(b[0], b[2]) > .02 * len(b); this.yaw = this.yaw === null ? ya + wrap(yawOf(b) - ya) : flat ? this.yaw + wrap(yawOf(b) - this.yaw) : this.yaw;
    if (k >= 1) return [to.target[0], to.target[1], to.target[2]];
    const yaw = ya + (this.yaw - ya) * k, pitch = pitchOf(a) + (pitchOf(b) - pitchOf(a)) * k, d = len(a) + (len(b) - len(a)) * k, c = Math.cos(pitch) * d;
    return [eye[0] + Math.sin(yaw) * c, eye[1] + Math.sin(pitch) * d, eye[2] + Math.cos(yaw) * c];
  }
}

/** What a move does from picture to picture, both ends standing still. */
export function measure(way: Way, fps = 30): Measures {
  const aim = new Aim(), n = Math.ceil(way.seconds * fps), m: Measures = { seconds: way.seconds, metres: way.metres, speed: 0, pace: 0, turn: 0, swing: 0 };
  let eye: V3 | null = null, dir: V3 | null = null, yaw = 0, path = 0, net = 0;
  for (let i = 0; i <= n; i++) {
    const x = i / n, e = way.eye(x), t = aim.at(x, e, way.from, way.to), v = sub(t, e), l = len(v) || 1, u: V3 = [v[0] / l, v[1] / l, v[2] / l], y = yawOf(u);
    if (eye && dir) {
      const speed = len(sub(e, eye)) * fps, turn = Math.acos(clamp(u[0] * dir[0] + u[1] * dir[1] + u[2] * dir[2], -1, 1)) / D * fps, dy = wrap(y - yaw);
      m.speed = Math.max(m.speed, speed); m.pace = Math.max(m.pace, speed / Math.max(2, len(sub(e, way.to.target)))); m.turn = Math.max(m.turn, turn); path += Math.abs(dy); net += dy;
    }
    eye = e; dir = u; yaw = y;
  }
  m.swing = (path - Math.abs(net)) / D;
  return m;
}

/** A way by `bow` as long as it must be to be slow enough (`seconds`), or null when it can't be. */
export function wayBy(from: Look, to: Look, bow: Bow): { way: Way; m: Measures } | null {
  const { seconds: [, longest], turn, pace, most } = FIRST_MOVE;
  let way = new Way(from, to, bow), m = measure(way);
  const slow = Math.max(m.turn / turn, m.pace / pace);
  if (slow > 1 && way.seconds < longest) { way = new Way(from, to, bow, Math.min(longest, way.seconds * slow)); m = measure(way); }
  return Math.max(m.turn / turn, m.pace / pace) > most || m.swing > 25 ? null : { way, m };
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
  private readonly list: { way: Way; m: Measures }[]; private i = 0; private x = 0;
  private readonly bodies: readonly (readonly number[])[];
  constructor(from: Look, to: Look, bodies: readonly (readonly number[])[] = []) {
    this.bodies = bodies;
    // (the one that turns least comes first, the plain bow before one much like it)
    this.list = BOWS.flatMap((b, i) => { const w = wayBy(from, to, b); return w ? [{ ...w, cost: w.m.turn / FIRST_MOVE.turn + w.m.pace / FIRST_MOVE.pace + w.m.swing / 20 + i * .08 }] : []; }).sort((a, b) => a.cost - b.cost);
    this.done = !this.list.length;
  }
  go(drawn: Drawn, over: () => boolean): void {
    while (!this.done) {
      const w = this.list[this.i], step = free(w.way, this.x, drawn, this.bodies);
      if (step === null) { this.i++; this.x = 0; if (this.i >= this.list.length) this.done = true; }
      else if ((this.x = step) >= 1) { this.found = w; this.done = true; }
      if (over()) return;
    }
  }
}
/** The next piece of `way` from the part `x` of its time on: where it ends, or null when it isn't free. */
function free(way: Way, x: number, drawn: Drawn, bodies: readonly (readonly number[])[], off: V3 = [0, 0, 0]): number | null {
  const p = way.eye(x); let y = x, q = p;
  do { y = Math.min(1, y + .01); q = way.eye(y); } while (y < 1 && len(sub(q, p)) < 5);
  // (the room it asks for shrinks toward the two ends: they are where the overview and the scene stand anyway)
  const ends = Math.min(len(sub(q, way.to.position)), len(sub(p, way.from.position)) + 2), room = clamp(FIRST_MOVE.arrive + ends * .15, FIRST_MOVE.arrive, FIRST_MOVE.room);
  return pieceFree(add(p, off), add(q, off), room, drawn, bodies, len(sub(q, way.to.position)) < 6) ? y : null;
}

/** A move under way. */
export class FirstMove {
  readonly way: Way; readonly m: Measures;
  /** Seconds into it, and into fading over to another place of the scene. */
  t = 0; private readonly aim = new Aim();
  private last: Look | null = null;
  /** What is still between the scene's place now and the one the move goes to: `eye` and `look`, let go over `seconds` from `at`. */
  private rest: { eye: V3; look: V3; at: number; seconds: number } | null = null;
  /** The scene was filmed from elsewhere with little of the way left: the move ends where it was going, and that change is a cut after it. */
  waits = false;
  private looked = 0; private bodies: readonly (readonly number[])[] = [];
  constructor(found: { way: Way; m: Measures }) { this.way = found.way; this.m = found.m; }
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
    const k = soft(x), eye = add(add(this.way.eye(x), sub(from.position, this.way.from.position), 1 - k), sub(end.position, this.way.to.position), k);
    return { position: eye, target: this.aim.at(x, eye, from, end), fov: from.fov };
  }
  /** Whether what is left of the way is still free, a piece at a time: false as soon as a piece isn't. */
  ahead(drawn: Drawn, bodies: readonly (readonly number[])[], over: () => boolean): boolean {
    const x = clamp(this.t / this.way.seconds), end = this.last; if (this.looked < x || this.looked >= 1) { this.looked = x; this.bodies = bodies; }
    while (this.looked < 1) {
      const k = soft(this.looked), o = this.off(), shift: V3 = end ? add([0, 0, 0], sub(add(end.position, o.eye), this.way.to.position), k) : [0, 0, 0], y = free(this.way, this.looked, drawn, this.bodies, shift);
      if (y === null) { this.looked = 1; return false; } this.looked = y; if (over()) return true;
    }
    return true;
  }
}

/** What the opening does with the overview and the scene: how long the overview stands at least (seconds since somebody sees
 *  it), how long at most when no move can be made, and while figures are still to come, and before a cut for who asked for less motion; how long the scene has been
 *  filmed before a way to it is looked for; how many scenes are tried; what a page's pictures may take (s) for a move to set off, and to go on;
 *  how long a place is shown where nobody is awake, and a scene whose picture must change after the arrival; ms of rays a picture. */
export const OPENS = { stands: 2.5, most: 10, figure: 20, still: 4, settle: .4, tries: 3, sets: 1 / 15, goes: 1 / 8, place: 12, waits: 6, rays: 2.5 } as const;
export type OpenerIn = {
  now: number; /** The overview's picture now, and since when somebody sees it. */ over: Look; since: number | null;
  /** What is filmed behind it: a scene of Souls, else a place (nobody is awake); null: nothing (yet). */
  scene: { key: string; pose: Look; place?: true } | null;
  /** Less motion is asked for, or there is no way out of where the overview stands. */
  still: boolean; /** Somebody's figure is still to come. */ awaits?: boolean; bodies: readonly (readonly number[])[];
  /** Rays in the drawn scene; `anew`: as it is now, not as it was listed. */
  rays: <T>(anew: boolean, run: (d: Drawn) => T) => T;
};
/** `over`: the overview; `move`; `scene`: the scene's own picture from here on; `cut`: the picture stands, and the next one is a cut to
 *  the same scene (`kept`) or to whatever is chosen. */
export type Opened = { on: 'over' | 'move' | 'scene' | 'cut'; pose: Look; kept?: boolean; refuse?: string };
export class Opener {
  move: FirstMove | null = null; why = '';
  private key: string | null = null; private at = 0; private search: Search | null = null; private tried = 0; private goneFor = 0;
  private times: number[] = []; private then: number | null = null; private dt = 0; private last: { key: string; pose: Look; place?: true } | null = null; private came: number | null = null; private seen: Look | null = null; private listed = -Infinity;
  /** Half of the page's last pictures took no longer than this (s). */
  private get pace(): number { const s = [...this.times].sort((a, b) => a - b); return s.length < 5 ? 0 : s[s.length >> 1]; }
  private cut(i: OpenerIn, why: string, kept = false): Opened { this.why = why; return { on: 'cut', pose: this.seen ?? i.over, kept }; }
  step(i: OpenerIn): Opened {
    this.dt = this.then === null ? 0 : Math.max(0, i.now - this.then); this.then = i.now; this.times.push(this.dt); if (this.times.length > 12) this.times.shift();
    const until = performance.now() + OPENS.rays, over = () => performance.now() >= until;
    if (this.move) return this.go(i, over);
    const seen = i.since === null ? -Infinity : i.now - i.since;
    if (i.still) return seen >= OPENS.still ? this.cut(i, 'less motion') : { on: 'over', pose: i.over };
    if (seen >= (i.awaits && !i.scene ? OPENS.figure : OPENS.most)) return this.cut(i, this.why || 'nothing to go to');
    const s = this.last = i.scene, wait = { on: 'over' as const, pose: i.over };
    if (!s) { this.key = null; return wait; }
    if (s.key !== this.key) { this.key = s.key; this.at = i.now; this.search = null; }
    if (i.now - this.at < OPENS.settle) return wait;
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
    const to = this.last!, pose = this.seen = m.picture(this.dt, i.over, to.pose);
    if (m.arrived) {
      this.came ??= i.now; const shown = i.now - this.came;
      if (to.place) return shown < OPENS.place ? { on: 'move', pose } : this.cut(i, 'the place was shown');
      return !m.waits ? { on: 'scene', pose } : shown < OPENS.waits ? { on: 'move', pose } : this.cut(i, 'the scene was taken from elsewhere', true);
    }
    if (this.pace > OPENS.goes) return this.cut(i, 'slow pictures', true);
    const anew = i.now - this.listed >= 2; if (anew) this.listed = i.now;
    return i.rays(anew, d => m.ahead(d, i.bodies, over)) ? { on: 'move', pose } : this.cut(i, 'something stands in the way', true);
  }
}
