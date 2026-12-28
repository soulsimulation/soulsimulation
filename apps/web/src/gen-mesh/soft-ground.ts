// #10526: painted ground without an outline to be seen: it begins over `fade` metres, ragged, and broken streaks run along
// its edge as salt and damp earth do along a water's. A lawn/1 whose kind gives a `fade` is drawn so. All of it is worked out
// a pixel at a time from two numbers, the distance to the outline (in the corners' colour, `EDGE_M`) and the place, so the
// ground under it needs few triangles and no picture.
import { areaFrame } from '../../../../packages/generators/src/areas.ts';
import * as THREE from 'three';
import { smallThings } from './small-scatter.ts';
import { drapeAreaSteps, Soup } from './soup.ts';

/** The corners carry two distances in these units, since a colour is what they have: to the outline (red), and to the sides
 *  where the ground only runs out, without a streak (green). */
export const EDGE_M = 256;
const BLOCK_M = 32;
/** How high it lies over the ground. Its joined squares may be 5 mm off (soup.ts `far`): it is still over the ground and under
 *  every ordinary painted ground (2 cm). Which of two soft ones is on top their `softOrder` says, not their height. */
export const SOFT_LIFT = 0.014;
/** A wide soft edge lies under a narrower one, and of two alike the larger under the smaller. */
export const softOrder = (fade: number, m2: number) => -1 - fade / 1000 - Math.min(m2, 9e6) / 1e11;
/** The pieces of a ground in several: its outline goes from one to the next on a line and back on the same one, so it closes a piece wherever it comes to a point again. */
export const softPieces = (poly: V2[]): V2[][] => {
  const open: V2[] = [], at = new Map<string, number>(), out: V2[][] = [];
  for (const p of poly) {
    const k = `${p[0]},${p[1]}`, i = at.get(k);
    if (i === undefined) { at.set(k, open.length); open.push(p); continue; }
    const ring = open.splice(i + 1); for (const q of ring) at.delete(`${q[0]},${q[1]}`);
    if (ring.length > 1) out.push([p, ...ring]);
  }
  if (open.length > 2) out.push(open);
  return out.length ? out : [poly];
};
/** The squares a ground of this half length and half width is laid in, metres: a small patch or a footpath has no corner inside it in squares of 2 m, and would not be seen. */
export const softCell = (hl: number, hw: number) => (Math.min(hl, hw) < 3 ? 0.5 : 2);
export type SoftGround = { color: string; fade: number; streaks: number; streak: string; along: [number, number]; more?: Partial<SoftMore> };
/** #10681: what else such a ground can have, each 0 (none) unless its kind or the world gives it.
 *  `lines`: how strong the lines are that a falling water left one below the other, `every` so many metres from the edge;
 *  `gravel`: small stones thrown over it, and no plates;
 *  `mosaic`: how much of it is a patchwork of crust (in the streaks' colour) and mud; `close`: what is seen from a few steps
 *  away: plates with cracks between them, lumps, grit and broken shells; `wet`: how dark and shining it is, inward from its
 *  edge; `tracks`: how clear the tyre marks are that cross it; `web`: it is nothing but what many feet or wheels wore into the
 *  ground there along `way` (x, z and half its width, at most `WAY` points): some faint tracks that cross, part and fade, paler
 *  or darker than the ground, which shows between them. */
export type SoftMore = { lines: number; every: number; mosaic: number; close: number; wet: number; tracks: number; web: number; gravel: number; way: [number, number, number][]; mud: string };
export const WAY = 24;
const share = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0);
const wayOf = (v: unknown): SoftMore['way'] => { const w = Array.isArray(v) ? v.filter((p) => Array.isArray(p) && p.length === 3 && p.every(Number.isFinite)) as SoftMore['way'] : []; return w.length > 1 && w.length <= WAY ? w : []; };
export const softMore = (p: Record<string, unknown>): SoftMore => ({ way: wayOf(p.way), lines: share(p.lines), every: typeof p.every === 'number' && p.every >= 2 ? p.every : 10, mosaic: share(p.mosaic), close: share(p.close), wet: share(p.wet), tracks: share(p.tracks), gravel: share(p.gravel), web: wayOf(p.way).length ? share(p.web) : 0, mud: typeof p.mud === 'string' ? p.mud : '#8a7a66' });
type V2 = [number, number];
const FACES: Record<string, V2> = { e: [1, 0], w: [-1, 0], s: [0, 1], n: [0, -1] };
/** The pieces of an outline that it fades to: all but those that face a side in `whole` (letters of e, w, s, n) and its
 *  ends toward a side in `out`: what lies farthest there and squarely faces it (`past`). */
export function softSides(poly: V2[], whole = '', out = ''): { fade: [V2, V2][]; past: [V2, V2][] } {
  let turn = 0; poly.forEach((a, i) => { const b = poly[(i + 1) % poly.length]; turn += a[0] * b[1] - b[0] * a[1]; });
  const far = new Map([...out].map((s) => [s, Math.max(...poly.map((p) => p[0] * FACES[s][0] + p[1] * FACES[s][1]))])), fade: [V2, V2][] = [], past: [V2, V2][] = [];
  poly.forEach((a, i) => {
    const b = poly[(i + 1) % poly.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, to = (s: string) => Math.sign(turn) * ((b[1] - a[1]) * FACES[s][0] - (b[0] - a[0]) * FACES[s][1]) / l;
    if ([...far].some(([s, most]) => to(s) > 0.95 && most - ((a[0] + b[0]) * FACES[s][0] + (a[1] + b[1]) * FACES[s][1]) / 2 < 15)) past.push([a, b]);
    else if (![...whole].some((s) => to(s) > 0.7)) fade.push([a, b]);
  });
  return { fade, past };
}
/** The pieces of the line a ground runs out toward (`end`: 2 to 40 points), where that is not its own sides. */
export const softEnd = (v: unknown): [V2, V2][] | null => { const l = Array.isArray(v) ? v.filter((p) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite)) as V2[] : []; return l.length > 1 && l.length <= 40 ? l.slice(1).map((b, i): [V2, V2] => [l[i], b]) : null; };
/** Where feet and wheels went, as a narrow strip along the middle of `way`: all a phone draws of it, with the plain program. */
export const softStrip = (way: [number, number, number][], half = 2.5): V2[] => {
  const side = (d: number) => way.map(([x, z, w], i): V2 => { const a = way[Math.max(0, i - 1)], b = way[Math.min(way.length - 1, i + 1)], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, h = Math.min(w, half) * d; return [x + ((b[1] - a[1]) / l) * h, z - ((b[0] - a[0]) / l) * h]; });
  return [...side(1), ...side(-1).reverse()];
};
const reachOf = (x: number, z: number, [p, q]: [V2, V2]): number => { const vx = q[0] - p[0], vz = q[1] - p[1], n = vx * vx + vz * vz, t = n ? Math.max(0, Math.min(1, ((x - p[0]) * vx + (z - p[1]) * vz) / n)) : 0, a = x - p[0] - vx * t, b = z - p[1] - vz * t; return a * a + b * b; };
/** How far a point is from them, at most `EDGE_M`; that far from an outline that fades nowhere. Asked for thousands of
 *  points, so each block of `BLOCK_M` keeps the pieces that can be nearest to a point in it. */
export function softAway(sides: [V2, V2][]): (x: number, z: number) => number {
  const near = new Map<number, [V2, V2][]>();
  return (x, z) => {
    const bx = Math.floor(x / BLOCK_M), bz = Math.floor(z / BLOCK_M), key = bx * 65_536 + bz; let list = near.get(key);
    if (!list) { const d = sides.map((s) => Math.sqrt(reachOf((bx + 0.5) * BLOCK_M, (bz + 0.5) * BLOCK_M, s))), most = Math.min(EDGE_M + BLOCK_M, ...d) + BLOCK_M * 1.42; near.set(key, list = sides.filter((_, i) => d[i] <= most)); }
    let b = EDGE_M * EDGE_M; for (const s of list) b = Math.min(b, reachOf(x, z, s)); return Math.sqrt(b);
  };
}
/** All that the corners of such a ground hang on besides the land, as plain data: it crosses to soft-ground.worker.ts. */
export type SoftLay = { poly: V2[]; fade: number; whole: string; out: string; end: [V2, V2][] | null };
/** Its corners, a row of squares a step: the same ones here and in the worker. */
export function* laySoft(lay: SoftLay, sample: (x: number, z: number) => number): Generator<void, Soup> {
  const soup = new Soup();
  for (const piece of softPieces(lay.poly)) {
    const sides = lay.end ? { fade: lay.end, past: [] } : softSides(piece, lay.whole, lay.out), away = softAway(sides.fade), past = softAway(sides.past), { hl, hw } = areaFrame(piece);
    yield* drapeAreaSteps(soup, piece, softCell(hl, hw), sample, SOFT_LIFT, (x, z) => [away(x, z) / EDGE_M, past(x, z) / EDGE_M, 0], { cells: 8, edge: 0, bend: Math.min(0.25, lay.fade / 40) / EDGE_M });
  }
  return soup;
}
/** The same as plain arrays, to cross from the worker. */
export type SoftCorners = { position: Float32Array<ArrayBuffer>; normal: Float32Array<ArrayBuffer>; color: Float32Array<ArrayBuffer>; index: Uint32Array<ArrayBuffer> | null };
export function cornersOf(g: THREE.BufferGeometry | null): SoftCorners | null {
  if (!g) return null; const of = (k: string) => g.attributes[k].array as Float32Array<ArrayBuffer>;
  return { position: of('position'), normal: of('normal'), color: of('color'), index: g.index ? g.index.array as Uint32Array<ArrayBuffer> : null };
}
/** The way its streaks run: along its longer side, to an eighth of a turn, so that two halves of one ground agree. */
export const softAlong = (poly: V2[]): V2 => { const { u, v, hl, hw } = areaFrame(poly), w = hl >= hw ? u : v, a = (Math.round(Math.atan2(w[1], w[0]) / (Math.PI / 4) + 4) % 4) * (Math.PI / 4); return [Math.cos(a), Math.sin(a)]; };
/** The program of a ground that only begins and has streaks, and of every ground on a phone: 8 sums of noise at a point, no picture. */
const PLAIN_HEAD = /* glsl */`
uniform vec3 uGround, uStreak;
uniform vec4 uSoft;   // fade (m), how strong the streaks are, the way they run (x, z)
varying vec3 vSoftAt;
float softHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
float softNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(softHash(i), softHash(i + vec2(1, 0)), f.x), mix(softHash(i + vec2(0, 1)), softHash(i + vec2(1, 1)), f.x), f.y); }
`;
const PLAIN_COLOUR = /* glsl */`
{
  float away = vColor.r * ${EDGE_M}.0, along = dot(vSoftAt.xz, uSoft.zw), px = fwidth(away);
  float patches = softNoise(vSoftAt.xz / 47.0) * 0.65 + softNoise(vSoftAt.xz / 16.0 + 9.0) * 0.35;
  // the water drew them neither at one distance all along nor equally strong everywhere
  float drawn = away + (softNoise(vSoftAt.xz / 120.0 + 3.0) - 0.5) * 34.0 + (softNoise(vSoftAt.xz / 37.0 + 17.0) - 0.5) * 11.0, much = smoothstep(0.22, 0.68, softNoise(vSoftAt.xz / 170.0 + 41.0));
  // long thin streaks that start and stop; what is finer than a pixel is its own middle
  float wide = mix(softNoise(vec2(along / 52.0, drawn / 5.0)), 0.5, smoothstep(2.0, 6.0, px)), thin = mix(softNoise(vec2(along / 21.0 + 5.0, drawn / 1.7)), 0.5, smoothstep(0.6, 2.0, px));
  float line = wide * 0.62 + thin * 0.38 + (patches - 0.5) * 0.5, damp = softNoise(vec2(along / 74.0 + 31.0, drawn / 9.0));
  float strong = uSoft.y * (0.3 + 0.7 * much) * (1.0 - smoothstep(110.0, 210.0, away));   // the water that drew them did not come from farther
  vec3 c = uGround * (0.9 + 0.2 * patches) * (1.0 - 0.2 * strong * smoothstep(0.58, 0.8, damp));
  diffuseColor.rgb = mix(c, uStreak, strong * smoothstep(0.54, 0.72, line));
  diffuseColor.a = smoothstep(0.1, 0.9, away / uSoft.x + (patches - 0.5) * 0.9 + (wide - 0.5) * 0.3) * smoothstep(0.0, 0.15, away / uSoft.x)
    * smoothstep(0.1, 0.9, vColor.g * ${EDGE_M}.0 / 45.0 + (patches - 0.5) * 0.9 * step(vColor.g, 0.9)) * smoothstep(0.0, 7.0, vColor.g * ${EDGE_M}.0);
}`;
const HEAD = /* glsl */`
uniform vec3 uGround, uStreak, uMud;
uniform vec4 uMore;   // lines, how many metres from one to the next, mosaic, close
uniform vec4 uWet;    // wet, tracks, web, gravel
uniform vec3 uWay[${WAY}]; uniform int uWays;   // its points: x, z, half its width
uniform vec4 uSoft;   // fade (m), how strong the streaks are, the way they run (x, z)
varying vec3 vSoftAt;
float softHigh = 0.0, softShine = 0.0;   // how high it stands at this point (m), how wet it is
vec2 softShell = vec2(0.0);   // how much of a shell lies here, and how pale that one is
float softHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
float softNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(softHash(i), softHash(i + vec2(1, 0)), f.x), mix(softHash(i + vec2(0, 1)), softHash(i + vec2(1, 1)), f.x), f.y); }
// what is finer than a point of the picture is its own middle, and costs nothing there
float softCalm(vec2 p, float from, float to, float m){ return m >= to ? 0.5 : mix(softNoise(p), 0.5, smoothstep(from, to, m)); }
// how far this point is from the nearest border between two plates (in parts of a plate), and which plate it is
vec2 softPlate(vec2 p){ vec2 i = floor(p), f = fract(p); float a = 9.0, b = 9.0, id = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 g = vec2(x, y); float h = softHash(i + g); vec2 d = g + 0.5 + 0.42 * vec2(sin(h * 40.0), cos(h * 57.0)) - f; float l = dot(d, d);
    if (l < a) { b = a; a = l; id = h; } else if (l < b) b = l; }
  return vec2(sqrt(b) - sqrt(a), id); }
// one wheel's mark, where a car went once: lines far apart that bend, start and stop; .x how much of it, .y how far along, .z how far to one side of its middle
vec3 softTrack(vec2 p, vec2 way, float seed, float m){ float t = dot(p, way), s = dot(p, vec2(-way.y, way.x)) + (softNoise(vec2(t / 61.0, seed)) - 0.5) * 34.0, one = floor(s / 41.0), side = abs(s - (one + 0.5) * 41.0) - 0.78; if (abs(side) > 0.18 + m || m > 0.5) return vec3(0.0, t, side); float off = abs(side) + (softNoise(p / 0.11) - 0.5) * 0.05;
  return vec3((1.0 - smoothstep(0.07, 0.15 + m, off)) * smoothstep(0.5, 0.62, softNoise(vec2(t / 83.0 + one * 3.7, seed + one))) * (1.0 - smoothstep(0.12, 0.5, m)), t, side); }
// broken shells and grit lying at random, so many to the metre: .x how much of this point one covers, .y which one it is
vec2 softGrit(vec2 p, float per, float m, float many){ if (m * per >= 0.8) return vec2(0.0, 0.5); vec2 l = mat2(0.83, -0.56, 0.56, 0.83) * p * per, i = floor(l); float h = softHash(i + 7.0), t = h * 90.0;
  vec2 q = l - i - 0.5 - 0.24 * vec2(sin(h * 311.0), cos(h * 173.0)); q = mat2(cos(t), -sin(t), sin(t), cos(t)) * q;
  float size = 0.14 + 0.22 * fract(h * 57.0), r = max(length(q * vec2(1.0, 1.2 + 1.4 * fract(h * 91.0))) / size, (q.x * 0.8 + q.y * 1.7) / size + 0.35 + 0.5 * fract(h * 37.0));
  return vec2(step(fract(h * 13.0), many) * (1.0 - smoothstep(0.8, 1.0 + per * m, r)) * (1.0 - smoothstep(0.25, 0.8, m * per)), fract(h * 71.0)); }
// somebody walked here, long ago: a wandering line of footprints, left and right in turn, that stops and starts
float softSteps(vec2 p, vec2 d, float seed, float m){ float t = dot(p, d), s = dot(p, vec2(-d.y, d.x)) + 5.0 * softNoise(vec2(t / 29.0, seed)) + 1.1 * softNoise(vec2(t / 7.0, seed + 9.0)), one = floor(s / 41.0), n = floor(t / 0.68);
  vec2 q = vec2(t - (n + 0.5) * 0.68, s - (one + 0.5) * 41.0 - (mod(n, 2.0) - 0.5) * 0.2);
  if (abs(q.y) > 0.052 * (1.15 + 8.0 * m)) return 0.0;
  return (1.0 - smoothstep(0.8, 1.15 + 8.0 * m, length(q / vec2(0.14, 0.052)))) * smoothstep(0.42, 0.55, softNoise(vec2(t / 31.0 + one * 5.3, seed))) * (1.0 - smoothstep(0.03, 0.1, m)); }
// how far a point lies to one side of a piece of uWay
float softBeside(vec2 p, int i){ vec2 a = uWay[i - 1].xy, v = uWay[i].xy - a, w = p - a; return (v.x * w.y - v.y * w.x) / max(length(v), 0.01); }
// what was worn along uWay: .x paler tracks, .y darker ones, .z the two ruts of a pair of wheels, .w dust over all of it
vec4 softWorn(vec2 p, float patches, float m){
  float best = 1e18, on = 0.0, part = 0.0, half_ = 1.0, sum = 0.0; int here = 1;
  for (int i = 1; i < uWays; i++) { vec3 a = uWay[i - 1], b = uWay[i]; vec2 v = b.xy - a.xy, w = p - a.xy; float l = max(length(v), 0.01), t = clamp(dot(w, v) / (l * l), 0.0, 1.0); vec2 o = w - v * t; float d = dot(o, o);
    if (d < best) { best = d; here = i; part = t; on = sum + t * l; half_ = mix(a.z, b.z, t); } sum += l; }
  // toward the end of a piece it bends into the next one, half and half where they meet: no corner
  int next = clamp(part < 0.5 ? here - 1 : here + 1, 1, uWays - 1);
  float side = mix(softBeside(p, here), softBeside(p, next), 0.5 * smoothstep(0.0, 1.0, abs(part - 0.5) * 2.0));
  float pale = 1.0, dark = 1.0, rut = 0.0;
  for (int k = 0; k < 7; k++) { float n = float(k); if (half_ - 1.0 - abs(n - 3.0) * 5.0 <= 0.0) continue; float h = softHash(vec2(n + 1.0, uWay[0].x));
    float mid = ((n + 0.5) / 7.0 * 2.0 - 1.0) * 0.52 + (softNoise(vec2(on / 170.0 + n * 17.3, h)) - 0.5) * 1.25, off = abs(side - mid * half_ - (softNoise(vec2(on / 31.0 + n * 7.7, 3.0)) - 0.5) * 3.0);
    if (off >= 2.85 + m) continue;
    float used = smoothstep(0.28, 0.62, softNoise(vec2(on / 135.0 + n * 31.1, 9.0)) * 0.62 + (1.0 - abs(n / 6.0 - 0.4) * 1.6) * 0.3 + h * 0.12) * smoothstep(0.0, 4.0, half_ - 1.0 - abs(n - 3.0) * 5.0), w = 0.8 + 1.1 * h;   // a narrow way has room for one or two
    float v = (1.0 - smoothstep(w * 0.4, w * 1.5 + m, off)) * min(1.0, w / (0.6 * m + 0.01)) * used * (0.45 + 0.55 * softNoise(vec2(on / 17.0 + n * 5.0, 5.0)));
    if (k % 3 == 1) dark *= 1.0 - v * 0.8; else pale *= 1.0 - v;
    rut = max(rut, (1.0 - smoothstep(0.07, 0.16 + m, abs(off - 0.74))) * used * (1.0 - smoothstep(0.05, 0.25, m))); }
  float ends = smoothstep(0.0, 40.0, on) * smoothstep(0.0, 40.0, sum - on), dust = (1.0 - smoothstep(0.35, 1.15, abs(side) / half_ + (patches - 0.5) * 0.9)) * (0.35 + 0.65 * patches);
  return vec4(1.0 - pale, 1.0 - dark, rut, dust) * ends; }
`;
const COLOUR = /* glsl */`
{
  float away = vColor.r * ${EDGE_M}.0, along = dot(vSoftAt.xz, uSoft.zw), px = fwidth(away);
  float patches = softNoise(vSoftAt.xz / 47.0) * 0.65 + softNoise(vSoftAt.xz / 16.0 + 9.0) * 0.35;
  // the water drew them neither at one distance all along nor equally strong everywhere
  float drawn = away + (softNoise(vSoftAt.xz / 120.0 + 3.0) - 0.5) * 34.0 + (softNoise(vSoftAt.xz / 37.0 + 17.0) - 0.5) * 11.0;
  float wide = softCalm(vec2(along / 52.0, drawn / 5.0), 2.0, 6.0, px), salt = 0.0, mud = 0.0, dim = 0.0, strand = 0.0;   // strand: how thick lies what the last water left
  float far = length(vViewPosition), air = smoothstep(50.0, 220.0, far), tide = 0.0;   // tide: the streaks as they are seen from the air; from a few steps away crust and shells hide more than half of them
  vec3 c = uGround * (0.9 + 0.2 * patches);
  if (uSoft.y > 0.0 && away < 210.0) {   // long thin streaks that start and stop; the water that drew them did not come from farther
    float shown = uMore.z > 0.0 ? 0.43 + 0.57 * air : 1.0;
    float much = smoothstep(0.22, 0.68, softNoise(vSoftAt.xz / 170.0 + 41.0)), strong = uSoft.y * (0.3 + 0.7 * much) * (1.0 - smoothstep(110.0, 210.0, away)), thin = softCalm(vec2(along / 21.0 + 5.0, drawn / 1.7), 0.6, 2.0, px);
    c *= 1.0 - 0.2 * shown * strong * smoothstep(0.58, 0.8, softNoise(vec2(along / 74.0 + 31.0, drawn / 9.0)));
    tide = strong * smoothstep(0.54, 0.72, wide * 0.62 + thin * 0.38 + (patches - 0.5) * 0.5); salt = shown * tide;
  }
  float m = length(fwidth(vSoftAt.xz)) * 0.7;   // metres to a point of the picture
  float grain = softCalm(vSoftAt.xz / 1.3 + 5.0, 0.3, 1.0, m);
  if (uMore.z > 0.0) {   // crust and mud lie in washes of every size, drawn out the way the water went; what is finer than a point is its own middle
    vec2 q = vSoftAt.xz + 26.0 * (vec2(softNoise(vSoftAt.xz / 41.0 + vec2(3.0, 0.0)), softNoise(vSoftAt.xz / 41.0 + vec2(0.0, 7.0))) - 0.5) + 9.0 * (vec2(softNoise(vSoftAt.xz / 13.0 + vec2(0.0, 8.0)), softNoise(vSoftAt.xz / 13.0 + vec2(4.0, 0.0))) - 0.5);
    q = vec2(dot(q, uSoft.zw) / 2.1, dot(q, vec2(-uSoft.w, uSoft.z)));
    float fine = softCalm(q / 7.0 + 23.0, 1.5, 5.0, m), here = softNoise(q / 95.0 + 61.0) * 0.4 + softNoise(q / 34.0 + 37.0) * 0.28 + fine * 0.18 + grain * 0.14;
    salt = max(salt, uMore.z * smoothstep(0.47, 0.66, here) * (0.62 + 0.38 * grain) * (1.0 - 0.5 * air)); mud = uMore.z * (1.0 - smoothstep(0.36, 0.52, here)) * (0.35 + 0.65 * smoothstep(0.25, 0.7, grain * 0.6 + fine * 0.4));
    // broken white shell over it, thick in drifts, thin between them, washed out of the hollows
    float strewn = smoothstep(0.25, 0.7, softNoise(q / 11.0 + 83.0) * 0.6 + softCalm(vSoftAt.xz / vec2(2.7, 5.3) + vec2(57.0, 0.0), 1.0, 3.0, m) * 0.4);
    float sown = smoothstep(0.3, 0.7, softNoise(vSoftAt.xz / 27.0 + vec2(47.0, 0.0)) * 0.55 + softNoise(vSoftAt.xz / 9.0 + vec2(0.0, 53.0)) * 0.45);   // much of it here, hardly any there: paler and darker places some 5 to 30 m wide
    tide *= 0.55 + 0.45 * sown;   // the lines of the water are broken where little shell lies
    sown = 0.58 + 0.45 * (sown - 0.58); strewn = 0.5 + 0.6 * (strewn - 0.5);   // or they are a smear, seen flat, and blots from the air
    c *= 1.0 + uMore.z * (0.36 * sown - 0.21) * (1.0 - 0.6 * air); mud *= 1.0 - 0.85 * air;
    salt = max(salt * (0.7 + 0.45 * sown), uMore.z * uMore.w * (0.06 + 0.3 * strewn + 0.62 * sown) * (1.0 - 0.6 * mud) * (1.0 - 0.7 * air)); mud *= 1.0 - 0.4 * strewn;
    // low plates of crust with ragged edges, a few steps wide: a lit rim, a thin line of shadow below it
    float plates = step(0.01, uMore.w) * smoothstep(0.4, 0.85, uMore.z) * (1.0 - uWet.w) * (1.0 - 0.8 * smoothstep(70.0, 200.0, far));
    if (plates > 0.0) { vec2 at = vSoftAt.xz, lie = mat2(0.8, 0.6, -0.6, 0.8) * at;
      float high = softNoise(at / 5.3 + vec2(0.0, 71.0)) * 0.4 + softNoise(lie / 1.7 + vec2(43.0, 0.0)) * 0.27 + softCalm(at / 0.47 + vec2(5.0, 0.0), 0.25, 0.7, m) * 0.21 + softCalm(lie / 0.15, 0.06, 0.2, m) * 0.12 + (softCalm(at / 0.043, 0.015, 0.05, m) - 0.5) * 0.07;
      if (far < 36.0) { vec2 broke = softPlate(at / 0.62 + 0.35 * vec2(softNoise(at * 1.7), softNoise(at * 1.7 + vec2(0.0, 11.0)))); high += (broke.y - 0.5) * 0.17 * smoothstep(0.0, 0.13 + m, broke.x) * (1.0 - smoothstep(16.0, 34.0, far)); }   // dried crust breaks at angles
      float soft = 0.012 + 0.16 * min(m, 0.8), top = smoothstep(0.5 - soft, 0.5 + soft, high), close = 1.0 - smoothstep(14.0, 32.0, far);
      float under = close <= 0.0 ? 0.0 : smoothstep(0.478, 0.492, high) * (1.0 - smoothstep(0.492, 0.502, high)) * close * smoothstep(0.3, 0.6, softNoise(at / 2.9 + vec2(0.0, 13.0))), lit = smoothstep(0.5, 0.512, high) * (1.0 - smoothstep(0.52, 0.56, high)) * close;
      salt = clamp(salt * (1.0 - 0.25 * plates * (1.0 - top)) + plates * (0.24 * top - 0.08 + 0.1 * lit), 0.0, 1.0); dim = plates * (0.13 * under + 0.05 * (1.0 - top)); softHigh += plates * 0.018 * smoothstep(0.47, 0.54, high) * close * (1.0 - smoothstep(0.03, 0.12, m)); }
  }
  if (uMore.x > 0.0) {   // the shores of other years, a bundle of thin pale lines of salt with dark weed between them, no two as wide or as far apart
    float at = (away + (softNoise(vSoftAt.xz / 88.0 + 7.0) - 0.5) * 18.0 + (softNoise(vSoftAt.xz / 23.0 + 3.0) - 0.5) * 3.2 + (softNoise(vSoftAt.xz / 6.0) - 0.5) * 0.9) / uMore.y, blur = px / uMore.y;
    float f = softNoise(vec2(at * 1.25, 5.0)) * 0.55 + softCalm(vec2(at * 3.6, 9.0), 0.1, 0.35, blur) * 0.45, held = smoothstep(0.42, 0.66, softNoise(vec2(vSoftAt.x / 76.0 + at * 0.35, vSoftAt.z / 76.0)) * 0.55 + softNoise(vSoftAt.xz / 27.0 + at * 1.7) * 0.3 + softNoise(vSoftAt.xz / 9.0 + 3.0) * 0.15);
    float broad = 0.5 + 0.09 * softNoise(vSoftAt.xz / 33.0 + 19.0);   // a line is broad here, thin there, and runs out
    float seen = uMore.x * (1.0 - smoothstep(4.5, 10.5, away / uMore.y + (patches - 0.5) * 5.0)) * (1.0 - smoothstep(0.5, 1.2, blur)), crest = smoothstep(broad, broad + 0.13, f) * held, weed = (1.0 - smoothstep(0.33, 0.47, f)) * smoothstep(0.4, 0.68, softNoise(vSoftAt.xz / 19.0) * 0.6 + grain * 0.4);
    if (uMore.y < 5.0) {   // the last high waters: bits of weed and shell, thick along two wandering lines with long gaps, thinner to both sides
      vec2 at = vSoftAt.xz; float laid = 0.0;
      for (int i = 0; i < 2; i++) { float n = float(i) * 19.0; float off = away - 2.4 - 2.6 * float(i) + (softNoise(at / 11.0 + vec2(n, 3.0)) - 0.5) * 5.0 + (softNoise(at / 2.6 + vec2(7.0, n)) - 0.5) * 1.6 + (softNoise(at / 0.7 + n) - 0.5) * 0.5;
        laid = max(laid, exp(-off * off * (off > 0.0 ? 1.6 : 6.0)) * smoothstep(0.42, 0.62, softNoise(at / 6.3 + vec2(0.0, 47.0 + n)) * 0.65 + softNoise(at / 1.4 + n) * 0.35)); }
      float bits = softNoise(at / 0.13) * 0.55 + softNoise(at.yx / 0.055) * 0.45;
      weed = mix(smoothstep(-0.05, 0.05, bits - 0.86 + 0.42 * laid), 0.35 * laid * laid, smoothstep(0.035, 0.1, m)) * (1.0 - smoothstep(40.0, 110.0, length(vViewPosition)));
      strand = laid; crest *= 0.4; softHigh += 0.012 * weed * (1.0 - smoothstep(0.02, 0.06, m)); seen = uMore.x; salt *= 1.0 - weed; }
    salt = mix(salt, max(salt * 0.4, crest * (0.7 + 0.3 * grain)), seen); mud = mix(mud, max(mud * 0.5, weed * 0.9), seen);
    softHigh += crest * 0.045 * seen * (1.0 - smoothstep(0.04, 0.35, m));   // seen as a rise from near by only
  }
  if (uWet.x > 0.0) softShine = uWet.x * smoothstep(0.3, 1.0, away / uSoft.x + (patches - 0.5) * 0.8 + (wide - 0.5) * 0.5) * (0.45 + 0.55 * smoothstep(0.3, 0.65, softNoise(vSoftAt.xz / vec2(3.1, 2.3) + 11.0) * 0.6 + grain * 0.4));   // wet in patches: a broken shimmer, no mirror
  if (uMore.w > 0.0 && m < 0.22) {   // from a few steps away
    float near = uMore.w * (1.0 - smoothstep(0.06, 0.22, m)), thin = m * 1.2; vec2 at = vSoftAt.xz, lie = mat2(0.8, 0.6, -0.6, 0.8) * at;
    // only a few damp hollows have dried into plates; their borders are nowhere equally wide, often stop, and sand has run into them
    vec2 big = vec2(9.0, 0.5); float dried = 0.0, rim = 0.0, crack = 0.0, hollow = smoothstep(0.56, 0.72, softNoise(at / 17.0 + vec2(5.0, 0.0))) * (1.0 - softShine) * (1.0 - uWet.w) * (1.0 - step(0.001, uWet.x));   // and none in ground that is wet: it lies on under the water, clear to the eye
    if (hollow > 0.0) dried = hollow * smoothstep(0.43, 0.64, softNoise(at / 6.1 + vec2(71.0, 0.0)) * 0.62 + softNoise(at / 1.7 + vec2(13.0, 0.0)) * 0.38);
    if (dried > 0.0) {
      vec2 bent = at + 0.16 * vec2(softNoise(at * 2.1), softNoise(at * 2.1 + vec2(0.0, 19.0))) + 0.05 * vec2(softNoise(at * 7.3 + vec2(3.0, 0.0)), softNoise(at * 7.3 + vec2(0.0, 41.0))); big = softPlate(bent / 0.37);
      float gape = smoothstep(0.22, 0.8, softNoise(at * 2.6 + vec2(9.0, 0.0)));
      if (m < 0.06) rim = (1.0 - smoothstep(0.02 * gape, 0.012 + 0.045 * gape + thin / 0.37, big.x)) * dried * smoothstep(0.02, 0.25, gape) * (0.35 + 0.65 * softNoise(at * 9.0 + vec2(0.0, 23.0))) * (1.0 - smoothstep(0.015, 0.06, m));
      if (m < 0.035) crack = (1.0 - smoothstep(0.03, 0.05 + 0.08 * gape + thin / 0.115, softPlate(bent / 0.115 + vec2(31.0, 0.0)).x)) * smoothstep(0.45, 0.65, softNoise(at / 1.9 + vec2(27.0, 0.0))) * dried * (1.0 - smoothstep(0.01, 0.035, m));
    }
    float lump = softNoise(at * 5.0) * 0.55 + softNoise(lie * 13.0) * 0.45, sand = m >= 0.03 ? 0.5 : mix(softNoise(lie * 95.0) * 0.55 + softNoise(lie * 41.0) * 0.45, 0.5, smoothstep(0.008, 0.03, m)), mid = softNoise(at * 1.3 + vec2(3.0, 0.0));
    // shells lie in drifts; from farther away a drift is a paler patch
    float drift = smoothstep(0.42, 0.72, softNoise(at / vec2(2.7, 5.3) + vec2(57.0, 0.0)) * 0.6 + softNoise(at * vec2(1.9, 1.1) + vec2(7.0, 0.0)) * 0.4) * (1.0 - 0.75 * mud);
    vec2 a = softGrit(at, 24.0, m, 0.09 + 0.6 * max(strand, drift * drift) + uWet.w * (0.12 + 0.3 * mid)), b = softGrit(at + vec2(3.1, 0.0), 61.0, m, 0.07 + 0.2 * drift + 0.7 * drift * drift + uWet.w * (0.3 + 0.4 * mid)); float up = smoothstep(0.15, 0.6, salt), shell = near * (0.75 - 0.2 * uWet.w) * max(a.x, b.x * 0.8);
    c *= 1.0 + near * ((big.y - 0.5) * 0.1 * dried + (sand - 0.5) * 0.4 + (lump - 0.5) * 0.2 + (mid - 0.5) * 0.22 - 0.12 * dried - (rim * 0.34 + crack * 0.22));
    salt = max(salt * (1.0 - near * (0.3 * (1.0 - lump) + 0.22 * (1.0 - sand) + 0.25 * (1.0 - mid) + 0.3 * rim)), near * drift * 0.3);
    softShell = vec2(shell, a.x > 0.1 ? a.y : b.y);
    float calm = m >= 0.11 ? 0.0 : smoothstep(0.35, 0.65, softNoise(at / 7.3 + vec2(0.0, 67.0)) * 0.7 + softNoise(at / 2.9 + vec2(19.0, 0.0)) * 0.3) * (1.0 - smoothstep(0.03, 0.11, m));   // smooth here, uneven there; from farther a flat view would make furrows of it
    softHigh += near * (calm * ((lump - 0.5) * 0.011 + (mid - 0.5) * 0.012) + (sand - 0.5) * 0.002 - rim * (1.0 - smoothstep(0.012, 0.045, m)) * mix(0.012, 0.002, up) - crack * 0.006 * (1.0 - up) + a.x * 0.0022 + b.x * 0.0009);
  }
  if (uWet.y > 0.0 && m < 0.5) {   // tyre marks press the crust in and turn up the damp ground under it
    vec3 a = softTrack(vSoftAt.xz, vec2(0.94, 0.34), 3.0, m), b = softTrack(vSoftAt.xz, vec2(-0.5, 0.866), 11.0, m); if (b.x > a.x) a = b; b = softTrack(vSoftAt.xz, vec2(-0.93, 0.37), 23.0, m); if (b.x > a.x) a = b;
    if (a.x > 0.0) {   // slanted lugs, to both sides of the middle, left only where the ground was damp enough to hold them
    float kept = smoothstep(0.45, 0.7, softNoise(vSoftAt.xz / 0.8 + vec2(0.0, 31.0)) * 0.6 + softNoise(vSoftAt.xz / 3.7) * 0.4) * (1.0 - smoothstep(0.006, 0.02, m)), lug = 0.5 + 0.5 * sin(a.y * 52.0 + abs(a.z) * 46.0), tread = 0.85 + (lug - 0.5) * 0.3 * kept, pressed = a.x * uWet.y * (0.7 + 0.3 * softNoise(vSoftAt.xz / 1.3 + vec2(17.0, 0.0)));
    salt *= 1.0 - 0.7 * pressed; c *= 1.0 - 0.3 * pressed * tread; softHigh -= pressed * (0.012 + 0.004 * lug * kept); }
  }
  if (uMore.z > 0.0 && uMore.w > 0.0 && m < 0.1) { float trod = max(softSteps(vSoftAt.xz, vec2(0.6, 0.8), 5.0, m), softSteps(vSoftAt.xz, vec2(0.98, -0.2), 17.0, m)); c *= 1.0 - 0.24 * trod; salt *= 1.0 - 0.5 * trod; softHigh -= 0.014 * trod; }
  float edge = 1.0;
  if (uWet.w > 0.0) {   // gravel: a low heap that ends ragged against the bare earth, its larger stones along that edge; bald and stained where a car stands
    vec2 at = vSoftAt.xz, cell = floor(at / 13.0), o = at - (cell + 0.25 + 0.5 * vec2(softHash(cell + 3.0), softHash(cell + 8.0))) * 13.0; float t = softHash(cell) * 6.28, has = softHash(cell + 21.0); o = mat2(cos(t), -sin(t), sin(t), cos(t)) * o;
    float rag = (softNoise(at / 1.9 + vec2(3.0, 0.0)) - 0.5) * 1.7 + (softNoise(at / 0.45) - 0.5) * 1.5 + (softCalm(at / 0.13, 0.03, 0.12, m) - 0.5);
    float bald = has < 0.45 ? 99.0 : (length(o / vec2(2.5, 1.15)) - 1.0) * 1.1, line = away - 1.8 + rag * 0.6, w = 0.03 + m, thick = 0.3 + 0.7 * smoothstep(-0.4, 0.5, bald + rag * 0.6);   // fewer stones on a bald place, never none
    edge = smoothstep(-w, w, line); softHigh += uWet.w * (0.03 * smoothstep(-0.02, 0.22, line) + 0.012 * thick);
    float brim = step(uSoft.x, 10.0) * smoothstep(-0.25, 0.0, line) * (1.0 - smoothstep(0.1, 0.5, line)); vec2 g = softGrit(at + vec2(0.0, 5.3), 9.0, m, uWet.w * (0.2 + 0.7 * brim) * thick), k = softGrit(at + vec2(2.7, 0.0), 21.0, m, uWet.w * 0.75 * thick);
    if (k.x > 0.1) softShell = vec2(max(softShell.x, 0.6 * k.x), k.y);
    if (g.x > 0.1) softShell = vec2(max(softShell.x, 0.85 * g.x), g.y);
    softHigh += 0.012 * g.x + 0.004 * k.x;
    float oil = step(0.9, has) * (0.5 + 0.5 * (1.0 - smoothstep(25.0, 60.0, length(vViewPosition)))) * (1.0 - smoothstep(0.5, 1.0, length(o / vec2(0.75, 0.5)) + rag * 0.35)); c *= 1.0 - 0.55 * oil; salt *= 1.0 - oil; softShell.x *= 1.0 - 0.7 * oil; edge = max(edge, 0.8 * oil);
  }
  float worn = 1.0;
  if (uWet.z > 0.0) { vec4 w = softWorn(vSoftAt.xz, patches, m); float by = 1.0 - smoothstep(0.03, 0.3, m);   // close by the packed ground itself is seen
    worn = uWet.z * clamp((0.26 + 0.2 * by) * w.w + mix(0.55, 0.8, by) * w.x + 0.5 * w.y + 0.3 * w.z, 0.0, 1.0);
    c *= (1.0 - 0.5 * w.y / (w.x + w.y + 0.25 * w.w + 1e-4)) * (1.0 - 0.22 * w.z); softHigh -= 0.02 * w.z; }
  salt = max(salt, tide * air);
  c = mix(c, uMud * (0.8 + 0.4 * patches), mud * 0.75 * (1.0 - salt)); c = mix(c, uStreak * (0.85 + 0.1 * patches + 0.1 * grain), salt * (1.0 - 0.6 * softShine)); c = mix(c, uStreak * mix(0.55, 1.12, softShell.y), softShell.x);
  diffuseColor.rgb = c * (1.0 - 0.26 * softShine) * (1.0 - dim);
  if (uWet.x > 0.0) away -= uWet.x * ((1.0 - softNoise(vSoftAt.xz / 16.0 + vec2(0.0, 15.0))) * 1.7 + (1.0 - softNoise(vSoftAt.xz / 5.3)) * 0.8);   // the last wave ran out farther here than there; only ever inward, or the outline itself shows as a straight line
  diffuseColor.a = smoothstep(0.1, 0.9, away / uSoft.x + (patches - 0.5) * 0.9 + (wide - 0.5) * 0.3) * smoothstep(0.0, 0.15, away / uSoft.x)
    * smoothstep(0.1, 0.9, vColor.g * ${EDGE_M}.0 / 45.0 + (patches - 0.5) * 0.9 * step(vColor.g, 0.9)) * smoothstep(0.0, 7.0, vColor.g * ${EDGE_M}.0) * worn;
  if (uWet.w > 0.0) diffuseColor.a = mix(diffuseColor.a, edge, uWet.w * step(uSoft.x, 10.0));   // where it begins over many metres there is no heap's edge
}`;
/** What stands up from it takes the light: from its height at the points beside this one, as a bump map does. */
const LIGHT = /* glsl */`
{
  vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition); vec2 most = 0.6 * vec2(length(sx), length(sy)); float hx = clamp(dFdx(softHigh), -most.x, most.x), hy = clamp(dFdy(softHigh), -most.y, most.y);   // no step is steeper than this: at a hard one the light tipped over into black dots
  if (uMore.x + uMore.w + uWet.y + uWet.z > 0.0) { vec3 a = cross(sy, normal), b = cross(normal, sx); float det = dot(sx, a); normal = normalize(max(abs(det), 1e-9) * normal - sign(det) * (hx * a + hy * b)); }
}`;
const made = new Map<string, THREE.MeshStandardMaterial>();
/** Does this ground need more than the plain program? Never on a phone, where every sum at a point of the picture counts. */
export const softRich = (of: SoftGround): boolean => { const n = softMore(of.more ?? {}); return smallThings() && n.lines + n.mosaic + n.close + n.wet + n.tracks + n.web + n.gravel > 0; };
/** #10723: the noise of the close program is read from one small picture made here once, not worked out each time: some 70 sums of four
 *  random numbers each were most of a program that took the graphics card three times as long to make ready as a usual one. A point holds the four
 *  random numbers at the corners of a square, the very ones `softHash` gives, and the shader runs between them as before: no filter of the
 *  card, whose 1/256 would show as steps, and it comes again where it always did, every 512 squares. `?softnoise=sums`: worked out, to compare. */
export const NOISE_SIDE = 512;
const SUMMED = HEAD.slice(HEAD.indexOf('float softNoise(vec2 p){'), HEAD.indexOf('// what is finer than a point of the picture'));
const READ = `uniform highp sampler2D uSoftNoise;
float softNoise(vec2 p){ vec2 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); vec4 h = texelFetch(uSoftNoise, ivec2(i) & ${NOISE_SIDE - 1}, 0); return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y); }
`;
const READ_HEAD = HEAD.replace(SUMMED, READ);
/** The numbers in it, as `softHash` works them out, with a card's 32-bit numbers: rounded otherwise it is another ground. */
export function noiseBytes(): Uint8Array {
  const n = NOISE_SIDE, one = new Uint8Array(n * n), out = new Uint32Array(n * n), F = Math.fround, part = (v: number) => F(v - Math.floor(v)), far = F(33.33), last = F(7.13);
  const a = Float32Array.from({ length: n }, (_, x) => part(F(x * F(0.1031)))), over = a.map((v) => v + far);
  for (let y = 0, k = 0; y < n; y++) {
    const b = part(F(y * F(0.1130))), up = F(b + far);
    for (let x = 0; x < n; x++) { const d = F(F(a[x] * up) + F(b * over[x])), p = F(a[x] + d), q = F(b + d), v = F(F(F(F(p + q) * p) * last) + q); one[k++] = (v - Math.floor(v)) * 255 + 0.5; }
  }
  // the lowest byte is the first of a point on every machine a browser runs on
  for (let y = 0, k = 0; y < n; y++) { const row = y * n, next = ((y + 1) % n) * n; for (let x = 0; x < n; x++) { const e = (x + 1) & (n - 1); out[k++] = one[row + x] | one[row + e] << 8 | one[next + x] << 16 | one[next + e] << 24; } }
  return new Uint8Array(out.buffer);
}
let noise: THREE.DataTexture | null = null;
const noisePicture = () => { if (!noise) { noise = new THREE.DataTexture(noiseBytes(), NOISE_SIDE, NOISE_SIDE); noise.name = 'soft ground noise'; noise.needsUpdate = true; } return noise; };   // read point by point: no filter, no smaller versions
const summed = () => typeof location !== 'undefined' && new URLSearchParams(location.search).get('softnoise') === 'sums';
/** What the page's own program for a rough surface gets for such a ground. */
export const softText = (rich: boolean, read = false): { head: string; colour: string; light: string } => (rich ? { head: read ? READ_HEAD : HEAD, colour: COLOUR, light: LIGHT } : { head: PLAIN_HEAD, colour: PLAIN_COLOUR, light: '' });
export function softGround(of: SoftGround, rich = softRich(of)): THREE.MeshStandardMaterial {
  const key = `${rich} ${JSON.stringify(of)}`, hit = made.get(key); if (hit) return hit;
  const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, transparent: true, depthWrite: false }); m.name = 'soft ground';
  const more = softMore(of.more ?? {}), read = rich && !summed(), text = softText(rich, read);   // the plain program knows no lines: there streaks stand for them
  m.onBeforeCompile = (shader) => {
    if (read) shader.uniforms.uSoftNoise = { value: noisePicture() };
    Object.assign(shader.uniforms, { uMud: { value: new THREE.Color(more.mud) }, uMore: { value: new THREE.Vector4(more.lines, more.every, more.mosaic, more.close) }, uWet: { value: new THREE.Vector4(more.wet, more.tracks, more.web, more.gravel) }, uWay: { value: new Float32Array(Array.from({ length: WAY }, (_, i) => more.way[i] ?? [0, 0, 1]).flat()) }, uWays: { value: more.way.length }, uGround: { value: new THREE.Color(of.color) }, uStreak: { value: new THREE.Color(of.streak) }, uSoft: { value: new THREE.Vector4(of.fade, rich ? of.streaks : Math.max(of.streaks, 0.8 * more.lines), ...of.along) } });
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vSoftAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvSoftAt = (modelMatrix * vec4(transformed, 1.0)).xyz;');
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>${text.head}`).replace('#include <color_fragment>', text.colour);
    if (rich) shader.fragmentShader = shader.fragmentShader.replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, 0.82, softShine);').replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>${text.light}`);
  };
  m.customProgramCacheKey = () => (rich ? read ? 'soft-ground/near, read' : 'soft-ground/near' : 'soft-ground');
  made.set(key, m); return m;
}
