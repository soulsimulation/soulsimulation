// #10526: painted ground without an outline to be seen: it begins over `fade` metres, ragged, and broken streaks run along
// its edge as salt and damp earth do along a water's. A lawn/1 whose kind gives a `fade` is drawn so. All of it is worked out
// a pixel at a time from two numbers, the distance to the outline (in the corners' colour, `EDGE_M`) and the place, so the
// ground under it needs few triangles and no picture.
import { areaFrame } from '@souls/generators';
import * as THREE from 'three';

/** The corners carry two distances in these units, since a colour is what they have: to the outline (red), and to the sides
 *  where the ground only runs out, without a streak (green). */
export const EDGE_M = 256;
const BLOCK_M = 32;
/** How high it lies over the ground. Its joined squares may be 5 mm off (soup.ts `far`): it is still over the ground and under
 *  every ordinary painted ground (2 cm). Which of two soft ones is on top their `softOrder` says, not their height. */
export const SOFT_LIFT = 0.014;
/** A wide soft edge lies under a narrower one, and of two alike the larger under the smaller. */
export const softOrder = (fade: number, m2: number) => -1 - fade / 1000 - Math.min(m2, 9e6) / 1e11;
export type SoftGround = { color: string; fade: number; streaks: number; streak: string; along: [number, number]; more?: Partial<SoftMore> };
/** #10681: what else such a ground can have, each 0 (none) unless its kind or the world gives it.
 *  `lines`: how strong the lines are that a falling water left one below the other, `every` so many metres from the edge;
 *  `mosaic`: how much of it is a patchwork of crust (in the streaks' colour) and mud; `close`: what is seen from a few steps
 *  away: plates with cracks between them, lumps, grit and broken shells; `wet`: how dark and shining it is, inward from its
 *  edge; `tracks`: how clear the tyre marks are that cross it; `web`: it is nothing but what many feet or wheels wore into the
 *  ground there: tracks of uneven width that run along it, cross, split and fade, with the ground itself between them. */
export type SoftMore = { lines: number; every: number; mosaic: number; close: number; wet: number; tracks: number; web: number; mud: string };
const share = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0);
export const softMore = (p: Record<string, unknown>): SoftMore => ({ lines: share(p.lines), every: typeof p.every === 'number' && p.every >= 2 ? p.every : 10, mosaic: share(p.mosaic), close: share(p.close), wet: share(p.wet), tracks: share(p.tracks), web: share(p.web), mud: typeof p.mud === 'string' ? p.mud : '#8a7a66' });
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
/** The way its streaks run: along its longer side, to an eighth of a turn, so that two halves of one ground agree. */
export const softAlong = (poly: V2[]): V2 => { const { u, v, hl, hw } = areaFrame(poly), w = hl >= hw ? u : v, a = (Math.round(Math.atan2(w[1], w[0]) / (Math.PI / 4) + 4) % 4) * (Math.PI / 4); return [Math.cos(a), Math.sin(a)]; };
const HEAD = /* glsl */`
uniform vec3 uGround, uStreak, uMud;
uniform vec4 uMore;   // lines, how many metres from one to the next, mosaic, close
uniform vec3 uWet;    // wet, tracks, web
uniform vec4 uSoft;   // fade (m), how strong the streaks are, the way they run (x, z)
varying vec3 vSoftAt;
float softHigh = 0.0, softShine = 0.0;   // how high it stands at this point (m), how wet it is
float softHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
float softNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(softHash(i), softHash(i + vec2(1, 0)), f.x), mix(softHash(i + vec2(0, 1)), softHash(i + vec2(1, 1)), f.x), f.y); }
// how far this point is from the nearest border between two plates (in parts of a plate), and which plate it is
vec2 softPlate(vec2 p){ vec2 i = floor(p), f = fract(p); float a = 9.0, b = 9.0, id = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 g = vec2(x, y); float h = softHash(i + g); vec2 d = g + 0.5 + 0.42 * vec2(sin(h * 40.0), cos(h * 57.0)) - f; float l = dot(d, d);
    if (l < a) { b = a; a = l; id = h; } else if (l < b) b = l; }
  return vec2(sqrt(b) - sqrt(a), id); }
// one wheel's mark, where a car went once: lines far apart that bend, start and stop; .x how much of it, .y how far along
vec2 softTrack(vec2 p, vec2 way, float seed, float m){ float t = dot(p, way), s = dot(p, vec2(-way.y, way.x)) + (softNoise(vec2(t / 61.0, seed)) - 0.5) * 34.0, one = floor(s / 41.0), off = abs(abs(s - (one + 0.5) * 41.0) - 0.78);
  return vec2((1.0 - smoothstep(0.1, 0.15 + m, off)) * smoothstep(0.5, 0.62, softNoise(vec2(t / 83.0 + one * 3.7, seed + one))) * (1.0 - smoothstep(0.12, 0.5, m)), t); }
// worn lines that follow an outline, each bent its own way: .x how worn it is here, .y how deep the wheels' two ruts are
vec2 softWorn(vec2 p, float away, float seed, float gap, float bend, float m){
  float at = away + (softNoise(p / 97.0 + seed) - 0.5) * bend + (softNoise(p / 29.0 + seed * 1.7) - 0.5) * bend * 0.22 + seed, one = floor(at / gap), off = abs(at - (one + 0.5) * gap), h = softHash(vec2(one, seed));
  float used = smoothstep(0.36, 0.62, softNoise(p / 118.0 + vec2(one * 5.3, seed * 3.1)) * 0.75 + h * 0.35), half_ = mix(0.75, 1.9, h) * (0.7 + 0.6 * softNoise(p / 13.0 + seed)), soft = 0.5 + m;
  float flat_ = (1.0 - smoothstep(half_ - soft * 0.5, half_ + soft, off)) * min(1.0, half_ / (0.5 * m + 0.01));
  return vec2(flat_ * used * (0.45 + 0.55 * h), (1.0 - smoothstep(0.1, 0.2 + m, abs(off - 0.72))) * used * (1.0 - smoothstep(0.05, 0.25, m))); }
`;
const COLOUR = /* glsl */`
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
  float salt = strong * smoothstep(0.54, 0.72, line), mud = 0.0;
  float m = length(fwidth(vSoftAt.xz)) * 0.7;   // metres to a point of the picture
  if (uMore.z > 0.0) {   // crust and mud lie in patches of every size; what is finer than a point is its own middle
    float fine = mix(softNoise(vSoftAt.xz / 5.5 + 23.0), 0.5, smoothstep(1.5, 4.0, m)), grain = mix(softNoise(vSoftAt.xz / 1.3 + 5.0), 0.5, smoothstep(0.4, 1.0, m));
    float here = softNoise(vSoftAt.xz / 88.0 + 61.0) * 0.46 + softNoise(vSoftAt.xz / 27.0 + 37.0) * 0.28 + fine * 0.18 + grain * 0.08;
    salt = max(salt, uMore.z * smoothstep(0.53, 0.6, here)); mud = uMore.z * smoothstep(0.47, 0.4, here);
  }
  if (uMore.x > 0.0) {   // the shores of other years: pale salt where each stood longest, and a dark rim of weed below it. None lies as far from the next as the last did
    float at = (away + (softNoise(vSoftAt.xz / 71.0 + 7.0) - 0.5) * 15.0 + (softNoise(vSoftAt.xz / 19.0 + 3.0) - 0.5) * 4.0 + (softNoise(vSoftAt.xz / 4.3) - 0.5) * 1.1) / uMore.y; at += (softNoise(vec2(at * 0.8, 5.0)) - 0.5) * 1.3;
    float one = floor(at), in1 = at - one, blur = px / uMore.y, there = softHash(vec2(one, 3.0));
    float held = smoothstep(0.42, 0.68, softNoise(vSoftAt.xz / 83.0 + one * 7.3) * 0.75 + there * 0.35), broken = 0.35 + 0.65 * smoothstep(0.25, 0.6, softNoise(vSoftAt.xz / 6.5 + one * 5.1)), broad = 0.12 + 0.34 * there * (0.5 + softNoise(vSoftAt.xz / 37.0 + one));
    float crest = smoothstep(0.0, 0.2 + blur, in1) * (1.0 - smoothstep(broad, broad + 0.22 + blur, in1)), weed = smoothstep(0.62, 0.76 + blur, in1) * (1.0 - smoothstep(0.8, 1.0 + blur, in1)) * smoothstep(0.35, 0.6, softNoise(vSoftAt.xz / 23.0 + one * 3.0));
    float seen = uMore.x * (1.0 - smoothstep(0.5, 1.2, blur)); salt = mix(salt, max(salt * 0.55, crest * held * broken), seen); mud = mix(mud, max(mud * 0.7, weed * held), seen);
    softHigh += crest * held * 0.05 * seen;
  }
  softShine = uWet.x * smoothstep(0.3, 1.0, away / uSoft.x + (patches - 0.5) * 0.8 + (wide - 0.5) * 0.5);
  if (uMore.w > 0.0 && m < 0.25) {   // from a few steps away
    float near = uMore.w * (1.0 - smoothstep(0.08, 0.25, m)), thin = m * 1.3;
    vec2 bent = vSoftAt.xz + 0.3 * vec2(softNoise(vSoftAt.xz * 1.1), softNoise(vSoftAt.xz * 1.1 + 19.0)) + 0.07 * vec2(softNoise(vSoftAt.xz * 5.3 + 3.0), softNoise(vSoftAt.xz * 5.3 + 41.0));
    vec2 big = softPlate(bent / 0.62), small = softPlate(bent / 0.17 + 31.0);
    // it has dried into plates here and there only, and their borders are nowhere equally wide
    float dried = smoothstep(0.38, 0.62, softNoise(vSoftAt.xz / 7.7 + 71.0) * 0.7 + softNoise(vSoftAt.xz / 2.3 + 13.0) * 0.3) * (1.0 - softShine), fine2 = smoothstep(0.5, 0.7, softNoise(vSoftAt.xz / 2.9 + 27.0)) * dried, gape = 0.25 + 1.3 * softNoise(vSoftAt.xz * 1.7 + 9.0);
    float rim = (1.0 - smoothstep(0.015 * gape, 0.075 * gape + thin / 0.62, big.x)) * dried, crack = (1.0 - smoothstep(0.02, 0.08 * gape + thin / 0.17, small.x)) * fine2 * (1.0 - smoothstep(0.02, 0.06, m));
    float lump = softNoise(vSoftAt.xz * 5.0) * 0.6 + softNoise(vSoftAt.xz * 13.0 + 7.0) * 0.4, sand = mix(softNoise(vSoftAt.xz * 95.0) * 0.6 + softNoise(vSoftAt.xz * 41.0) * 0.4, 0.5, smoothstep(0.008, 0.03, m));
    vec2 lie = mat2(0.83, 0.56, -0.56, 0.83) * vSoftAt.xz * 26.0, cell = floor(lie); float is = softHash(cell + 7.0), turn = is * 90.0; vec2 in2 = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * (fract(lie) - 0.5 - 0.2 * vec2(sin(is * 311.0), cos(is * 173.0)));
    float drifts = smoothstep(0.45, 0.75, softNoise(vSoftAt.xz / 3.7 + 57.0)), shell = step(0.96 - 0.3 * drifts, is) * (1.0 - smoothstep(0.1, 0.17, length(in2 * vec2(1.0, 1.9)))) * (1.0 - smoothstep(0.01, 0.035, m)) * (1.0 - 0.7 * mud);
    // on crust the salt has grown up along the borders; in mud they are open
    float up = smoothstep(0.15, 0.6, salt);
    c *= 1.0 + near * ((big.y - 0.5) * 0.12 * dried + (sand - 0.5) * 0.42 + (lump - 0.5) * 0.24 - (1.0 - up) * (rim * 0.3 + crack * 0.3));
    salt = max(salt, near * up * rim * 0.8) * (1.0 - near * 0.22 * (1.0 - lump) - near * 0.2 * up * (1.0 - sand)); salt = max(salt, near * shell * 0.85);
    softHigh += near * ((lump - 0.5) * 0.035 + (sand - 0.5) * 0.005 + rim * mix(-0.016, 0.01, up) - crack * 0.008 * (1.0 - up) + shell * 0.004);
  }
  if (uWet.y > 0.0 && m < 0.5) {   // tyre marks press the crust in and turn up the damp ground under it
    vec2 a = softTrack(vSoftAt.xz, vec2(0.94, 0.34), 3.0, m), b = softTrack(vSoftAt.xz, vec2(-0.5, 0.866), 11.0, m); if (b.x > a.x) a = b;
    float tread = mix(0.7 + 0.3 * step(0.5, fract(a.y * 7.0)), 0.85, smoothstep(0.01, 0.04, m)), pressed = a.x * uWet.y;
    salt *= 1.0 - 0.7 * pressed; c *= 1.0 - 0.3 * pressed * tread; softHigh -= 0.025 * pressed * tread;
  }
  float worn = 1.0;
  if (uWet.z > 0.0) {   // three sets of them, each with its own bends, so they cross and part
    vec2 a = softWorn(vSoftAt.xz, away, 13.0, 11.0, 30.0, m), b = softWorn(vSoftAt.xz, away, 47.0, 17.0, 62.0, m), d = softWorn(vSoftAt.xz, away, 83.0, 26.0, 110.0, m);
    float all = 1.0 - (1.0 - a.x) * (1.0 - b.x) * (1.0 - d.x), rut = max(a.y, max(b.y, d.y)), dust = smoothstep(0.3, 0.75, softNoise(vSoftAt.xz / 41.0 + 77.0) * 0.6 + patches * 0.4);
    worn = uWet.z * clamp(all * (0.75 + 0.35 * wide) + 0.16 * dust, 0.0, 1.0); worn = max(worn, uWet.z * rut * 0.5);
    c *= 1.0 - 0.16 * rut; softHigh -= 0.02 * rut;
  }
  c = mix(c, uMud * (0.86 + 0.28 * patches), mud * 0.8 * (1.0 - salt)); c = mix(c, uStreak * (0.94 + 0.12 * patches), salt * (1.0 - 0.6 * softShine));
  diffuseColor.rgb = c * (1.0 - 0.36 * softShine);
  diffuseColor.a = smoothstep(0.1, 0.9, away / uSoft.x + (patches - 0.5) * 0.9 + (wide - 0.5) * 0.3) * smoothstep(0.0, 0.15, away / uSoft.x)
    * smoothstep(0.1, 0.9, vColor.g * ${EDGE_M}.0 / 45.0 + (patches - 0.5) * 0.9 * step(vColor.g, 0.9)) * smoothstep(0.0, 7.0, vColor.g * ${EDGE_M}.0) * worn;
}`;
/** What stands up from it takes the light: from its height at the points beside this one, as a bump map does. */
const LIGHT = /* glsl */`
{
  vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition); float hx = dFdx(softHigh), hy = dFdy(softHigh);
  if (uMore.x + uMore.w + uWet.y + uWet.z > 0.0) { vec3 a = cross(sy, normal), b = cross(normal, sx); float det = dot(sx, a); normal = normalize(max(abs(det), 1e-9) * normal - sign(det) * (hx * a + hy * b)); }
}`;
const made = new Map<string, THREE.MeshStandardMaterial>();
export function softGround(of: SoftGround): THREE.MeshStandardMaterial {
  const key = JSON.stringify(of), hit = made.get(key); if (hit) return hit;
  const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, transparent: true, depthWrite: false }); m.name = 'soft ground';
  const more = softMore(of.more ?? {});
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { uMud: { value: new THREE.Color(more.mud) }, uMore: { value: new THREE.Vector4(more.lines, more.every, more.mosaic, more.close) }, uWet: { value: new THREE.Vector3(more.wet, more.tracks, more.web) }, uGround: { value: new THREE.Color(of.color) }, uStreak: { value: new THREE.Color(of.streak) }, uSoft: { value: new THREE.Vector4(of.fade, of.streaks, ...of.along) } });
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vSoftAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvSoftAt = (modelMatrix * vec4(transformed, 1.0)).xyz;');
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>${HEAD}`).replace('#include <color_fragment>', COLOUR)
      .replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, 0.32, softShine);').replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>${LIGHT}`);
  };
  m.customProgramCacheKey = () => 'soft-ground';
  made.set(key, m); return m;
}
