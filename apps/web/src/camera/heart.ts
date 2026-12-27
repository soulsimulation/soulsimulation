// #11376: the one picture a world opens on: a view from above of its heart, where the most is built.
// 1. What stands (`standsOf`): a box for each thing as large as a hut or a post, how much it counts for, whether it was
//    built or has grown. A thing somebody can carry is none of it: the view stays when a chair is moved.
// 2. The heart (`heartOf`): the spot with the most built within NEAR m of it, lamps counting too, and how far round it
//    reaches. Never the middle between two places: it is looked for where things stand, not between them. Souls may say
//    which of two places it is, never the side it is seen from.
// 3. The view (`heartView`): BEARINGS sides, a few heights and distances, each drawn as boxes on a small grid and judged by
//    how much of the heart is to be seen, how full the picture is, water and bare ground, what stands large in front,
//    what lies behind. The horizon stands in the upper part of every one of them.
// Numbers in, numbers out, no clock and no chance: the same world gives the same view, by day and by night.

export type Vec3 = [number, number, number];
/** One thing that stands: its box on the ground, its foot and top, what it counts for (0: it only stands in the way). */
export type Stand = { x0: number; z0: number; x1: number; z1: number; y0: number; y1: number; weight: number };
export type Heart = { x: number; z: number; r: number };
export type HeartIn = {
  stands: readonly Stand[];
  ground: (x: number, z: number) => number | null;
  /** Whether there is water at a point. */
  water?: (x: number, z: number) => boolean;
  souls?: readonly { x: number; z: number }[];
  /** Width over height, at a 45° vertical field of view. */
  aspect: number;
};
export type HeartView = { id: string; label: string; p: Vec3; target: Vec3 };
export type Judged = { view: HeartView; score: number; bearing: number; up: number; heart: number; built: number; bare: number; water: number; front: number };

/** Its id among Broadcast's views. */
export const HEART = 'world:heart';
const DEG = Math.PI / 180;
/** How far round a spot things count as standing about it (m). */
const NEAR = 34;
/** The heart reaches at least and at most this far round its middle (m). */
const LEAST = 9, MOST = 42;
const BEARINGS = 24, UPS = [15, 21, 28] as const, FAR = [1, 1.3] as const;
/** The camera looks at most this far down (°), so the horizon stands in the upper part of the picture (half of it is 22.5°). */
const DOWN = 17;
/** What is judged stands within this of the heart (m), and is no more than so many things. */
const REACH = 170, THINGS = 240;
/** Things this light are props: no part of the picture that is judged. */
const LIGHTEST = 1.4;

type Def = { components: object; tags?: readonly string[]; size?: { box?: readonly number[] } };
type Thing = { id: string; def: string; in: { parent: string }; state?: Record<string, unknown> };
type Obb = { c: readonly number[]; half: readonly number[]; y0: number; y1: number };
/** What stands on the ground of a page's world model. */
export function standsOf<E extends Thing, D extends Def>(m: { entities: ReadonlyMap<string, E>; resolvedDef(ref: string): D | undefined; footprint(e: E): readonly Obb[]; worldPose(e: E): { x: number; y: number; z: number; s: number } }): Stand[] {
  const out: Stand[] = [];
  for (const e of m.entities.values()) if (e.in.parent === 'world') try {
    const d = m.resolvedDef(e.def); if (!d || 'landform' in d.components) continue;
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    for (const b of m.footprint(e)) {
      const r = Math.min(Math.hypot(b.half[0], b.half[1]), 1.2 * Math.max(b.half[0], b.half[1]));
      x0 = Math.min(x0, b.c[0] - r); x1 = Math.max(x1, b.c[0] + r); z0 = Math.min(z0, b.c[1] - r); z1 = Math.max(z1, b.c[1] + r); y0 = Math.min(y0, b.y0); y1 = Math.max(y1, b.y1);
    }
    if (!(y1 - y0 >= 1.5)) continue; // (a rug, a path, a bench: nothing a picture is of)
    const grown = !!d.tags?.includes('plant'), box = d.size?.box, lit = e.state?.on !== false && e.state?.lit !== false && ('light' in d.components || 'lights' in d.components);
    if (box?.length === 3) { // (a crown or a roof is wider and higher than the walls and trunks one walks into)
      const { x, y, z, s } = m.worldPose(e), half = Math.max(box[0], box[2]) * s / 2; y1 = Math.max(y1, y + box[1] * s);
      if (grown) { x0 = Math.min(x0, x - half * .8); x1 = Math.max(x1, x + half * .8); z0 = Math.min(z0, z - half * .8); z1 = Math.max(z1, z + half * .8); }
    }
    out.push({ x0, z0, x1, z1, y0, y1, weight: grown ? 0 : Math.min(16, Math.sqrt((x1 - x0) * (z1 - z0))) * Math.min(1, (y1 - y0) / 3) + (lit ? 1.5 : 0) });
  } catch { /* no footprint to work out: it is not seen here */ }
  return out;
}

const midX = (s: Stand) => (s.x0 + s.x1) / 2, midZ = (s: Stand) => (s.z0 + s.z1) / 2;
/** Where the most is built, or null: nothing is. */
export function heartOf(stands: readonly Stand[], souls: HeartIn['souls'] = []): Heart | null {
  const built = stands.filter(s => s.weight >= LIGHTEST && s.x1 - s.x0 < 200 && s.z1 - s.z0 < 200); if (!built.length) return null;
  const cells = new Map<string, Stand[]>(), key = (x: number, z: number) => `${Math.floor(x / (2 * NEAR))},${Math.floor(z / (2 * NEAR))}`;
  for (const s of built) { const k = key(midX(s), midZ(s)), l = cells.get(k); if (l) l.push(s); else cells.set(k, [s]); }
  const about = (x: number, z: number) => { const l: Stand[] = []; for (const i of [-1, 0, 1]) for (const j of [-1, 0, 1]) { const c = cells.get(key(x + i * 2 * NEAR, z + j * 2 * NEAR)); if (c) l.push(...c); } return l; };
  const share = (x: number, z: number, px: number, pz: number) => Math.exp(-((px - x) ** 2 + (pz - z) ** 2) / (2 * NEAR * NEAR));
  let best: Stand | null = null, most = 0;
  for (const s of built) {
    const x = midX(s), z = midZ(s); let n = 0;
    for (const o of about(x, z)) n += o.weight * share(x, z, midX(o), midZ(o));
    for (const b of souls) n += 2 * share(x, z, b.x, b.z);
    if (n > most * (1 + 1e-9)) { most = n; best = s; }
  }
  // (its middle: that of what stands about it, looked for from there a few times)
  let x = midX(best!), z = midZ(best!);
  for (let k = 0; k < 4; k++) { let a = 0, b = 0, w = 0; for (const o of about(x, z)) { const v = o.weight * share(x, z, midX(o), midZ(o)) ** 2; a += v * midX(o); b += v * midZ(o); w += v; } x = a / w; z = b / w; }
  const reach = about(x, z).map(o => ({ d: Math.hypot(midX(o) - x, midZ(o) - z) + Math.min(o.x1 - o.x0, o.z1 - o.z0) / 2, w: o.weight * share(x, z, midX(o), midZ(o)) })).sort((a, b) => a.d - b.d);
  let left = .8 * reach.reduce((a, q) => a + q.w, 0), r = LEAST; for (const q of reach) { r = q.d; if ((left -= q.w) <= 0) break; }
  return { x, z, r: Math.min(MOST, Math.max(LEAST, r)) };
}

/** Every side, height and distance of the heart that has a clear place for the camera, judged, best first. */
export function heartViews(i: HeartIn, h = heartOf(i.stands, i.souls)): Judged[] {
  if (!h) return [];
  const aspect = i.aspect > 0 ? i.aspect : 1, half = Math.tan(22.5 * DEG), wide = half * aspect, g = i.ground(h.x, h.z) ?? 0;
  const cols = Math.max(12, Math.min(40, Math.round(24 * aspect))), rows = 24, cells = cols * rows, depth = new Float32Array(cells), owner = new Int32Array(cells);
  // (what is near enough to be in the picture; of very many the largest)
  const large = (s: Stand) => (s.x1 - s.x0 + s.z1 - s.z0) * (s.y1 - s.y0);
  let near = i.stands.filter(s => (s.weight >= LIGHTEST || s.weight === 0) && Math.hypot(midX(s) - h.x, midZ(s) - h.z) < REACH && s.x1 - s.x0 < 200 && s.z1 - s.z0 < 200);
  if (near.length > THINGS) near = near.map((s, k) => ({ s, k, l: large(s) })).sort((a, b) => b.l - a.l || a.k - b.k).slice(0, THINGS).map(q => q.s);
  const mine = near.map(s => s.weight >= LIGHTEST && Math.hypot(midX(s) - h.x, midZ(s) - h.z) <= h.r + 6 ? s.weight : 0), all = mine.reduce((a, b) => a + b, 0) || 1;
  // (ground with something standing within a few metres is no bare ground)
  const held = new Set<number>(), at = (x: number, z: number) => (Math.floor(x / 8) + 4096) * 8192 + Math.floor(z / 8) + 4096;
  for (const s of near) for (let x = s.x0 - 8; x <= s.x1 + 8; x += 8) for (let z = s.z0 - 8; z <= s.z1 + 8; z += 8) held.add(at(x, z));
  // (water is asked for once for each spot of the ground)
  const wet = new Map<number, boolean>(), pool = (x: number, z: number) => { const k = at(x, z); let v = wet.get(k); if (v === undefined) wet.set(k, v = !!i.water?.(x, z)); return v; };
  // (what stands out: the thing most seen from afar)
  let mark = -1, stout = 0; near.forEach((s, k) => { const v = mine[k] * (s.y1 - s.y0); if (v > stout) { stout = v; mark = k; } });
  const tall = near.reduce((a, s, k) => mine[k] ? Math.max(a, s.y1 - g) : a, 0);
  const out: Judged[] = [];
  for (const up of UPS) for (const far of FAR) for (let b = 0; b < BEARINGS; b++) {
    // (from the south-west first, the side worlds were always first seen from: of equals the earlier stays)
    const bearing = Math.atan2(1.1, -.9) + b * 2 * Math.PI / BEARINGS, cb = Math.cos(bearing), sb = Math.sin(bearing);
    // the heart across the picture; upright, where it would be a speck, its middle; and the tallest of it under the top edge
    const across = h.r / wide, dist = far * Math.max(14, Math.min(aspect < 1 ? 62 : 90, Math.max(across, tall * 1.5, h.r * 1.1))), flat = dist * Math.cos(up * DEG);
    const ex = h.x + cb * flat, ez = h.z + sb * flat, ground = i.ground(ex, ez); if (ground === null) continue;
    let low = ground + 5; for (const s of near) if (ex > s.x0 - 5 && ex < s.x1 + 5 && ez > s.z0 - 5 && ez < s.z1 + 5) low = Math.max(low, s.y1 + 4);
    const ey = Math.max(g + 1.5 + dist * Math.sin(up * DEG), low), steep = Math.atan2(ey - g - 1.5, flat), pitch = Math.min(steep * .85, DOWN * DEG);
    if (steep > 45 * DEG) continue;
    let hidden = false; for (let k = .1; k < .95 && !hidden; k += .1) { const y = i.ground(ex + (h.x - ex) * k, ez + (h.z - ez) * k); hidden = y !== null && y > ey + (g + 3 - ey) * k; } if (hidden) continue;
    // the boxes on the grid: right, up and forward of the lens
    const cp = Math.cos(pitch), sp = Math.sin(pitch), fx = -cb, fz = -sb, rx = -fz, rz = fx;
    depth.fill(Infinity); owner.fill(-1); const whole = new Float64Array(near.length), seen = new Float64Array(near.length); let front = 0;
    for (let k = 0; k < near.length; k++) {
      const s = near[k]; let u0 = Infinity, u1 = -Infinity, v0 = Infinity, v1 = -Infinity, d = Infinity, behind = false;
      for (let c = 0; c < 8 && !behind; c++) {
        const x = (c & 1 ? s.x1 : s.x0) - ex, z = (c & 2 ? s.z1 : s.z0) - ez, y = (c & 4 ? s.y1 : s.y0) - ey, f = x * fx + z * fz, w = f * cp - y * sp;
        if (w < 1) { behind = true; break; }
        const u = (x * rx + z * rz) / w / wide, v = (y * cp + f * sp) / w / half; u0 = Math.min(u0, u); u1 = Math.max(u1, u); v0 = Math.min(v0, v); v1 = Math.max(v1, v); d = Math.min(d, w);
      }
      if (behind) { if (Math.hypot(midX(s) - ex, midZ(s) - ez) < 25 && s.y1 > ey - 2) front += .2; continue; }
      whole[k] = Math.max(1e-6, (u1 - u0) * (v1 - v0)) * cells / 4;
      if (u1 < -1 || u0 > 1 || v1 < -1 || v0 > 1) continue;
      const i0 = Math.max(0, Math.floor((u0 + 1) / 2 * cols)), i1 = Math.min(cols - 1, Math.floor((u1 + 1) / 2 * cols)), j0 = Math.max(0, Math.floor((v0 + 1) / 2 * rows)), j1 = Math.min(rows - 1, Math.floor((v1 + 1) / 2 * rows));
      for (let j = j0; j <= j1; j++) for (let q = i0; q <= i1; q++) { const c = j * cols + q; if (d < depth[c]) { depth[c] = d; owner[c] = k; } }
      if (whole[k] < 1) { seen[k] = .5; }
    }
    let built = 0, water = 0, bare = 0, behind = 0;
    for (let j = 0; j < rows; j++) for (let q = 0; q < cols; q++) {
      const c = j * cols + q, k = owner[c];
      if (k >= 0) { seen[k]++; if (near[k].weight) built++; if (depth[c] > dist + h.r) behind++; if (depth[c] < dist * .45 && depth[c] < dist - h.r * .7) front += 1 / cells; continue; }
      const v = ((j + .5) / rows * 2 - 1) * half, drop = sp - v * cp; if (drop <= .01) continue; // (the sky)
      const t = (ey - g) / drop, u = ((q + .5) / cols * 2 - 1) * wide, f = cp + v * sp; if (t > 900) continue;
      const x = ex + (fx * f + rx * u) * t, z = ez + (fz * f + rz * u) * t;
      if (pool(x, z)) water++; else if (!held.has(at(x, z))) bare++;
    }
    let heart = 0; for (let k = 0; k < near.length; k++) if (mine[k]) heart += mine[k] * Math.min(1, seen[k] / Math.max(1, whole[k])) / all;
    let middle = 0; if (mark >= 0 && seen[mark]) { const s = near[mark], x = midX(s) - ex, z = midZ(s) - ez, w = x * fx + z * fz; middle = Math.max(0, 1 - Math.abs((x * rx + z * rz) / w / wide) / .8) * Math.min(1, seen[mark] / Math.max(1, whole[mark])); }
    const W = water / cells, B = bare / cells, F = built / cells;
    // (the sun is low in the east or the west alone: a view that looks that way has it in the lens for an hour a day)
    const sun = Math.max(0, Math.abs(fx) - .85) / .15;
    const score = 3 * heart + 1.6 * Math.min(1, F / .35) + .6 * middle + .5 * Math.min(1, behind / cells / .1) - 1.4 * W - 1 * B - 4 * Math.min(1, front) - .25 * sun - (far > 1 ? .1 : 0);
    out.push({ score, bearing: b, up, heart, built: F, bare: B, water: W, front, view: { id: HEART, label: 'The heart of the world', p: [ex, ey, ez], target: [ex + fx * cp * dist, ey - sp * dist, ez + fz * cp * dist] } });
  }
  return out.sort((a, b) => b.score - a.score || a.bearing - b.bearing);
}
/** The view a world opens on, or null: nothing is built there. */
export const heartView = (i: HeartIn): HeartView | null => heartViews(i)[0]?.view ?? null;
