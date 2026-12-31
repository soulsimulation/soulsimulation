// #11376: the one picture a world opens on: a view from above of its heart, where the most is built.
// 1. What stands (`standsOf`): a box for each thing as large as a hut or a post, how much it counts for, whether it was
//    built or has grown. A thing somebody can carry is none of it: the view stays when a chair is moved.
// 2. The heart (`heartOf`): of the world's settlements (places.ts) the one where the world itself has people arrive (its
//    thing named `arrival`: so its owner can say which), else of those where any Soul is, awake or asleep, the one with the most built, lamps
//    counting too: a town nobody lives in is not it. In that the
//    spot with the most within NEAR m of it, and how far round it reaches. Never the middle between two places. How many are
//    about just now and where in it doesn't count: the view stays the same from one visit to the next.
// 3. The view (`heartView`): BEARINGS sides, a few heights and distances, each drawn as boxes on a small grid and judged by
//    how much of the heart is to be seen and how much of it is lit at night, how full the picture is, water and bare ground, what stands large in front,
//    what is cut by the edge (much, in a small place), what lies behind (houses, hills, mountains, water). The horizon stands in the upper part of every one of them.
// Numbers in, numbers out, no clock and no chance: the same world gives the same view, by day and by night.

import { PLACE_GAP, settle } from './places.ts';

export type Vec3 = [number, number, number];
/** One thing that stands: the middle, half sizes and turn (cosine, sine) of its box on the ground, its foot and top, what it
 *  counts for (0: it only stands in the way). */
export type Stand = { x: number; z: number; a: number; b: number; cos: number; sin: number; y0: number; y1: number; weight: number;
  /** It is seen lit at night: a lamp that is on, a building's windows. */
  lit?: boolean };
export type Range = { from: number; to: number; h: number; d: number; profile: readonly number[] };
export type Wood = { area: readonly (readonly number[])[]; high: number; box: readonly [number, number, number, number] };
export type Heart = { x: number; z: number; r: number };
export type HeartIn = {
  stands: readonly Stand[];
  /** [x, z] where the world itself has people arrive, or null. */
  arrival?: readonly [number, number] | null;
  /** [x, z] of each Soul of the world, where that is known. */
  souls?: readonly (readonly [number, number])[];
  ground: (x: number, z: number) => number | null;
  /** Where trees stand close by the area, and how high. */
  woods?: readonly Wood[];
  /** Mountains past the land's end: between two compass bearings, in degrees, how high and how far off. */
  ranges?: readonly Range[];
  /** Whether there is water at a point. */
  water?: (x: number, z: number) => boolean;
  /** Judge every one closely (for a look at them; the page needs the best only). */
  all?: boolean;
  /** Width over height, at a 45° vertical field of view. */
  aspect: number;
};
export type HeartView = { id: string; label: string; p: Vec3; target: Vec3; /** How far out the thing in its middle reaches (WorldTour.ts goes no nearer to it than that). */ reach?: number };
export type Judged = { view: HeartView; score: number; bearing: number; up: number; heart: number; built: number; bare: number; water: number; front: number; back: number; cut: number };

/** Its id among Broadcast's views. */
export const HEART = 'world:heart';
const DEG = Math.PI / 180;
/** How far round a spot things count as standing about it (m). */
const NEAR = 34;
/** The heart reaches at least and at most this far round its middle (m). */
const LEAST = 9, MOST = 55;
const BEARINGS = 24, UPS = [18, 25, 33] as const, FAR = [1, 1.35, 1.8] as const;
/** Upright the camera stands back until so much of the heart is in the picture, but no farther than so many times the
 *  distance it has across: a phone is as high as a computer's window, and what is far off gets small on it. */
const ENOUGH = .8, BACK = 1.3, STEP = 1.12, WINDOW = 16 / 9;
/** The camera looks at most this far down (°), so the horizon stands in the upper part of the picture (half of it is 22.5°). */
const DOWN = 17;
/** What is judged stands within this of the heart (m), and is no more than so many things. */
const REACH = 170, THINGS = 240, CLOSELY = 14, LITTLE = 3.5;
/** Things this light are props: no part of the picture that is judged. */
const LIGHTEST = 1.4;

type Def = { components: object; make?: { gen?: string }; tags?: readonly string[]; size?: { box?: readonly number[] } };
type Thing = { id: string; def: string; in: { parent: string }; state?: Record<string, unknown>; shape?: { area?: readonly (readonly number[])[] }; params?: Record<string, unknown> };
type Obb = { c: readonly number[]; half: readonly number[]; yaw: number; y0: number; y1: number };
/** What stands on the ground of a page's world model. */
export function standsOf<E extends Thing, D extends Def>(m: { entities: ReadonlyMap<string, E>; resolvedDef(ref: string): D | undefined; footprint(e: E): readonly Obb[]; worldPose(e: E): { x: number; y: number; z: number; yaw: number; s: number } }): Stand[] {
  const out: Stand[] = [];
  for (const e of m.entities.values()) if (e.in.parent === 'world') try {
    const d = m.resolvedDef(e.def); if (!d || 'landform' in d.components) continue;
    const at = m.worldPose(e), cos = Math.cos(at.yaw), sin = Math.sin(at.yaw);
    let a0 = Infinity, b0 = Infinity, a1 = -Infinity, b1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    for (const o of m.footprint(e)) { // (as the thing itself is turned)
      const dx = o.c[0] - at.x, dz = o.c[1] - at.z, a = dx * cos - dz * sin, b = dx * sin + dz * cos, c = Math.abs(Math.cos(o.yaw - at.yaw)), n = Math.abs(Math.sin(o.yaw - at.yaw)), ha = o.half[0] * c + o.half[1] * n, hb = o.half[0] * n + o.half[1] * c;
      a0 = Math.min(a0, a - ha); a1 = Math.max(a1, a + ha); b0 = Math.min(b0, b - hb); b1 = Math.max(b1, b + hb); y0 = Math.min(y0, o.y0); y1 = Math.max(y1, o.y1);
    }
    if (!(y1 - y0 >= 1.5) || a1 - a0 > 200 || b1 - b0 > 200) continue; // (a rug, a path, a bench; a whole region: nothing a picture is of)
    const grown = !!d.tags?.includes('plant'), box = d.size?.box, lit = e.state?.on !== false && e.state?.lit !== false && ('light' in d.components || 'lights' in d.components);
    if (box?.length === 3) { // (a crown or a roof is wider and higher than the walls and trunks one walks into)
      y1 = Math.max(y1, at.y + box[1] * at.s);
      if (grown) { a0 = Math.min(a0, -box[0] * at.s * .4); a1 = Math.max(a1, box[0] * at.s * .4); b0 = Math.min(b0, -box[2] * at.s * .4); b1 = Math.max(b1, box[2] * at.s * .4); }
    }
    const a = (a0 + a1) / 2, b = (b0 + b1) / 2;
    out.push({ x: at.x + a * cos + b * sin, z: at.z - a * sin + b * cos, a: (a1 - a0) / 2, b: (b1 - b0) / 2, cos, sin, y0, y1,
      weight: grown ? 0 : Math.min(16, Math.sqrt((a1 - a0) * (b1 - b0))) * Math.min(1, (y1 - y0) / 3) + (lit ? 1.5 : 0), lit: lit || !!d.make?.gen?.startsWith('building/') || !!d.tags?.includes('building') && d.tags.includes('home') }); // (gen-mesh/building-windows.ts, home-windows.ts)
  } catch { /* no footprint to work out: it is not seen here */ }
  return out;
}
/** The woods of a page's world model: ground overgrown higher than a person looks over. */
export function woodsOf<E extends Thing, D extends Def>(m: { entities: ReadonlyMap<string, E>; resolvedDef(ref: string): D | undefined }): Wood[] {
  const out: Wood[] = [];
  for (const e of m.entities.values()) { const area = e.in.parent === 'world' && e.shape?.area; if (!area || area.length < 3) continue;
    const d = m.resolvedDef(e.def), high = d?.size?.box?.[1] ?? 0; if (!d?.tags?.includes('plant') || high < 3) continue;
    const xs = area.map(p => p[0]), zs = area.map(p => p[1]); out.push({ area, high, box: [Math.min(...xs), Math.min(...zs), Math.max(...xs), Math.max(...zs)] }); }
  return out;
}
/** The mountains a page's world model says it has round it. */
export function rangesOf<E extends Thing>(m: { entities: ReadonlyMap<string, E> }): Range[] {
  const out: Range[] = [], ok = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
  for (const e of m.entities.values()) if (e.in.parent === 'world' && Array.isArray(e.params?.ranges)) for (const q of e.params.ranges as Partial<Range>[]) if (q && ok(q.from) && ok(q.to) && ok(q.h) && ok(q.d) && q.d > 0) out.push({ from: q.from, to: q.to, h: q.h, d: q.d, profile: Array.isArray(q.profile) && q.profile.every(ok) ? q.profile : [] });
  return out;
}
const inside = (w: Wood, x: number, z: number) => { if (x < w.box[0] || x > w.box[2] || z < w.box[1] || z > w.box[3]) return false; let v = false;
  for (let i = 0, j = w.area.length - 1; i < w.area.length; j = i++) { const a = w.area[i], b = w.area[j]; if (a[1] > z !== b[1] > z && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0]) v = !v; } return v; };

/** The things in one order, whatever order a page got them in: the same world, the same view. */
const inOrder = (l: readonly Stand[]) => [...l].sort((a, b) => a.x - b.x || a.z - b.z || a.y1 - b.y1 || a.a - b.a || a.b - b.b);

/** The places of a world, each with what stands in it (the first `towns` are settlements, the rest lone things), those where any Soul is, and the one its heart is looked for in: one
 *  settlement; in a world without one (a few houses) all. */
function settled(built: Stand[], arrival: HeartIn['arrival'], souls: readonly (readonly [number, number])[]): { places: Stand[][]; towns: number; lived: ReadonlySet<Stand[]>; first: Stand[] } {
  const found = settle(built, 1).map(p => p.things), held = new Set(found.flat()), more = found.map((): number[] => []), alone: Stand[][] = [], all = (l: readonly Stand[]) => l.reduce((a, s) => a + s.weight, 0);
  // (a house off by itself counts with the settlement it is nearest to; far from all of them it is a place of its own)
  if (found.length) built.forEach((s, k) => { if (held.has(k)) return; let best = -1, off = 1.5 * PLACE_GAP; found.forEach((l, n) => { for (const o of l) { const d = Math.hypot(built[o].x - s.x, built[o].z - s.z); if (d < off) { off = d; best = n; } } }); if (best >= 0) more[best].push(k); else alone.push([s]); });
  const places = found.map((l, n) => [...l, ...more[n]].sort((a, b) => a - b).map(k => built[k])).concat(alone);
  // (a Soul is at the settlement it is nearest to, no farther off than a house that counts with it)
  const lived = new Set<Stand[]>(); if (places.length > 1) for (const [x, z] of souls) { let best: Stand[] | null = null, off = 1.5 * PLACE_GAP; for (const p of places) for (const s of p) { const d = Math.hypot(s.x - x, s.z - z); if (d < off) { off = d; best = p; } } if (best && all(best) >= LITTLE) lived.add(best); }
  if (arrival) { // (no farther off than open ground parts two settlements; a few houses there do as well)
    const off = (s: Stand) => Math.hypot(s.x - arrival[0], s.z - arrival[1]), near = built.filter(s => off(s) <= PLACE_GAP);
    if (all(near) >= LITTLE) { const first = near.reduce((a, s) => off(s) < off(a) ? s : a); return { places, towns: found.length, lived, first: places.find(p => p.includes(first)) ?? near }; }
  }
  return { places, towns: found.length, lived, first: (lived.size ? places.filter(p => lived.has(p)) : places).reduce<Stand[] | null>((a, p) => a && all(a) >= all(p) ? a : p, null) ?? built };
}
/** Where the most is built, or null: next to nothing is (a lamp, a few posts: from above, an empty meadow). */
export function heartOf(stands: readonly Stand[], arrival: HeartIn['arrival'] = null, souls: readonly (readonly [number, number])[] = []): Heart | null {
  const built = settled(inOrder(stands.filter(s => s.weight >= LIGHTEST)), arrival, souls).first; if (!built.length) return null;
  const cells = new Map<string, Stand[]>(), cell = (x: number) => Math.floor(x / (2 * NEAR)), key = (x: number, z: number) => `${cell(x)},${cell(z)}`;
  for (const s of built) { const k = key(s.x, s.z), l = cells.get(k); if (l) l.push(s); else cells.set(k, [s]); }
  const about = (x: number, z: number) => { const l: Stand[] = []; for (const i of [-1, 0, 1]) for (const j of [-1, 0, 1]) { const c = cells.get(`${cell(x) + i},${cell(z) + j}`); if (c) l.push(...c); } return l; };
  const share = (x: number, z: number, px: number, pz: number) => Math.exp(-((px - x) ** 2 + (pz - z) ** 2) / (2 * NEAR * NEAR));
  let best: Stand | null = null, most = 0;
  for (const s of built) {
    const x = s.x, z = s.z; let n = 0;
    for (const o of about(x, z)) n += o.weight * share(x, z, o.x, o.z);
    if (n > most * (1 + 1e-9)) { most = n; best = s; }
  }
  if (most < LITTLE) return null;
  // (its middle: that of what stands about it, looked for from there a few times)
  let x = best!.x, z = best!.z;
  for (let k = 0; k < 4; k++) { let a = 0, b = 0, w = 0; for (const o of about(x, z)) { const v = o.weight * share(x, z, o.x, o.z) ** 2; a += v * o.x; b += v * o.z; w += v; } x = a / w; z = b / w; }
  const reach = about(x, z).map(o => ({ d: Math.hypot(o.x - x, o.z - z) + Math.max(o.a, o.b), w: o.weight * share(x, z, o.x, o.z) })).sort((a, b) => a.d - b.d);
  let left = .8 * reach.reduce((a, q) => a + q.w, 0), r = LEAST; for (const q of reach) { r = q.d; if ((left -= q.w) <= 0) break; }
  for (const o of about(x, z)) if (Math.hypot(o.x - x, o.z - z) < LEAST) r = Math.max(r, Math.hypot(o.a, o.b)); // (one large building: to its corners)
  return { x, z, r: Math.min(MOST, Math.max(LEAST, r)) };
}

/** Every side, height and distance of the heart that has a clear place for the camera, judged, best first. */
export function heartViews(i: HeartIn, h = heartOf(i.stands, i.arrival, i.souls)): Judged[] {
  if (!h) return [];
  const woods = i.woods ?? [], grown = (x: number, z: number) => { let v = 0; for (const w of woods) if (w.high > v && inside(w, x, z)) v = w.high; return v; };
  const half = Math.tan(22.5 * DEG), g = i.ground(h.x, h.z) ?? 0;
  // (what is near enough to be in the picture; of very many the largest)
  const large = (s: Stand) => (s.a + s.b) * (s.y1 - s.y0);
  let near = inOrder(i.stands.filter(s => (s.weight >= LIGHTEST || s.weight === 0) && Math.hypot(s.x - h.x, s.z - h.z) < REACH));
  near = near.map((s, k) => ({ s, k, l: large(s) })).sort((a, b) => b.l - a.l || a.k - b.k).slice(0, THINGS).map(q => q.s);
  const mine = near.map(s => s.weight >= LIGHTEST && Math.hypot(s.x - h.x, s.z - h.z) <= h.r + 6 ? s.weight : 0), all = mine.reduce((a, b) => a + b, 0) || 1;
  // (ground with something standing within a few metres is no bare ground)
  const held = new Set<number>(), at = (x: number, z: number) => (Math.floor(x / 8) + 4096) * 8192 + Math.floor(z / 8) + 4096;
  for (const s of near) { const r = Math.max(s.a, s.b) + 8; for (let x = s.x - r; x <= s.x + r; x += 8) for (let z = s.z - r; z <= s.z + r; z += 8) held.add(at(x, z)); }
  // (water is asked for once for each spot of the ground)
  const wet = new Map<number, boolean>(), pool = (x: number, z: number) => { const k = at(x, z); let v = wet.get(k); if (v === undefined) wet.set(k, v = !!i.water?.(x, z)); return v; };
  // (what stands out: the thing most seen from afar)
  let mark = -1, stout = 0; near.forEach((s, k) => { const v = mine[k] * (s.y1 - s.y0); if (v > stout) { stout = v; mark = k; } });
  const tall = near.reduce((a, s, k) => mine[k] ? Math.max(a, s.y1 - g) : a, 0);
  // how much of all that stands about is in the heart: near 1, a small place, which belongs into the picture whole
  const small = all / Math.max(all, near.reduce((a, s) => a + s.weight, 0)), SKY = 72;
  // how far hills and mountains rise over the horizon that way, by the angle's tangent
  const rises = new Float32Array(SKY).fill(-1), rise = (dx: number, dz: number) => {
    const k = ((Math.round(Math.atan2(dz, dx) / (2 * Math.PI) * SKY) % SKY) + SKY) % SKY; if (rises[k] >= 0) return rises[k];
    const a = k / SKY * 2 * Math.PI, x = Math.cos(a), z = Math.sin(a), eye = g + 25; let v = 0;
    for (let t = h.r + 60; t < 1500; t *= 1.25) { const y = i.ground(h.x + x * t, h.z + z * t); if (y !== null) v = Math.max(v, (y - eye) / t); }
    const compass = Math.atan2(x, -z) / DEG; // (x is east, z south)
    for (const q of i.ranges ?? []) { const span = ((q.to - q.from) % 360 + 360) % 360 || 360, on = ((compass - q.from) % 360 + 360) % 360; if (on > span) continue;
      const w = on / span * (q.profile.length - 1), n = Math.floor(w); v = Math.max(v, q.h / q.d * (q.profile.length ? q.profile[n] + ((q.profile[n + 1] ?? q.profile[n]) - q.profile[n]) * (w - n) : 1)); }
    return rises[k] = v;
  };
  // one view, judged on a grid so many cells high, by so many of the things
  // the picture's shape, and how far off the heart is about as wide as it (upright, where it would be a speck, less)
  let aspect = 1, wide = half, base = 14; const shape = (a: number) => { aspect = a; wide = half * a; base = Math.max(14, Math.min(a < 1 ? 62 : 110, Math.max(h.r / wide, tall * 1.5, h.r * 1.1))); };
  const judge = (up: number, far: number, b: number, rows: number, n: number, coarse = false): Judged | null => {
    const cols = Math.max(Math.round(rows / 2), Math.min(Math.round(rows * 5 / 3), Math.round(rows * aspect))), cells = cols * rows, depth = new Float32Array(cells).fill(Infinity), owner = new Int32Array(cells).fill(-1);
    // (from the south-west first, the side worlds were always first seen from: of equals the earlier stays)
    const bearing = Math.atan2(1.1, -.9) + b * 2 * Math.PI / BEARINGS, cb = Math.cos(bearing), sb = Math.sin(bearing);
    // the heart across the picture; upright, where it would be a speck, its middle; and the tallest of it under the top edge
    const dist = far * base, flat = dist * Math.cos(up * DEG);
    const ex = h.x + cb * flat, ez = h.z + sb * flat, ground = i.ground(ex, ez); if (ground === null) return null;
    let low = ground + 5 + grown(ex, ez); for (const s of near) if (Math.hypot(ex - s.x, ez - s.z) < Math.hypot(s.a, s.b) + 5) low = Math.max(low, s.y1 + 4);
    const ey = Math.max(g + 1.5 + dist * Math.sin(up * DEG), low), steep = Math.atan2(ey - g - 1.5, flat), pitch = Math.min(steep * .85, DOWN * DEG);
    if (steep > 50 * DEG) return null;
    let hidden = false; for (let k = .1; k < .95 && !hidden; k += .1) { const x = ex + (h.x - ex) * k, z = ez + (h.z - ez) * k, y = i.ground(x, z); hidden = y !== null && y + (k < .75 ? grown(x, z) : 0) > ey + (g + 3 - ey) * k; } if (hidden) return null;
    // the boxes on the grid: right, up and forward of the lens
    const cp = Math.cos(pitch), sp = Math.sin(pitch), fx = -cb, fz = -sb, rx = -fz, rz = fx;
    const whole = new Float64Array(n), seen = new Float64Array(n); let front = 0, cut = 0;
    for (let k = 0; k < n; k++) {
      const s = near[k]; let u0 = Infinity, u1 = -Infinity, v0 = Infinity, v1 = -Infinity, d = Infinity, behind = false;
      for (let c = 0; c < 8 && !behind; c++) {
        const a = c & 1 ? s.a : -s.a, q = c & 2 ? s.b : -s.b, x = s.x + a * s.cos + q * s.sin - ex, z = s.z - a * s.sin + q * s.cos - ez, y = (c & 4 ? s.y1 : s.y0) - ey, f = x * fx + z * fz, w = f * cp - y * sp;
        if (w < 1) { behind = true; break; }
        const u = (x * rx + z * rz) / w / wide, v = (y * cp + f * sp) / w / half; u0 = Math.min(u0, u); u1 = Math.max(u1, u); v0 = Math.min(v0, v); v1 = Math.max(v1, v); d = Math.min(d, w);
      }
      if (behind) { if (mine[k]) cut += mine[k] / all; if (Math.hypot(s.x - ex, s.z - ez) < 25 && s.y1 > ey - 2) front += .2; continue; }
      whole[k] = Math.max(1e-6, (u1 - u0) * (v1 - v0)) * cells / 4;
      // (in a small place also what is out of the picture, and a little air round it)
      if (mine[k] && Math.max(-u0, u1, -v0, v1) > 1 - .06 * small) cut += mine[k] / all * Math.max(small * small, u1 < -1 || u0 > 1 || v1 < -1 || v0 > 1 ? 0 : Math.min(1, whole[k] / cells * 12));
      if (u1 < -1 || u0 > 1 || v1 < -1 || v0 > 1) continue;
      // (a house of the heart that the edge of the picture cuts through)
      const i0 = Math.max(0, Math.floor((u0 + 1) / 2 * cols)), i1 = Math.min(cols - 1, Math.floor((u1 + 1) / 2 * cols)), j0 = Math.max(0, Math.floor((v0 + 1) / 2 * rows)), j1 = Math.min(rows - 1, Math.floor((v1 + 1) / 2 * rows));
      for (let j = j0; j <= j1; j++) for (let q = i0; q <= i1; q++) { const c = j * cols + q; if (d < depth[c]) { depth[c] = d; owner[c] = k; } }
      if (whole[k] < 1) { seen[k] = .5; }
    }
    let built = 0, water = 0, bare = 0, behind = 0, lake = 0;
    for (let j = 0; j < rows; j++) for (let q = 0; q < cols; q++) {
      const c = j * cols + q, k = owner[c];
      if (k >= 0) { seen[k]++; if (near[k].weight) built++; if (depth[c] > dist + h.r) behind++; if (depth[c] < dist * .45 && depth[c] < dist - h.r * .7) front += 1 / cells; continue; }
      const v = ((j + .5) / rows * 2 - 1) * half, drop = sp - v * cp; if (drop <= .01) continue; // (the sky)
      const t = (ey - g) / drop, u = ((q + .5) / cols * 2 - 1) * wide, f = cp + v * sp; if (t > 900) continue;
      const x = ex + (fx * f + rx * u) * t, z = ez + (fz * f + rz * u) * t;
      if (coarse ? pool(Math.floor(x / 24) * 24 + 12, Math.floor(z / 24) * 24 + 12) : pool(x, z)) { if (t * Math.hypot(f, u) > dist * Math.cos(pitch) + h.r) lake++; else water++; } else if (!held.has(at(x, z))) bare++;
    }
    let heart = 0; for (let k = 0; k < n; k++) if (mine[k]) heart += mine[k] * Math.min(1, seen[k] / Math.max(1, whole[k])) / all;
    // (lit windows and lamps in it, day and night alike: of two views as good, the one that is no dark picture at night)
    let lights = 0; for (let k = 0; k < n; k++) if (near[k].lit) lights += Math.min(1, seen[k] / Math.max(1, whole[k]));
    let middle = 0; if (mark >= 0 && mark < n && seen[mark]) { const s = near[mark], x = s.x - ex, z = s.z - ez, w = x * fx + z * fz; middle = Math.max(0, 1 - Math.abs((x * rx + z * rz) / w / wide) / .8) * Math.min(1, seen[mark] / Math.max(1, whole[mark])); }
    // what is behind it: houses farther on, water, hills; a flat horizon is the emptiest
    let hills = 0; for (let q = 0; q < 9; q++) { const u = (q - 4) / 4 * wide; hills += Math.min(1, Math.max(0, rise(fx * cp + rx * u, fz * cp + rz * u) - .008) / .03) / 9; }
    const back = Math.min(1, behind / cells / .1 * .6 + lake / cells / .08 * .7 + hills);
    const W = (water + lake * .3) / cells, B = bare / cells, F = built / cells;
    // (the sun is low in the east or the west alone: a view that looks that way has it in the lens for an hour a day)
    const sun = Math.max(0, Math.abs(fx) - .85) / .15;
    const score = 3 * heart + 1.6 * Math.min(1, F / .35) + .6 * middle + 1.3 * back + .5 * Math.min(1, lights / 8) - 1.4 * W - 1 * B - 4 * Math.min(1, front) - (2 + 4 * small * small) * cut - .25 * sun - .25 * (far - 1);
    return { score, bearing: b, up, heart, built: F, bare: B, water: (water + lake) / cells, back, cut, front, view: { id: HEART, label: 'The heart of the world', p: [ex, ey, ez], target: [ex + fx * cp * dist, ey - sp * dist, ez + fz * cp * dist] } };
  };
  // (all of them roughly, then the best of them closely)
  type Rough = Judged & { far: number };
  const best = (l: Rough[]) => l.sort((a, b) => b.score - a.score || a.bearing - b.bearing || a.up - b.up || a.far - b.far);
  // (coarse: water, the dearest to ask for, is asked for every 24 m in the rough round)
  const from = (fars: readonly number[], closely?: number, coarse = false): Rough[] => {
    const rough: Rough[] = [], close: Rough[] = [];
    for (const up of UPS) for (const far of fars) for (let b = 0; b < BEARINGS; b++) { const v = judge(up, far, b, 12, Math.min(near.length, 90), coarse); if (v) rough.push({ ...v, far }); }
    for (const c of best(rough).slice(0, closely)) { const v = judge(c.up, c.far, c.bearing, 24, near.length); if (v) close.push({ ...v, far: c.far }); }
    return best(close);
  };
  const own = i.aspect > 0 ? i.aspect : 1, closely = i.all ? undefined : CLOSELY; shape(own);
  let views = from(FAR, closely);
  if (aspect < 1 && views.length && views[0].heart < ENOUGH) {
    shape(WINDOW); const across = from(FAR, 4, true)[0], most = across ? across.far * base * BACK : 0; shape(own);
    // (at the farthest first: mostly that is not enough yet, and it is the answer)
    const at = (far: number) => { const back = from([far], closely, true); return back.length && back[0].heart > views[0].heart ? back : null; }, last = most / base, end = last > views[0].far + .01 ? at(last) : null;
    if (end) { let found = end; if (end[0].heart > ENOUGH) for (let far = views[0].far * STEP; far < last - .01; far *= STEP) { const back = at(far); if (back && back[0].heart >= ENOUGH) { found = back; break; } } views = found; }
  }
  return views;
}
/** The view a world opens on, or null: next to nothing is built there. */
export const heartView = (i: HeartIn): HeartView | null => heartViews(i)[0]?.view ?? null;

/** #12120: the views of the part of a world where its Souls live, for Broadcast: null where that is no question (one settlement, none lived in or all of
 *  them): there it finds its views itself. The heart from another side than
 *  the page opens on, then the spots with the most built round them, SPOT_APART m from each other at the least, each looked at
 *  as the heart is, from nearer. One view a step: each takes a few ms. */
export function* homeViews(i: HeartIn): Generator<void, HeartView[] | null> {
  const { places, towns, lived, first } = settled(inOrder(i.stands.filter(s => s.weight >= LIGHTEST)), i.arrival, i.souls ?? []);
  if (!lived.size || places.slice(0, towns).every(p => lived.has(p) || p === first)) return null; // (a lone hut far off is no other settlement)
  const home = inOrder([...new Set([first, ...lived])].flat()), out: HeartView[] = [], had: Vec3[] = [], h = heartOf(i.stands, i.arrival, i.souls); if (!h) return null;
  const add = (v: HeartView | undefined, id: string, label: string, reach?: number) => { if (v) out.push({ ...v, id, label, ...(reach ? { reach } : {}) }); };
  const sides = heartViews(i, h), turn = (v: Judged) => Math.abs((v.bearing - sides[0].bearing + 1.5 * BEARINGS) % BEARINGS - BEARINGS / 2);
  add(sides.find(v => turn(v) * 360 / BEARINGS >= OTHER_SIDE)?.view, 'home:heart', 'The heart of the world'); yield;
  // (`home` is in the order of x: only what stands within three SPOTs counts)
  let from = 0; const full = home.map(s => { while (home[from].x < s.x - 3 * SPOT) from++; let n = 0; for (let k = from; k < home.length && home[k].x <= s.x + 3 * SPOT; k++) n += home[k].weight * Math.exp(-((home[k].x - s.x) ** 2 + (home[k].z - s.z) ** 2) / (2 * SPOT * SPOT)); return n; }), order = home.map((_, k) => k).sort((a, b) => full[b] - full[a] || a - b);
  for (const k of order) {
    const s = home[k]; if (out.length >= HOME_MOST || full[k] < full[order[0]] * SPOT_LEAST) break;
    if (had.some(p => Math.hypot(p[0] - s.x, p[2] - s.z) < SPOT_APART)) continue;
    had.push([s.x, 0, s.z]); const reach = Math.hypot(s.a, s.b), r = Math.max(LEAST, Math.min(SPOT, reach));
    add(heartViews(i, { x: s.x, z: s.z, r })[0]?.view, `home:${Math.round(s.x)},${Math.round(s.z)}`, 'Built place', reach); yield;
  }
  return out.length > 1 ? out : null;
}
/** How far round a spot counts (m), how far apart two are, how full one is beside the fullest at the least, how many views, and how far round the heart its other side is (°). */
const OTHER_SIDE = 75, SPOT = 14, SPOT_APART = 26, SPOT_LEAST = .12, HOME_MOST = 8;

/** #12119: the lit sights of a world at night: views of the places with the most light (`lights`: those that are on, [x, y, z, kind, scale]; one in a hand is no place), LIT_APART m from each
 *  other at the least, those where Souls live before any other. As `homeViews`, one view a step. */
export function* litViews(i: HeartIn, lights: readonly (readonly unknown[])[]): Generator<void, HeartView[]> {
  const { places, lived, first } = settled(inOrder(i.stands.filter(s => s.weight >= LIGHTEST)), i.arrival, i.souls ?? []), here = new Set<Stand>([...(lived.size ? lived : places), first].flat());
  // (what stands about, by squares; then the lights, those of one small square as one: a string has hundreds of bulbs. A step each)
  const G = PLACE_GAP, by = new Map<string, Stand[]>(), at = (x: number, z: number, g: number) => `${Math.floor(x / g)},${Math.floor(z / g)}`;
  for (const s of i.stands) if (s.weight >= LIGHTEST) { const k = at(s.x, s.z, G), l = by.get(k); if (l) l.push(s); else by.set(k, [s]); }
  yield;
  const near = (x: number, z: number) => { let best: Stand | null = null, off = G; for (let a = -G; a <= G; a += G) for (let b = -G; b <= G; b += G) for (const s of by.get(at(x + a, z + b, G)) ?? []) { const d = Math.hypot(s.x - x, s.z - z); if (d < off) { off = d; best = s; } } return !!best && here.has(best); };
  const lit = new Map<string, { x: number; z: number; w: number }>();
  for (const l of lights) if (l[3] !== 'portable') { const x = l[0] as number, z = l[2] as number, w = Math.max(.2, Math.min(2, Number(l[4]) || 1)), k = at(x, z, LIT_ROUND / 2), had = lit.get(k); if (had) { had.x += (x - had.x) * w / (had.w + w); had.z += (z - had.z) * w / (had.w + w); had.w += w; } else lit.set(k, { x, z, w }); }
  const on = [...lit.values()].filter(l => near(l.x, l.z)).sort((a, b) => a.x - b.x || a.z - b.z);
  yield;
  let from = 0; const full = on.map(l => { while (on[from].x < l.x - 3 * LIT_ROUND) from++; let n = 0; for (let k = from; k < on.length && on[k].x <= l.x + 3 * LIT_ROUND; k++) n += on[k].w * Math.exp(-((on[k].x - l.x) ** 2 + (on[k].z - l.z) ** 2) / (2 * LIT_ROUND * LIT_ROUND)); return n; });
  const order = on.map((_, k) => k).sort((a, b) => full[b] - full[a] || a - b), out: HeartView[] = [], had: { x: number; z: number }[] = [];
  yield;
  for (const k of order) {
    const l = on[k]; if (out.length >= LIT_MOST) break;
    if (had.some(p => Math.hypot(p.x - l.x, p.z - l.z) < LIT_APART)) continue;
    had.push(l); const v = heartViews({ ...i, stands: i.stands.filter(s => Math.hypot(s.x - l.x, s.z - l.z) < LIT_SEES) }, { x: l.x, z: l.z, r: SPOT })[0]?.view; if (v) out.push({ ...v, id: `lit:${Math.round(l.x)},${Math.round(l.z)}`, label: 'Lit place' }); yield;
  }
  return out;
}
/** How far round a light others count with it (m), how far apart two sights are, how many there are, and how far off a thing counts in the picture of one. */
const LIT_ROUND = 8, LIT_APART = 30, LIT_MOST = 12, LIT_SEES = 120;
