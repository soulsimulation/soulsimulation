// road/1 and path/1: roads as systems. Owner: L3. Spec <eden4>/29 WP3, 33 §2 row 6.
//   - the control path is smoothed (Catmull-Rom, ≈2 m) into the centre line every half shares;
//   - width, kerbs (decor), shoulders (a verge surface each side), material;
//   - grading: `prepareRoad` freezes a profile that keeps the slope under `maxGrade` (cut and fill,
//     approach embankments) into params.grade; physics turns it into a `channel` landform (mode set)
//     so the ground itself is graded and the road drapes on it (ground is the only height source);
//   - auto-bridges: where the centre line crosses water, prepare records spans; physics leaves the
//     ground alone there (channel strength 0) and emits bridge deck surfaces at absolute heights;
//   - intersections are a viewer matter (same-priority surfaces merge; kerbs and markings stop at
//     another road's ribbon; a junction patch rounds the corners).
import { n } from './geom.ts';
import { arcLengths, band, hyp, movingAverage, pathSig, round2, smoothPath, subPath, valueAt, type AbsOBB, type AbsSurface, type TerrainQuery } from './terrain-query.ts';
import type { Baked, Generator, Shape, Vec2 } from './types.ts';
import { bounds2, boxOfBounds } from './geom.ts';
import type { Value } from './fields.ts';

export type Span = { from: number; to: number; y0: number; y1: number; rise: number };
export type Grade = { sig: string; h?: number[]; spans?: Span[]; maxGrade?: number; cut?: number; fill?: number };

const pathOf = (shape: Shape | undefined): Vec2[] => shape?.path ?? [[-5, 0], [5, 0]];
export const centreLine = (shape: Shape | undefined): Vec2[] => smoothPath(pathOf(shape), 2, 400);

/** The prepared grade, if it was computed for this exact path; else null (stale or never prepared). */
export function gradeOf(params: Record<string, Value>, shape: Shape | undefined): Grade | null {
  const g = params.grade as Grade | null | undefined;
  if (!g || typeof g !== 'object' || g.sig !== pathSig(pathOf(shape))) return null;
  return g;
}

/** Deck height along a span at arc length q (parabolic arch over the straight line between abutments). */
export function deckAt(sp: Span, q: number): number { const u = (q - sp.from) / Math.max(1e-6, sp.to - sp.from); return sp.y0 + (sp.y1 - sp.y0) * u + sp.rise * 4 * u * (1 - u); }

function roadPhysics(params: Record<string, Value>, shape: Shape | undefined, defaults: { width: number; material: string; tag: string }, c = centreLine(shape)): Baked {
  const w = n(params.width, defaults.width), sh = n(params.shoulder, defaults.tag === 'road' ? 0.6 : 0), mat = String(params.material ?? defaults.material);
  const s = arcLengths(c), total = s[s.length - 1];
  const grade = gradeOf(params, shape), spans = grade?.spans ?? [];
  const inSpan = (q: number) => spans.find((sp) => q >= sp.from && q <= sp.to);
  const surfaces: AbsSurface[] = [], colliders: AbsOBB[] = [], notes: string[] = [];
  // ground runs between spans
  let cur = 0;
  const runs: [number, number][] = [];
  for (const sp of [...spans].sort((a, b) => a.from - b.from)) { if (sp.from > cur + 0.5) runs.push([cur, sp.from]); cur = Math.max(cur, sp.to); }
  if (total > cur + 0.5) runs.push([cur, total]);
  for (const [a, b] of runs) {
    const sub = a === 0 && b === total ? c : subPath(c, s, a, b);
    surfaces.push({ level: 0, y: 0.04, polygon: band(sub, w / 2, -w / 2), material: mat, tag: defaults.tag });
    if (sh > 0) { surfaces.push({ level: 0, y: 0.02, polygon: band(sub, w / 2 + sh, w / 2), material: 'gravel', tag: 'shoulder' }, { level: 0, y: 0.02, polygon: band(sub, -w / 2, -w / 2 - sh), material: 'gravel', tag: 'shoulder' }); }
  }
  // bridge decks: 2 m quads at absolute heights, rails as absolute colliders
  for (const sp of spans) {
    const steps = Math.max(1, Math.ceil((sp.to - sp.from) / 2));
    for (let k = 0; k < steps; k++) {
      const q0 = sp.from + ((sp.to - sp.from) * k) / steps, q1 = sp.from + ((sp.to - sp.from) * (k + 1)) / steps;
      const seg = subPath(c, s, q0, q1), y = (deckAt(sp, q0) + deckAt(sp, q1)) / 2;
      surfaces.push({ level: 0, y, polygon: band([seg[0], seg[seg.length - 1]], w / 2, -w / 2), material: mat === 'asphalt' ? 'stone' : mat === 'cobble' ? 'stone' : 'wood', tag: 'bridge', abs: true });
      const [a, b] = [seg[0], seg[seg.length - 1]], dx = b[0] - a[0], dz = b[1] - a[1], len = hyp(dx, dz) || 1, yaw = Math.atan2(-dz / len, dx / len);
      for (const side of [1, -1]) colliders.push({ c: [(a[0] + b[0]) / 2 - (dz / len) * side * (w / 2 + 0.1), (a[1] + b[1]) / 2 + (dx / len) * side * (w / 2 + 0.1)], half: [len / 2, 0.08], yaw, y0: y, y1: y + 1.0, tag: 'rail', abs: true });
    }
    notes.push(`bridge ${sp.from.toFixed(0)}–${sp.to.toFixed(0)} m, deck ${sp.y0.toFixed(1)}→${sp.y1.toFixed(1)} m`);
  }
  let landform: Baked['landform'];
  const maxGrade = n(params.maxGrade, 0.08);
  if (grade?.h && grade.h.length === c.length && maxGrade > 0) {
    const strength = c.map((_, i) => (inSpan(s[i]) ? 0 : 1));
    // soften the strength at abutments so embankments meet the bank, not a cliff
    landform = { kind: 'channel', path: c, levels: grade.h, w: w / 2 + sh + 0.3, edge: Math.min(24, Math.max(3, w * 0.7, 1.6 * Math.max(grade.cut ?? 0, grade.fill ?? 0))), mode: 'set', strength };
    notes.push(`graded to ≤ ${(100 * (grade.maxGrade ?? maxGrade)).toFixed(1)} % (cut ${(grade.cut ?? 0).toFixed(1)} m, fill ${(grade.fill ?? 0).toFixed(1)} m)`);
  } else if (maxGrade > 0 && params.grade) notes.push('grade is stale for this path: run prepareRoad again');
  const bb = bounds2(band(c, w / 2 + sh, -w / 2 - sh));
  return { box: boxOfBounds(bb, 0.2), colliders, surfaces, slots: [], ...(landform ? { landform } : {}), tris: c.length * (defaults.tag === 'road' ? 16 : 6) + spans.length * 400, notes };
}

export const roadGen: Generator = {
  id: 'road/1', form: 'path', owner: 'L3', doc: 'A road along a spline: width, material, kerbs, shoulders; follows and grades the terrain (prepareRoad); auto-bridges water.',
  params: {
    width: { type: 'number', min: 2, max: 30, default: 6 }, material: { type: 'enum', values: ['asphalt', 'cobble', 'gravel', 'dirt', 'sand'], default: 'cobble' },
    kerb: { type: 'bool', default: true }, shoulder: { type: 'number', min: 0, max: 4, default: 0.6 },
    maxGrade: { type: 'number', min: 0, max: 0.2, default: 0.08, doc: 'carve/fill to keep slope below this (0 = follow terrain)' },
    autoBridge: { type: 'bool', default: true }, lines: { type: 'bool', default: false },
    color: { type: 'color', doc: "the surface's own colour instead of its material's" }, wear: { type: 'number', min: 0, max: 1, default: 0, doc: "how worn it is: 0 new, 1 ragged at its edges, with the ground's own sand and dust drifted over it (asphalt, gravel, dirt, sand)" },
    middle: { type: 'color', doc: "the middle line's colour, where lines are drawn (default: white)" },
    surface: { type: 'bool', default: true, doc: 'false: only a line to go along; nothing is drawn, and the ground or the road under it shows' },
    drive: { type: 'enum', values: ['no', 'both', 'along'], default: 'no', doc: 'a road that driven things keep to: both: in both directions, each on its own side; along: only as its line runs' },
    side: { type: 'enum', values: ['right', 'left'], default: 'right', doc: 'which side of it a driven thing keeps to' },
    grade: { type: 'json', doc: 'frozen by prepareRoad: {sig, h[], spans[]} — profile per centre-line point and bridge spans' },
  },
  physics({ params, shape }) { return roadPhysics(params, shape, { width: 6, material: 'cobble', tag: 'road' }); },
};
export const footpathGen: Generator = {
  id: 'path/1', form: 'path', owner: 'L3', doc: 'A footpath: narrow, follows the terrain, gravel, dirt, cobble, stone flags or a boardwalk; bridges water like a road.',
  params: {
    width: { type: 'number', min: 0.5, max: 6, default: 1.6 }, material: { type: 'enum', values: ['gravel', 'dirt', 'cobble', 'stone', 'wood'], default: 'gravel' },
    edging: { type: 'bool', default: false }, maxGrade: { type: 'number', min: 0, max: 0.3, default: 0 }, autoBridge: { type: 'bool', default: true },
    grade: { type: 'json', doc: 'frozen by prepareRoad' },
  },
  physics({ params, shape }) { return roadPhysics(params, shape, { width: 1.6, material: 'gravel', tag: 'path' }); },
};

/** A railway's bed, how steep it may be and how wide its bends are, metres and rise over run: `core-rail-track`'s bed and bend, and a slope a train climbs. */
export const RAILWAY = { width: 2.8, maxGrade: 0.03, bend: 24 };
/**
 * A railway's middle line: its drawn points themselves, straight between them, and at each a circle of `bend` metres that
 * touches both straights (a smaller one where they are too short for it). A train runs on exactly this: the engine rounds a
 * drawn way so for whatever hauls others (`sim/src/courses/lines.rs`, `rounded`). A path that comes back to its beginning is
 * one loop. Points at most `step` apart on a straight and 2 m in a bend.
 */
export function railLine(path: Vec2[], bend = RAILWAY.bend, step = 6): Vec2[] {
  const p = path.filter((a, i) => i === 0 || hyp(a[0] - path[i - 1][0], a[1] - path[i - 1][1]) > 1e-3);
  if (p.length < 3) return p.length < 2 ? p.slice() : straight(p[0], p[1], step);
  const round = p.length > 3 && hyp(p[0][0] - p[p.length - 1][0], p[0][1] - p[p.length - 1][1]) < 0.5;
  if (round) p.pop();
  const n = p.length, pieces = round ? n : n - 1;
  const d = Array.from({ length: pieces }, (_, k): Vec2 => { const a = p[k], b = p[(k + 1) % n], l = hyp(b[0] - a[0], b[1] - a[1]); return [(b[0] - a[0]) / l, (b[1] - a[1]) / l]; });
  const far = d.map((_, k) => hyp(p[(k + 1) % n][0] - p[k][0], p[(k + 1) % n][1] - p[k][1]));
  // The turn at each point, and the tangent of half of it: how far before the point a circle of 1 m begins.
  const by = p.map((_, k) => { if (!round && (k === 0 || k === n - 1)) return 0; const a = d[(k + pieces - 1) % pieces], b = d[k]; return Math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]); });
  const slope = by.map((t) => Math.tan(Math.min(Math.abs(t), 3.1) / 2));
  const r = p.map((_, k) => {
    if (slope[k] < 1e-6) return 0;
    const fits = (piece: number, other: number) => far[piece] / (slope[k] + slope[other]);
    return Math.min(bend, fits((k + pieces - 1) % pieces, (k + n - 1) % n), fits(k % pieces, (k + 1) % n));
  });
  const out: Vec2[] = [];
  const to = (q: Vec2) => { const a = out[out.length - 1]; if (!a) out.push(q); else out.push(...straight(a, q, step).slice(1)); };
  for (let k = 0; k < n; k++) {
    if (!r[k]) { to(p[k]); continue; }
    const a = d[(k + pieces - 1) % pieces], before = r[k] * slope[k], side = Math.sign(by[k]);
    const from: Vec2 = [p[k][0] - a[0] * before, p[k][1] - a[1] * before], mid: Vec2 = [from[0] - a[1] * r[k] * side, from[1] + a[0] * r[k] * side];
    to(from);
    const m = Math.max(1, Math.ceil((Math.abs(by[k]) * r[k]) / 2)), x = from[0] - mid[0], z = from[1] - mid[1];
    for (let j = 1; j <= m; j++) { const t = (by[k] * j) / m, co = Math.cos(t), si = Math.sin(t); out.push([mid[0] + x * co - z * si, mid[1] + x * si + z * co]); }
  }
  if (round) to(out[0]);
  return out;
}
function straight(a: Vec2, b: Vec2, step: number): Vec2[] {
  const l = hyp(b[0] - a[0], b[1] - a[1]), n = Math.max(1, Math.ceil(l / step - 1e-9));
  return l < 1e-6 ? [a] : Array.from({ length: n + 1 }, (_, k): Vec2 => (k === n ? b : [a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]));
}
export const railwayGen: Generator = {
  id: 'railway/1', form: 'path', owner: 'L3', doc: 'A railway along a path: straight between its points, a 24 m circle at each; a ballast bed level with the ground, sleepers and two rails; graded like a road, only flatter; bridges water.',
  params: {
    width: { type: 'number', min: 2.4, max: 6, default: RAILWAY.width, doc: 'the bed; the rails keep their gauge' },
    maxGrade: { type: 'number', min: 0, max: 0.1, default: RAILWAY.maxGrade, doc: 'carve/fill to keep slope below this (0 = follow terrain)' },
    autoBridge: { type: 'bool', default: true }, grade: { type: 'json', doc: 'frozen by prepareRoad' },
  },
  physics({ params, shape }) { return roadPhysics({ maxGrade: RAILWAY.maxGrade, ...params }, shape, { width: RAILWAY.width, material: 'gravel', tag: 'railway' }, railLine(pathOf(shape))); },
};

/**
 * Freeze a road's grade and bridges from the world it is placed in. Call before placing (the skill)
 * or from the compiler (patch requested). Returns params to merge: `{ grade }`.
 * Profile: the cross-section mean of the ground, a 24 m moving average, then forward/backward
 * passes that cap the slope at maxGrade; spans where the centre line is over water get a deck at
 * water + clearance and the approaches are re-capped (embankments).
 */
export function prepareRoad(q: TerrainQuery, path: Vec2[], params: Record<string, Value> = {}, c = centreLine({ path })): { grade: Grade } {
  const s = arcLengths(c), N = c.length;
  const w = n(params.width, 6), maxGrade = n(params.maxGrade, 0.08), auto = params.autoBridge !== false;
  const g = maxGrade * 0.95; // headroom for the centimetre rounding of the frozen profile
  const raw = c.map(([x, z], i) => {
    const a = c[Math.max(0, i - 1)], b = c[Math.min(N - 1, i + 1)], dx = b[0] - a[0], dz = b[1] - a[1], l = hyp(dx, dz) || 1, nx = -dz / l, nz = dx / l;
    return (q.height(x, z) * 2 + q.height(x + nx * w / 2, z + nz * w / 2) + q.height(x - nx * w / 2, z - nz * w / 2)) / 4;
  });
  // water crossings → spans (wet runs extended by an abutment margin)
  const spans: Span[] = [];
  if (auto) {
    const wet = c.map(([x, z], i) => { const lv = q.waterLevel(x, z); return lv !== null && lv > raw[i] - 0.05 ? lv : null; });
    for (let i = 0; i < N; i++) {
      if (wet[i] === null) continue;
      let j = i; let lv = wet[i]!; while (j + 1 < N && wet[j + 1] !== null) { j++; lv = Math.max(lv, wet[j]!); }
      const from = Math.max(0, s[i] - 2.5), to = Math.min(s[N - 1], s[j] + 2.5);
      const bank0 = valueAt(raw, s, from), bank1 = valueAt(raw, s, to), clear = lv + 1.4;
      const y0 = Math.max(bank0, clear), y1 = Math.max(bank1, clear);
      spans.push({ from: round2(from), to: round2(to), y0: round2(y0), y1: round2(y1), rise: round2(Math.min(1.5, (to - from) * 0.04)) });
      i = j;
    }
  }
  if (maxGrade <= 0) return { grade: { sig: pathSig(path), spans } };
  let h = movingAverage(raw, s, 24);
  const pin = (arr: number[]) => { for (const sp of spans) for (let i = 0; i < N; i++) if (s[i] >= sp.from && s[i] <= sp.to) arr[i] = deckAt(sp, s[i]); };
  pin(h);
  for (let pass = 0; pass < 3; pass++) {
    for (let i = 1; i < N; i++) { const d = (s[i] - s[i - 1]) * g; if (h[i] > h[i - 1] + d) h[i] = h[i - 1] + d; else if (h[i] < h[i - 1] - d) h[i] = h[i - 1] - d; }
    for (let i = N - 2; i >= 0; i--) { const d = (s[i + 1] - s[i]) * g; if (h[i] > h[i + 1] + d) h[i] = h[i + 1] + d; else if (h[i] < h[i + 1] - d) h[i] = h[i + 1] - d; }
    // decks may not sink below their clearance: lift and re-run
    for (const sp of spans) for (let i = 0; i < N; i++) if (s[i] >= sp.from && s[i] <= sp.to && h[i] < deckAt(sp, s[i])) h[i] = deckAt(sp, s[i]);
  }
  // spans follow the final profile at their ends (so the deck meets the graded approach)
  for (const sp of spans) { sp.y0 = round2(Math.max(sp.y0, valueAt(h, s, sp.from))); sp.y1 = round2(Math.max(sp.y1, valueAt(h, s, sp.to))); }
  let cut = 0, fill = 0;
  for (let i = 0; i < N; i++) { const d = h[i] - raw[i]; if (d < cut) cut = d; if (d > fill) fill = d; }
  return { grade: { sig: pathSig(path), h: h.map(round2), spans, maxGrade, cut: round2(-cut), fill: round2(fill) } };
}

/** Steepest slope of a profile (rise/run), for tests and describe. */
export function steepest(h: number[], c: Vec2[]): number { const s = arcLengths(c); let m = 0; for (let i = 1; i < h.length; i++) { const d = s[i] - s[i - 1]; if (d > 0.5) m = Math.max(m, Math.abs(h[i] - h[i - 1]) / d); } return m; }
