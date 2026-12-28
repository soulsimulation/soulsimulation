// road/1, path/1, railway/1, parking/1 mesh halves: draped paving in the Eden look. Owner: L3.
//   cobble / stone: running-bond setts with grout, each stone its own tone; asphalt: a dark ribbon
//   with dashed centre and edge lines (`middle`: the centre line's colour); gravel: speckled; dirt / sand: with wheel ruts; wood: a
//   boardwalk. Kerbs (chamfered) along both edges, stopping where another road's ribbon begins;
//   junction patches round T and X crossings (drawn once, by the lower id) with kerb arcs; verges;
//   bridge spans (from the frozen grade) as stone arches or timber trestles. A worn road (`wear`) has a ragged edge that
//   melts into the ground beside it, and dust lies on it; one with `surface: false` is only a line, and nothing is drawn.
import { centreLine, deckAt, fbm, gradeOf, railLine, type Span } from '@souls/generators';
import type { Entity, WorldModel } from '@souls/world-compiler';
import * as THREE from 'three';
import { groundBaseFor, terrainColorFor } from './ground-palette.ts';
import { coloursOf, openOf } from './own-ground.ts';
import { registerMesh, type MeshCtx } from './registry.ts';
import { at, bridgeDeck, dirAt, line, type Line } from './l3-path.ts';
import { Soup, h01, mix, overLand, rgb, scale, soupMesh, type RGB, type V3 } from './soup.ts';

const BASE: Record<string, string> = { asphalt: '#4d5054', cobble: '#a49b8c', gravel: '#b5ad9c', dirt: '#8e6d4b', sand: '#d6c08c', stone: '#bdb5a5', wood: '#a07a4f' };
const GROUT: Record<string, string> = { cobble: '#6f685d', stone: '#8a8273' };
const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);

type Other = { id: string; L: Line; w: number; side: number; bb: [number, number, number, number]; look: string; bridged: boolean };
/** What a surface looks like: two of the same look are one surface where they lie on each other. */
const lookOf = (mat: unknown, color: unknown) => `${String(mat)} ${typeof color === 'string' ? color : ''}`;
/** A road or a path as the others see it; null: `e` is none, or nothing of it is drawn. */
function wayOf(model: WorldModel, e: Entity): Other | null {
  if (!e.shape || !('path' in e.shape) || e.params?.surface === false) return null;
  const d = model.resolvedDef(e.def); if (!d || d.make.kind !== 'gen' || (d.make.gen !== 'road/1' && d.make.gen !== 'path/1')) return null;
  const road = d.make.gen === 'road/1', w = num(e.params?.width, num(d.params.width?.default, road ? 6 : 1.6)), side = num(e.params?.shoulder, num(d.params.shoulder?.default, road ? 0.6 : 0));
  const c = centreLine(e.shape); const L = line(c);
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of c) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
  const mat = e.params?.material ?? d.params.material?.default ?? (road ? 'cobble' : 'gravel');
  return { id: e.id, L, w, side, bb: [x0 - w, z0 - w, x1 + w, z1 + w], look: lookOf(mat, e.params?.color), bridged: !!gradeOf(e.params ?? {}, e.shape)?.spans?.length };
}
/** Other roads and paths in the world (for junctions and kerb cuts). */
function otherRoads(model: WorldModel, self: Entity): Other[] {
  const out: Other[] = [];
  for (const e of model.entities.values()) { const o = e.id === self.id ? null : wayOf(model, e); if (o) out.push(o); }
  return out;
}
/** The world's ways that meet one of `things`, or lie on it or on its verge: what is drawn of them there follows from both. */
function joined(model: WorldModel, things: readonly Entity[]): Entity[] {
  const ways = things.flatMap((e) => wayOf(model, e) ?? []), out: Entity[] = []; if (!ways.length) return out;
  const touch = (a: Other, b: Other) => {
    const near = (a.w + b.w) / 2 + a.side + b.side + 0.5, far = near + 2.5;
    if (a.bb[0] > b.bb[2] + far || b.bb[0] > a.bb[2] + far || a.bb[1] > b.bb[3] + far || b.bb[1] > a.bb[3] + far) return false;
    return junctions(a.id, a.L, a.w, [b]).length > 0 || a.L.c.some(([x, z]) => nearestOn(b.L, x, z).d < near) || b.L.c.some(([x, z]) => nearestOn(a.L, x, z).d < near);
  };
  for (const e of model.entities.values()) { const a = wayOf(model, e); if (a && ways.some((b) => b.id !== a.id && touch(a, b))) out.push(e); }
  return out;
}
/** A line's pieces in runs of `RUN`, each with its bounds [x0, z0, x1, z1]: what is far from a run is not measured against its
 *  pieces (#10191: every corner of every flag of a long road asks for the roads near it). */
const RUN = 16, lineRuns = new WeakMap<Line, Float64Array>();
function runsOf(L: Line): Float64Array {
  let b = lineRuns.get(L); if (b) return b;
  const n = Math.max(0, L.c.length - 1), count = Math.ceil(n / RUN); lineRuns.set(L, b = new Float64Array(count * 4));
  for (let r = 0; r < count; r++) {
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
    for (let i = r * RUN; i <= Math.min(n, (r + 1) * RUN); i++) { const [x, z] = L.c[i]; x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
    b.set([x0, z0, x1, z1], r * 4);
  }
  return b;
}
const SLACK = 1e-6; // m: more than rounding can move a distance, so that a run is only left out where none of its pieces can count
export function nearestOn(L: Line, x: number, z: number): { d: number; q: number } {
  let best = Infinity, bq = 0; const b = runsOf(L);
  let most = Infinity; if (b.length > 4) for (let i = 0; i < L.c.length; i += RUN) { const dx = L.c[i][0] - x, dz = L.c[i][1] - z; most = Math.min(most, dx * dx + dz * dz); }
  most = Math.sqrt(most) + SLACK;
  for (let r = 0, k = 0; k < b.length; r++, k += 4) {
    const ox = Math.max(b[k] - x, 0, x - b[k + 2]), oz = Math.max(b[k + 1] - z, 0, z - b[k + 3]), reach = Math.min(most, best + SLACK); if (ox * ox + oz * oz > reach * reach) continue;
    for (let i = r * RUN + 1; i < Math.min(L.c.length, (r + 1) * RUN + 1); i++) {
      const a = L.c[i - 1], e = L.c[i], vx = e[0] - a[0], vz = e[1] - a[1], n = vx * vx + vz * vz; let t = n ? ((x - a[0]) * vx + (z - a[1]) * vz) / n : 0; t = t < 0 ? 0 : t > 1 ? 1 : t;
      const d = Math.hypot(x - a[0] - vx * t, z - a[1] - vz * t); if (d < best) { best = d; bq = L.s[i - 1] + (L.s[i] - L.s[i - 1]) * t; }
    }
  }
  return { d: best, q: bq };
}
const inBB = (o: Other, x: number, z: number) => x >= o.bb[0] && x <= o.bb[2] && z >= o.bb[1] && z <= o.bb[3];
/** Whether `o`'s own surface lies here: beside its line, not round its end, where it draws nothing (#9953). */
const paves = (o: Other, x: number, z: number) => { const n = nearestOn(o.L, x, z); return n.d < o.w / 2 + 0.05 && n.q > 0 && n.q < o.L.total; };
const onOther = (others: Other[], x: number, z: number, pad = 0) => others.some((o) => inBB(o, x, z) && nearestOn(o.L, x, z).d < o.w / 2 + pad);

/**
 * Junctions with the other roads. `x`: centre lines cross (a full patch, drawn once by the lower id;
 * both roads give way inside it). `t-mine`: this road ends on the other (this road stops at the
 * other's edge and draws the corner fillets on its own side). `t-theirs`: the other ends on this
 * road (this road keeps its surface; its kerb opens on that side). `side` points from the junction
 * centre into the ending road. `join`: a tee where the other road ends too, so it has no corners to round; `whole`: this
 * road gives way to the other nowhere.
 */
type Junction = { x: number; z: number; r: number; other: Other; kind: 'x' | 't-mine' | 't-theirs'; side?: [number, number]; d?: [number, number]; wEnd?: number; wThru?: number; join?: boolean; whole?: boolean };
const RF = 2.5; // corner fillet radius (m)
const UNDER = 0.04; // the lift of what is tucked under a road's own surface (0.05), so that no seam of ground shows between them
function junctions(id: string, L: Line, w: number, others: Other[]): Junction[] {
  const out: Junction[] = [];
  const ends = (M: Line) => [{ p: M.c[0], q: 0 }, { p: M.c[M.c.length - 1], q: M.total }];
  /** A tee where line E (width wE) ends on line T (width wT): centre on T, T's direction d, normal n toward E. */
  const tee = (E: Line, q: number, T: Line, wE: number, wT: number, kind: 't-mine' | 't-theirs', o: Other): Junction | null => {
    const p = E.c[q === 0 ? 0 : E.c.length - 1], nr = nearestOn(T, p[0], p[1]); if (nr.d >= wT / 2 + 2.5) return null;
    const [x, z] = at(T, nr.q), d = dirAt(T, nr.q), inward = at(E, q === 0 ? Math.min(E.total, 4) : Math.max(0, E.total - 4));
    let nx = -d[1], nz = d[0]; if ((inward[0] - x) * nx + (inward[1] - z) * nz < 0) { nx = -nx; nz = -nz; }
    return { x, z, r: wT / 2 + RF + 0.5, other: o, kind, side: [nx, nz], d, wEnd: wE, wThru: wT };
  };
  let lx0 = Infinity, lz0 = Infinity, lx1 = -Infinity, lz1 = -Infinity; for (const [x, z] of L.c) { lx0 = Math.min(lx0, x); lz0 = Math.min(lz0, z); lx1 = Math.max(lx1, x); lz1 = Math.max(lz1, z); }
  for (const o of others) {
    // skip a road too far away to meet this one: o.bb already pads o's centre line by o.w; a tee needs an end within the
    // through road's half width + 2.5 m of its centre line, a crossing needs the centre lines to touch (L3e: same junctions)
    const far = Math.max(w, o.w) / 2 + 3.5;
    if (lx0 > o.bb[2] + far || lx1 < o.bb[0] - far || lz0 > o.bb[3] + far || lz1 < o.bb[1] - far) continue;
    const r = Math.max(w, o.w) / 2 + 1.4;
    let tees: Junction[] = [];
    for (const { q } of ends(L)) { const j = tee(L, q, o.L, w, o.w, 't-mine', o); if (j) tees.push(j); }
    for (const { q } of ends(o.L)) { const j = tee(o.L, q, L, o.w, w, 't-theirs', o); if (j) tees.push(j); }
    // Each ends on the other: one goes on where the other stops (`join`), or they run along each other for a stretch. One of
    // the two is `whole`, or both would give way and leave the ground they share bare (#9953): the wider, else the lower id.
    const whole = (w !== o.w ? w > o.w : id < o.id) && tees.some((j) => j.kind === 't-theirs');
    for (const j of tees) { j.whole = whole; j.join = tees.some((k) => k.kind !== j.kind && Math.hypot(k.x - j.x, k.z - j.z) < r + 3); }
    tees = tees.filter((j) => !j.join || j.kind === (whole ? 't-theirs' : 't-mine'));
    out.push(...tees);
    const runs = runsOf(o.L);
    for (let i = 1; i < L.c.length; i++) for (let j = 1; j < o.L.c.length; j++) {
      const p = L.c[i - 1], p2 = L.c[i];
      if (j % RUN === 1) { const k = (j - 1) / RUN * 4; if (Math.max(p[0], p2[0]) < runs[k] - SLACK || Math.min(p[0], p2[0]) > runs[k + 2] + SLACK || Math.max(p[1], p2[1]) < runs[k + 1] - SLACK || Math.min(p[1], p2[1]) > runs[k + 3] + SLACK) { j += RUN - 1; continue; } }
      const q = o.L.c[j - 1], q2 = o.L.c[j];
      const rx = p2[0] - p[0], rz = p2[1] - p[1], sx = q2[0] - q[0], sz = q2[1] - q[1], den = rx * sz - rz * sx; if (Math.abs(den) < 1e-9) continue;
      const t = ((q[0] - p[0]) * sz - (q[1] - p[1]) * sx) / den, u = ((q[0] - p[0]) * rz - (q[1] - p[1]) * rx) / den;
      if (t < 0 || t > 1 || u < 0 || u > 1) continue;
      const x = p[0] + rx * t, z = p[1] + rz * t;
      if (tees.some((k) => Math.hypot(k.x - x, k.z - z) < r + 3)) continue;
      out.push({ x, z, r, other: o, kind: 'x' });
    }
  }
  return out;
}
/**
 * Stretches at this road's ends that are not drawn (#9953): where it stops at another road, what would stick out on that one's
 * far side. A road that goes on past it by its own width or more keeps its end, and so does one that meets a third road
 * there, or closes on itself.
 */
function tipsPast(L: Line, w: number, juncs: Junction[], others: Other[]): [number, number][] {
  const out: [number, number][] = [];
  for (const back of [false, true]) for (const j of juncs) {
    if (j.kind !== 't-mine' || j.whole) continue;
    const p = (k: number) => at(L, back ? L.total - k : k), on = (k: number) => paves(j.other, ...p(k)), [x, z] = p(0), far = p(L.total);
    if ((L.total > 2 * w && Math.hypot(far[0] - x, far[1] - z) < w) || others.some((o) => o !== j.other && nearestOn(o.L, x, z).d < o.w / 2 + 0.5)) continue;
    let k = 0; while (k < Math.min(w, L.total) && !on(k)) k += 0.1;
    if (!on(k)) continue;
    let inner = 0; while (k + inner < L.total && on(k + inner)) inner += 0.1;
    if (k + inner >= L.total) continue; // it comes from nowhere else: this is the whole path, a door's front path
    // up to where the other's surface still lies under this road's whole width
    const wide = (q: number) => [w / 2, -w / 2].every((t) => paves(j.other, ...at(L, back ? L.total - q : q, t)));
    let cut = k; for (let q = k; q <= k + Math.min(w, inner / 2); q += 0.1) if (wide(q)) cut = q;
    if (cut > 0) out.push(back ? [L.total - cut, L.total] : [0, cut]);
  }
  return out;
}
/** Where a kerb or edge line must stop: inside a crossing's disc; for tees, the mouth of the joining road plus its fillets. */
function kerbCut(j: Junction, x: number, z: number, pad = 0): boolean {
  const dx = x - j.x, dz = z - j.z, f = j.join ? 0 : RF;
  if (j.kind === 'x') return Math.hypot(dx, dz) < j.r + pad;
  const along = dx * j.d![0] + dz * j.d![1], across = dx * j.side![0] + dz * j.side![1];
  if (j.kind === 't-theirs') return across > 0 && Math.abs(along) < j.wEnd! / 2 + f + pad;           // the through road opens its kerb
  return across < j.wThru! / 2 + f + pad && Math.abs(along) < j.wEnd! / 2 + f + 1 + pad;           // the ending road stops short, fillets take over
}
const inPatch = (j: Junction, x: number, z: number, pad = 0) => (j.kind === 'x' ? Math.hypot(x - j.x, z - j.z) < j.r + pad : kerbCut(j, x, z, pad));
/**
 * Corner fillets of a tee (drawn by the ending road): two quarter-round flares between its edges and the through road's edge,
 * with kerbs round the arcs. A flare follows both edges as they run, at whatever angle they meet, and is left out where one of
 * them is missing beside it: the ending road stops short, or the through road has ended (#9953).
 */
function fillets(soup: Soup, j: Junction, L: Line, others: Other[], G: (x: number, z: number, lift: number) => V3, col: (x: number, z: number, r: number) => RGB, kerb: boolean) {
  const T = j.other.L, e0 = j.wThru! / 2, last = L.c[L.c.length - 1];
  const back = Math.hypot(L.c[0][0] - j.x, L.c[0][1] - j.z) > Math.hypot(last[0] - j.x, last[1] - j.z);
  for (const side of [1, -1]) {
    const edge = (q: number, t = (side * j.wEnd!) / 2) => at(L, back ? L.total - q : q, t), off = (q: number) => nearestOn(T, ...edge(q)).d - e0;
    // corner C: where this edge of the ending road leaves the through road
    let q0 = 0, q1 = 0;
    while (off(q1) < 0 && q1 < L.total) { q0 = q1; q1 += 0.25; }
    if (off(q1) < 0 || (q1 === 0 && off(0) > 0.3)) continue;
    for (let k = 0; k < 12; k++) { const m = (q0 + q1) / 2; if (off(m) < 0) q0 = m; else q1 = m; }
    const C = edge(q1), c = nearestOn(T, C[0], C[1]).q, mid = at(T, c), l = at(T, c, 1), d = dirAt(T, c), m = edge(q1, 0);
    const away = ((C[0] - m[0]) * d[0] + (C[1] - m[1]) * d[1]) / (j.wEnd! / 2), way = Math.sign(away), left = Math.sign((C[0] - mid[0]) * (l[0] - mid[0]) + (C[1] - mid[1]) * (l[1] - mid[1]));
    if (Math.abs(away) < 0.34) continue; // nearly along the through road: no corner to round
    if (c + way * RF < 0 || c + way * RF > T.total || q1 + RF > L.total) continue;
    const P = (s: number, t: number): [number, number] => { const a = at(T, c + way * s, left * e0), b = edge(q1 + t); return [a[0] + b[0] - C[0], a[1] + b[1] - C[1]]; };
    // both sides of it are paved
    if (![0.1, 0.5, 0.9].every((f) => { const a = at(T, c + way * RF * f, left * (e0 - 0.25)); return others.some((o) => inBB(o, a[0], a[1]) && paves(o, a[0], a[1])); })) continue;
    // its rim: along the arc, and 0.3 m under both roads; filled from the corner outwards, in steps short enough to lie on a slope
    const O = [-0.3, -0.3], rim = [[RF, -0.3], ...Array.from({ length: 9 }, (_, k) => [RF - Math.sin((Math.PI * k) / 16) * RF, RF - Math.cos((Math.PI * k) / 16) * RF]), [-0.3, RF]];
    const on = (k: number, r: number) => { const [x, z] = P(O[0] + (rim[k][0] - O[0]) * r, O[1] + (rim[k][1] - O[1]) * r); return G(x, z, UNDER); }, tint = (v: V3, r: number) => col(v[0], v[2], r);
    for (let k = 0; k < rim.length - 1; k++) for (let r = 0; r < 1; r += 0.25) { const a = on(k, r), b = on(k, r + 0.25), c = on(k + 1, r + 0.25), d = on(k + 1, r); soup.topQuad(a, b, c, d, [tint(a, r), tint(b, r + 0.25), tint(c, r + 0.25), tint(d, r)]); }
    // the kerb follows the arc
    if (kerb) for (let k = 0; k < 8; k++) {
      const a0 = (Math.PI / 2) * (k / 8), a1 = (Math.PI / 2) * ((k + 1) / 8);
      const p0 = P(RF - Math.cos(a0) * (RF + 0.08), RF - Math.sin(a0) * (RF + 0.08)), p1 = P(RF - Math.cos(a1) * (RF + 0.08), RF - Math.sin(a1) * (RF + 0.08));
      kerbSeg(soup, G(p0[0], p0[1], 0), G(p1[0], p1[1], 0));
    }
  }
}

export function buildRoad(ctx: MeshCtx, kind: 'road' | 'path'): THREE.Object3D | null {
  const e = ctx.entity; if (!e.shape || !('path' in e.shape)) return null;
  if (ctx.params.surface === false) return null; // only a line to go along
  const p = ctx.params, w = num(p.width, kind === 'road' ? 6 : 1.6), sh = num(p.shoulder, kind === 'road' ? 0.6 : 0), mat = String(p.material ?? (kind === 'road' ? 'cobble' : 'gravel'));
  const kerb = p.kerb !== false && kind === 'road' && mat !== 'dirt' && mat !== 'sand', lines = p.lines === true || (mat === 'asphalt' && kind === 'road' && p.lines !== false && w >= 5);
  const L = line(centreLine(e.shape));
  const ground = (x: number, z: number) => ctx.model.terrain.sample(x, z);
  const grade = gradeOf(p, e.shape), spans: Span[] = grade?.spans ?? [];
  const others = otherRoads(ctx.model, e), juncs = junctions(e.id, L, w, others), look = lookOf(mat, p.color);
  // a way that runs along a wider one of the same look is that one's surface: drawn twice, its edge shows as a line down the
  // road. So this road gives way to the wider ones, and to none that gives way to it: one of the two draws the ground they share
  const under = others.filter((o) => o.w > w && !o.bridged && o.look === look), over = new Set(spans.length ? [] : others.filter((o) => o.w < w && o.look === look));
  const meets = juncs.filter((j) => j.kind !== 't-mine' || !over.has(j.other)), tips = tipsPast(L, w, meets, others);
  const inSpan = (q: number) => spans.some((sp) => q >= sp.from - 0.01 && q <= sp.to + 0.01) || tips.some(([a, b]) => q >= a && q <= b);
  const inJunc = (x: number, z: number, pad = 0) => juncs.some((j) => kerbCut(j, x, z, pad));
  const giveWay = (x: number, z: number) => under.some((o) => inBB(o, x, z) && paves(o, x, z)) || meets.some((j) => (j.kind === 'x' && inPatch(j, x, z, -0.3)) || (j.kind === 't-mine' && !j.whole && inBB(j.other, x, z) && paves(j.other, x, z)));
  const base = rgb(typeof p.color === 'string' && /^#/.test(p.color) ? p.color : BASE[mat] ?? BASE.cobble);
  const soup = new Soup();
  const paved = overLand(ground), G = (x: number, z: number, lift: number): V3 => [x, paved(x, z) + lift, z];
  const tone = (a: number, b: number, k = 0) => 0.86 + h01(a, b, k) * 0.24;
  const stations = (step: number) => { const out: number[] = []; for (let q = 0; q < L.total; q += step) out.push(q); out.push(L.total); return out; };

  // a worn surface: `e` metres in from its nearest edge, how much of the ground beside it lies on it, by place alone, so that
  // two roads that meet agree. Its edge is ragged: `rim` metres are gone from it here
  const wear = mat in GROUT || mat === 'wood' ? 0 : Math.max(0, Math.min(1, num(p.wear, 0))), ramp = (v: number) => (v <= 0 ? 0 : v >= 1 ? 1 : v * v * (3 - 2 * v));
  const groundColor = terrainColorFor((ctx.model.state as { ground?: { palette?: string } }).ground?.palette), gc = new THREE.Color(), level = ctx.model.constants?.base ?? 0;
  const worn = (x: number, z: number, e: number): RGB => {
    groundColor(gc, level, 0, level, x, z);
    const drift = 1 - ramp(e / (0.4 + 1.1 * fbm(x, z, 4, 2, 71))), dust = 0.55 * ramp((fbm(x, z, 9, 2, 72) - 0.46) / 0.3);
    return mix(scale(base, 0.9 + 0.2 * fbm(x, z, 14, 2, 73)), [gc.r, gc.g, gc.b], Math.min(1, wear * Math.max(drift, dust)));
  };
  // how far in from the edge of this road, or of one of its look that it meets, whichever is more: no edge runs across a mouth
  const met = wear ? [...new Set(juncs.map((j) => j.other))].filter((o) => o.look === look) : [];
  const inside = (x: number, z: number, e: number) => met.reduce((m, o) => (inBB(o, x, z) ? Math.max(m, o.w / 2 - nearestOn(o.L, x, z).d) : m), e);
  const rim = (q: number, side: number) => { const [x, z] = at(L, q, (side * w) / 2); return inside(x, z, 0) > 0 ? 0 : Math.min(w / 8, wear * 1.1 * fbm(x, z, 9, 2, 74)); };
  // 1) base ribbon (grout for setts, the surface itself otherwise), in 1 m stations, 3 lanes across; a worn one in 2 m stations,
  // its corners close together at its edges
  const qs = stations(wear ? 2 : kind === 'road' ? 1 : 0.8), across = wear ? [1, 1 - Math.min(0.5, 2 / w), 0.35, -0.35, Math.min(0.5, 2 / w) - 1, -1] : null, cols = across ? across.length - 1 : mat === 'asphalt' || mat === 'gravel' ? 4 : 2;
  const lane = (q: number, c: number) => (!across ? w / 2 - (w * c) / cols : (across[c] * w) / 2 - (c < 2 ? rim(q, 1) : c > cols - 2 ? -rim(q, -1) : 0));   // the sand's inner side wanders with the edge
  const baseCol = mat in GROUT ? rgb(GROUT[mat]) : base, edge = scale(base, 0.95); // `edge`: beside another road, where a flag may be left out
  for (let k = 0; k < qs.length - 1; k++) {
    const q0 = qs[k], q1 = qs[k + 1]; if (inSpan((q0 + q1) / 2)) continue;
    for (let cI = 0; cI < cols; cI++) {
      const T = [lane(q0, cI), lane(q1, cI), lane(q1, cI + 1), lane(q0, cI + 1)];
      const a = at(L, q0, T[0]), b = at(L, q1, T[1]), c = at(L, q1, T[2]), d = at(L, q0, T[3]);
      const V = [a, b, c, d], over = V.map((v) => giveWay(v[0], v[1])); if (over.every(Boolean)) continue;
      const [A, B, C, D] = V.map((v, i) => G(v[0], v[1], over[i] ? UNDER : 0.05)); // corner by corner, so that no slit opens to the next cell
      const speck = (x: number, z: number) => mat === 'gravel' ? scale(base, 0.82 + h01(Math.round(x * 3), Math.round(z * 3), 1) * 0.3) : mat === 'asphalt' ? scale(base, 0.94 + h01(Math.round(x), Math.round(z), 2) * 0.1) : (mat === 'dirt' || mat === 'sand') ? scale(base, 0.92 + h01(Math.round(x * 2), Math.round(z * 2), 3) * 0.14) : baseCol;
      const tint = V.map((v, i) => (wear ? worn(v[0], v[1], inside(v[0], v[1], (cI === 0 && i < 2) || (cI === cols - 1 && i > 1) ? 0 : w / 2 - Math.abs(T[i]))) : over[i] ? edge : speck(v[0], v[1]))) as [RGB, RGB, RGB, RGB];
      soup.topQuad(A, B, C, D, tint);
    }
    // wheel ruts on dirt / sand tracks
    if (mat === 'dirt' || mat === 'sand') for (const t of [w * 0.22, -w * 0.22]) { const m = at(L, (q0 + q1) / 2, t); if (giveWay(m[0], m[1])) continue; const a = at(L, q0, t + 0.25), b = at(L, q1, t + 0.25), c = at(L, q1, t - 0.25), d = at(L, q0, t - 0.25); soup.topQuad(G(a[0], a[1], 0.06), G(b[0], b[1], 0.06), G(c[0], c[1], 0.06), G(d[0], d[1], 0.06), scale(base, 0.8)); }
  }
  // 2) setts: running bond along the road (cobble 0.45 × 0.3, stone flags 0.9 × 0.6, wood boards)
  if (mat === 'cobble' || mat === 'stone' || mat === 'wood') {
    const len = mat === 'cobble' ? 0.5 : mat === 'stone' ? 0.9 : 0.25, wid = mat === 'cobble' ? 0.34 : mat === 'stone' ? 0.6 : w, gap = mat === 'wood' ? 0.03 : 0.05;
    const nAcross = Math.max(1, Math.round(w / wid)), ww = w / nAcross;
    let row = 0;
    for (let q = 0; q < L.total - 0.05; q += len, row++) {
      if (inSpan(q + len / 2)) continue;
      const q1 = Math.min(L.total, q + len - gap);
      for (let k = 0; k < nAcross + 1; k++) {
        const off = mat === 'wood' ? 0 : (row % 2) * ww / 2;
        let t0 = w / 2 - k * ww + off, t1 = t0 - ww + gap;
        t0 = Math.min(w / 2, t0); t1 = Math.max(-w / 2, t1); if (t0 - t1 < 0.08) continue;
        const m = at(L, (q + q1) / 2, (t0 + t1) / 2);
        if (giveWay(m[0], m[1])) continue;
        const a = at(L, q, t0), b = at(L, q1, t0), c = at(L, q1, t1), d = at(L, q, t1);
        const col = scale(base, tone(row, k, 7));
        soup.topQuad(G(a[0], a[1], 0.085), G(b[0], b[1], 0.085), G(c[0], c[1], 0.085), G(d[0], d[1], 0.085), col);
      }
    }
  }
  // 2b) old asphalt: squares mended with newer, darker asphalt, and thin cracks across the road and down its middle, a few
  // straight pieces each. By place along the road alone, so that every viewer sees the same; none where another road lies
  if (mat === 'asphalt' && wear > 0) {
    const free = (q: number, t: number, r: number) => { const [x, z] = at(L, q, t); return !inSpan(q) && q > r && q < L.total - r && !onOther(others, x, z, r) && !inJunc(x, z, r); };
    const flag = (q0: number, q1: number, t0: number, t1: number, lift: number, c: RGB) => { const a = at(L, q0, t1), b = at(L, q1, t1), d = at(L, q1, t0), e = at(L, q0, t0); soup.topQuad(G(a[0], a[1], lift), G(b[0], b[1], lift), G(d[0], d[1], lift), G(e[0], e[1], lift), c); };
    const half = w / 2 - 0.9, dark = scale(base, 0.42), crack = (pts: [number, number][]) => { for (let i = 1; i < pts.length; i++) {
      const [q0, t0] = pts[i - 1], [q1, t1] = pts[i], l = Math.hypot(q1 - q0, t1 - t0) || 1, n: [number, number] = [-(t1 - t0) / l * 0.03, (q1 - q0) / l * 0.03];
      const P = (q: number, t: number): V3 => { const [x, z] = at(L, q, t); return G(x, z, 0.062); };
      soup.topQuad(P(q0 + n[0], t0 + n[1]), P(q1 + n[0], t1 + n[1]), P(q1 - n[0], t1 - n[1]), P(q0 - n[0], t0 - n[1]), dark);
    } };
    const [ox, oz] = L.c[0], pick = (i: number, k: number) => h01(Math.round(ox) + i, Math.round(oz) + k, k);
    for (let i = 0, q = 4; q < L.total - 4; i++, q += 7) {
      if (pick(i, 1) < wear * 0.55) { const t = (pick(i, 2) * 2 - 1) * (half - 1), l = 1 + pick(i, 3) * 2.4, b = 0.6 + pick(i, 4) * 0.9; if (free(q, t, 3)) flag(q - l / 2, q + l / 2, Math.max(-half, t - b), Math.min(half, t + b), 0.057, scale(base, 0.68 + pick(i, 5) * 0.16)); }
      if (pick(i, 6) < wear * 1.6 && free(q + 3, 0, 4)) crack([-1, -0.5, 0, 0.45, 1].map((f, k) => [q + 3 + (pick(i, 10 + k) - 0.5) * 1.1, f * (half + 0.3)]));
      if (pick(i, 7) < wear * 1.3 && free(q + 1, 0, 6)) crack([0, 1, 2, 3].map((k) => [q - 2 + k * 2.1, (pick(i, 20 + k) - 0.5) * 0.5]));
    }
  }
  // 3) markings on asphalt: dashed centre line, solid edge lines; stop at junctions
  if (lines) {
    const white = rgb('#ece8dc'), middle = typeof p.middle === 'string' && /^#[0-9a-f]{6}$/i.test(p.middle) ? rgb(p.middle) : white;
    for (let q = 0; q < L.total - 3; q += 6) {
      const m = at(L, q + 1.5); if (inSpan(q + 1.5) || juncs.some((j) => j.kind !== 't-theirs' && inPatch(j, m[0], m[1], 1)) || onOther(others, m[0], m[1], 0.5)) continue;
      const a = at(L, q, 0.07), b = at(L, q + 3, 0.07), c = at(L, q + 3, -0.07), d = at(L, q, -0.07);
      soup.topQuad(G(a[0], a[1], 0.07), G(b[0], b[1], 0.07), G(c[0], c[1], 0.07), G(d[0], d[1], 0.07), middle);
    }
    for (const side of [1, -1]) for (let k = 0; k < qs.length - 1; k++) {
      const q0 = qs[k], q1 = qs[k + 1], t = side * (w / 2 - 0.35), m = at(L, (q0 + q1) / 2, t);
      if (inSpan((q0 + q1) / 2) || inJunc(m[0], m[1], 0.6) || onOther(others, m[0], m[1], 0.2)) continue;
      const a = at(L, q0, t + 0.06), b = at(L, q1, t + 0.06), c = at(L, q1, t - 0.06), d = at(L, q0, t - 0.06);
      soup.topQuad(G(a[0], a[1], 0.07), G(b[0], b[1], 0.07), G(c[0], c[1], 0.07), G(d[0], d[1], 0.07), scale(white, 0.95));
    }
  }
  // 4) junction patches (once per pair, by the lower id): a round patch in the base surface + kerb arcs
  for (const j of juncs) {
    if (j.kind === 't-theirs' || (j.kind === 'x' && !(e.id < j.other.id))) continue;
    const col = mat in GROUT ? scale(base, 0.95) : base;
    if (j.kind === 't-mine') { if (!j.join) fillets(soup, j, L, others, G, wear ? (x, z, r) => worn(x, z, 1.4 * (1 - r)) : () => col, kerb); continue; }
    // where both roads look the same its rim lies on them: raised, the gap under it shows as a dark arc from close by. Setts keep theirs
    const segs = 24, lip = j.other.look === look && !(mat in GROUT) ? 0.052 : 0.075;
    for (let k = 0; k < segs; k++) {
      const a0 = (k / segs) * Math.PI * 2, a1 = ((k + 1) / segs) * Math.PI * 2;
      const on = (a: number, r: number, lift: number): [V3, RGB] => { const x = j.x + Math.cos(a) * r, z = j.z + Math.sin(a) * r; return [G(x, z, lift), wear ? worn(x, z, inside(x, z, w / 2 - nearestOn(L, x, z).d)) : col]; };
      // a worn one in two rings: only the outer one, between the mouths, fades into the ground
      const mid = wear ? Math.min(w, j.other.w) / 2 : j.r, [C, A, B] = [on(0, 0, 0.075), on(a0, mid, wear ? 0.075 : lip), on(a1, mid, wear ? 0.075 : lip)];
      soup.topQuad(C[0], A[0], B[0], C[0], [C[1], A[1], B[1], C[1]]);
      if (wear) { const D = on(a0, j.r, lip), E = on(a1, j.r, lip); soup.topQuad(A[0], D[0], E[0], B[0], [A[1], D[1], E[1], B[1]]); }
    }
    if (mat === 'cobble' || mat === 'stone') for (let ring = 1; ring * 0.5 < j.r; ring++) { // radial setts in a crossing
      const r0 = ring * 0.5 - 0.5, r1 = ring * 0.5 - 0.05, nn = Math.max(6, Math.round((2 * Math.PI * r1) / 0.42));
      for (let k = 0; k < nn; k++) { const a0 = (k / nn) * Math.PI * 2 + ring * 0.3, a1 = a0 + (Math.PI * 2) / nn * 0.88; soup.topQuad(G(j.x + Math.cos(a0) * r0, j.z + Math.sin(a0) * r0, 0.09), G(j.x + Math.cos(a0) * r1, j.z + Math.sin(a0) * r1, 0.09), G(j.x + Math.cos(a1) * r1, j.z + Math.sin(a1) * r1, 0.09), G(j.x + Math.cos(a1) * r0, j.z + Math.sin(a1) * r0, 0.09), scale(base, tone(ring, k, 11))); }
    }
    if (kerb) { // kerb arcs where the crossing patch edge is outside both ribbons
      const segK = 40;
      for (let k = 0; k < segK; k++) {
        const a0 = (k / segK) * Math.PI * 2, a1 = ((k + 1) / segK) * Math.PI * 2;
        const p0: [number, number] = [j.x + Math.cos(a0) * (j.r + 0.08), j.z + Math.sin(a0) * (j.r + 0.08)], p1: [number, number] = [j.x + Math.cos(a1) * (j.r + 0.08), j.z + Math.sin(a1) * (j.r + 0.08)];
        const outside = (pt: [number, number]) => nearestOn(L, pt[0], pt[1]).d > w / 2 + 0.05 && nearestOn(j.other.L, pt[0], pt[1]).d > j.other.w / 2 + 0.05;
        if (outside(p0) && outside(p1)) kerbSeg(soup, G(p0[0], p0[1], 0), G(p1[0], p1[1], 0));
      }
    }
  }
  // 5) kerbs along both edges, cut at other ribbons and junction patches
  if (kerb) for (const side of [1, -1]) for (let k = 0; k < qs.length - 1; k++) {
    const q0 = qs[k], q1 = qs[k + 1]; if (inSpan((q0 + q1) / 2)) continue;
    const a = at(L, q0, side * (w / 2 + 0.08)), b = at(L, q1, side * (w / 2 + 0.08)), m = at(L, (q0 + q1) / 2, side * (w / 2 + 0.08));
    if (onOther(others, m[0], m[1], 0.1) || inJunc(m[0], m[1], 0.05)) continue;
    kerbSeg(soup, G(a[0], a[1], 0), G(b[0], b[1], 0));
  }
  // 6) verges (shoulders): a band of rough grass / gravel each side
  if (sh > 0) {
    const pal = (ctx.model.state as { ground?: { palette?: string } }).ground?.palette ?? 'grass', made = openOf(pal), dry = made === 'desert' || made === 'dust' || made === 'sand';
    const verge = dry ? rgb('#c9a46c') : made === 'snow' ? rgb('#dfe4e8') : mat === 'asphalt' ? rgb('#7d8a5c') : rgb('#b2a98f'), outer = coloursOf(pal) ? rgb(groundBaseFor(pal)) : dry ? rgb('#d1ad74') : made === 'snow' ? rgb('#eef2f5') : rgb('#6f8f4f');
    for (const side of [1, -1]) for (let k = 0; k < qs.length - 1; k++) {
      const q0 = qs[k], q1 = qs[k + 1]; if (inSpan((q0 + q1) / 2)) continue;
      const t0 = side * (w / 2 + (kerb ? 0.16 : 0)), t1 = side * (w / 2 + sh), m = at(L, (q0 + q1) / 2, (t0 + t1) / 2);
      if (onOther(others, m[0], m[1], 0.2) || inJunc(m[0], m[1], 0.2)) continue;
      const a = at(L, q0, t0), b = at(L, q1, t0), c = at(L, q1, t1), d = at(L, q0, t1), v = scale(verge, 0.9 + h01(k, side, 4) * 0.15);
      soup.topQuad(G(a[0], a[1], 0.035), G(b[0], b[1], 0.035), G(c[0], c[1], 0.03), G(d[0], d[1], 0.03), [v, v, mix(v, outer, 0.4), mix(v, outer, 0.4)]);
    }
  }
  // 7) bridge spans
  const style = mat === 'cobble' || mat === 'stone' || mat === 'asphalt' ? 'stone' : 'wood';
  const water = (x: number, z: number) => { const g = ctx.model.ground(); let lv: number | null = null; for (const wt of g.waters) { if (wt.area && insidePoly(x, z, wt.area)) lv = wt.level; } return lv; };
  for (const sp of spans) bridgeDeck(soup, L, sp, w + (kerb ? 0.3 : 0), style, ground, water);
  const mesh = soupMesh(soup, `road ${e.name ?? e.id}`, { shadow: spans.length > 0 });
  if (mesh) { mesh.userData.tris = soup.tris; void dirAt; }
  return mesh;
}
function insidePoly(px: number, pz: number, poly: [number, number][]) { let inside = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const [xi, zi] = poly[i], [xj, zj] = poly[j]; if ((zi > pz) !== (zj > pz) && px < ((xj - xi) * (pz - zi)) / (zj - zi) + xi) inside = !inside; } return inside; }
const KERB = rgb('#cfc8b8');
function kerbSeg(soup: Soup, a: V3, b: V3) {
  // chamfered kerb stone: 0.16 wide, 0.13 high, sunk 0.05
  soup.beam([a[0], a[1] - 0.05, a[2]], [b[0], b[1] - 0.05, b[2]], 0.16, 0.18, scale(KERB, 0.95 + h01(Math.round(a[0] * 10), Math.round(a[2] * 10)) * 0.08), 0.04);
}

/** A railway, set into the ground: whoever crosses it walks over it, and a wheel that stands on the ground stands on its rails. */
const RAIL = { gauge: 0.72, top: 0.1, high: 0.05, wide: 0.07, bed: 0.05, sleeper: [2.3, 0.07, 0.24], every: 2 / 3 };
export function buildRailway(ctx: MeshCtx): THREE.Object3D | null {
  const e = ctx.entity; if (!e.shape || !('path' in e.shape)) return null;
  const p = ctx.params, w = num(p.width, 2.8), L = line(railLine(e.shape.path as [number, number][]));
  const ground = (x: number, z: number) => ctx.model.terrain.sample(x, z);
  const spans: Span[] = gradeOf(p, e.shape)?.spans ?? [];
  const level = (q: number, x: number, z: number) => { const sp = spans.find((s) => q >= s.from && q <= s.to); return sp ? deckAt(sp, q) : ground(x, z); };
  const soup = new Soup(), ballast = rgb('#8c857a'), timber = rgb('#5e4a38'), steel = rgb('#6e6a66');
  const P = (q: number, t: number, lift: number): V3 => { const [x, z] = at(L, q, t), [cx, cz] = at(L, q); return [x, level(q, cx, cz) + lift, z]; };
  const n = Math.max(1, Math.round(L.total)), step = L.total / n;
  for (let k = 0; k < n; k++) {
    const q0 = k * step, q1 = q0 + step, mid = (q0 + q1) / 2;
    if (!spans.some((sp) => mid >= sp.from && mid <= sp.to)) {
      const tone = scale(ballast, 0.92 + h01(k, 1, 5) * 0.12), low = scale(tone, 0.86);
      soup.topQuad(P(q0, w / 2 - 0.2, RAIL.bed), P(q1, w / 2 - 0.2, RAIL.bed), P(q1, 0.2 - w / 2, RAIL.bed), P(q0, 0.2 - w / 2, RAIL.bed), tone);
      for (const side of [1, -1]) soup.topQuad(P(q0, side * (w / 2 - 0.2), RAIL.bed), P(q1, side * (w / 2 - 0.2), RAIL.bed), P(q1, side * w / 2, 0), P(q0, side * w / 2, 0), low);
    }
    for (const side of [1, -1]) soup.beam(P(q0, side * RAIL.gauge, RAIL.top - RAIL.high), P(q1, side * RAIL.gauge, RAIL.top - RAIL.high), RAIL.wide, RAIL.high, steel);
  }
  const m = Math.max(1, Math.round(L.total / RAIL.every)), [across, high, along] = RAIL.sleeper;
  for (let k = 0; k < m; k++) {
    const q = ((k + 0.5) * L.total) / m, tone = scale(timber, 0.9 + h01(k, 2, 6) * 0.2);
    soup.topQuad(P(q - along / 2, across / 2, high), P(q + along / 2, across / 2, high), P(q + along / 2, -across / 2, high), P(q - along / 2, -across / 2, high), tone);
  }
  const water = (x: number, z: number) => { let lv: number | null = null; for (const wt of ctx.model.ground().waters) if (wt.area && insidePoly(x, z, wt.area)) lv = wt.level; return lv; };
  for (const sp of spans) bridgeDeck(soup, L, sp, w, 'wood', ground, water);
  return soupMesh(soup, `railway ${e.name ?? e.id}`, { shadow: spans.length > 0 });
}
registerMesh({ gen: 'railway/1', world: true, build: buildRailway });

registerMesh({ gen: 'road/1', world: true, joined, build: (ctx) => buildRoad(ctx, 'road') });
registerMesh({ gen: 'path/1', world: true, joined, build: (ctx) => buildRoad(ctx, 'path') });
export type { RGB };
