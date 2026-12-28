/**
 * #10946: the picture while the viewer stays on one scene. Broadcast's own shots change every 5 to 12 s, the camera goes round its
 * Soul in between, and indoors each change is a cut: right for a programme that goes about, restless for somebody who chose to stay. This holds the shot on screen until
 * it has had its time, then goes to what the planner shows by then: by a slow move round the people where the way is clear, by a
 * cut only to a clearly other side or size. The planner knows nothing of it and runs on underneath; automatic never comes here.
 */
export type HeldView = { position: readonly [number, number, number]; target: readonly [number, number, number]; fov: number };
export const HOLD = {
  /** #11512, the pace while staying: a picture has this long while somebody of it speaks or does something, and `quiet` where
   *  little happens, for there only another side is new; and up to `pause` more till a line or a throw is over (s). */
  least: 30, quiet: 12, pause: 4,
  /** A change that would only jump a little waits until then (s). */
  long: 60,
  /** Within a shot Broadcast's camera may move by itself so far round them (radians); more is another angle, and waits for its time. */
  drift: .3,
  /** The people hidden or out of the picture for this long are a view lost: left at once (s). */
  lost: 1,
  /** No shot is shorter than this (s) while its people are still seen in it, whatever the planner gave up: a second's shot reads as a stumble. */
  shot: 2.5,
  /** Nobody in it turns so much as a cheek to it for this long, while Broadcast's own view shows a face: its time is up; but
   *  never twice within `turns` (s), or one who dances would keep the camera going. */
  away: 3, turns: 10,
  /** A move round them: up to this far round (radians), this far (m), at this pace (m/s), within these seconds. */
  round: 1.9, far: 12, pace: 1.2, over: [2.5, 7] as const,
  /** A cut one understands: this much round them (radians). They are out of the shot once they are so much nearer or farther. */
  side: 1, size: 1.8,
  /** The lens belongs to the shot: a slow move keeps it. It goes only where the lens it keeps is so much of that place's own: with a
   *  narrower one somebody would be cropped there, with a wider one they are small. */
  lens: [.9, 1.5] as const,
};
type V3 = [number, number, number];
export type HoldFrame = {
  now: number; dt: number;
  /** What Broadcast shows now; `change`: it cut, or began another framing without a cut. */
  view: HeldView; change: 'cut' | 'framing' | null;
  /** Where the first of the shot's people is (chest height), whether they walk, and whether little happens. */
  at: readonly [number, number, number]; walks: boolean; quiet: boolean; /** Somebody of it is in the middle of a line, or of something short. */ says?: boolean;
  /** They go faster than anybody walks (in a car): no camera that stands keeps them, so Broadcast's own shot goes on. */
  fast?: boolean;
  /** Whether they are seen from a view; whether the camera can go through these places with them in sight. */
  sees(v: HeldView): boolean; /** Whether another Soul stands before them. */ covered?(v: HeldView): boolean;
  /** Broadcast's own view does not show them either: the camera does not go there, whatever its reason; null: not known yet. */
  blind?: boolean | null;
  /** How far they turn to a view: 1 into it, 0 side on, -1 their back (whoever does most). */
  faces?(v: HeldView): number;
  /** null: not known yet (it is looked at in pieces); asked again on the next picture. */
  way(path: readonly V3[]): boolean | null;
};
const ease = (k: number) => k * k * (3 - 2 * k), turn = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const polar = (p: readonly number[], c: readonly number[]) => ({ a: Math.atan2(p[2]! - c[2]!, p[0]! - c[0]!), r: Math.hypot(p[0]! - c[0]!, p[2]! - c[2]!), y: p[1]! - c[1]! });
/** How far round `c` it is from `a` to `b` (radians): the shorter way; `was`: on from there, also past half a turn. */
const roundOf = (a: readonly number[], b: readonly number[], c: readonly number[], was = 0) => was + turn(polar(b, c).a - polar(a, c).a - was);
/** The place a share `k` of the way round `c` from `a` to `b`. */
const between = (a: readonly number[], b: readonly number[], c: readonly number[], k: number, by = roundOf(a, b, c)): V3 => {
  const p = polar(a, c), q = polar(b, c), w = p.a + by * k, r = p.r + (q.r - p.r) * k;
  return [c[0]! + Math.cos(w) * r, c[1]! + p.y + (q.y - p.y) * k, c[2]! + Math.sin(w) * r];
};
const mix = (a: readonly number[], b: readonly number[], k: number) => [0, 1, 2].map((i) => a[i]! + (b[i]! - a[i]!) * k) as V3;
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!);

export class SceneHold {
  private mode: 'with' | 'hold' | 'move' = 'with'; private since: number | null = null; private view: HeldView | null = null;
  private at: V3 = [0, 0, 0]; private far = 1; private asked = -Infinity; private lostAt: number | null = null; private awayAt: number | null = null; private turnedAt = -Infinity; private gone = false; private stands = false;
  private from: HeldView | null = null; private began = 0; private lasts = 0;
  /** How far round them the move goes: who walks through between its two ends does not turn it about. */
  private round = 0;
  /** The lens a slow move kept: it stands until the next cut, whatever Broadcast's own is there. */
  private lens: number | null = null;
  /** The view this shot began with; how fast the camera goes, m/s (it is slowed, never stopped dead). */
  private first: HeldView | null = null; private speed: { eye: V3; look: V3 } = { eye: [0, 0, 0], look: [0, 0, 0] };
  /** The camera stands (it is not moving over to Broadcast's view). */
  get still(): boolean { return this.mode === 'hold'; }
  /** How long the shot on screen has run (s). */
  age(now: number): number { return this.since === null ? 0 : now - this.since; }
  reset(): void { this.turnedAt = -Infinity; this.anew(); }
  private anew(): void { this.mode = 'with'; this.since = this.view = this.lostAt = this.awayAt = null; this.gone = this.stands = false; this.first = this.lens = null; this.speed = { eye: [0, 0, 0], look: [0, 0, 0] }; }
  /** The shot on screen shows nothing (Broadcast measured it): it is left at once. `stands`: it is only given up by the planner, and
   *  has its `HOLD.shot` first while its people are seen. */
  lose(stands = false): void { this.stands = stands && (this.stands || !this.gone); this.gone = true; }
  /** The view for the screen. `own`: not Broadcast's (it stands, or moves over to it); `cut`: the picture jumps on this frame. */
  step(f: HoldFrame): { view: HeldView; own: boolean; cut: boolean } {
    if (this.since === null || !this.view) return this.take(f, f.change === 'cut');
    const least = (f.quiet ? HOLD.quiet : HOLD.least) + (f.says ? HOLD.pause : 0), dark = f.blind !== undefined && f.blind !== false;
    const gone = this.gone && !(this.stands && f.now - this.since < HOLD.shot && f.sees(this.view) && !f.covered?.(this.view));
    if (this.mode === 'with') {
      const a = polar(this.first!.position, f.at), b = polar(f.view.position, f.at), goes = Math.abs(turn(b.a - a.a)) > HOLD.drift;
      const passes = f.fast || f.change !== 'cut' && (f.walks || !goes && f.change === null);
      if (passes && !gone) { if (f.change) this.since = f.now; if (f.change || f.walks || f.fast) this.first = f.view; if (f.change === 'cut') this.lens = null; const v = this.lens === null ? f.view : { ...f.view, fov: this.lens }; this.went(v, f.dt); this.view = v; return { view: v, own: v.fov !== f.view.fov, cut: f.change === 'cut' }; }
      this.stand(f);
    } else if (this.mode === 'move') {
      // (they walk through a place at either end: there is no way round them from there)
      const near = Math.min(polar(this.from!.position, f.at).r, polar(f.view.position, f.at).r) < 1;
      if (near || f.change === 'cut' || dark && !gone && this.lostAt !== null && f.now - this.lostAt >= HOLD.lost) this.stand(f);
      else {
        // (what the way was clear of may have come since: a door, somebody)
        if (f.sees(this.view)) this.lostAt = null; else this.lostAt ??= f.now;
        if (gone || this.lostAt !== null && f.now - this.lostAt >= HOLD.lost) return this.take(f, true);
        const k = (f.now - this.began) / this.lasts, e = ease(Math.min(1, k)), a = this.from = this.slow(this.from!, f.dt);
        // (there: the shot goes on, with the lens it had)
        if (k >= 1) { this.anew(); this.since = f.now; this.first = f.view; this.lens = a.fov === f.view.fov ? null : a.fov; this.view = { ...f.view, fov: a.fov }; return { view: this.view, own: this.lens !== null, cut: false }; }
        this.round = roundOf(a.position, f.view.position, f.at, this.round);
        this.view = { position: between(a.position, f.view.position, f.at, e, this.round), target: mix(a.target, f.view.target, e), fov: a.fov };
        return { view: this.view, own: true, cut: false };
      }
    }
    // the camera stands, and turns after its people
    const held = this.slow(this.view, f.dt), by = mix([0, 0, 0], f.at.map((x, i) => x - this.at[i]!), Math.min(1, f.dt / .4));
    this.at = mix(this.at, f.at, Math.min(1, f.dt / .4));
    const v: HeldView = this.view = { ...held, target: mix(held.target, held.target.map((x, i) => x + by[i]!), 1) }, far = apart(f.at, v.position) / this.far;
    if (far > HOLD.size || far < 1 / HOLD.size || !f.sees(v)) this.lostAt ??= f.now; else this.lostAt = null;
    if (f.fast) return this.take(f, true);
    if (f.faces && f.faces(v) < -.35 && f.faces(f.view) > 0) this.awayAt ??= f.now; else this.awayAt = null;
    const back = f.now - this.turnedAt >= HOLD.turns && this.awayAt !== null && f.now - this.awayAt >= HOLD.away;
    const age = f.now - this.since, worse = dark || !!f.covered?.(f.view) && !f.covered(v);
    // (hidden or gone: no looking for a way first)
    // (who only walked farther off or nearer is still seen: the shot has its `HOLD.shot`)
    const kept = f.now - this.since < HOLD.shot && f.sees(v) && !f.covered?.(v);
    if (gone || this.lostAt !== null && f.now - this.lostAt >= HOLD.lost && !dark && !kept) return this.take(f, true);
    if (!worse && (back || age >= least) && f.now - this.asked >= .5) {
      const p = polar(v.position, f.at), q = polar(f.view.position, f.at), round = Math.abs(turn(q.a - p.a)), way = apart(f.view.position, v.position), lens = Math.tan(v.fov * Math.PI / 360) / Math.tan(f.view.fov * Math.PI / 360);
      const free = round <= HOLD.round && way <= HOLD.far && lens >= HOLD.lens[0] && lens <= HOLD.lens[1] && f.way(Array.from({ length: 9 }, (_, i) => between(v.position, f.view.position, f.at, i / 8)));
      if (free === null) return { view: v, own: true, cut: false };
      this.asked = f.now;
      if (free) {
        this.mode = 'move'; this.from = v; this.round = turn(q.a - p.a); this.began = f.now; this.lasts = Math.max(HOLD.over[0], Math.min(HOLD.over[1], Math.max(way, round * p.r) / HOLD.pace)); this.lostAt = null; if (back) this.turnedAt = f.now;
      } else if (round >= HOLD.side || age >= HOLD.long) { if (back) this.turnedAt = f.now; return this.take(f, true); }
    }
    return { view: v, own: true, cut: false };
  }
  private take(f: HoldFrame, cut: boolean) { this.anew(); this.since = f.now; this.view = this.first = f.view; return { view: f.view, own: false, cut }; }
  private went(v: HeldView, dt: number) { const by = (a: readonly number[], b: readonly number[]) => { const s = a.map((x, i) => (x - b[i]!) / Math.max(.001, dt)) as V3; return Math.hypot(...s) < 6 ? s : [0, 0, 0] as V3; }; this.speed = { eye: by(v.position, this.view!.position), look: by(v.target, this.view!.target) }; }
  /** What is left of the speed it had, for a moment. */
  private slow(v: HeldView, dt: number): HeldView {
    const { eye, look } = this.speed, k = Math.exp(-dt / .4), on = (p: readonly number[], s: V3) => p.map((x, i) => x + s[i]! * dt) as V3; this.speed = { eye: eye.map((x) => x * k) as V3, look: look.map((x) => x * k) as V3 };
    return { position: on(v.position, eye), target: on(v.target, look), fov: v.fov };
  }
  private stand(f: HoldFrame) { this.mode = 'hold'; this.at = [...f.at]; this.far = Math.max(.5, apart(f.at, this.view!.position)); this.lostAt = this.awayAt = null; this.asked = -Infinity; }
}

/** A ride has one shot, from the side it travels past. While the viewer stays on it, this often (s) it goes to another. */
export const RIDE_ANEW = 48;
export type RideSide = { azimuth: number; /** Its distance, of the usual one. */ near: number };
/** Another side of the ride, and nearer or farther by turns: the first with a clear way round (`lasts`, s: a slow move), else the
 *  first that is clear (`lasts` 0: a cut); null: none is. `way`: nothing stands between two places near one another. */
export function otherSide(at: RideSide, clear: (s: RideSide) => boolean, way: (a: RideSide, b: RideSide) => boolean): (RideSide & { lasts: number }) | null {
  const near = at.near < 1 ? 1 : .65, sides = [1.3, -1.3, 1.9, -1.9, Math.PI].map((by) => ({ azimuth: at.azimuth + by, near })).filter(clear);
  const free = sides.find((s) => { let last = at; for (let i = 1; i <= 12; i++) { const next = goingRound(at, s, i / 12); if (!clear(next) || !way(last, next)) return false; last = next; } return true; });
  const to = free ?? sides[0]; return to ? { ...to, lasts: free ? 6 * Math.abs(to.azimuth - at.azimuth) : 0 } : null;
}
/** Where it is a share `k` of the way. */
export const goingRound = (a: RideSide, b: RideSide, k: number): RideSide => { const e = ease(Math.max(0, Math.min(1, k))); return { azimuth: a.azimuth + (b.azimuth - a.azimuth) * e, near: a.near + (b.near - a.near) * e }; };
/** How far `p` is from the way between `a` and `b`, m. */
export function besides(p: readonly number[], a: readonly number[], b: readonly number[]): number {
  const d = [0, 1, 2].map((i) => b[i]! - a[i]!), n = d[0]! ** 2 + d[1]! ** 2 + d[2]! ** 2, k = n ? Math.max(0, Math.min(1, [0, 1, 2].reduce((s, i) => s + (p[i]! - a[i]!) * d[i]!, 0) / n)) : 0;
  return apart(p, mix(a, b, k));
}
