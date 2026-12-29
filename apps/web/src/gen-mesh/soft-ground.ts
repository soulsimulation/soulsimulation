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
export type SoftGround = { color: string; fade: number; streaks: number; streak: string; along: [number, number] };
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
uniform vec3 uGround, uStreak;
uniform vec4 uSoft;   // fade (m), how strong the streaks are, the way they run (x, z)
varying vec3 vSoftAt;
float softHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
float softNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(softHash(i), softHash(i + vec2(1, 0)), f.x), mix(softHash(i + vec2(0, 1)), softHash(i + vec2(1, 1)), f.x), f.y); }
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
  diffuseColor.rgb = mix(c, uStreak, strong * smoothstep(0.54, 0.72, line));
  diffuseColor.a = smoothstep(0.1, 0.9, away / uSoft.x + (patches - 0.5) * 0.9 + (wide - 0.5) * 0.3) * smoothstep(0.0, 0.15, away / uSoft.x)
    * smoothstep(0.1, 0.9, vColor.g * ${EDGE_M}.0 / 45.0 + (patches - 0.5) * 0.9 * step(vColor.g, 0.9)) * smoothstep(0.0, 7.0, vColor.g * ${EDGE_M}.0);
}`;
const made = new Map<string, THREE.MeshStandardMaterial>();
export function softGround(of: SoftGround): THREE.MeshStandardMaterial {
  const key = JSON.stringify(of), hit = made.get(key); if (hit) return hit;
  const m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, transparent: true, depthWrite: false }); m.name = 'soft ground';
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { uGround: { value: new THREE.Color(of.color) }, uStreak: { value: new THREE.Color(of.streak) }, uSoft: { value: new THREE.Vector4(of.fade, of.streaks, ...of.along) } });
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vSoftAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvSoftAt = (modelMatrix * vec4(transformed, 1.0)).xyz;');
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>${HEAD}`).replace('#include <color_fragment>', COLOUR);
  };
  m.customProgramCacheKey = () => 'soft-ground';
  made.set(key, m); return m;
}
