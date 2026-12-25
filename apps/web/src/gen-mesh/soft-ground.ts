// #10526: painted ground without an outline to be seen: it begins over `fade` metres, ragged, and broken streaks run along
// its edge as salt and damp earth do along a water's. A lawn/1 whose kind gives a `fade` is drawn so. All of it is worked out
// a pixel at a time from two numbers, the distance to the outline (in the corners' colour, `EDGE_M`) and the place, so the
// ground under it needs few triangles and no picture.
import { areaFrame } from '@souls/generators';
import * as THREE from 'three';

/** The corners carry the distance to the outline in these units (red), since a colour is what they have. */
export const EDGE_M = 256;
export type SoftGround = { color: string; fade: number; streaks: number; streak: string; along: [number, number] };
type V2 = [number, number];
const FACES: Record<string, V2> = { e: [1, 0], w: [-1, 0], s: [0, 1], n: [0, -1] };
/** The pieces of an outline that it fades to: all but those that face a side in `whole` (letters of e, w, s, n). */
export function softSides(poly: V2[], whole = ''): [V2, V2][] {
  let turn = 0; poly.forEach((a, i) => { const b = poly[(i + 1) % poly.length]; turn += a[0] * b[1] - b[0] * a[1]; });
  const out = poly.map((a, i): [V2, V2] => [a, poly[(i + 1) % poly.length]]).filter(([a, b]) => {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, n: V2 = [Math.sign(turn) * (b[1] - a[1]) / l, -Math.sign(turn) * (b[0] - a[0]) / l];
    return ![...whole].some((s) => FACES[s] && n[0] * FACES[s][0] + n[1] * FACES[s][1] > 0.7);
  });
  return out;
}
/** How far a point is from them; far from an outline that fades nowhere. */
export function softAway(sides: [V2, V2][], x: number, z: number): number {
  let b = EDGE_M; for (const [p, q] of sides) { const vx = q[0] - p[0], vz = q[1] - p[1], n = vx * vx + vz * vz, t = n ? Math.max(0, Math.min(1, ((x - p[0]) * vx + (z - p[1]) * vz) / n)) : 0; b = Math.min(b, Math.hypot(x - p[0] - vx * t, z - p[1] - vz * t)); }
  return b;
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
  // long thin streaks that start and stop; what is finer than a pixel is its own middle
  float wide = mix(softNoise(vec2(along / 52.0, away / 5.0)), 0.5, smoothstep(2.0, 6.0, px)), thin = mix(softNoise(vec2(along / 21.0 + 5.0, away / 1.7)), 0.5, smoothstep(0.6, 2.0, px));
  float line = wide * 0.62 + thin * 0.38 + (patches - 0.5) * 0.5, damp = softNoise(vec2(along / 74.0 + 31.0, away / 9.0));
  vec3 c = uGround * (0.9 + 0.2 * patches) * (1.0 - 0.2 * uSoft.y * smoothstep(0.58, 0.8, damp));
  diffuseColor.rgb = mix(c, uStreak, uSoft.y * smoothstep(0.54, 0.72, line));
  diffuseColor.a = smoothstep(0.1, 0.9, away / uSoft.x + (patches - 0.5) * 0.9 + (wide - 0.5) * 0.3) * smoothstep(0.0, 0.15, away / uSoft.x);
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
