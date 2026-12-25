// How the bugbot moves, from what the world says of it (place, heading, metres walked, what it is doing) and nothing
// else. Two groups of three legs take turns. A foot that is down is a place on the ground, kept until it is lifted, so
// it cannot slide; where it comes down is worked out from where the body WILL be, by reading the way ahead (`at`).
// The step runs on ground covered, not on time: `went`, and the arc the feet turn through while it turns on the spot.
import { angleTo, at as put, clamp, deg, euler, len, mix, mix3, smooth, sub, times, undo, type V } from './math.ts';
import { alive, chance } from './alive.ts';
import { ANTENNA_BONES, BODY, FEMUR, LEGS, reach, TIBIA, type Bone } from './rig.ts';

/** One moment of a body the world moves. Millimetres, millidegrees (0 faces +z, 90000 faces +x), milliseconds. */
export type State = { t: number; x: number; y: number; z: number; heading: number; speed: number; went: number; doing: string; sees: number | null; /** How high above it what it `sees` is, millidegrees; without it, at the height of somebody who stands there. */ high?: number | null; fresh?: boolean };
export type Ahead = (t: number) => State | null | undefined;
export type Ground = (x: number, z: number, y: number) => number;

/** Metres of one full cycle of all legs at size 1; it stretches when the body hurries. */
export const CYCLE = 0.140, CYCLE_HURRY = 0.185;
const REACH = 0.26;                   // cycles a standing foot may fall behind its place before the others have to be down
const HOLD = 0.56;                    // the part of a cycle a foot is down
const TURN_R = 0.150;                 // turning by one radian counts as this much ground
const DROP = 0.10;                    // seconds a lifted foot takes to come down when the ground stops passing
const FULL = 0.965;                   // the longest a leg is ever drawn out
const LOOSE = 0.045;                  // cycles a foot may be late to go up or early to come down
const LIFT = 0.024, SEE = 1400, EVERY = 50;
const PART = 0.020;                   // seconds: the longest part of a step made at once
const BACK = 250, ASLEEP = 250;       // ms the clock may go back, or miss, before the body is put down anew where it is
const SLOPE = [0.18, 0.36];           // rise of the ground from which it goes with care, and at which it does so fully: 10 and 20 degrees
const STEP = 0.010;                   // metres: more than this at once is an edge, not a slope
const FAR = 300;                      // mm it may move in one step before the same
const GROUP = [0, 0.5, 0, 0.5, 0, 0.5]; // left front, right middle, left back go together; then the others

type Foot = { at: V; up: boolean; from: V; to: V; p0: number; p1: number; k: number; clock: number; toe: number; most: number; late: number; early: number; cut: boolean; /** How much of its step is done. */ u: number };
type Glimpse = { x: number; z: number; yaw: number; p: number };
/** A value that follows its aim like a sprung thing: `w` how fast, `d` how much it swings past (1 not at all). */
class Spring {
  x = 0; v = 0; w: number; d: number;
  constructor(w: number, d: number) { this.w = w; this.d = d; }
  to(aim: number, dt: number) { for (let n = Math.max(1, Math.ceil(dt * 120)), h = dt / n, i = 0; i < n; i++) { this.v += (this.w * this.w * (aim - this.x) - 2 * this.d * this.w * this.v) * h; this.x += this.v * h; } return this.x; }
  set(x: number) { this.x = x; this.v = 0; }
}
export { chance };
/** How much of the head's own life there is in what it does standing; the rest looks where the world says. */
const CALM: Readonly<Record<string, number>> = { stands: 1, looks: 0.45, waits: 0.25 };
const yawOf = (s: State) => s.heading / 1000 * deg;

export class Walk {
  /** Every bone's frame in the body's own space (origin on the ground under it, facing +z), at size 1. */
  readonly pose: V[];
  readonly feet: Foot[] = [];
  /** Where the body's origin is drawn, metres, and its heading. */
  place = { x: 0, y: 0, z: 0, yaw: 0 };
  /** The longest leg's reach, 1 being straight (tests read it). */
  stretch = 0;
  readonly size: number;
  private readonly seed: number; private readonly list: Bone[]; private readonly rest: V[]; private readonly ground: Ground;
  private p = 0; private last: State | null = null; private speed = 0; private still = 0; private began = 0; private sunk = 0;
  private readonly head = [new Spring(15, 0.82), new Spring(13, 0.85), new Spring(11, 0.75)];
  private readonly body = [new Spring(9, 0.9), new Spring(10, 0.7), new Spring(10, 0.8), new Spring(6, 0.9)]; // height, pitch, roll, yaw
  private readonly slope = [new Spring(7, 1), new Spring(7, 1), new Spring(9, 1)];
  /** On a slope the feet stand nearer together and the steps are shorter, and more: 0 on the level, where nothing changes. */
  private care = 0;
  private readonly push = new Spring(16, 1);
  private readonly feeler: Spring[] = [];
  /** How much of its standing life (alive.ts) is in the body, and in the head, which may have something to look at. */
  private readonly calm = [new Spring(5, 1), new Spring(5, 1)];

  constructor(list: Bone[], seed: number, size: number, ground: Ground = (_x, _z, y) => y) {
    this.list = list; this.seed = seed; this.size = size; this.ground = ground;
    this.pose = list.map((b) => b.bind.slice());
    this.rest = list.map((b) => (b.parent < 0 ? b.bind : times(undo(list[b.parent].bind), b.bind)));
    for (let k = 0; k < ANTENNA_BONES * 4; k++) { const n = (k >> 1) % ANTENNA_BONES; this.feeler.push(new Spring(19 - n * 3.2, 0.26 + 0.03 * n)); }
  }

  /** Where a foot belongs when the body is at `g`. `run` draws the forelegs in, which stand far out in front at rest. */
  private stand(leg: number, g: { x: number; z: number; yaw: number }, run = 0): V {
    const at = LEGS[leg].foot, f = [at[0], 0, at[2] - (leg % 3 === 0 ? 0.026 : 0) * run], c = Math.cos(g.yaw), s = Math.sin(g.yaw), k = this.size * (1 - 0.22 * this.care);
    const x = g.x + (f[0] * c + f[2] * s) * k, z = g.z + (-f[0] * s + f[2] * c) * k;
    return [x, this.ground(x, z, this.place.y), z];
  }
  private cycle(v: number) { return mix(CYCLE, CYCLE_HURRY, smooth(0.30, 0.65, v / this.size)) * this.size * (1 - 0.2 * this.care); }
  /** Whether it stands and does not turn, so that what turns it between two moments is what it stands on: a boat. */
  private borne(a: State, b: State) { return !a.speed && !b.speed && a.doing !== 'turns' && b.doing !== 'turns'; }
  /** Ground covered between two moments, in cycles. */
  private cover(a: State, b: State, borne = this.borne(a, b)) {
    const w = b.went >= a.went ? b.went - a.went : b.went, r = borne ? 0 : Math.abs(angleTo(yawOf(b), yawOf(a)));
    return (w / 1000 + r * TURN_R * this.size) / this.cycle(b.speed / 1000);
  }
  /** The way ahead as far as it is known, and where (in cycles) the body comes to rest on it. */
  private look(now: State, at: Ahead) {
    const list: Glimpse[] = [{ x: now.x / 1000, z: now.z / 1000, yaw: this.place.yaw, p: this.p }]; let a = now, idle = 0, rest = Infinity;
    for (let k = EVERY; k <= SEE; k += EVERY) {
      const b = at(now.t + k); if (!b) break;
      // Without what carries it: the feet go along with that when it comes.
      const d = this.cover(a, b), l = list[list.length - 1], own = a.speed || b.speed ? 1 / 1000 : 0; list.push({ x: l.x + (b.x - a.x) * own, z: l.z + (b.z - a.z) * own, yaw: l.yaw + angleTo(yawOf(b), l.yaw), p: l.p + d });
      idle = d < 0.004 ? idle + 1 : 0; if (idle >= 3) { rest = l.p + d; break; }
      a = b;
    }
    return { list, rest };
  }
  private when(list: Glimpse[], p: number): Glimpse {
    for (let i = 1; i < list.length; i++) if (list[i].p >= p) { const a = list[i - 1], b = list[i], u = b.p > a.p ? clamp((p - a.p) / (b.p - a.p)) : 1; return { x: mix(a.x, b.x, u), z: mix(a.z, b.z, u), yaw: mix(a.yaw, b.yaw, u), p }; }
    const n = list.length, b = list[n - 1]; if (n < 2 || b.p - list[0].p < 1e-4) return b;
    const a = list[Math.max(0, n - 4)], u = clamp((p - b.p) / Math.max(1e-4, b.p - a.p), 0, 3); // past what is known: straight on
    return { x: b.x + (b.x - a.x) * u, z: b.z + (b.z - a.z) * u, yaw: b.yaw + (b.yaw - a.yaw) * u, p };
  }

  private settle(s: State) {
    const g = this.place = { x: s.x / 1000, y: s.y / 1000, z: s.z / 1000, yaw: yawOf(s) };
    g.y = this.ground(g.x, g.z, g.y); this.p = HOLD - 0.01 + (chance(this.seed, 5) < 0.5 ? 0 : 0.5); this.speed = s.speed / 1000; this.still = 1;
    this.feet.length = 0;
    LEGS.forEach((_, i) => { const at = this.stand(i, g); this.feet.push({ at, up: false, from: at, to: at, p0: 0, p1: 0, k: Math.floor(this.p + GROUP[i]) - 1, clock: 0, toe: 0, most: 1, late: 0, early: 0, cut: false, u: 0 }); });
    for (const q of [...this.head, ...this.body, ...this.slope, ...this.feeler, this.push]) q.set(0);
    // Put down on a slope it stands as the slope lies, at once.
    const { fall, roll, high } = this.lie(); [fall, roll, high].forEach((v, i) => this.slope[i].set(v)); this.care = this.steep(); this.body[0].set(-0.022 * this.care);
    const share = s.speed === 0 ? CALM[s.doing] : undefined; this.calm[0].set(share === undefined ? 0 : 1); this.calm[1].set(share ?? 0);
    this.last = s; this.sunk = 0; this.began = this.p;
  }

  step(now: State, dt: number, at: Ahead): V[] {
    const was = this.last, gap = was ? now.t - was.t : 0;
    // The clock was set right by a little: hold still until it has caught up.
    if (was && !now.fresh && gap < 0 && gap >= -BACK) return this.pose;
    if (!was || now.fresh || gap < 0 || gap > ASLEEP || Math.hypot(now.x - was.x, now.z - was.z) > FAR) { this.settle(now); this.part(now, clamp(dt, 0, PART), at); return this.pose; }
    // A foot lands, and the next ones go up, within a frame of a slow page as well: the step is made in short parts.
    const n = Math.max(1, Math.ceil(Math.max(dt, gap / 1000) / PART - 1e-6)); let left = dt;
    for (let i = 1; i < n; i++) { const mid = at(was.t + gap * i / n); if (mid) { this.part(mid, dt / n, at); left -= dt / n; } }
    this.part(now, left, at);
    return this.pose;
  }
  private part(now: State, dt: number, at: Ahead) {
    const was = this.last!, g = this.place, yaw0 = g.yaw;
    // Just before its own turn begins its heading is on the way there already: that is its own.
    const borne = this.borne(was, now) && (now.heading === was.heading || at(now.t + 100)?.doing !== 'turns'), y0 = g.y + (was.speed || now.speed ? 0 : this.bear(was, now, borne));
    this.p += this.cover(was, now, borne); this.last = now;
    g.x = now.x / 1000; g.z = now.z / 1000; g.yaw += angleTo(yawOf(now), g.yaw); g.y = this.ground(g.x, g.z, now.y / 1000);
    // At the edge of something laid down the ground under the body steps: the body does not, its feet lift it.
    if (Math.abs(g.y - y0) > STEP) this.slope[2].x -= (g.y - y0) / this.size;
    const v = now.speed / 1000, push = dt > 0 ? (v - this.speed) / dt : 0, spin = dt > 0 && !borne ? (g.yaw - yaw0) / dt : 0; this.speed = v;
    const { list, rest } = this.look(now, at), resting = rest - this.p < 0.012;
    this.still = resting ? this.still + dt : 0; if (resting) this.began = this.p;
    this.walk(list, rest, resting, dt);
    this.carry(now, list, push, spin, dt, at);
  }

  /** With no speed of its own its feet are places on what it stands on, and go with that; they turn with it too, but for its own
   *  turn (`turns` false). How far that rose under it, metres. */
  private bear(was: State, now: State, turns: boolean) {
    if (was.x === now.x && was.y === now.y && was.z === now.z && was.heading === now.heading) return 0;
    const [x, z] = [was.x / 1000, was.z / 1000], up = this.ground(x, z, now.y / 1000) - this.ground(x, z, was.y / 1000), a = turns ? angleTo(yawOf(now), yawOf(was)) : 0, c = Math.cos(a), s = Math.sin(a);
    const go = ([fx, fy, fz]: V): V => [now.x / 1000 + (fx - x) * c + (fz - z) * s, fy + up, now.z / 1000 - (fx - x) * s + (fz - z) * c];
    for (const f of this.feet) { f.at = go(f.at); f.from = go(f.from); f.to = go(f.to); }
    return up;
  }

  /** How far (in cycles) a group's feet stand behind their places, seen along the way the body goes; below 0 ahead of them. */
  private behind(group: number, list: Glimpse[], run: number) {
    const here = list[0], next = this.when(list, here.p + 0.12); let most = -1;
    this.feet.forEach((f, i) => {
      if (GROUP[i] !== group) return;
      const a = this.stand(i, here, run), b = this.stand(i, next, run), x = b[0] - a[0], z = b[2] - a[2], l = Math.hypot(x, z); if (l < 1e-5) return;
      most = Math.max(most, ((a[0] - f.at[0]) * x + (a[2] - f.at[2]) * z) / (l * l) * 0.12);
    });
    return most;
  }

  private walk(list: Glimpse[], rest: number, resting: boolean, dt: number) {
    const F = this.feet, here = list[0], run = smooth(0.06, 0.34, this.speed / this.size) * clamp((rest - this.p) / 0.6), settled = rest - this.p > 1.2 && this.p - this.began > 1.2, swings = [0, 0.5].map((g) => F.some((f, i) => GROUP[i] === g && f.up));
    F.forEach((f, i) => {
      const c = this.p + GROUP[i], k = Math.floor(c);
      // It is due once its hold is over; if the way was too short then, it goes later in the same turn, never while the others are up.
      if (!f.up && !resting && c - k >= HOLD + (settled ? f.late : 0) && f.k !== k && rest - this.p > 0.05 && !swings[GROUP[i] ? 0 : 1]) {
        f.k = k; f.up = true; f.clock = 0; f.from = f.at; f.p0 = this.p;
        // From a standing start the feet that carry are not ahead of the body as they are in full walk: then this step is a short one.
        // No two steps alike: this one comes down a little early, the next goes up a little late. Neither ever takes a foot from the ground.
        f.early = settled ? LOOSE * chance(this.seed, k, 40 + i) : 0; f.late = LOOSE * chance(this.seed, k + 1, 50 + i);
        f.most = clamp(REACH - this.behind(GROUP[i] ? 0 : 0.5, list, run), 0.18, 1 - HOLD);
      }
      if (!f.up) { f.toe = 0; return; }
      if (f.clock === 0) {
        const due = Math.max(f.k + 1 - GROUP[i] - f.early, f.p0 + 0.18), cut = Math.min(f.p0 + f.most, Math.max(rest, f.p0 + 0.03));
        f.cut = cut < due; f.p1 = Math.min(due, cut);
        f.to = this.stand(i, this.when(list, Math.min(f.cut ? f.p1 + HOLD / 2 : (f.p1 + f.k + 1 - GROUP[i] + HOLD + f.late) / 2, rest)), run);
        if (resting) { f.cut = true; f.clock = DROP; f.from = f.at; f.p0 = 0; } // the ground stopped passing: come down by the clock
      }
      if (f.clock > 0) { f.p0 += dt / f.clock; f.to = this.stand(i, here); }
      const u = f.clock > 0 ? clamp(f.p0) : clamp((this.p - f.p0) / Math.max(1e-4, f.p1 - f.p0));
      f.u = u;
      if (u >= 1) {
        f.at = f.to; f.up = false; f.toe = 0;
        if (f.cut && f.clock <= DROP) this.p = this.began = Math.max(this.p, f.k + 1 - GROUP[i]); // a step cut short is still a step: the others are next
        return;
      }
      const far = clamp(len(sub(f.to, f.from)) / (0.05 * this.size), 0.35, 1), e = mix(u, smooth(0, 1, u), 0.72), q = mix3(f.from, f.to, e);
      q[1] = mix(f.from[1], f.to[1], e) + LIFT * this.size * far * Math.pow(Math.sin(Math.PI * Math.pow(u, 0.85)), 0.9);
      f.at = q; f.toe = 0.42 * far * Math.sin(Math.PI * u);
    });
    if (!resting || this.still < 0.06 || F.some((f) => f.up)) return;
    // At rest a foot that stands askew is set right, three at a time and without haste.
    const off = F.map((f, i) => len(sub(f.at, this.stand(i, here))) / this.size), worst = (g: number) => Math.max(...off.filter((_, i) => GROUP[i] === g));
    const g = worst(0) >= worst(0.5) ? 0 : 0.5;
    if (worst(g) > 0.007) F.forEach((f, i) => { if (GROUP[i] === g && off[i] > 0.004) { f.up = true; f.clock = 0.17 + 0.05 * chance(this.seed, i); f.p0 = 1e-6; f.from = f.at; } });
    else if (this.still < 0.06 + dt * 2 || F.some((f, i) => f.k !== Math.floor(this.p + GROUP[i]) - 1)) { this.p = Math.ceil(this.p) + HOLD - 0.01 + (chance(this.seed, Math.round(this.p)) < 0.5 ? 0 : 0.5); F.forEach((f, i) => { f.k = Math.floor(this.p + GROUP[i]) - 1; }); }
  }

  private steep() { return smooth(SLOPE[0], SLOPE[1], Math.hypot(Math.tan(this.slope[0].x), Math.tan(this.slope[1].x))); }

  /** The feet as the body sees them, and how the ground lies under those that are down. */
  private lie() {
    const own = this.feet.map((f) => this.own(f.at)), mean = own.reduce((s, q) => s + q[1], 0) / 6;
    const side = (pick: (i: number) => boolean) => { let s = 0, n = 0; own.forEach((q, i) => { if (!this.feet[i].up && pick(i)) { s += q[1]; n++; } }); return n ? s / n : mean; };
    return { own, fall: Math.atan2(side((i) => i % 3 === 2) - side((i) => i % 3 === 0), 0.27), roll: Math.atan2(side((i) => i < 3) - side((i) => i >= 3), 0.27), high: side(() => true) };
  }

  /** The body on its feet, the head, the feelers: then every bone. */
  private carry(now: State, list: Glimpse[], push: number, spin: number, dt: number, at: Ahead) {
    const S = this.seed, t = now.t / 1000, g = this.place, k = this.size, doing = now.doing, moves = clamp(this.speed / (0.16 * k) + Math.abs(spin) * 0.35);
    const glance = (every: number, n: number) => chance(S, Math.floor(t / every + chance(S, 9)), n) * 2 - 1;
    const soon = (s: number) => angleTo(list[Math.min(list.length - 1, Math.round(s * 1000 / EVERY))].yaw, g.yaw);
    // Standing, it has a life of its own (alive.ts): that comes in when it has stopped and is gone again before it is in full walk.
    const share = this.speed === 0 ? CALM[doing] : undefined;
    this.calm.forEach((q, i) => { q.w = share === undefined ? 9 : 4; if (q.to(share === undefined ? 0 : i ? share : 1, dt) < 1e-3 && share === undefined) q.set(0); });
    const [all, inHead] = this.calm.map((q) => clamp(q.x)), life = all > 0 ? alive(S, t) : null;
    let [hy, hp, hr] = [0, 0, 0], low = 0, lean = 0, turnBody = 0;
    if (doing === 'looks' && now.sees === null) {
      const tilt = chance(S, Math.floor(t / 1.9 + chance(S, 9)), 7) < 0.6;
      hy = 0.60 * glance(0.95, 1); hp = 0.17 * glance(0.95, 2) - 0.03; hr = tilt ? 0.30 * glance(1.9, 3) : 0; turnBody = hy * 0.12; lean = hp * 0.35; low = -0.003 * glance(1.9, 4);
    } else if (doing === 'waits' || doing === 'looks') {
      hy = now.sees === null ? 0 : clamp(angleTo(now.sees / 1000 * deg, g.yaw), -0.72, 0.72); hp = -0.17; hr = 0.20 * glance(1.7, 3); low = -0.006; lean = -0.05; turnBody = hy * 0.16;
      if (now.high != null) { const up = clamp(now.high / 1000 * deg, -0.4, 1.1); hp = -0.62 * up; lean = -0.17 * up; low = 0.003; } // the head as far as the neck goes, the body the rest
    } else if (doing === 'turns') { hy = clamp(soon(0.30) * 1.1, -0.5, 0.5); hr = -hy * 0.15; }
    else if (doing === 'hurries') { hp = -0.05; hy = clamp(soon(0.45), -0.35, 0.35); lean = 0.035; }
    else if (doing === 'walks') { hy = clamp(clamp(soon(0.7) * 1.2, -0.4, 0.4) + 0.12 * glance(1.6, 1), -0.45, 0.45); hp = 0.05 + 0.04 * glance(1.3, 2); }
    else if (!all) { hy = 0.22 * glance(1.8, 1); hp = 0.05 * glance(1.8, 2); hr = 0.08 * glance(2.7, 3); }
    low -= 0.015 * smooth(0.28, 0.66, this.speed / k); // the faster, the closer to the ground
    low -= 0.022 * this.care; // and on a slope, so that the legs reach down it
    const c = 2 * Math.PI * this.p, slow = this.push.to(clamp(push / k, -3, 3), dt);
    hy = this.head[0].to(hy, dt); hp = this.head[1].to(hp + 0.018 * moves * Math.sin(2 * c + 0.8), dt); hr = this.head[2].to(hr, dt);

    // The lie of the ground under the feet, then the small life of the trunk: it dips at each change of legs, leans into speed.
    const { own, fall, roll, high } = this.lie();
    this.care = this.steep();
    const dy = this.slope[2].to(high, dt) + this.body[0].to(low, dt) + moves * (0.0048 * Math.cos(2 * c) + 0.0012 * Math.sin(c + 0.6)) + (1 - moves) * 0.0016 * Math.sin(t * 1.9 + S);
    const p = this.body[1].to(lean - 0.030 * slow, dt) + this.slope[0].to(fall, dt) + moves * 0.014 * Math.sin(2 * c + 0.9), r = this.body[2].to(-0.08 * clamp(spin, -3, 3) * this.speed, dt) + this.slope[1].to(roll, dt) + moves * 0.036 * Math.sin(c + 0.35), w = this.body[3].to(turnBody, dt) + moves * 0.022 * Math.cos(c);
    const M = this.pose, b = life ? life.body.map((v) => v * all) : null, E = b ? euler(w + b[3], p + b[4], r + b[5]) : euler(w, p, r);
    if (life) { hy += life.head[0] * inHead; hp += life.head[1] * inHead; hr += life.head[2] * inHead; }
    M[0] = this.list[0].bind; M[1] = [...E.slice(0, 12), BODY[0] + moves * 0.0055 * Math.sin(c), BODY[1] + dy, BODY[2], 1]; if (b) for (const i of [0, 1, 2]) M[1][12 + i] += b[i];
    const neck = this.rest[2]; M[2] = times(M[1], times([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, neck[12], neck[13], neck[14], 1], euler(hy - w * 0.6, hp - p * 0.7, hr - r * 0.7)));

    // What rises before it (or sinks) the feelers have noticed a moment before the head goes after it.
    const then = now.high == null ? null : at(now.t + 350)?.high, notice = then == null ? 0 : clamp((then - now.high!) / 1000 * deg * 1.6, -0.3, 0.3);
    // Feelers: each joint is a soft spring, the outer ones softer; they lag behind, swing past and come to rest.
    let bone = 3;
    for (const s of [0, 1]) {
      const sign = s ? -1 : 1, seek = doing === 'looks' ? 1 : doing === 'waits' ? 0.7 : doing === 'stands' ? 0.45 : 0.3, seeks = seek * (1 - all);
      const f1 = t * (1.25 + 0.3 * chance(S, 20 + s)) + 6 * chance(S, 22 + s), f2 = t * (0.83 + 0.25 * chance(S, 24 + s)) + 6 * chance(S, 26 + s);
      for (let n = 0; n < ANTENNA_BONES; n++, bone++) {
        const at = (s * ANTENNA_BONES + n) * 2, mine = life ? [life.feelers[at] * all, life.feelers[at + 1] * all] : [0, 0], late = 0.35 * n;
        const ahead = seeks * 0.075 * Math.sin(f1 - late) + moves * (0.035 + 0.05 * Math.sin(c + (s ? Math.PI : 0) - late)) - 0.050 * slow * (0.6 + 0.3 * n) + (doing === 'hurries' ? -0.10 : 0) - 0.020 * this.head[1].v - notice * (1 - 0.15 * n);
        const out = -sign * seeks * 0.055 * Math.sin(f2 - late) + 0.028 * (this.head[0].v + spin) * (0.6 + 0.25 * n) - 0.03 * this.head[2].v;
        const a = clamp(this.feeler[at].to(ahead, dt) + mine[0], -0.4, 0.4), b = clamp(this.feeler[at + 1].to(out, dt) + mine[1], -0.4, 0.4);
        M[bone] = times(M[this.list[bone].parent], times(this.rest[bone], euler(0, a, b)));
      }
    }
    // Legs last: from the hips the body carries to the feet the ground holds.
    let carried = times(M[1], undo(this.list[1].bind)); this.stretch = 0;
    // A leg is never pulled longer than it is: before that the body sinks, and rises again without haste.
    let need = 0, must = 0;
    const lack = (leg: (typeof LEGS)[number], foot: V, toe: number, most = FULL) => {
      const hip = put(carried, leg.hip), q = reach(leg, hip, foot, toe), full = most * (FEMUR + TIBIA) * leg.long, away = Math.hypot(q.ankle[0] - hip[0], q.ankle[2] - hip[2]);
      return hip[1] - q.ankle[1] - Math.sqrt(Math.max(0, full * full - away * away));
    };
    LEGS.forEach((leg, i) => {
      const f = this.feet[i]; need = Math.max(need, lack(leg, own[i], f.toe)); must = Math.max(must, lack(leg, own[i], f.toe, 0.995));
      // A foot on its way down from something: the body goes down with it, not once it is there.
      if (f.up && f.from[1] - f.to[1] > STEP) need = Math.max(need, lack(leg, [own[i][0], (f.to[1] - g.y) / k, own[i][2]], 0) * smooth(0, 0.75, f.u));
    });
    const deep = Math.max(Math.min(need, 0.06), this.sunk * Math.exp(-dt * 7));
    this.sunk = Math.max(Math.min(deep, this.sunk + dt * 0.30), Math.min(must, 0.06 + 0.02 * this.care));
    if (this.sunk > 1e-5) { M[1][13] -= this.sunk; for (let b = 2; b < bone; b++) M[b][13] -= this.sunk; carried = times(M[1], undo(this.list[1].bind)); }
    LEGS.forEach((leg, i) => {
      const q = reach(leg, put(carried, leg.hip), own[i], this.feet[i].toe);
      this.stretch = Math.max(this.stretch, q.stretch); M[bone++] = q.femur; M[bone++] = q.tibia; M[bone++] = q.tarsus;
    });
  }
  /** The feet as the body sees them, in its own metres, and which of them are lifted. */
  soles(): { at: V[]; up: boolean[]; ax: number; az: number } {
    const g = this.place, c = Math.cos(g.yaw), s = Math.sin(g.yaw), d = 0.15 * this.size, x = this.ground(g.x + c * d, g.z - s * d, g.y) - this.ground(g.x - c * d, g.z + s * d, g.y), z = this.ground(g.x + s * d, g.z + c * d, g.y) - this.ground(g.x - s * d, g.z - c * d, g.y);
    return { at: this.feet.map((f) => this.own(f.at)), up: this.feet.map((f) => f.up), ax: x / (2 * d), az: z / (2 * d) };
  }
  /** A world point in the body's own space at size 1. */
  private own(p: V): V { const g = this.place, c = Math.cos(g.yaw), s = Math.sin(g.yaw), x = p[0] - g.x, z = p[2] - g.z; return [(x * c - z * s) / this.size, (p[1] - g.y) / this.size, (x * s + z * c) / this.size]; }
}
