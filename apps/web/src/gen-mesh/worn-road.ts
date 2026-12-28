// #10723: old asphalt, worked out a pixel at a time: bleached, mended in squares, cracked, with the ground beside it blown over its
// broken edge; and ways driven into sand or earth. A road whose `wear` is over 0 is drawn so. Its corners carry the ground's colour and how many metres in from
// the nearest edge they are (`roadIn`); all else follows the place in the world, so two roads that meet agree, a joined
// batch draws as its pieces do, and the road needs no picture and no corner more.
import * as THREE from 'three';
import { readSamples, SOFT_CUT, SOFT_EDGE } from './soft-cut.ts';

/** A road and a way have one text, so the driver makes one program of it; `uRut` says which it is. A road is solid, but by its alpha, not by its text. */
const HEAD = /* glsl */`
#undef OPAQUE
uniform vec4 uOldRoad;   // its colour, how worn it is
uniform float uSoftCut;  // soft-cut.ts
uniform float uRut;      // a way: metres in from its edge at which wheels go
varying vec3 vRoadAt; varying float vRoadIn;
float roadHigh = 0.0, roadSand = 0.0, roadTar = 0.0;
float roadHash(vec2 p){ p = fract(mod(p, 512.0) * vec2(0.1031, 0.1130)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13 + p.y); }
// what is finer than a point of the picture (m metres) is its own mean
float roadNoise(vec2 at, float cell, float m){ vec2 p = at / cell, i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(roadHash(i), roadHash(i + vec2(1, 0)), f.x), mix(roadHash(i + vec2(0, 1)), roadHash(i + vec2(1, 1)), f.x), f.y), 0.5, smoothstep(0.35, 1.0, m / cell)); }
// how far a point is from the nearest border between two plates, in parts of a plate
float roadPlate(vec2 p){ vec2 i = floor(p), f = fract(p); float a = 9.0, b = 9.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) { vec2 g = vec2(x, y); float h = roadHash(i + g); vec2 d = g + 0.5 + 0.42 * vec2(sin(h * 40.0), cos(h * 57.0)) - f; float l = dot(d, d); if (l < a) { b = a; a = l; } else if (l < b) b = l; }
  return sqrt(b) - sqrt(a); }
`;
const COLOUR = /* glsl */`
{
  vec2 at = vRoadAt.xz; float m = length(fwidth(at)) * 0.7, wear = uOldRoad.w, near = 1.0 - smoothstep(0.03, 0.16, m), crumb = 1.0 - smoothstep(0.02, 0.07, m); // a crumb a point or two wide would be a speck, not a grain
  float broad = roadNoise(at, 13.0, m), mid = roadNoise(at + 40.0, 2.9, m), small = roadNoise(at + 9.0, 0.62, m), grit = roadNoise(at, 0.05, m) * 0.5 + roadNoise(at + 3.0, 0.017, m) * 0.5;
  // its edge has broken off here and there
  float lost = wear * (0.9 * roadNoise(at + 70.0, 1.7, m) + 0.35 * small + 0.3 * crumb * (roadNoise(at + 44.0, 0.13, m) - 0.5) - 0.2); if (vRoadIn < lost) discard;
  float rim = vRoadIn - lost; vec3 land = diffuseColor.rgb;
  vec3 c = uOldRoad.rgb * (0.8 + 0.26 * broad + 0.16 * mid);
  c *= 1.0 + (grit - 0.5) * 0.75 * near; roadHigh += (grit - 0.5) * 0.004 * near;
  // squares mended with newer asphalt, no two of one size, none at the very edge
  vec2 cell = floor(at / 7.3), q = (fract(at / 7.3) - 0.5) * 7.3; float h = roadHash(cell + 5.0), k = roadHash(cell + 19.0);
  if (h < wear * 0.75) {
    vec2 half_ = vec2(0.5 + 1.5 * fract(h * 91.0), 0.5 + 1.5 * fract(k * 53.0)); q -= (vec2(fract(h * 37.0), fract(k * 71.0)) - 0.5) * 3.0;
    float d = max(abs(q.x) - half_.x, abs(q.y) - half_.y) + (mid - 0.5) * 0.5 + (small - 0.5) * 0.4 + (roadNoise(at + 52.0, 0.11, m) - 0.5) * 0.16, on = (1.0 - smoothstep(-0.05 - m, 0.03 + m, d)) * smoothstep(0.3, 0.6, rim);
    c = mix(c, uOldRoad.rgb * (0.6 + 0.24 * k) * (0.86 + 0.28 * mid) * (1.0 + (grit - 0.5) * 0.4 * near), on * (0.5 + 0.35 * small)); roadHigh -= on * 0.003;
  }
  // long cracks, some of them filled with tar, and between them places where it has gone to small pieces
  if (m < 0.35) {
    vec2 bent = at + 0.5 * vec2(roadNoise(at + 11.0, 0.9, m), roadNoise(at + 23.0, 0.9, m)) + 0.1 * vec2(roadNoise(at + 5.0, 0.16, m), roadNoise(at + 17.0, 0.16, m));
    float big = roadPlate(bent / 3.4) * 3.4, open = smoothstep(0.3, 0.65, roadNoise(at + 31.0, 4.7, m)), filled = step(0.55, roadNoise(at + 90.0, 11.0, m)) * open;
    float seen = 1.0 - smoothstep(0.08, 0.35, m), w = mix(0.006 + 0.014 * open * small, 0.02 + 0.02 * small, filled), crack = (1.0 - smoothstep(w, w + 0.012 + m, big)) * seen * min(1.0, w * 2.5 / (m + 0.01)) * (0.35 + 0.65 * open);
    c = mix(c, mix(uOldRoad.rgb * 0.34, vec3(0.022), filled), crack * 0.9); roadTar = crack * filled; roadHigh -= crack * (1.0 - filled) * 0.006;
    float broken = smoothstep(0.6, 0.72, roadNoise(at + 57.0, 3.7, m) * 0.7 + small * 0.3) * (1.0 - smoothstep(0.02, 0.07, m));
    if (broken > 0.0) { float bit = (1.0 - smoothstep(0.01, 0.045 + m / 0.21, roadPlate(bent / 0.21))) * broken; c *= 1.0 - 0.42 * bit; roadHigh -= bit * 0.0018; }
  }
  // sand: thick along the edge, in tongues, a film in the hollows; wheels keep their way clean
  // and here and there a stretch nearly gone under it. It ends in crumbs, never in a haze: seen from above a little dust lies over all, and the streets stay darker than the land
  float under = smoothstep(0.5, 0.74, roadNoise(at + 120.0, 31.0, m) * 0.65 + broad * 0.35), tongue = roadNoise(at + 3.0, 5.3, m), drift = 1.0 - smoothstep(0.0, 0.3 + 2.0 * tongue * tongue + 0.5 * mid + 1.2 * under, rim + (small - 0.5) * 0.35), wheels = 1.0 - smoothstep(0.25, 0.7, abs(rim - 1.7));
  float film = smoothstep(0.42, 0.8, broad * 0.55 + mid * 0.3 + small * 0.15) * (0.75 - 0.4 * wheels) + under * (0.5 - 0.25 * wheels);
  float crumbs = roadNoise(at + 52.0, 0.11, m) * 0.55 + roadNoise(at + 8.0, 0.045, m) * 0.45, soft = 0.07 + 0.4 * min(m, 0.4) + 0.06 * (1.0 - crumb), above = smoothstep(12.0, 120.0, cameraPosition.y - vRoadAt.y);
  float heap = smoothstep(0.5 - soft, 0.5 + soft, max(drift, film) + (crumbs - 0.5) * 0.9 * crumb);
  roadSand = clamp(max(heap, 0.12 + 0.2 * broad + 0.08 * above) * (0.55 + 1.1 * wear), 0.0, 1.0) * (0.82 + 0.36 * grit); roadSand = clamp(roadSand, 0.0, 1.0);
  roadSand = max(roadSand, 1.0 - smoothstep(0.0, 0.001 + 3.0 * fwidth(vRoadIn), rim)); // it ends in the ground's colour over three points of the picture, whichever way one looks at it
  c = mix(c, land * (0.88 + 0.16 * small + 0.12 * (grit - 0.5) * near), roadSand * 0.92); roadHigh = mix(roadHigh, (small - 0.5) * 0.02, roadSand * 0.7) * near;
  diffuseColor.rgb = c;
}`;
/** A worn way over sand or earth: no surface of its own but the ground driven bare, with two ruts that wander, fill with
 *  blown sand here and there and have a low bank, and the fainter trace of others who kept a little more to the side. */
const WAY = /* glsl */`
{
  vec2 at = vRoadAt.xz; float m = length(fwidth(at)) * 0.7, near = 1.0 - smoothstep(0.03, 0.16, m), relief = 1.0 - smoothstep(0.08, 0.4, m); vec3 land = diffuseColor.rgb;
  float broad = roadNoise(at, 13.0, m), mid = roadNoise(at + 40.0, 2.9, m), small = roadNoise(at + 9.0, 0.62, m), fine = roadNoise(at + 60.0, 0.17, m), grit = roadNoise(at, 0.05, m) * 0.5 + roadNoise(at + 3.0, 0.017, m) * 0.5;
  // it has no edge: it thins out into whatever ground lies beside it, in patches and at last in grains
  float over = smoothstep(0.0, 0.95, vRoadIn - 0.55 * roadNoise(at + 90.0, 1.9, m) - 0.25 * small + 0.12 + 0.35 * (grit - 0.5) * near); if (over < uSoftCut) discard; diffuseColor.a = over;
  float bare = smoothstep(0.05, 0.7 + 0.9 * roadNoise(at + 3.0, 5.3, m), vRoadIn + (small - 0.5) * 0.5) * (0.7 + 0.3 * mid);
  float sway = 0.5 * (roadNoise(at + 21.0, 7.7, m) - 0.5) + 0.12 * (small - 0.5) + 0.05 * (fine - 0.5), off = abs(vRoadIn - uRut + sway), blown = smoothstep(0.52, 0.76, roadNoise(at + 31.0, 4.7, m)), left = bare * (1.0 - 0.8 * blown);
  float rut = (1.0 - smoothstep(0.09, 0.21 + m, off)) * left, bank = smoothstep(0.16, 0.26, off) * (1.0 - smoothstep(0.26, 0.5, off)) * left;
  float other = (1.0 - smoothstep(0.05, 0.2 + m, abs(vRoadIn - uRut + 0.34 + 1.1 * (roadNoise(at + 77.0, 11.0, m) - 0.5)))) * bare * smoothstep(0.35, 0.6, roadNoise(at + 13.0, 8.3, m));
  vec3 c = mix(land, uOldRoad.rgb * (0.9 + 0.2 * broad), bare * (0.45 + 0.4 * uOldRoad.w));
  c *= (1.0 - 0.17 * rut * (0.75 + 0.5 * fine)) * (1.0 - 0.07 * other) * (1.0 + 0.05 * bank);
  // small stones lie where no wheel goes
  float stone = smoothstep(0.7, 0.86, roadNoise(at + 8.0, 0.075, m)) * smoothstep(0.35, 0.7, mid) * bare * (1.0 - rut) * near;
  c *= 1.0 + (grit - 0.5) * 0.4 * near * bare; c = mix(c, c * (0.62 + 0.5 * fine), stone);
  roadHigh = (0.014 * bank - 0.028 * rut - 0.008 * other + 0.006 * (small - 0.5) * bare) * relief + ((grit - 0.5) * 0.003 * bare + 0.008 * stone) * near; roadSand = 1.0;
  diffuseColor.rgb = c;
}`;
/** What stands up from it takes the light: from its height at the points beside this one, as a bump map does. */
const LIGHT = /* glsl */`
{
  vec3 sx = dFdx(-vViewPosition), sy = dFdy(-vViewPosition); float hx = dFdx(roadHigh), hy = dFdy(roadHigh);
  vec3 a = cross(sy, normal), b = cross(normal, sx); float det = dot(sx, a); normal = normalize(max(abs(det), 1e-9) * normal - sign(det) * (hx * a + hy * b));
}`;
/** The patch is the class's own and reads nothing per thing, so its roads may be joined (StaticBatchOwner.ts, `batchSafeShader`). */
class WornRoadMaterial extends THREE.MeshStandardMaterial {
  override onBeforeCompile(shader: Parameters<THREE.Material['onBeforeCompile']>[0]) {
    const [r, g, b, wear, rut] = this.userData.oldRoad as number[]; shader.uniforms.uOldRoad = { value: new THREE.Vector4(r, g, b, wear) }; shader.uniforms.uRut = { value: rut }; shader.uniforms.uSoftCut = SOFT_CUT;
    shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nattribute float roadIn; varying vec3 vRoadAt; varying float vRoadIn;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvRoadAt = (modelMatrix * vec4(transformed, 1.0)).xyz; vRoadIn = roadIn;');
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', `#include <common>${HEAD}`).replace('#include <color_fragment>', `#include <color_fragment>\nif (uRut > 0.0) ${WAY} else ${COLOUR}`)
      .replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor = mix(mix(0.9, 0.45, roadTar), 1.0, roadSand);').replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>${LIGHT}`);
  }
  override onBeforeRender(renderer: THREE.WebGLRenderer) { if (this.userData.oldRoad[4]) readSamples(renderer); }
  override customProgramCacheKey() { return 'worn-road/4'; }
}
const made = new Map<string, WornRoadMaterial>();
/** `color`: the surface's own, as light (linear); `wear`: 0 to 1; `rut`: over 0 for a way over sand or earth, where its wheels go. */
export function wornRoad(color: readonly [number, number, number], wear: number, rut = 0): THREE.MeshStandardMaterial {
  const key = [...color, wear, rut].join(); let m = made.get(key);
  if (!m) { m = new WornRoadMaterial({ vertexColors: true, roughness: 0.9, metalness: 0, side: THREE.DoubleSide, ...(rut ? SOFT_EDGE : {}) }); m.name = rut ? 'worn way' : 'worn road'; m.userData.oldRoad = [...color, wear, rut]; m.userData.batchSafeShader = true; made.set(key, m); }
  return m;
}
/** Every corner's distance from the nearest edge, as `inside` says it. */
export function roadIn(g: THREE.BufferGeometry, inside: (x: number, z: number) => number) {
  const p = g.attributes.position, out = new Float32Array(p.count), known = new Map<string, number>();
  for (let i = 0; i < p.count; i++) { const x = p.getX(i), z = p.getZ(i), key = `${x},${z}`; let e = known.get(key); if (e === undefined) known.set(key, e = Math.max(0, inside(x, z))); out[i] = e; }
  g.setAttribute('roadIn', new THREE.BufferAttribute(out, 1));
}
