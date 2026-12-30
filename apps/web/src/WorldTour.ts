/** VF5 (Gene): "When absolutely nothing is happening, broadcast should just do beautiful epic and varied trajectories
 * of town, from far and from close, just showing everything off."
 *
 * Broadcast's idle tour: a never-repeating sequence of eased camera moves built from the authored Explore views
 * (town places and the Regions districts): high flyovers, crane rises and descents, dolly passes, orbits around
 * landmarks, low glides along a view's own sightline and close push-ins. Each move lasts 10–25 s. A move that starts
 * near where the camera is glides in from there; one far away (`NEAR`) is a deliberate cut. Time of day steers the choice:
 * night prefers lit town streets and close views, dawn/dusk the skylines and panoramas, day everything.
 * A move is checked once against the drawn scenery before it runs (its path stays clear of walls and the view keeps
 * its target in sight); otherwise a safer move on the same view is used. No per-frame cost beyond a pose. */
export type TourView = { id: string; label: string; p: readonly [number, number, number]; target: readonly [number, number, number]; /** #11980: next to the world's other views there is little in it. */ dull?: true; /** #12020: it is of all that stands there: no move ends close to its middle. */ whole?: true };
export type TourPose = { position: [number, number, number]; target: [number, number, number]; fov: number };
export type MoveType = 'flyover' | 'crane-up' | 'crane-down' | 'dolly' | 'orbit' | 'push' | 'glide' | 'detail';
export type TourMove = { view: TourView; type: MoveType; seconds: number; at: (k: number) => TourPose };
export type TourContext = {
  /** 0 = night … 1 = full day; null when unknown. */
  daylight: number | null;
  /** A view to favour now and then (e.g. where people are). */
  prefer?: TourView | null;
  /** Path safety: is the camera clear here, and does the view from here reach the target? */
  clear?: (p: readonly number[]) => boolean;
  sight?: (from: readonly number[], to: readonly number[]) => boolean;
  /** Open sky above (never inside a tent, a hall or under a roof). */
  open?: (p: readonly number[]) => boolean;
  /** #12239: whether a picture shows more than a wall beside the line to its target. */
  shows?: (pose: { position: readonly number[]; target: readonly number[]; fov: number }) => boolean;
  /** Lane W1: the page is still arriving: a new move is the authored view's gentle push (its sightline is clear by
   *  authoring), chosen without the ray checks (~0.25 s of a 2x-CPU Eden 2026 arrival); later moves are checked. */
  quick?: boolean;
};

const ease = (k: number) => .5 - .5 * Math.cos(Math.PI * Math.min(1, Math.max(0, k)));
const lerp3 = (a: readonly number[], b: readonly number[], k: number): [number, number, number] => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
const dist = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
/** Small deterministic PRNG (mulberry32), so a sequence is reproducible in tests and varied in use. */
export function rng(seed: number) { let a = seed >>> 0; return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }

/** #11457: every move has this lens (degrees tall), so that one goes over into the next with none to change. A flyover's picture was made
 *  for one of 50 and a detail's for one of 40: they stand so much farther from, and nearer to, what they look at. */
export const TOUR_FOV = 45;
const asBy = (fov: number) => Math.tan(fov * Math.PI / 360) / Math.tan(TOUR_FOV * Math.PI / 360);

/** One move of `type` on `view`, as a pose for k in 0..1 (eased inside). */
export function makeMove(view: TourView, type: MoveType, seconds: number, side: 1 | -1): TourMove {
  const t = view.target, p = view.p, d = [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
  const flat = Math.hypot(d[0], d[2]) || 1, r = Math.hypot(d[0], d[1], d[2]) || 1;
  const right = [d[2] / flat, 0, -d[0] / flat]; // horizontal, perpendicular to the sightline
  const fov = TOUR_FOV;
  const at = (k: number): TourPose => {
    const e = ease(k);
    switch (type) {
      case 'orbit': { // a slow arc around the target, keeping height and distance
        const a = side * (e - .5) * .8, c = Math.cos(a), s = Math.sin(a);
        return { position: [t[0] + d[0] * c - d[2] * s, p[1], t[2] + d[0] * s + d[2] * c], target: [...t], fov };
      }
      case 'crane-up': case 'crane-down': { // rise or descend on the view's own vertical, looking at the target
        const lo = Math.max(t[1] + 3, t[1] + d[1] * .45), hi = t[1] + Math.max(d[1] * 1.35, d[1] + 8);
        const y = type === 'crane-up' ? lo + (hi - lo) * e : hi + (lo - hi) * e;
        return { position: [p[0], y, p[2]], target: [t[0], t[1] + (y - p[1]) * .15, t[2]], fov };
      }
      case 'dolly': { // a lateral pass, the target sliding along a little behind
        const A = Math.min(16, r * .35) * side, o = (e - .5) * 2 * A;
        return { position: [p[0] + right[0] * o, p[1], p[2] + right[2] * o], target: [t[0] + right[0] * o * .6, t[1], t[2] + right[2] * o * .6], fov };
      }
      case 'flyover': { // high and wide: a long lateral sweep with a slight climb
        const A = r * .45 * side, o = (e - .5) * 2 * A;
        const target: [number, number, number] = [t[0] + right[0] * o * .5, t[1], t[2] + right[2] * o * .5];
        return { position: lerp3(target, [p[0] + right[0] * o, p[1] * (1 + .12 * e), p[2] + right[2] * o], asBy(50)), target, fov };
      }
      case 'push': case 'glide': { // along the authored sightline toward the target (clear by construction)
        const amount = type === 'glide' ? .45 : .3;
        return { position: lerp3(p, t, amount * e), target: [...t], fov };
      }
      case 'detail': { // close: start nearer than the authored view, push in gently
        const near = Math.min(16, r * .5) * asBy(40), k0 = 1 - near / r, k1 = 1 - near * .7 / r;
        return { position: lerp3(p, t, k0 + (k1 - k0) * e), target: [...t], fov };
      }
    }
  };
  return { view, type, seconds, at };
}

/** P7f: the broadcast's first move on a view while the page is arriving (and the phone's arrival poster, arrival-shot.ts):
 *  the authored view's gentle push (its sightline is clear by authoring). Its pose at k = 0 is the view itself. */
export const openingMove = (view: TourView): TourMove => makeMove(view, 'push', 14, 1);

const PANORAMA = /panorama|all of eden|overview/i, NIGHT = /night|town|street|plaza|canal|homes|courtyard|market|fountain|tea|tower|kiosk|bandstand/i;
const SKYLINE = /panorama|lookout|hillside|cliff|seaside|harbour|vineyard|observatory|castle|alpine|festival|lake|river/i;

/** #6939: a view shown again within this many seconds (the rundown's repeat window) is filmed from another side, its
 *  move beginning at least `AGAIN_APART` round from where it began before; the turns tried, in order (0: its own eye). LOOKS, WAITS: `looks`. */
const AGAIN_S = 180, AGAIN_APART = Math.PI / 3, LOOKS = 4, WAITS = 24, TURNS = [0, 1, -1, 2, .5, -.5, 1.5, -1.5].map((q) => q * Math.PI / 2);
/** A move glides in from where the camera is only if it begins within this many metres of it, and (#11193) within this share of
 *  the new move's own distance to what it looks at (#11457: its view's, where that is less): in a small world the other side of a view is a few metres away, and a glide
 *  there in 3 s swung past the middle at 10 to 20 m/s. */
const NEAR = 40, NEAR_SHARE = .65;
/** #11193: a tour that was not on screen for over a second and comes back with less than this left of its move begins the next
 *  one at once: its cut is then the one that brought the tour back, never a second one right after it (WorldDirector MIN_CUT). */
const COMES_BACK = 6;
/** #11980: a dull view is drawn this much less often than another, and stays this long (s), on one of the moves that go least far. */
const DULL_SHARE = .3, DULL_S = 8, DULL_TYPES: readonly MoveType[] = ['push', 'detail'];
const wrapAngle = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
/** The bearing from a move's target to its camera where it begins. */
const startBearing = (m: TourMove) => { const p = m.at(0); return Math.atan2(p.position[2] - p.target[2], p.position[0] - p.target[0]); };
/** `v` with its eye turned `a` round its target, its height and distance kept. */
function turned(v: TourView, a: number): TourView {
  const dx = v.p[0] - v.target[0], dz = v.p[2] - v.target[2], c = Math.cos(a), s = Math.sin(a);
  return { ...v, p: [v.target[0] + dx * c - dz * s, v.p[1], v.target[2] + dx * s + dz * c] };
}

export class WorldTour {
  private next = rng(Date.now());
  private move: TourMove | null = null;
  private start = 0;
  /** When a pose was last asked for. */
  private posed = -Infinity;
  private recentViews: string[] = [];
  /** #6939: where each view's moves began (the bearing from its target to the camera) and when, for `AGAIN_S`. */
  private stood: { id: string; bearing: number; t: number }[] = [];
  private recentTypes: MoveType[] = [];
  private from: TourPose | null = null;
  private last: TourPose | null = null;
  private count = 0;
  private run = 0;
  private views: readonly TourView[];
  constructor(views: readonly TourView[], seed?: number) { this.views = views; if (seed !== undefined) this.next = rng(seed); }
  reset() { this.move = null; this.from = null; this.last = null; this.recentViews = []; this.recentTypes = []; this.stood = []; this.seen.clear(); this.verdicts.clear(); this.draws = []; this.waits = 0; this.count = 0; this.run = 0; }
  get current() { return this.move; }
  /** #6511: a new list of views (the found views are remade as Souls move); the move running keeps its own view. */
  setViews(views: readonly TourView[]) { if (views.length) this.views = views; }

  private weight(v: TourView, daylight: number | null) {
    const night = daylight !== null && daylight < .3, golden = daylight !== null && daylight >= .3 && daylight < .65;
    let w = v.dull ? DULL_SHARE : 1;
    if (night) w *= NIGHT.test(v.label + v.id) ? 3 : PANORAMA.test(v.label) ? .5 : .08; // dark hills and woods read as black at night
    else if (golden) w *= SKYLINE.test(v.label) || PANORAMA.test(v.label) ? 2.5 : 1;
    if (/night/i.test(v.label) && !night) w *= .2;
    // A few moves in one district, then a cut elsewhere: neighbours of the last pose (a continuous glide away) are
    // favoured until three moves have run on without a cut.
    if (this.last && this.run < 3 && dist(v.p, this.last.position) < 40) w *= 4;
    const i = this.recentViews.lastIndexOf(v.id);
    if (i >= 0) w *= .02 + .12 * (this.recentViews.length - 1 - i);
    return w;
  }
  private types(v: TourView, daylight: number | null): MoveType[] {
    if (v.dull) return [...DULL_TYPES];
    const h = v.p[1] - v.target[1], r = dist(v.p, v.target), night = daylight !== null && daylight < .3;
    const out: MoveType[] = [];
    if (PANORAMA.test(v.label) || h > 30) out.push('flyover', 'flyover', 'crane-down', 'orbit');
    else if (h < 8) out.push(...(v.whole ? [] : ['glide', 'glide'] as MoveType[]), 'dolly', 'orbit', 'push'); // (#12060: a glide ends so near that not all are in the picture)
    else out.push('orbit', 'orbit', 'crane-up', 'crane-down', 'dolly', 'push');
    if (r > 14 && h < 30 && !v.whole) out.push('detail', ...(night ? ['detail', 'detail'] as MoveType[] : []));
    return out.filter(t => t !== this.recentTypes.at(-1));
  }
  private pick<T>(items: readonly T[], weight: (x: T) => number) {
    const ws = items.map(weight), total = ws.reduce((a, b) => a + b, 0);
    let x = this.draw() * total;
    for (let i = 0; i < items.length; i++) { x -= ws[i]; if (x <= 0) return items[i]; }
    return items[items.length - 1];
  }
  /** #12239: a look (`shows`) costs some sixty rays, 4 to 5 ms. So one a frame while a move is on: where the next would be due the choice stops
   *  (`short`), that move's end stands still, and the next frame goes the same way again (`draws`) with what is known by then (`seen`,
   *  `verdicts`), for WAITS frames at most. With none on screen (the first; back from a Soul) nothing can stand: LOOKS at once, and as many for the last tries. What was not looked at then counts as a wall. */
  private looks = 0; private left = 0; private short = false; private waits = 0; private stands = false;
  private draws: number[] = []; private drawn = 0;
  private draw() { return this.draws[this.drawn++] ??= this.next(); }
  /** What a look said of a picture, for AGAIN_S; whether each move of this choice can be filmed. */
  private seen = new Map<string, { ok: boolean; t: number }>(); private verdicts = new Map<string, boolean>();
  private known(key: string, now: number) { const had = this.seen.get(key); return had && now - had.t <= AGAIN_S && now >= had.t ? had.ok : null; }
  private get undecided() { return this.short && this.waits < WAITS && this.stands; }
  /** Check a move once: its path stays clear and keeps the target in sight. */
  private safe(m: TourMove, ctx: TourContext, now: number): boolean {
    if (!ctx.clear && !ctx.sight && !ctx.open && !ctx.shows) return true;
    const ends = ctx.shows ? [m.at(0), m.at(1)] : [], keys = ends.map(p => [...p.position, ...p.target].map(Math.round).join()), key = keys.join(';'), had = ctx.shows && this.verdicts.get(m.type + key);
    if (typeof had === 'boolean') return had;
    const is = keys.map(k => this.known(k, now)); if (is.includes(false)) return false;
    if (is.includes(null) && this.looks >= this.left) { this.short = true; return false; }
    const ok = this.free(m, ctx) && ends.every((p, i) => {
      if (is[i]) return true;
      if (this.looks >= this.left) { this.short = true; return false; }
      this.looks++; if (this.seen.size > 200) this.seen.clear();
      const ok = ctx.shows!(p); this.seen.set(keys[i], { ok, t: now }); return ok;
    });
    if (ctx.shows && !this.short) this.verdicts.set(m.type + key, ok);
    return ok;
  }
  private free(m: TourMove, ctx: TourContext) {
    for (const k of [0, .2, .4, .6, .8, 1]) {
      const pose = m.at(k);
      if (ctx.clear && !ctx.clear(pose.position)) return false;
      if (ctx.open && (k === 0 || k === .4 || k === 1) && !ctx.open(pose.position)) return false;
      if (ctx.sight && k !== .2 && k !== .6 && !ctx.sight(pose.position, pose.target)) return false;
    }
    return true;
  }
  /** #6939: a view shown again within `AGAIN_S` is filmed from another side: its eye turned round its target (height and
   *  distance kept) until the move begins `AGAIN_APART` or more from every side it began on then, and is safe. A view
   *  with no such side keeps its own. */
  private aside(view: TourView, now: number, make: (v: TourView) => TourMove, ok: (m: TourMove) => boolean): TourMove | null {
    const before = this.stood.filter((x) => x.id === view.id && now - x.t <= AGAIN_S).map((x) => x.bearing);
    for (const turn of TURNS) {
      const m = make(turn ? turned(view, turn) : view);
      if (before.every((b) => Math.abs(wrapAngle(startBearing(m) - b)) >= AGAIN_APART) && ok(m)) return m;
      if (this.undecided) return null;
    }
    return null;
  }
  /** The next move; null: not decided before the next frame. */
  private choose(ctx: TourContext, now: number): TourMove | null {
    this.looks = this.drawn = 0; this.short = false; this.left = this.stands ? 1 : LOOKS;
    const prefer = ctx.prefer && !ctx.prefer.dull && (this.count === 0 || this.count % 3 === 2) && this.recentViews.at(-1) !== ctx.prefer.id ? ctx.prefer : null;
    if (ctx.quick) return openingMove(prefer ?? this.pick(this.views, v => this.weight(v, ctx.daylight)));
    for (let attempt = 0; attempt < 6; attempt++) {
      const view = prefer && attempt === 0 ? prefer : this.pick(this.views, v => this.weight(v, ctx.daylight));
      const options = this.types(view, ctx.daylight);
      for (let tries = 0; tries < 3 && options.length; tries++) {
        const type = this.pick(options, () => 1), seconds = view.dull ? DULL_S : type === 'detail' ? 11 + this.draw() * 4 : type === 'flyover' ? 20 + this.draw() * 5 : 14 + this.draw() * 8;
        const side = this.draw() < .5 ? 1 : -1;
        const m = this.aside(view, now, v => makeMove(v, type, seconds, side), m => this.safe(m, ctx, now));
        if (m || this.undecided) return m;
        options.splice(options.indexOf(type), 1);
      }
      // The authored view itself is clear: a gentle push along its sightline is always safe.
      const fallback = makeMove(view, 'push', view.dull ? DULL_S : 14, 1);
      if (this.safe(fallback, ctx, now)) return fallback;
      if (this.undecided) return null;
    }
    // (#12239: none of those tried: the view seen longest ago that has a safe push, from a side it began on lately too, before one that isn't safe)
    if (!this.stands) { this.left += LOOKS; this.short = false; }
    const views = [...this.views].sort((a, b) => this.recentViews.lastIndexOf(a.id) - this.recentViews.lastIndexOf(b.id)), push = (v: TourView) => makeMove(v, 'push', v.dull ? DULL_S : 14, 1);
    for (const v of views) for (const turn of TURNS) { const m = push(turn ? turned(v, turn) : v); if (this.safe(m, ctx, now)) return m; if (this.undecided) return null; }
    return push(views[0]);
  }
  /** The tour's pose at `now` (seconds). Starts a new move when the last one has run its course. */
  pose(now: number, ctx: TourContext): TourPose & { id: string; cut: boolean } {
    let cut = false;
    const away = now - this.posed > 1; this.posed = now;
    this.stands = !!this.move && !away;
    const over = !this.move || this.waits > 0 || now - this.start >= this.move.seconds - (away ? COMES_BACK : 0), chosen = over ? this.choose(ctx, now) : null;
    if (over && !chosen) this.waits++;
    if (chosen || !this.move) {
      const previous = this.last; this.waits = 0; this.draws.splice(0, this.drawn); this.verdicts.clear();
      this.move = chosen!; this.start = now; this.count++;
      this.stood = [...this.stood.filter((x) => now - x.t <= AGAIN_S), { id: this.move.view.id, bearing: startBearing(this.move), t: now }];
      this.recentViews = [...this.recentViews, this.move.view.id].slice(-10);
      this.recentTypes = [...this.recentTypes, this.move.type].slice(-4);
      // Continuous when the next move begins near the camera; a deliberate cut otherwise.
      const begin = this.move.at(0);
      this.from = previous && dist(previous.position, begin.position) < Math.min(NEAR, Math.min(dist(begin.position, begin.target), dist(this.move.view.p, this.move.view.target)) * NEAR_SHARE) && dist(previous.target, begin.target) < 60 ? previous : null;
      cut = !this.from; this.run = cut ? 0 : this.run + 1;
    }
    const k = (now - this.start) / this.move.seconds;
    let pose = this.move.at(k);
    if (this.from) { // glide in from where the previous move ended over the first 3 s
      const b = ease((now - this.start) / 3);
      if (b < 1) pose = { position: lerp3(this.from.position, pose.position, b), target: lerp3(this.from.target, pose.target, b), fov: pose.fov };
      else this.from = null;
    }
    this.last = pose;
    return { ...pose, id: `${this.move.type}:${this.move.view.id}`, cut };
  }
}
