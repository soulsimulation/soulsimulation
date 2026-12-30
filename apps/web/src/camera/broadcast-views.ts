// #6511 (live director 6): the views Broadcast draws from, in every world. Three sources make one list of TourViews:
//   1. the world's named places and landmarks, as before (Eden's town views, a god world's own, `hints.views`);
//   2. areas where Souls are: each cluster of AREA_MIN or more Souls (a 30 m grid, neighbours merged) gives an aerial,
//      AERIAL_LOW to AERIAL_HIGH metres up (as far as most of them stand apart, #12020) and looking down about AERIAL_DOWN, from the side the view rose says has the
//      lowest skyline and the deepest background, never with the sun within SUN_CLEAR of the lens on any of the moves
//      the tour can make of it;
//   3. the world itself: where a world has no named place, an orbit over what is built (the arrival picture's framing,
//      entity-arrival.ts), so every world has at least one view; and a view of each of its largest built places (up to
//      BUILT_MOST groups of BUILT_MIN or more things, 8 m blocks of the space map, on a BUILT_CELL grid, so each house is its own place), framed as a named landmark is.
// Each view carries its night rank (`rank`): lit things first, then the rest, water and open ground last (#5182's
// narrowing to views with a Soul near stays the director's, WorldDirector.drawLandmark). An aerial's id is
// `area:<cell>` (the 30 m cell holding the cluster's middle), so the memory of #6507 tells areas apart and an area's
// view keeps its id while its Souls mill about. Pure logic over plain data; its own lazy chunk (WorldBroadcast loads it).
import { makeMove, type MoveType, type TourView } from '../WorldTour.ts';
import { entityArrivalPose } from '../entity-arrival.ts';
import { cellOf, peopled, placeBox, settle, type Box, type Settlement } from './places.ts';

export type ViewKind = 'named' | 'area' | 'world';
/** `rank`: the night order, 0 lit, 1 the rest, 2 water and open ground. */
export type FoundView = TourView & { kind: ViewKind; rank: number };
/** The view rose's answer for a spot (space-map/rose.ts, as the planner's Space.backdrop gives it): for a subject at
 *  (x, z) seen from `bearing` (atan2(z, x) from it to the camera), into `out`: metres a camera can sit back, metres of
 *  background behind the subject, the skyline behind it in degrees above level. False when it cannot say. */
export type Backdrop = (x: number, z: number, bearing: number, out: number[]) => boolean;
export type ViewsIn = {
  named: readonly TourView[];
  /** `tall`: how high the body itself is, m, where it is no person's height. */
  bodies: readonly { p: readonly number[]; tall?: number }[];
  /** [x0, z0, x1, z1] of what is built, and how many things; null: nothing known. */
  bounds: readonly [number, number, number, number] | null;
  built: number;
  /** Where things are built (each one's middle, on the ground, and its top): the built places' views. */
  things?: readonly { p: readonly number[]; top: number }[];
  /** Where lamps, fires and the like stand (lightsOf). */
  lights?: readonly (readonly number[])[];
  ground?: (x: number, z: number) => number | null;
  /** 0 night … 1 noon; null unknown. */
  daylight: number | null;
  /** Toward the sun, a unit vector; null when there is none (night, or not known). */
  sun: readonly number[] | null;
  backdrop?: Backdrop | null;
};

export const BUILT_MIN = 2, BUILT_MOST = 3, BUILT_CELL = 12;
export const AREA_CELL = 30, AREA_MIN = 3, AERIAL_LOW = 20, AERIAL_HIGH = 60, AERIAL_DOWN = 40, SUN_CLEAR = 25, PERSON = 1.75;
/** #12060: small bodies (up to SMALL m, floating heads) are looked at from SMALL_UP of the height, 25 degrees down and not 40, or only their crowns show. */
const SMALL = 1, SMALL_UP = .56;
/** Between these daylights the light is low: a view with the sun to its side is chosen (golden skylines). */
export const LOW_LIGHT: readonly [number, number] = [.2, .5];
const DEG = Math.PI / 180, DIRS = 16;

/** The night order of a named view: 0 where a light that is on (a lamp, a fire, a room with one) is within SHINES m of what it looks at, else 1. */
export const nightRank = (v: { target: readonly number[] }, lights: ViewsIn['lights'] = []): number =>
  lights!.some(l => (l as readonly unknown[])[3] !== 'portable' && Math.hypot(l[0] - v.target[0], l[2] - v.target[2]) <= SHINES) ? 0 : 1;
const SHINES = 14;

/** Whether the sun is within `deg` of the line from `eye` to `target`. */
export function sunInLens(eye: readonly number[], target: readonly number[], sun: readonly number[] | null, deg = SUN_CLEAR): boolean {
  if (!sun) return false;
  const vx = target[0] - eye[0], vy = target[1] - eye[1], vz = target[2] - eye[2], l = Math.hypot(vx, vy, vz) || 1, s = Math.hypot(sun[0], sun[1], sun[2]) || 1;
  return Math.acos(Math.max(-1, Math.min(1, (vx * sun[0] + vy * sun[1] + vz * sun[2]) / (l * s)))) < deg * DEG;
}

/** The moves WorldTour can make of a view (its `types`, both sides), sampled: is the sun clear of the lens on all? */
export function sunClear(view: TourView, sun: readonly number[] | null): boolean {
  if (!sun) return true;
  const h = view.p[1] - view.target[1], r = Math.hypot(view.p[0] - view.target[0], view.p[1] - view.target[1], view.p[2] - view.target[2]);
  const types: MoveType[] = h > 30 || /panorama|overview/i.test(view.label) ? ['flyover', 'crane-down', 'orbit'] : h < 8 ? ['glide', 'dolly', 'orbit', 'push'] : ['orbit', 'crane-up', 'crane-down', 'dolly', 'push'];
  if (r > 14 && h < 30) types.push('detail');
  for (const t of types) for (const side of [1, -1] as const) { const m = makeMove(view, t, 15, side);
    for (const k of [0, .25, .5, .75, 1]) { const q = m.at(k); if (sunInLens(q.position, q.target, sun)) return false; } }
  return true;
}

export type Cluster = { cell: string; c: [number, number, number]; n: number; r: number };
const off = (p: readonly number[], q: readonly number[]) => Math.hypot(p[0] - q[0], p[2] - q[2]);
/** These together: their middle, its cell, how many, how far out the furthest. */
function round(of: readonly (readonly number[])[], size = AREA_CELL): Cluster {
  const c = [0, 1, 2].map(k => of.reduce((a, p) => a + p[k], 0) / of.length) as [number, number, number];
  return { cell: `${Math.floor(c[0] / size)},${Math.floor(c[2] / size)}`, c, n: of.length, r: Math.max(...of.map(p => off(p, c))) };
}
/** Souls together: AREA_CELL cells holding anyone, neighbouring cells merged; a cluster of AREA_MIN or more. The cell
 *  named is the one holding the cluster's middle. */
export function clusters(bodies: readonly { p: readonly number[] }[], min = AREA_MIN, size = AREA_CELL): Cluster[] {
  const cells = new Map<string, number[]>();
  bodies.forEach((b, i) => { if (!b.p.every(Number.isFinite)) return; const k = `${Math.floor(b.p[0] / size)},${Math.floor(b.p[2] / size)}`; (cells.get(k) ?? cells.set(k, []).get(k)!).push(i); });
  const seen = new Set<string>(), out: Cluster[] = [];
  for (const k of [...cells.keys()].sort()) {
    if (seen.has(k)) continue;
    const group: number[] = [], todo = [k]; seen.add(k);
    while (todo.length) { const at = todo.pop()!, [cx, cz] = at.split(',').map(Number); group.push(...cells.get(at)!);
      for (let dx = -1; dx <= 1; dx++) for (let dz = -1; dz <= 1; dz++) { const n = `${cx + dx},${cz + dz}`; if (cells.has(n) && !seen.has(n)) { seen.add(n); todo.push(n); } } }
    if (group.length < min) continue;
    out.push(round(group.map(i => bodies[i].p), size));
  }
  return out;
}

/** How square to the side the sun stands, seen along a horizontal bearing from the camera (1 at 90°, 0 ahead or behind). */
const sideLight = (vx: number, vz: number, sun: readonly number[] | null) => { if (!sun) return 0; const l = Math.hypot(vx, vz) || 1, s = Math.hypot(sun[0], sun[2]); return s < 1e-6 ? 0 : 1 - Math.abs((vx * sun[0] + vz * sun[2]) / (l * s)); };

/** #12020: where most of a cluster stand: the tightest two thirds of its Souls, AREA_MIN at least. One who is off on their own does not
 *  send the camera up and away from the others. Its cell stays the cluster's: the view keeps its id. `few`: AREA_MIN of them, the closest together. */
export function most(cl: Cluster, bodies: readonly { p: readonly number[] }[], few = false): Cluster {
  const of = bodies.map(b => b.p).filter(p => off(p, cl.c) <= cl.r + 1e-6), k = few ? AREA_MIN : Math.max(AREA_MIN, Math.ceil(of.length * 2 / 3)); if (of.length <= k) return cl;
  // (looked for from two dozen of them at most: the views are remade once a second)
  const step = Math.ceil(of.length / 24), at = of.filter((_, i) => i % step === 0).map(p => ({ p, d: of.map(q => off(q, p)).sort((x, y) => x - y)[k - 1] })).reduce((a, x) => x.d < a.d ? x : a).p;
  return { ...round([...of].sort((x, y) => off(x, at) - off(y, at)).slice(0, k)), cell: cl.cell, n: cl.n };
}

/** An aerial over a cluster: the eye AERIAL_LOW to AERIAL_HIGH up, just high enough to have all of it in the picture (#12020), about AERIAL_DOWN below
 *  level, from the side with the lowest skyline and deepest background (the rose) whose moves keep the sun out of the
 *  lens; with the light low, the side with the sun across the view. Null when no side keeps the sun out. `tall`: how high
 *  its tallest body is: around small ones there is less room, and the eye stands lower and nearer (#12060). */
export function aerial(cl: Cluster, daylight: number | null, sun: readonly number[] | null, backdrop?: Backdrop | null, tall = PERSON): FoundView | null {
  const size = Math.min(1, tall / PERSON), small = tall <= SMALL, up = Math.min(AERIAL_HIGH, Math.max(AERIAL_LOW * size, 1.5 * (cl.r + (small ? 1 : 3)))), flat = up / Math.tan(AERIAL_DOWN * DEG);
  // (as far away on the ground, lower: nearer to them, and still all of them in the picture)
  const h = small ? up * SMALL_UP : up;
  // (what it looks at: for small ones a point before their middle, so that on screen, where Broadcast looks less steeply down
  //  (broadcast-horizon.ts), the nearest and the farthest are about equally far from the middle of the picture)
  const before = small ? cl.r * .65 : 0;
  const low = daylight !== null && daylight >= LOW_LIGHT[0] && daylight < LOW_LIGHT[1], rose = [0, 0, 0];
  let best: FoundView | null = null, bestScore = -Infinity;
  for (let d = 0; d < DIRS; d++) {
    // from the south-west first (the arrival's side), then round: ties keep the earlier
    const bearing = Math.atan2(1.1, -.9) + (d * 2 * Math.PI) / DIRS, x = Math.cos(bearing), z = Math.sin(bearing), ex = cl.c[0] + x * flat, ez = cl.c[2] + z * flat;
    const target: [number, number, number] = [cl.c[0] + x * before, cl.c[1] + 1, cl.c[2] + z * before];
    const view: FoundView = { id: `area:${cl.cell}`, label: `Where ${cl.n} Souls are`, p: [ex, target[1] + h, ez], target, kind: 'area', rank: 1, whole: true };
    if (!sunClear(view, sun)) continue;
    let score = 0;
    if (backdrop?.(cl.c[0], cl.c[2], bearing, rose)) score += Math.min(1, rose[1] / 100) - Math.min(1, rose[2] / 30);
    if (low) score += sideLight(x, z, sun);
    if (score > bestScore + 1e-9) { bestScore = score; best = view; }
  }
  return best;
}

/** The world itself: the arrival's framing of what is built (entity-arrival.ts), turned to the first side round from the
 *  arrival's own whose moves keep the sun out of the lens. */
export function worldOrbit(bounds: readonly [number, number, number, number] | null, built: number, ground: (x: number, z: number) => number | null, sun: readonly number[] | null): FoundView {
  const a = entityArrivalPose(bounds ?? [NaN, NaN, NaN, NaN], built, ground, 45, 16 / 9);
  const t = a.target, dx = a.eye[0] - t[0], dz = a.eye[2] - t[2];
  let first: FoundView | null = null;
  for (let k = 0; k < 8; k++) {
    const r = (k * Math.PI) / 4, c = Math.cos(r), s = Math.sin(r);
    const view: FoundView = { id: 'world:overview', label: 'Overview', p: [t[0] + dx * c - dz * s, a.eye[1], t[2] + dx * s + dz * c], target: [t[0], t[1], t[2]], kind: 'world', rank: 2 };
    first ??= view;
    if (sunClear(view, sun)) return view;
  }
  return first!;
}

/** The largest built places (BUILT_MIN or more things together, `clusters` over them), up to BUILT_MOST, each framed
 *  as world-env.ts frames a named landmark (back 1.9 × its size + 6 m, up 0.38 of that), from the first side round from
 *  the south-west whose moves keep the sun out of the lens. Ids `built:<cell>`. */
export const builtPlaces = (things: readonly { p: readonly number[]; top: number }[], sun: readonly number[] | null): FoundView[] => framed(builtSpots(things), sun);
type BuiltSpot = { cl: Cluster; top: number };
/** The largest built places and how high each stands, before the sun has a say (#10979: kept while nothing is built). */
const builtSpots = (things: readonly { p: readonly number[]; top: number }[]): BuiltSpot[] => clusters(things, BUILT_MIN, BUILT_CELL)
  .map(cl => { let top = 2, stands = 0; for (const t of things) if (off(t.p, cl.c) <= cl.r + 1e-6) { top = Math.max(top, t.top - cl.c[1]); stands += Math.max(0, t.top - t.p[1]); } return { cl, top, stands }; })
  // (#10945: the largest is the one with the most standing on it: a yard of things lying flat is many things and an empty picture)
  .sort((a, b) => b.stands - a.stands).slice(0, BUILT_MOST);
function framed(spots: readonly BuiltSpot[], sun: readonly number[] | null): FoundView[] {
  const out: FoundView[] = [];
  for (const { cl, top } of spots) {
    const size = Math.max(2 * cl.r, top), dist = Math.max(10, Math.min(70, size * 1.9 + 6)), ty = cl.c[1] + Math.min(top, 8) * .45;
    for (let k = 0; k < 8; k++) {
      const a = Math.atan2(1.1, -.9) + (k * Math.PI) / 4;
      const v: FoundView = { id: `built:${cl.cell}`, label: 'Built place', p: [cl.c[0] + Math.cos(a) * dist, ty + 2 + dist * .38, cl.c[2] + Math.sin(a) * dist], target: [cl.c[0], ty, cl.c[2]], kind: 'world', rank: 1 };
      if (sunClear(v, sun)) { out.push(v); break; }
    }
  }
  return out;
}

/** #10945: how much of a view's picture what stands there fills, 0 to 1: each built block (BLOCK m wide) as an upright board from the ground
 *  under it to its top, as the lens sees it (45 degrees, 16:9), counted once where they overlap. What lies flat fills next to nothing. */
export function fills(v: TourView, things: readonly { p: readonly number[]; top: number }[]): number {
  const f = [v.target[0] - v.p[0], v.target[1] - v.p[1], v.target[2] - v.p[2]], l = Math.hypot(f[0], f[1], f[2]), flat = Math.hypot(f[0], f[2]); if (flat < 1e-6) return 0;
  for (let i = 0; i < 3; i++) f[i] /= l;
  const rx = -f[2] * l / flat, rz = f[0] * l / flat, ux = -rz * f[1], uy = rz * f[0] - rx * f[2], uz = rx * f[1], k = Math.tan(22.5 * DEG), wide = k * 16 / 9;
  const seen = new Uint8Array(COLS * ROWS); let n = 0;
  for (const t of things) {
    const x = t.p[0] - v.p[0], z = t.p[2] - v.p[2], lo = t.p[1] - v.p[1], hi = t.top - v.p[1], zl = x * f[0] + lo * f[1] + z * f[2], zh = x * f[0] + hi * f[1] + z * f[2];
    if (zl < 1 || zh < 1) continue;
    const across = (x * rx + z * rz) / zl / wide, half = BLOCK / 2 / zl / wide, y0 = (x * ux + lo * uy + z * uz) / zl / k, y1 = (x * ux + hi * uy + z * uz) / zh / k;
    const c1 = Math.min(COLS - 1, Math.floor((across + half + 1) / 2 * COLS - .5)), r1 = Math.min(ROWS - 1, Math.floor((y1 + 1) / 2 * ROWS - .5));
    for (let c = Math.max(0, Math.ceil((across - half + 1) / 2 * COLS - .5)); c <= c1; c++) for (let r = Math.max(0, Math.ceil((y0 + 1) / 2 * ROWS - .5)); r <= r1; r++) if (!seen[r * COLS + c]) { seen[r * COLS + c] = 1; n++; }
  }
  return n / seen.length;
}
const COLS = 96, ROWS = 54;
/** A view of a settlement that is filled less than this much of its fullest one is none. */
export const EMPTY_BESIDE = .25;
/** A settlement's views without those with next to nothing in them; the first, its overview, stays. */
function filled(views: FoundView[], things: NonNullable<ViewsIn['things']>, known: Map<string, number>): FoundView[] {
  if (!things.length) return views;
  const f = views.map(v => { const k = `${v.p} ${v.target}`; let n = known.get(k); if (n === undefined) { if (known.size > 64) known.clear(); known.set(k, n = fills(v, things)); } return n; }), most = Math.max(...f);
  return views.filter((_, i) => !i || f[i] >= most * EMPTY_BESIDE);
}

/** #10979: the world itself and what is built in it: one overview and its largest built places, as `worldOrbit` and
 *  `builtPlaces` give them, or, in a world with several settlements, for each of the first PLACES_MOST an overview of its
 *  heart and its largest built places, the settlement with more Souls or more light first. */
export const PLACES_MOST = 3;
/** #11980: a settlement that is all one building, with no Soul in it and its fullest view filled less than this much of the world's fullest and
 *  less than DULL_FILL of its picture (a village or a hall fills more, however tall the town is), gives that one view, a dull one: a single house on a plain, whose overview and largest built place are the same picture. */
export const DULL_BESIDE = 1 / 2, DULL_FILL = .08;
function worldViews(i: ViewsIn): FoundView[] {
  const ground = i.ground ?? (() => null), at = (p: readonly number[]) => ({ x: p[0], z: p[2] }), w = settled(i.things ?? [], i.lights ?? [], i.bounds);
  if (w.places.length < 2) return filled([worldOrbit(w.box, i.built, ground, i.sun), ...framed(w.built[0], i.sun)], i.things ?? [], w.fills);
  const full = (v: FoundView) => w.fills.get(`${v.p} ${v.target}`) ?? 1, each = peopled(w.places, i.bodies.map(b => at(b.p))).slice(0, PLACES_MOST).map(pl => {
    const box = [pl.box[0] - 10, pl.box[1] - 10, pl.box[2] + 10, pl.box[3] + 10] as const, built = w.built[w.places.findIndex(p => p.cell === pl.cell)];
    const views = filled([{ ...worldOrbit(box, pl.things.length, ground, i.sun), id: `world:overview:${pl.cell}`, rank: pl.lit ? 0 : 2 }, ...framed(built.slice(0, 2), i.sun)], i.things ?? [], w.fills); // (each by itself: a village is not held against a town)
    return { views, one: built.length === 1 && built[0].cl.n === pl.things.length, souls: pl.souls };
  });
  const most = Math.max(...each.flatMap(e => e.views.map(full)));
  return each.flatMap(({ views, one, souls }) => { const best = views.reduce((a, b) => full(b) > full(a) ? b : a); return one && !souls && full(best) < Math.min(DULL_FILL, most * DULL_BESIDE) ? [{ ...best, dull: true as const }] : views; });
}
type Settled = { key: string; places: Settlement[]; built: BuiltSpot[][]; box: ViewsIn['bounds']; /** (how much each view of it is filled) */ fills: Map<string, number> };
let last: Settled | null = null;
/** The settlements of what is built, each with its built places (one settlement or none: the world's), and the box of the
 *  world's own overview. The views are looked for once a second, so this is worked out once for each state of the built
 *  things and the lamps that stand, and kept until one is built, moved or removed. */
function settled(things: NonNullable<ViewsIn['things']>, lights: NonNullable<ViewsIn['lights']>, bounds: ViewsIn['bounds']): Settled {
  let a = things.length, b = lights.length;
  const mix = (v: number) => { const n = Math.round(v * 100) | 0; a = Math.imul(a ^ n, 0x01000193); b = Math.imul(b + n, 0x5bd1e995) ^ (b >>> 13); };
  for (const t of things) { mix(t.p[0]); mix(t.p[1]); mix(t.p[2]); mix(t.top); }
  // (a lamp in a hand goes where its Soul goes: none of the place's)
  for (const l of lights) if ((l as readonly unknown[])[3] !== 'portable') { mix(l[0]); mix(l[2]); }
  const key = `${things.length} ${a} ${b} ${bounds?.join()}`;
  if (last?.key === key) return last;
  const cell = (x: number, z: number) => cellOf(x, z, LIT_NEAR), lit = new Set<number>();
  for (const l of lights) if ((l as readonly unknown[])[3] !== 'portable') for (const x of [-.5, .5]) for (const z of [-.5, .5]) lit.add(cell(l[0] + x * LIT_NEAR, l[2] + z * LIT_NEAR));
  const spots = things.map(t => ({ x: t.p[0], z: t.p[2], lit: lit.size > 0 && lit.has(cell(t.p[0], t.p[2])) })), places = settle(spots);
  return last = { key, places, fills: new Map(), built: places.length < 2 ? [builtSpots(things)] : places.map(p => builtSpots(p.things.map(k => things[k]))), box: bounds && (places.length < 2 ? placeBox([...bounds] as Box, spots, 10, places) : bounds) };
}
/** A thing with a light about this near (m) is lit by it. */
const LIT_NEAR = 12;

/** #10979: how far round its middle an aerial has to hold something: about what it shows on every side of it. */
export const AERIAL_SEES = 25;
/** Whether an aerial over the middle of a cluster shows Souls together, or something built (`things`; not known: no). */
const held = (cl: Cluster, bodies: readonly { p: readonly number[] }[], things: ViewsIn['things']) =>
  bodies.filter(b => off(b.p, cl.c) <= AERIAL_SEES).length >= AREA_MIN || !!things?.some(t => off(t.p, cl.c) <= AERIAL_SEES);
/** Whether some cluster's middle holds too few Souls to be a picture by themselves: what is built has to be asked. */
export const astray = (bodies: readonly { p: readonly number[] }[]): boolean => clusters(bodies).some(c => !held(c, bodies, undefined));
/** #10979: Souls who stand apart are one cluster of the grid, and its middle can be sand none of them stands on. Such a
 *  cluster is the group within AREA_CELL of the Soul with the most others about it, if that is AREA_MIN; else no view. */
export function gathered(cl: Cluster, bodies: readonly { p: readonly number[] }[], things: ViewsIn['things']): Cluster[] {
  if (held(cl, bodies, things)) return [cl];
  let best: (readonly number[])[] = [];
  for (const b of bodies) if (off(b.p, cl.c) <= cl.r + 1e-6) { const about = bodies.map(o => o.p).filter(p => off(p, b.p) <= AERIAL_SEES); if (about.length > best.length) best = about; }
  return best.length < AREA_MIN ? [] : [round(best)];
}

/** The list Broadcast draws views from: the named ones, an aerial for each cluster of Souls, and the world orbit where
 *  nothing is named. */
/** #12243: a world with more named views than this is shown by them. */
export const NAMED_FEW = 3;
export const fewNamed = (named: readonly unknown[]) => named.length <= NAMED_FEW;
/** #12243: the world's own views beside a few named ones, none of which looks at the place where most is built (two things out on the sand
 *  were named, not the dome everybody lives in), without those of a place a named one shows. */
function unnamed(i: ViewsIn): FoundView[] {
  const things = i.things ?? [], { places } = settled(things, i.lights ?? [], i.bounds), shown = (p: readonly number[]) => i.named.some(v => off(v.target, p) < NEAR_NAMED);
  if (!places.length || places.reduce((a, p) => p.things.length > a.things.length ? p : a).things.some(k => shown(things[k].p))) return [];
  return worldViews(i).filter(v => !shown(v.target));
}
/** What stands or is looked at this near (m) to where a named view looks is shown by it. */
const NEAR_NAMED = 25;
export function viewsFor(i: ViewsIn): FoundView[] {
  // (the world orbit before the areas: with nothing named it is the world's opening view)
  const out: FoundView[] = i.named.map(v => ({ ...v, kind: 'named' as const, rank: nightRank(v, i.lights) }));
  if (!i.named.length) out.push(...worldViews(i)); else if (fewNamed(i.named)) out.push(...unnamed(i));
  // (#10979: `cl` itself where its middle holds something; else the Souls of it who are together)
  for (const cl of clusters(i.bodies).flatMap(c => gathered(c, i.bodies, i.things))) {
    // (small ones are looked at from lower down)
    const tallest = (c: Cluster) => Math.max(...i.bodies.filter(b => off(b.p, c.c) <= c.r + 1e-6).map(b => b.tall ?? PERSON), 0) || PERSON;
    // (of small ones who float apart, the few who are closest together: all of them would be specks)
    const small = tallest(cl) <= SMALL, near = most(cl, i.bodies, small);
    const a = aerial(near, i.daylight, i.sun, i.backdrop, tallest(near)); if (a) out.push(a);
  }
  return out;
}

/** What is built in a drawn scene, for the world orbit: the bounds of its obstacles (else the scene's own) and how many. */
export function builtOf(scene: { bounds: readonly number[]; obstacles: readonly { obb: { c: readonly number[]; half: readonly number[] }; y0: number; y1: number }[] }): { bounds: [number, number, number, number] | null; built: number; things: { p: [number, number, number]; top: number }[] } {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  const things = scene.obstacles.map(o => ({ p: [o.obb.c[0], o.y0, o.obb.c[1]] as [number, number, number], top: o.y1 }));
  for (const o of scene.obstacles) { const r = Math.hypot(o.obb.half[0], o.obb.half[1]); x0 = Math.min(x0, o.obb.c[0] - r); x1 = Math.max(x1, o.obb.c[0] + r); z0 = Math.min(z0, o.obb.c[1] - r); z1 = Math.max(z1, o.obb.c[1] + r); }
  if (Number.isFinite(x0)) return { bounds: [x0, z0, x1, z1], built: scene.obstacles.length, things };
  const b = scene.bounds;
  return { bounds: b.length === 4 && b.every(Number.isFinite) ? [b[0], b[1], b[2], b[3]] : null, built: 0, things };
}

/** The bridge: of `views`, the one whose target is nearest `place` (the next story's, on the ground). */
export function nearestTo<T extends { target: readonly number[] }>(views: readonly T[], place: readonly [number, number]): T | null {
  let best: T | null = null, d = Infinity;
  for (const v of views) { const e = Math.hypot(v.target[0] - place[0], v.target[2] - place[1]); if (e < d) { d = e; best = v; } }
  return best;
}

type LightLike = { isDirectionalLight?: boolean; castShadow?: boolean; intensity?: number; position: { x: number; y: number; z: number }; target: { position: { x: number; y: number; z: number } } };
type NodeLike = { parent: NodeLike | null; children: readonly unknown[] };
/** Toward the scene's sun (the directional light that casts shadows), a unit vector; null when it is out or not found. */
export function sunOf(roots: readonly NodeLike[]): [number, number, number] | null {
  let top: NodeLike | null = roots[0] ?? null;
  while (top?.parent) top = top.parent;
  const l = top?.children.find(c => (c as LightLike).isDirectionalLight && (c as LightLike).castShadow) as LightLike | undefined;
  if (!l || !((l.intensity ?? 0) > .05)) return null;
  const dx = l.position.x - l.target.position.x, dy = l.position.y - l.target.position.y, dz = l.position.z - l.target.position.z, n = Math.hypot(dx, dy, dz);
  return n > 1e-6 ? [dx / n, dy / n, dz / n] : null;
}

/** #10979: where the world's lights are, as world-env.ts lists them on its group (none: by day before the first look, or a
 *  world without one). */
export function lightsOf(roots: readonly NodeLike[]): readonly (readonly number[])[] {
  let top: NodeLike | null = roots[0] ?? null;
  while (top?.parent) top = top.parent;
  for (const c of top?.children ?? []) { const l = (c as { userData?: { litPlaces?: unknown } }).userData?.litPlaces; if (Array.isArray(l)) return l as number[][]; }
  return [];
}

/** The space map's tiles as the found views read them (space-map/space-map.ts `Tile`; its layout, repeated here so this
 *  chunk does not take the map's module: 64 × 64 cells of 0.5 m per 32 m tile, centimetres above `base`, flag 2 soft). */
type TileLike = { tx: number; tz: number; base: number; ground: Int16Array; bottom: Int16Array; top: Int16Array; flags: Uint8Array };
const MAP_N = 64, MAP_CELL = .5, MAP_TILE = 32, MAP_SOFT = 2, BLOCK = 8, BLOCK_CELLS = 8, STANDING = 150;
/** Where things are built, from the space map (a world drawn by the new engine gives Broadcast no obstacles, only its
 *  open ground): each 8 m block with at least BLOCK_CELLS cells of hard cover standing STANDING cm or more above the
 *  ground, at the block's middle, with its top. */
type Built = { p: [number, number, number]; top: number };
/** What each tile was found to hold: a tile is replaced whole when something on it changes, never written (space-map.ts
 *  `Fixed`), so it is read once. And the cover arrays that say "nothing here" throughout, which bare tiles share. */
const listed = new WeakMap<TileLike, readonly Built[]>(), bare = new WeakSet<Int16Array>(), NONE = 32767, NOTHING: readonly Built[] = [];
const standsNothing = (bottom: Int16Array): boolean => {
  if (bare.has(bottom)) return true;
  for (let c = 0; c < bottom.length; c++) if (bottom[c] !== NONE) return false;
  bare.add(bottom); return true;
};
/** #10665: with `until` (performance.now()) tiles not read before are read until then; null: not all of them yet, and it
 *  goes on where it stopped the next time it is asked. */
export function builtFromMap(tiles: Iterable<TileLike>): Built[];
export function builtFromMap(tiles: Iterable<TileLike>, until: number): Built[] | null;
export function builtFromMap(tiles: Iterable<TileLike>, until = Infinity): Built[] | null {
  const out: Built[] = [], per = MAP_N / (BLOCK / MAP_CELL), count = new Int32Array(per * per), top = new Float32Array(per * per), ground = new Float32Array(per * per);
  let read = 0;
  for (const t of tiles) {
    let built = listed.get(t);
    if (!built) {
      if (!bare.has(t.bottom) && read++ && performance.now() >= until) return null; // (one at least, so it always gets on)
      built = NOTHING;
      if (!standsNothing(t.bottom)) {
        const here: Built[] = built = []; count.fill(0); top.fill(-Infinity); ground.fill(0);
        for (let j = 0; j < MAP_N; j++) for (let i = 0; i < MAP_N; i++) {
          const c = j * MAP_N + i, b = Math.floor(j / (MAP_N / per)) * per + Math.floor(i / (MAP_N / per));
          if (t.bottom[c] > t.top[c] || (t.flags[c] & MAP_SOFT) || t.top[c] - t.ground[c] < STANDING) continue;
          count[b]++; if (t.base + t.top[c] / 100 > top[b]) top[b] = t.base + t.top[c] / 100; ground[b] += t.base + t.ground[c] / 100;
        }
        for (let b = 0; b < per * per; b++) if (count[b] >= BLOCK_CELLS)
          here.push({ p: [t.tx * MAP_TILE + ((b % per) + .5) * BLOCK, ground[b] / count[b], t.tz * MAP_TILE + (Math.floor(b / per) + .5) * BLOCK], top: top[b] });
      }
      listed.set(t, built);
    }
    for (const b of built) out.push(b);
  }
  return out;
}
