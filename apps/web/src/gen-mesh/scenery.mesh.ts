// far-land/1 and panorama/1 mesh halves (lane MARSLAND-FAR): what lies beyond the walkable edge.
//  - far-land/1: a polar ring of coarse low-poly ground from the extent edge (heights and colours taken from the
//    terrain there, so there is no seam) out to `radius`, vertex-painted from data (areas, strips, sea); strips and
//    roads as crisp ribbons (lateral bands, polygon offset, clipped to outside the extent), utility poles and wires
//    along roads, sparse shrub mounds (one instanced draw), and the sea as one water polygon at its level. Past the view's
//    end ground, strips, roads and sea go on to the horizon as meshes of their own (beyond.ts, #10677).
//  - panorama/1: mountain ranges at real distances as a camera-following ring (a vertex shader places every vertex at
//    its true elevation angle for the current eye, earth curvature included), drawn at a fixed depth just in front of
//    the sky dome, so it is behind every real thing; a ground/water skirt fills below the horizon to ~600 m (seen only
//    where a world has no far land).
// The view's depth buffer (near 0.1, far 2400) cannot hold anything beyond ~2.1 km in front of the sky dome, so the
// panorama sits exactly there and stands in for everything farther (a large world's longer view: atmosphere/sky-depth.ts). Coordinates: x east, z south; bearings compass.
import * as THREE from 'three';
import { centreLine } from '@souls/generators';
import { TILE_M } from '@souls/ground';
import { obbOverlap, type WorldModel } from '@souls/world-compiler';
import { registerMesh, type MeshCtx } from './registry.ts';
import { edgePaint } from './areas.mesh.ts';
import { overLand } from './soup.ts';
import { terrainColorFor } from './ground-palette.ts';
import { isBare } from './playa-mottle.ts';
import { AIR_CAP_M, type SeaCalm, seaCalm, seaEnds, seaMurk, setWaterUv, waterMaterial, waterMesh } from './water.ts';
import { largeGround, LAND_BEYOND_M } from '../ground-size.ts';
import { RANGE_STEP, SKY_DEPTH } from '../atmosphere/sky-depth.ts';
import { GRADE_A, GRADE_B, GRADE_GLSL, GRADE_PARS } from '../atmosphere/grade.ts';
import { NOISE_MAP } from '../atmosphere/chunks.ts';
import { reliefOf, WALL, type Relief } from './ranges.ts';
import { beyond, FALLS, FAR_DEPTH, FAR_SKY, FAR_SKY_GLSL, landGoesOn, LAND_TO_M, levelBeyond, LONG_AIR, pathBeyond, putBeyond, readSky, roundPast, STACK, straightBeyond, strayBeyond, waverBeyond } from './beyond.ts';

type V2 = [number, number];
type RGB = [number, number, number];
const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const _c = new THREE.Color();
const rgb = (hex: string): RGB => { _c.set(hex); return [_c.r, _c.g, _c.b]; };
const mix = (a: RGB, b: RGB, t: number): RGB => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
const mul = (a: RGB, f: number): RGB => [a[0] * f, a[1] * f, a[2] * f];
const sstep = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
function h01(a: number, b = 0, c = 0): number { let h = (Math.imul(a | 0, 374761393) + Math.imul(b | 0, 668265263) + Math.imul(c | 0, 2147483647)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h = (h ^ (h >>> 16)) >>> 0; return h / 4294967296; }
/** Smooth value noise in 2-D (lattice 1), 0..1. */
function vn(x: number, z: number, seed: number): number {
  const xi = Math.floor(x), zi = Math.floor(z), fx = x - xi, fz = z - zi, u = fx * fx * (3 - 2 * fx), v = fz * fz * (3 - 2 * fz);
  const a = h01(xi, zi, seed), b = h01(xi + 1, zi, seed), c = h01(xi, zi + 1, seed), d = h01(xi + 1, zi + 1, seed);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
function vn1(x: number, seed: number): number { const xi = Math.floor(x), f = x - xi, u = f * f * (3 - 2 * f); return h01(xi, seed) * (1 - u) + h01(xi + 1, seed) * u; }

// ---------------------------------------------------------------- finishes
type Finish = { c: string; m: string[]; shrub?: string; sh?: number; d?: string; da?: number; bed?: true };   // bed: water made it, so past what is given it goes on in bends; a strip may say it itself
/** Ground finishes (drone-frame colours, Salton basin): base colour, mottle colours (patches), shrub colour, shrubs/ha. */
const FINISH: Record<string, Finish> = {
  playa: { c: '#d3c4a4', m: ['#c2b292', '#ddd2bb', '#c9b48e'], d: '#b2a283', da: 0.25 },
  salt: { c: '#e9e6df', m: ['#c99e72', '#dcd8cf', '#f3f1ec'], d: '#c39a70', da: 0.45 },
  // the salt-pan mosaic between the levee and the shore: pale crusts, orange-brown flats and dark shrub patches
  flats: { c: '#bdb5a5', m: ['#a8845f', '#dedad0', '#7f7862'], shrub: '#4a4838', sh: 30, d: '#4b4a38', da: 0.75 },
  beach: { c: '#eeebe4', m: ['#e2ded4', '#f6f4ef'] },
  scrub: { c: '#5e5946', m: ['#3f3b2e', '#857a5e', '#55533f'], shrub: '#403d2f', sh: 45, d: '#34322a', da: 0.7 },
  wash: { c: '#57543f', m: ['#3f4334', '#8f8670', '#5a7044'], shrub: '#3c4232', sh: 60, d: '#30352a', da: 0.75, bed: true },
  delta: { c: '#5f6a49', m: ['#465538', '#76894f', '#958b74'], shrub: '#3f4e34', sh: 55, d: '#34412c', da: 0.65 },
  mud: { c: '#a8998a', m: ['#928472', '#b8ab95'] },
  track: { c: '#e2d9c6', m: ['#d6ccb7'] },
  sand: { c: '#dccca8', m: ['#cdbb94', '#e6d9bb'] },
  grass: { c: '#7a8f55', m: ['#6a804a', '#8c9c62'], shrub: '#5a7040', sh: 25 },
  rock: { c: '#8f877b', m: ['#7a7368', '#a39a8c'] },
  dirt: { c: '#a99276', m: ['#957f63', '#b9a386'] },
};
type Paint = { base: RGB; mott: RGB[]; shrub: RGB | null; sh: number; seed: number; det: RGB; da: number; bed: boolean };
function paintOf(f: { m?: unknown; c?: unknown; shrubs?: unknown; bed?: unknown }, seed: number): Paint {
  const fin = FINISH[String(f.m ?? '')] ?? FINISH.playa;
  const base = typeof f.c === 'string' && /^#[0-9a-f]{6}$/i.test(f.c) ? rgb(f.c) : rgb(fin.c);
  return { base, mott: fin.m.map(rgb), shrub: fin.shrub ? rgb(fin.shrub) : null, sh: num(f.shrubs, fin.sh ?? 0), seed, det: rgb(fin.d ?? fin.c), da: fin.da ?? 0, bed: typeof f.bed === 'boolean' ? f.bed : fin.bed ?? false };
}
/** A finish's colour at a point: base, broken into soft patches of its mottle colours, plus a little grain. */
function paintAt(p: Paint, x: number, z: number, amount: number): RGB {
  let c = p.base;
  for (let i = 0; i < p.mott.length; i++) {
    const s = 55 + i * 41, t = sstep(0.56, 0.78, vn(x / s, z / s, p.seed * 7 + i * 13));
    if (t > 0) c = mix(c, p.mott[i], t * amount);
  }
  const g = 1 + (h01(Math.floor(x / 9), Math.floor(z / 9), p.seed) - 0.5) * 0.06 * amount;
  return mul(c, g);
}

// ---------------------------------------------------------------- geometry helpers
const pointsOf = (v: unknown): V2[] => (Array.isArray(v) ? v.filter((p): p is V2 => Array.isArray(p) && p.length === 2 && Number.isFinite(p[0]) && Number.isFinite(p[1])) : []);
/** What of a face lies within `half` metres of a middle, to both sides. */
export function withinBox(poly: readonly V2[], cx: number, cz: number, half: number): V2[] {
  let out = [...poly];
  for (const [i, sign, at] of [[0, 1, cx + half], [0, -1, half - cx], [1, 1, cz + half], [1, -1, half - cz]] as const) {
    const was = out; out = [];
    was.forEach((b, k) => { const a = was[(k || was.length) - 1], da = at - sign * a[i], db = at - sign * b[i]; if ((da < 0) !== (db < 0)) { const t = da / (da - db); out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]); } if (db >= 0) out.push(b); });
  }
  return out;
}
const NEAR_SEA_M = 12_000;   // farther than any view of things reaches
function inPoly(px: number, pz: number, poly: V2[]) { let inside = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const [xi, zi] = poly[i], [xj, zj] = poly[j]; if ((zi > pz) !== (zj > pz) && px < ((xj - xi) * (pz - zi)) / (zj - zi) + xi) inside = !inside; } return inside; }
function segDist(px: number, pz: number, a: V2, b: V2) { const vx = b[0] - a[0], vz = b[1] - a[1], n = vx * vx + vz * vz; let t = n ? ((px - a[0]) * vx + (pz - a[1]) * vz) / n : 0; t = t < 0 ? 0 : t > 1 ? 1 : t; return Math.hypot(px - a[0] - vx * t, pz - a[1] - vz * t); }
function lineDist(px: number, pz: number, path: V2[], closed: boolean) { let d = Infinity; for (let i = 1; i < path.length; i++) d = Math.min(d, segDist(px, pz, path[i - 1], path[i])); if (closed && path.length > 2) d = Math.min(d, segDist(px, pz, path[path.length - 1], path[0])); return d; }
function bbox(p: V2[], pad: number): [number, number, number, number] { let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of p) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); } return [x0 - pad, z0 - pad, x1 + pad, z1 + pad]; }
const inBox = (x: number, z: number, b: [number, number, number, number]) => x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3];
/** Resample a polyline so no step is longer than `step` (keeps the corners). */
function resample(p: V2[], step: number): V2[] {
  const out: V2[] = p.length ? [p[0]] : [];
  for (let i = 1; i < p.length; i++) { const [ax, az] = p[i - 1], [bx, bz] = p[i], l = Math.hypot(bx - ax, bz - az), n = Math.max(1, Math.ceil(l / step)); for (let k = 1; k <= n; k++) out.push([ax + ((bx - ax) * k) / n, az + ((bz - az) * k) / n]); }
  return out;
}
/** Pieces of a polyline outside a rectangle (Liang–Barsky per segment). */
function outsideRect(p: V2[], r: [number, number, number, number]): V2[][] {
  const pieces: V2[][] = []; let cur: V2[] = [];
  const flush = () => { if (cur.length > 1) pieces.push(cur); cur = []; };
  for (let i = 1; i < p.length; i++) {
    const a = p[i - 1], b = p[i], dx = b[0] - a[0], dz = b[1] - a[1];
    let t0 = 0, t1 = 1, hit = true;
    for (const [pp, q] of [[-dx, a[0] - r[0]], [dx, r[2] - a[0]], [-dz, a[1] - r[1]], [dz, r[3] - a[1]]] as [number, number][]) {
      if (Math.abs(pp) < 1e-12) { if (q < 0) { hit = false; break; } continue; }
      const t = q / pp; if (pp < 0) { if (t > t1) { hit = false; break; } if (t > t0) t0 = t; } else { if (t < t0) { hit = false; break; } if (t < t1) t1 = t; }
    }
    const at = (t: number): V2 => [a[0] + dx * t, a[1] + dz * t];
    if (!hit || t1 - t0 < 1e-9) { if (!cur.length) cur.push(a); cur.push(b); continue; }
    if (t0 > 1e-9) { if (!cur.length) cur.push(a); cur.push(at(t0)); }
    flush();
    if (t1 < 1 - 1e-9) cur.push(at(t1), b);
  }
  flush();
  return pieces;
}

type Rect = [number, number, number, number];
/** A box that holds nothing: a ribbon cut by it is drawn whole. */
const NOWHERE: Rect = [1e9, 1e9, 1e9 + 1, 1e9 + 1];
/** #10987: a painted way where a road of the world ends on its line inside the ground (`ways`: each road's line and how wide it is).
 *  `on`: from that end out, `inside` as far as the ground's edge and `out` from there; `rest`: what is left of the way. A road that
 *  reaches the edge, or none on the line, or something in between (`free` says no) leaves the way as it was. */
export function fromRoadEnds(path: V2[], rect: Rect, w: number, ways: readonly { line: readonly V2[]; w: number }[], free: (inside: V2[]) => boolean = () => true): { on: { inside: V2[]; out: V2[] }[]; rest: V2[] } {
  const on: { inside: V2[]; out: V2[] }[] = []; let rest = path;
  const within = ([x, z]: V2) => x > rect[0] && x < rect[2] && z > rect[1] && z < rect[3];
  const nearest = (p: V2, l: readonly V2[]) => {
    let d = Infinity, i = 0, t = 0;
    for (let k = 1; k < l.length; k++) { const [ax, az] = l[k - 1], ex = l[k][0] - ax, ez = l[k][1] - az, n = ex * ex + ez * ez, u = n ? Math.max(0, Math.min(1, ((p[0] - ax) * ex + (p[1] - az) * ez) / n)) : 0, q = Math.hypot(p[0] - ax - ex * u, p[1] - az - ez * u); if (q < d) { d = q; i = k; t = u; } }
    return { d, i, s: i + t };
  };
  /** The first point of a line that lies `m` along it from its beginning, or its other end. */
  const back = (l: readonly V2[], m: number) => { let s = 0, k = 1; while (k < l.length - 1 && (s += Math.hypot(l[k][0] - l[k - 1][0], l[k][1] - l[k - 1][1])) < m) k++; return l[k]; };
  for (let side = 0; side < 2; side++) {
    rest = [...rest].reverse();   // its far end first, then its near one; twice is as it was
    const piece = outsideRect(rest, rect).at(-1); if (!piece || piece[0] === rest[0] || within(rest[rest.length - 1])) continue;
    const edge = piece[0], cross = nearest(edge, rest); if (ways.some((o) => nearest(edge, o.line).d <= o.w / 2)) continue;
    let end: { p: V2; i: number; s: number } | null = null;
    for (const o of ways) for (const l of [o.line, [...o.line].reverse()]) {
      if (l.length < 2 || !within(l[0])) continue;
      // it ends here, on the way's line, and comes along it from further in: asked two widths back, where one from the side is off the line
      const a = nearest(l[0], rest), b = nearest(back(l, 2 * w), rest);
      if (a.d <= w / 2 && b.d <= w / 2 && b.s < a.s && a.s < cross.s && (!end || a.s > end.s)) end = { p: l[0], i: a.i, s: a.s };
    }
    if (!end) continue;
    const at = end.p, inside: V2[] = [at, ...rest.slice(end.i, cross.i).filter(([x, z]) => Math.hypot(x - at[0], z - at[1]) > w), edge]; if (!free(inside)) continue;
    const [ax, az] = rest[end.i - 1], [bx, bz] = rest[end.i], t = end.s - end.i;   // what is left ends on the line itself, so its other half lies where it lay
    on.push({ inside, out: piece }); rest = [...rest.slice(0, end.i), [ax + (bx - ax) * t, az + (bz - az) * t]];
  }
  return { on, rest };
}

// ---------------------------------------------------------------- materials (shared, cached)
const mats = new Map<string, THREE.Material>();
function landMat(offset = 0): THREE.MeshStandardMaterial {
  const k = `land${offset}`; let m = mats.get(k) as THREE.MeshStandardMaterial | undefined;
  if (!m) { m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, metalness: 0 }); if (offset) { m.polygonOffset = true; m.polygonOffsetFactor = offset < 0 ? 1 : -1; m.polygonOffsetUnits = -4 * offset; } withDetail(m); mats.set(k, m); }
  return m;
}
/** Fine ground detail the coarse grid cannot carry: a vertex's `detail` (rgb = its finish's dark mottle, a = amount)
 *  breaks the colour into patches with the atmosphere's tiling noise at three scales (one texture, three taps). */
function withDetail(m: THREE.MeshStandardMaterial) {
  const wide = landGoesOn();   // a fourth tap, not on a phone
  m.onBeforeCompile = (sh) => {
    sh.uniforms.uFarNoise = NOISE_MAP; sh.uniforms.uFarNoiseOn = { get value() { return NOISE_MAP.value ? 1 : 0; } };
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nattribute vec4 detail;\nvarying vec4 vFarDetail;\nvarying vec2 vFarXZ;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvFarDetail = detail;\nvFarXZ = (modelMatrix * vec4(transformed, 1.0)).xz;');
    sh.fragmentShader = sh.fragmentShader.replace('#include <common>', '#include <common>\nuniform sampler2D uFarNoise;\nuniform float uFarNoiseOn;\nvarying vec4 vFarDetail;\nvarying vec2 vFarXZ;')
      .replace('#include <color_fragment>', `#include <color_fragment>
      if (uFarNoiseOn > 0.5 && vFarDetail.a > 0.001) {
        vec2 q1 = mat2(0.866, 0.5, -0.5, 0.866) * vFarXZ, q2 = mat2(0.6, -0.8, 0.8, 0.6) * vFarXZ;   // rotated taps: no lattice-aligned blocks
${wide ? `vec4 far4 = texture2D(uFarNoise, q2 * (1.0 / 1190.0) + 0.19); vec2 q0 = vFarXZ + (far4.gb - 0.5) * 120.0;   // bent, or the tile of 173 m would show again and again from high up` : 'vec2 q0 = vFarXZ;'}
        float n1 = texture2D(uFarNoise, q0 * (1.0 / 173.0)).r, n2 = texture2D(uFarNoise, q1 * (1.0 / 41.0) + 0.37).b, n3 = texture2D(uFarNoise, q2 * (1.0 / 13.0) + 0.71).g;
${wide ? `// from high up: thicker here, thinner there over a kilometre, and softer far off
        float n0 = far4.g, off = smoothstep(150.0, 900.0, length(vFarXZ - cameraPosition.xz) + cameraPosition.y);
        float n = n1 * 0.5 + n2 * 0.38 + n3 * 0.12 + (n0 - 0.5) * 0.6 * off, w = mix(0.09, 0.24, off);
        diffuseColor.rgb = mix(diffuseColor.rgb, vFarDetail.rgb, smoothstep(0.55 - w, 0.55 + w, n) * vFarDetail.a * mix(1.0, 0.65, off));
        if (off > 0.0) {   // from up there a plain is no one tone: paler and darker flats, a few hundred metres to some kilometres wide
          float flats = texture2D(uFarNoise, vFarXZ / 4700.0).r * 0.5 + texture2D(uFarNoise, mat2(0.8, 0.6, -0.6, 0.8) * vFarXZ / 11300.0 + 0.4).b * 0.5;
          diffuseColor.rgb *= 1.0 - off * min(vFarDetail.a * 3.3, 1.0) * (vec3(0.17, 0.15, 0.17) * (smoothstep(0.3, 0.7, flats) - 0.35) + 0.07 * (smoothstep(0.25, 0.7, n0) - 0.4));
        }` : `diffuseColor.rgb = mix(diffuseColor.rgb, vFarDetail.rgb, smoothstep(0.46, 0.64, n1 * 0.5 + n2 * 0.38 + n3 * 0.12) * vFarDetail.a);`}
        diffuseColor.rgb *= 1.0 + (n3 - 0.5) * 0.1 * vFarDetail.a;
      }`);
  };
  m.customProgramCacheKey = () => `far-land-detail${wide ? ' wide' : ''}`;
}
/** The same land past the view's end; `over`: strips and roads on it. */
function beyondMat(base: number, over: boolean): THREE.MeshStandardMaterial { const k = `beyond${base}${over}`; let m = mats.get(k) as THREE.MeshStandardMaterial | undefined; if (!m) { m = beyond(landMat(), base, over); mats.set(k, m); } return m; }
function shrubMat(): THREE.MeshStandardMaterial { let m = mats.get('shrub') as THREE.MeshStandardMaterial | undefined; if (!m) { m = new THREE.MeshStandardMaterial({ roughness: 1, metalness: 0, flatShading: true }); mats.set('shrub', m); } return m; }
function poleMat(): THREE.MeshStandardMaterial { let m = mats.get('pole') as THREE.MeshStandardMaterial | undefined; if (!m) { m = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.95, metalness: 0, side: THREE.DoubleSide }); mats.set('pole', m); } return m; }
function wireMat(): THREE.LineBasicMaterial { let m = mats.get('wire') as THREE.LineBasicMaterial | undefined; if (!m) { m = new THREE.LineBasicMaterial({ color: '#2f2a26', transparent: true, opacity: 0.45 }); mats.set('wire', m); } return m; }
function disposeOnRemove(g: THREE.Object3D) { g.addEventListener('removed', () => g.traverse((o) => { const mm = o as THREE.Mesh; if (mm.geometry) mm.geometry.dispose(); })); }

/** Vertex buffers for a vertex-coloured mesh. */
type Det = [number, number, number, number];
const NO_DET: Det = [0, 0, 0, 0];
class Buf {
  pos: number[] = []; col: number[] = []; idx: number[] = []; det: number[] = [];
  v(x: number, y: number, z: number, c: RGB, d: Det = NO_DET) { this.pos.push(x, y, z); this.col.push(c[0], c[1], c[2]); this.det.push(d[0], d[1], d[2], d[3]); return this.pos.length / 3 - 1; }
  quad(a: number, b: number, c: number, d: number) { this.idx.push(a, c, b, b, c, d); }
  get tris() { return this.idx.length / 3; }
  /** What of another one lies farther than `from` from a place, laid over this. */
  add(b: Buf, x: number, z: number, from: number) {
    const to = new Map<number, number>(), copy = (i: number) => { let n = to.get(i); if (n === undefined) { to.set(i, n = this.pos.length / 3); for (const k of ['pos', 'col'] as const) this[k].push(b[k][i * 3], b[k][i * 3 + 1], b[k][i * 3 + 2]); this.det.push(b.det[i * 4], b.det[i * 4 + 1], b.det[i * 4 + 2], b.det[i * 4 + 3]); } return n; };
    for (let t = 0; t < b.idx.length; t += 3) { const [i, j, k] = [b.idx[t], b.idx[t + 1], b.idx[t + 2]]; if ([i, j, k].some((v) => Math.hypot(b.pos[v * 3] - x, b.pos[v * 3 + 2] - z) > from)) this.idx.push(copy(i), copy(j), copy(k)); }
  }
  /** Only the triangles with a corner nearer than `r` to a place. */
  within(x: number, z: number, r: number) { const near = (i: number) => Math.hypot(this.pos[i * 3] - x, this.pos[i * 3 + 2] - z) < r, was = this.idx; this.idx = []; for (let t = 0; t < was.length; t += 3) if (near(was[t]) || near(was[t + 1]) || near(was[t + 2])) this.idx.push(was[t], was[t + 1], was[t + 2]); }
  geometry() { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(this.pos, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(this.col, 3)); g.setAttribute('detail', new THREE.Float32BufferAttribute(this.det, 4)); g.setIndex(this.idx); g.computeVertexNormals(); return g; }
}

// ---------------------------------------------------------------- far-land/1
/** How far off a strip of a few metres can still be told from the beach beside it. */
const WET_TO_M = 9000;
/** What is seen through a sea, away from its shore. */
const BED = '#5f8fb0';
type Area = { poly: V2[]; bb: [number, number, number, number]; p: Paint; edge: number };
type Strip = { path: V2[]; ends: V2[][]; bb: [number, number, number, number]; p: Paint; w: number; edge: number; tracks: number[]; trackW: number; trackC: RGB };
type Road = { path: V2[]; ends: V2[][]; w: number; lines: boolean; dashed: boolean; c: RGB; middle: RGB; poles: { side: number; every: number; h: number } | null };
type Sea = { poly: V2[]; bb: [number, number, number, number]; level: number; c: string; murk: number; still: SeaCalm | null; one: boolean; beach: number; beachP: Paint; wet: { c: RGB; up: number; under: number } | null };

/** In steps (registry.ts `buildSteps`): a fifth of a second on a desktop, a second on a phone. */
function* buildFarLand(ctx: MeshCtx): Generator<void, THREE.Object3D | null> {
  const m = ctx.model, P = ctx.params, wp = m.worldPose(ctx.entity), ox = wp.x, oz = wp.z;
  // the terrain picture covers whole tiles, so it can overhang the extent: start where it ends
  const [ex0, ez0, ex1, ez1] = m.ground().extent;
  const bx0 = Math.floor(ex0 / TILE_M) * TILE_M, bz0 = Math.floor(ez0 / TILE_M) * TILE_M, bx1 = Math.ceil(ex1 / TILE_M) * TILE_M, bz1 = Math.ceil(ez1 / TILE_M) * TILE_M, cx = (bx0 + bx1) / 2, cz = (bz0 + bz1) / 2, hx = (bx1 - bx0) / 2, hz = (bz1 - bz0) / 2;
  // a large world's corners can lie beyond the radius it gives: the ring then goes 300 m past the farthest, all the way round
  const base = m.constants.base, R = Math.max(num(P.radius, 2300), largeGround([ex0, ez0, ex1, ez1]) ? Math.hypot(hx, hz) + LAND_BEYOND_M : 0), mottle = num(P.mottle, 0.5), seed = (ctx.entity.seed ?? 0) | 0;
  const W = (p: V2[]): V2[] => p.map(([x, z]) => [x + ox, z + oz]);
  const terrainColor = terrainColorFor((m.state as { ground?: { palette?: string } }).ground?.palette);
  const tc = new THREE.Color();
  terrainColor(tc, base, 0, base, 0, 0);
  const gBase: RGB = typeof P.ground === 'string' && /^#/.test(P.ground) ? rgb(P.ground) : [tc.r, tc.g, tc.b];
  const groundP: Paint = { base: gBase, mott: [mul(gBase, 0.92), mul(gBase, 1.05), mix(gBase, [0.6, 0.6, 0.6], 0.18)], shrub: null, sh: 0, seed: seed + 1, det: mul(gBase, 0.82), da: 0.3, bed: false };
  const bare = isBare((m.state as { ground?: { palette?: string } }).ground?.palette), bareGround = (x: number, z: number): RGB => { terrainColor(tc, base, 0, base, x, z); return [tc.r, tc.g, tc.b]; };   // scraped and worn as the ground inside
  const areas: Area[] = (Array.isArray(P.areas) ? P.areas : []).flatMap((f, i) => { const o = f as Record<string, unknown>; const poly = W(pointsOf(o.pts)); if (poly.length < 3) return []; const edge = num(o.edge, 30); return [{ poly, bb: bbox(poly, edge), p: paintOf(o, seed + 11 + i), edge }]; });
  const rect: [number, number, number, number] = [bx0, bz0, bx1, bz1];
  const goesOn = landGoesOn(), on = (path: V2[]): { path: V2[]; ends: V2[][] } => (goesOn ? pathBeyond(path, cx, cz, R) : { path, ends: [] });
  const strips: Strip[] = (Array.isArray(P.strips) ? P.strips : []).flatMap((f, i) => { const o = f as Record<string, unknown>; const { path, ends } = on(W(pointsOf(o.pts))); if (path.length < 2) return []; const w = Math.max(2, num(o.w, 60)), edge = num(o.edge, Math.min(30, w * 0.3)); return [{ path, ends, bb: bbox(path, w / 2 + edge), p: paintOf(o, seed + 31 + i), w, edge, tracks: Array.isArray(o.tracks) ? (o.tracks as unknown[]).filter((t): t is number => typeof t === 'number') : [], trackW: num(o.trackW, 4), trackC: rgb(FINISH.track.c) }]; });
  const hex = (v: unknown, d: string) => rgb(typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : d);
  const roads: Road[] = (Array.isArray(P.roads) ? P.roads : []).flatMap((f) => { const o = f as Record<string, unknown>; const { path, ends } = on(goesOn ? roundPast(W(pointsOf(o.pts)), rect, false) : W(pointsOf(o.pts))); if (path.length < 2) return []; const po = o.poles as Record<string, unknown> | undefined; return [{ path, ends, w: Math.max(4, num(o.w, 12)), lines: o.lines !== false, dashed: o.lines === 'dashed', c: hex(o.c, '#4d5054'), middle: hex(o.middle, '#ece8dc'), poles: po ? { side: num(po.side, 1) < 0 ? -1 : 1, every: Math.max(20, num(po.every, 60)), h: num(po.h, 10) } : null }]; });
  const so = P.sea as Record<string, unknown> | null | undefined, wo = so?.wet as Record<string, unknown> | undefined;
  const seaPoly = so ? (goesOn ? roundPast(W(pointsOf(so.pts)), rect) : W(pointsOf(so.pts))) : [];
  const ownBeach = (Array.isArray(P.areas) ? P.areas : []).find((a) => (a as Record<string, unknown>).m === 'beach') as Record<string, unknown> | undefined;   // a world that paints its beach has that one all along
  const sea: Sea | null = seaPoly.length >= 3 ? { poly: seaPoly, bb: bbox(seaPoly, num(so!.beach, 40) + 10), level: base + num(so!.level, -1), c: typeof so!.c === 'string' ? so!.c : '#4f8fb4', murk: seaMurk(so!), still: seaCalm(so!), one: typeof so!.murk === 'number', beach: num(so!.beach, 40), beachP: paintOf((goesOn && ownBeach) || { m: 'beach' }, seed + 71), wet: goesOn && wo ? { c: hex(wo.c, '#7d776b'), up: num(wo.up, 4), under: num(wo.under, 8) } : null } : null;
  // past the ring the sea and its shore go on to the horizon
  const openPts = goesOn && sea ? openSea(m, waterOf(m)) : null, open = openPts && waverBeyond(roundPast(openPts, rect), cx, cz, R * 1.15, seed), farSea: Sea | null = sea && open ? { ...sea, poly: open, bb: bbox(open, sea.beach + 10) } : sea;

  /** The far ground's colour and height at a point (the painted features in order, then the sea). */
  const groundAt = (x: number, z: number) => (bare ? bareGround(x, z) : paintAt(groundP, x, z, mottle));
  // patches smaller than the steps in which the far land is painted would come out as streaks: there the ground has its mean colour
  let mean: RGB | null = null; const meanGround = (): RGB => (mean ??= Array.from({ length: 64 }, (_, i) => groundAt(cx + (h01(i, 1) - 0.5) * 2 * R, cz + (h01(i, 2) - 0.5) * 2 * R)).reduce<RGB>((a, c) => [a[0] + c[0] / 64, a[1] + c[1] / 64, a[2] + c[2] / 64], [0, 0, 0]));
  const colourAt = (x: number, z: number, soft: number, water = sea, ribbons = strips, even = 0, dry = false): RGB => {
    let c = even < 1 ? groundAt(x, z) : meanGround(); if (even > 0 && even < 1) c = mix(c, meanGround(), even);
    for (const a of areas) { if (!inBox(x, z, a.bb)) continue; const e = Math.max(a.edge, soft), d = lineDist(x, z, a.poly, true), s = inPoly(x, z, a.poly) ? d : -d, t = sstep(-e, e, s); if (t > 0) c = mix(c, paintAt(a.p, x, z, mottle), t); }
    for (const s of ribbons) { if (!inBox(x, z, s.bb)) continue; const e = Math.max(s.edge, soft), d = lineDist(x, z, s.path, false), t = sstep(s.w / 2 + e, s.w / 2 - e * 0.5, d); if (t > 0) c = mix(c, paintAt(s.p, x, z, mottle), t); }
    if (water && inBox(x, z, water.bb)) {
      const d = lineDist(x, z, water.poly, true), inside = inPoly(x, z, water.poly);
      if (inside && !dry) c = mix(paintAt(water.beachP, x, z, mottle), rgb(BED), sstep(0, 60, d));
      else if (water.beach > 0) c = mix(c, paintAt(water.beachP, x, z, mottle), sstep(water.beach + Math.max(10, soft), water.beach * 0.5, d));
    }
    return c;
  };
  /** The far ground past the ring: the land's own colour under the sea too. Its points lie up to kilometres apart, and one in the
   *  sea's blue would tint the land behind every bay; the bed lies over it, as exact as the sea (below). */
  const landAt = (x: number, z: number, soft: number): RGB => colourAt(x, z, soft, farSea, [], 1, true);
  /** The fine-detail ink at a point (same weights as colourAt): its finish's dark mottle and how much of it. */
  const detailAt = (x: number, z: number, soft: number, water = sea, ribbons = strips, dry = false): Det => {
    let d: RGB = groundP.det, a = groundP.da;
    const blend = (p: Paint, t: number) => { const wa = a * (1 - t), wb = p.da * t, w = wa + wb; d = w > 1e-6 ? mix(d, p.det, wb / w) : d; a = w; };
    for (const ar of areas) { if (!inBox(x, z, ar.bb)) continue; const e = Math.max(ar.edge, soft), dd = lineDist(x, z, ar.poly, true), sgn = inPoly(x, z, ar.poly) ? dd : -dd, t = sstep(-e, e, sgn); if (t > 0) blend(ar.p, t); }
    for (const st of ribbons) { if (!inBox(x, z, st.bb)) continue; const e = Math.max(st.edge, soft), dd = lineDist(x, z, st.path, false), t = sstep(st.w / 2 + e, st.w / 2 - e * 0.5, dd); if (t > 0) blend(st.p, t); }
    if (water && inBox(x, z, water.bb)) { const dd = lineDist(x, z, water.poly, true); if (!dry && inPoly(x, z, water.poly)) a = 0; else if (water.beach > 0) a *= 1 - sstep(water.beach + Math.max(10, soft), water.beach * 0.5, dd); }
    return [d[0], d[1], d[2], a];
  };
  const heightAt = (x: number, z: number, water = sea): number => {
    if (!water || !inBox(x, z, water.bb)) return base;
    const d = lineDist(x, z, water.poly, true);
    if (inPoly(x, z, water.poly)) return water.level - Math.min(8, 0.4 + d * 0.04);
    return water.level + (base - water.level) * sstep(0, Math.max(10, water.beach), d) + 0.05;
  };

  const group = new THREE.Group(); group.name = 'far land'; group.userData.cameraTransparent = true;
  const past = new THREE.Group(); past.name = 'far land: beyond'; const over = new Buf(), OVER_M = R * 0.4;   // what goes on past the view's end; strips and roads there, in the order they lie
  const ink: Det = [groundP.det[0], groundP.det[1], groundP.det[2], groundP.da];   // the plain's own
  const stats = { tris: 0, draws: 0, shrubs: 0, poles: 0 };
  const SEG = 300, K = 40, q = 1.06, qK = Math.pow(q, K), WIDER = 1.22;   // the ring's spokes and rows, below
  const edge = (a: number) => Math.min(Math.abs(Math.cos(a)) > 1e-6 ? hx / Math.abs(Math.cos(a)) : Infinity, Math.abs(Math.sin(a)) > 1e-6 ? hz / Math.abs(Math.sin(a)) : Infinity);
  /** The far ground's colour as it is drawn just past the ring: from the ring's last row, with the ways' colours blurred by its long steps,
   *  over to the land's own at the next. What is laid there has to end in it, or its edge stands out. */
  const besideRing = (x: number, z: number): RGB => {
    const t = (Math.hypot(x - cx, z - cz) / R - 1) / (WIDER - 1); if (t >= 1) return landAt(x, z, 0);
    const u = ((Math.atan2(z - cz, x - cx) / (Math.PI * 2) + 1) % 1) * (SEG / 2), k = Math.floor(u), last = (s: number) => { const a = (s / (SEG / 2)) * Math.PI * 2, step = (Math.max(50, R - edge(a)) * (q - 1) * qK) / (qK - 1); return colourAt(cx + Math.cos(a) * R, cz + Math.sin(a) * R, step * 0.6, sea, strips, 1); };
    const by = u - k, near = 1 - Math.max(0, t), b = Math.min(by, near), a = near - b, one = last(k), other = last(k + 1), land = landAt(x, z, 0);   // as the two triangles between the four points have it
    return [0, 1, 2].map((i) => one[i] * a + other[i] * b + land[i] * (1 - near)) as RGB;
  };
  // ---- the ground ring: spokes from the extent edge outward, geometric radial spacing (8 m at the edge, ~85 m out); past R in
  // ever longer steps to beyond the horizon, each place there the mean of a few round it
  {
    const ROWS = K + Math.ceil(Math.log(LAND_TO_M / R) / Math.log(WIDER)) + 1, FIRST = 24, FAR_ROWS = ROWS - FIRST * 3 / 4;   // the ring's nearest rows are seen from outside only: one in four
    const b = new Buf(), far = new Buf(), painted = edgePaint(m);
    for (let s = 0; s <= SEG; s++) {
      const a = (s / SEG) * Math.PI * 2, ca = Math.cos(a), sa = Math.sin(a), d0 = edge(a), span = Math.max(50, R - d0);
      const ex = cx + ca * (d0 - 0.5), ez = cz + sa * (d0 - 0.5), hEdge = m.terrain.sample(ex, ez);
      terrainColor(tc, hEdge, m.terrain.slope(ex, ez), base, ex, ez); const cEdge: RGB = painted?.(ex, ez) ?? [tc.r, tc.g, tc.b];
      for (let k = 0; k <= K; k++) {
        const r = d0 + (span * (Math.pow(q, k) - 1)) / (qK - 1), x = cx + ca * r, z = cz + sa * r, out = r - d0;
        const step = (span * (q - 1) * Math.pow(q, k)) / (qK - 1);
        const join = Math.exp(-out / 45);
        const y = k === 0 ? hEdge : heightAt(x, z) + (hEdge - base) * join;
        const c = k === 0 ? cEdge : mix(colourAt(x, z, step * 0.6, sea, strips, sstep(R * 0.55, R, r)), cEdge, join * 0.85);
        const dd = detailAt(x, z, step * 0.6), det: Det = k === 0 ? NO_DET : [dd[0], dd[1], dd[2], dd[3] * (1 - join)];
        b.v(x, y, z, c, det); if (goesOn && s % 2 === 0 && (k >= FIRST || k % 4 === 0)) { const under = k === K && farSea && inPoly(x, z, farSea.poly) && lineDist(x, z, farSea.poly, true) > 30; far.v(x, y, z, under ? landAt(x, z, step * 0.6) : c, under ? detailAt(x, z, step * 0.6, farSea, [], true) : det); }
      }
      if (goesOn && s % 2 === 0) for (let k = K + 1; k < ROWS; k++) {
        const r = R * Math.pow(WIDER, k - K), x = cx + ca * r, z = cz + sa * r, wide = r * (WIDER - 1), soft = Math.min(wide * 0.3, 400); let c: RGB = [0, 0, 0];
        for (let i = 0; i < 4; i++) { const at = landAt(x + (h01(s % SEG, k, i) - 0.5) * wide, z + (h01(s % SEG, k, i + 4) - 0.5) * wide, soft); c = [c[0] + at[0] / 4, c[1] + at[1] / 4, c[2] + at[2] / 4]; }
        far.v(x, heightAt(x, z, farSea), z, c, detailAt(x, z, soft, farSea, [], true));
      }
      yield;
    }
    for (const [of, rows, segs] of [[b, K + 1, SEG], [far, FAR_ROWS, goesOn ? SEG / 2 : 0]] as const) for (let s = 0; s < segs; s++) for (let k = 0; k < rows - 1; k++) { const a = s * rows + k, a2 = (s + 1) * rows + k; of.quad(a, a + 1, a2, a2 + 1); }
    yield;
    if (goesOn) { past.add(putBeyond(new THREE.Mesh(far.geometry(), beyondMat(base, false)), 0, 'far land: ground beyond')); stats.tris += far.tris; stats.draws++; }
    yield;
    const mesh = new THREE.Mesh(b.geometry(), landMat(-1)); mesh.name = 'far land: ground';   // a hair farther than what the world paints past its own edge: from a kilometre up the picture could not tell which lies on top
    mesh.receiveShadow = false; mesh.castShadow = false;
    group.add(mesh); stats.tris += b.tris; stats.draws++;
  }
  // ---- ribbons: strips (lateral bands with tracks) and roads; triangles inside the extent are dropped (exactly enough:
  // straddling quads are split in 4 up to 3 times), the rest drawn over the ground with a polygon offset
  const inside = (box: number[]) => (x: number, z: number) => x > box[0] && x < box[2] && z > box[1] && z < box[3], insideRect = inside(rect);
  const ribbon = (b: Buf, path: V2[], bands: { o0: number; o1: number; col: (x: number, z: number, o: number) => RGB; det?: Det }[], lift: number, jag: number, jseed: number, box = rect, step = 18, narrow = (_x: number, _z: number) => 1, landAtY = (x: number, z: number) => heightAt(x, z), least = -Infinity) => {
    const pts = resample(path, step), within = box === rect ? insideRect : inside(box);
    for (const piece of outsideRect(pts, box)) {
      if (piece.length < 2) continue;
      const nrm: V2[] = piece.map((_, i) => { const a = piece[Math.max(0, i - 1)], c = piece[Math.min(piece.length - 1, i + 1)], dx = c[0] - a[0], dz = c[1] - a[1], l = Math.hypot(dx, dz) || 1; return [-dz / l, dx / l]; });
      let sAcc = 0; const sAt: number[] = piece.map((p, i) => (i ? (sAcc += Math.hypot(p[0] - piece[i - 1][0], p[1] - piece[i - 1][1])) : 0));
      for (const band of bands) {
        const row: number[][] = [];
        for (let i = 0; i < piece.length; i++) {
          const [px, pz] = piece[i], [nx, nz] = nrm[i];
          const j0 = band.o0 === bands[0].o0 ? (vn1(sAt[i] / 37, jseed) - 0.5) * jag : 0, j1 = band.o1 === bands[bands.length - 1].o1 ? (vn1(sAt[i] / 41, jseed + 5) - 0.5) * jag : 0;
          const ids: number[] = [];
          const thin = narrow(px, pz); for (const o of [band.o0 + j0, band.o1 + j1]) { const x = px + nx * o * thin, z = pz + nz * o * thin; ids.push(b.v(x, Math.max(landAtY(x, z) + lift, least), z, band.col(x, z, o), band.det ?? NO_DET)); }
          row.push(ids);
        }
        for (let i = 1; i < row.length; i++) {
          const a = row[i - 1][0], c = row[i - 1][1], d = row[i][0], e = row[i][1];
          const P3 = (k: number): V2 => [b.pos[k * 3], b.pos[k * 3 + 2]];
          const allOut = [a, c, d, e].every((k) => !within(...P3(k)));
          if (allOut) b.quad(a, d, c, e);
          else if ([a, c, d, e].some((k) => !within(...P3(k)))) splitQuad(b, a, c, d, e, within, 3);
        }
      }
    }
  };
  if (strips.length) {
    for (const [i, s] of strips.entries()) {
      const b = new Buf(), hw = s.w / 2;
      const cuts = [-hw, ...s.tracks.flatMap((t) => [t - s.trackW / 2, t + s.trackW / 2]).filter((o) => o > -hw && o < hw), hw].sort((x, y) => x - y);
      const bands: { o0: number; o1: number; col: (x: number, z: number, o: number) => RGB; det?: Det }[] = [];
      for (let k = 1; k < cuts.length; k++) {
        const o0 = cuts[k - 1], o1 = cuts[k], mid = (o0 + o1) / 2, track = s.tracks.some((t) => Math.abs(t - mid) < s.trackW / 2 + 1e-6);
        bands.push({ o0, o1, det: track ? NO_DET : [s.p.det[0], s.p.det[1], s.p.det[2], s.p.da], col: track ? (x, z) => mix(s.trackC, paintAt(s.p, x, z, mottle), 0.45) : (x, z, o) => { const c = paintAt(s.p, x, z, mottle); return mix(c, colourAt(x, z, 0), sstep(hw * 0.55, hw * 1.05, Math.abs(o)) * 0.6); } });
      }
      ribbon(b, s.path, bands, 0.05, s.w * 0.3, seed + 101 + i, rect, 18, (x, z) => (s.p.bed ? s.ends : []).reduce((w, [at]) => w * (0.3 + 0.7 * sstep(0, 420, Math.hypot(x - at[0], z - at[1]))), 1));   // towards an end that nobody gave, a stream runs out into its bed
      if (goesOn) over.add(b, cx, cz, OVER_M);
      // past what is given a stream bed goes on in bends, narrower; anything else straight on, as wide as it is. Both more and more
      // as the land they cross, and gone after a few kilometres
      for (const run of s.ends) {
        const [x0, z0] = run[0], gone = (x: number, z: number, to: number) => sstep(0, to, Math.hypot(x - x0, z - z0)), plain = (x: number, z: number) => mix(paintAt(s.p, x, z, 0), s.p.det, s.p.da * 0.3);
        const col = (x: number, z: number, o: number) => mix(besideRing(x, z), plain(x, z), (1 - gone(x, z, 2400)) * (1 - Math.abs(o) / hw) * 0.8);
        if (!s.p.bed) { ribbon(over, straightBeyond(run), bands.map((q) => ({ ...q, col: (x, z, o) => mix(q.col(x, z, o), landAt(x, z, 0), gone(x, z, 2400)), det: ink })), 0.05, 0, 0, rect, Infinity); continue; }
        yield; ribbon(over, strayBeyond(run, seed + i), [{ o0: -hw, o1: 0, col, det: ink }, { o0: 0, o1: hw, col, det: ink }], 0.05, 0, 0, rect, Infinity, (x, z) => 0.5 - 0.3 * gone(x, z, 3500));
      }
      if (goesOn) b.within(cx, cz, R); yield; if (!b.tris) continue;
      const mesh = new THREE.Mesh(b.geometry(), landMat(1 + i)); mesh.name = `far land: strip ${i + 1}`; group.add(mesh); stats.tris += b.tris; stats.draws++;
    }
  }
  // ---- the wet strip where the sea ends, as the world states it: on along the shore past the world's own edge, as far as one can
  // tell it from the beach
  if (sea?.wet && farSea) {
    const { c, up, under } = sea.wet, poly = farSea.poly, seen = ([x, z]: V2) => Math.hypot(x - cx, z - cz) < WET_TO_M, first = poly.findIndex((p, i) => seen(p) && !seen(poly[(i + poly.length - 1) % poly.length]));
    const shore: V2[] = []; if (first >= 0) for (let i = first; i < first + poly.length && seen(poly[i % poly.length]); i++) shore.push(poly[i % poly.length]);
    if (shore.length > 1) {
      const [[ax, az], [bx, bz]] = shore, l = Math.hypot(bx - ax, bz - az) || 1, land = inPoly((ax + bx) / 2 - (bz - az) / l, (az + bz) / 2 + (bx - ax) / l, poly) ? -1 : 1;   // on which side of its line; under water the sea nearby lies too close over it to hide it, so it ends a step in
      // no softer edge towards the land: there lies what the world paints past its own edge
      const b = new Buf(), [o0, o1] = land > 0 ? [-Math.min(1, under), up] : [-up, Math.min(1, under)]; ribbon(b, shore, [{ o0, o1, col: () => c }], 0.05, up / 2, seed + 171, rect, 36);
      over.add(b, cx, cz, OVER_M); b.within(cx, cz, R);
      if (b.tris) { const mesh = new THREE.Mesh(b.geometry(), landMat(2 + strips.length)); mesh.name = 'far land: wet strip'; group.add(mesh); stats.tris += b.tris; stats.draws++; }
    }
  }
  // ---- the wet strip where the sea ends, as the world states it: on along the shore past the world's own edge, as far as one can
  // tell it from the beach
  if (sea?.wet && farSea) {
    const { c, up, under } = sea.wet, poly = farSea.poly, seen = ([x, z]: V2) => Math.hypot(x - cx, z - cz) < WET_TO_M, first = poly.findIndex((p, i) => seen(p) && !seen(poly[(i + poly.length - 1) % poly.length]));
    const shore: V2[] = []; if (first >= 0) for (let i = first; i < first + poly.length && seen(poly[i % poly.length]); i++) shore.push(poly[i % poly.length]);
    if (shore.length > 1) {
      const [[ax, az], [bx, bz]] = shore, l = Math.hypot(bx - ax, bz - az) || 1, land = inPoly((ax + bx) / 2 - (bz - az) / l, (az + bz) / 2 + (bx - ax) / l, poly) ? -1 : 1;   // on which side of its line; under water the sea nearby lies too close over it to hide it, so it ends a step in
      // no softer edge towards the land: there lies what the world paints past its own edge
      const b = new Buf(), [o0, o1] = land > 0 ? [-Math.min(1, under), up] : [-up, Math.min(1, under)]; ribbon(b, shore, [{ o0, o1, col: () => c }], 0.05, up / 2, seed + 171, rect, 36, undefined, undefined, sea.level - 0.1);   // no deeper than just under the water: lower, and the ring's long triangles stand out over it, a pale thread along the shore
      over.add(b, cx, cz, OVER_M); b.within(cx, cz, R);
      if (b.tris) { const mesh = new THREE.Mesh(b.geometry(), landMat(2 + strips.length)); mesh.name = 'far land: wet strip'; group.add(mesh); stats.tris += b.tris; stats.draws++; }
    }
  }
  // ---- the ground under the world's own shore, on past the world's edge: the ring's triangles are 25 m long there and lay up to a metre lower than the
  // ground they meet, which the page's shade in corners drew as a dark line. The section of the ground along the edge goes on beside the shore,
  // and sinks into the ring at its end and, softly, at its two sides.
  const lake = sea?.still ? (m.ground().waters.find((w) => w.area && Math.abs(w.level - sea.level) < 0.05)?.area as V2[] | undefined) : undefined, lakeBox = lake && bbox(lake, 0);
  if (lake && lakeBox) {
    const cut = (a: V2, b: V2) => [0, 1].some((k) => [lakeBox[k], lakeBox[k + 2]].some((v) => Math.abs(a[k] - v) < 0.01 && Math.abs(b[k] - v) < 0.01)), b = new Buf(), n = lake.length, WIDE = 34, SINK = 40;
    const first = lake.findIndex((p, i) => cut(lake[(i + n - 1) % n], p) && !cut(p, lake[(i + 1) % n])), shore: V2[] = first < 0 ? [] : [lake[first]];
    for (let i = first; shore.length && i < first + n && !cut(lake[i % n], lake[(i + 1) % n]); i++) shore.push(lake[(i + 1) % n]);
    const from = (p: V2) => ([0, 1] as const).flatMap((k) => ([k, k + 2] as const).filter((e) => Math.abs(p[k] - rect[e]) < 0.01).map((e) => ({ k, inward: e < 2 ? 0.05 : -0.05 })))[0];
    for (const found of shore.length ? outsideRect(shore, rect) : []) {
      const piece = from(found[0]) ? [...found] : [...found].reverse(), start = from(piece[0]); if (!start) continue;   // it begins at the world's edge
      // what the world paints reaches to the lake's end: the ground goes on past that along the far sea's shore, and sinks only there
      const sp = farSea!.poly, e = piece[piece.length - 1], f = piece[piece.length - 2], off = (p: V2) => (p[0] - e[0]) * (e[0] - f[0]) + (p[1] - e[1]) * (e[1] - f[1]), near = sp.reduce((best, p, i) => (Math.hypot(p[0] - e[0], p[1] - e[1]) < Math.hypot(sp[best][0] - e[0], sp[best][1] - e[1]) ? i : best), 0), by = off(sp[(near + 1) % sp.length]) > off(sp[(near + sp.length - 1) % sp.length]) ? 1 : sp.length - 1;
      for (let i = near, k = 0, left = SINK; left > 0 && k < sp.length; k++, i = (i + by) % sp.length) { const last = piece[piece.length - 1], q = sp[i], l = Math.hypot(q[0] - last[0], q[1] - last[1]); if (off(q) <= 0 || l < 0.01) continue; const t = Math.min(1, left / l); piece.push([last[0] + (q[0] - last[0]) * t, last[1] + (q[1] - last[1]) * t]); left -= l; }
      const [x0, z0] = piece[0], side = (p: V2, o: number): V2 => (start.k ? [p[0] + o, p[1]] : [p[0], p[1] + o]), section = Array.from({ length: 2 * WIDE + 1 }, (_, i) => { const [x, z] = side([x0, z0], i - WIDE); return m.terrain.sample(start.k ? x : x + start.inward, start.k ? z + start.inward : z); });
      const way = resample(piece, 6), long = way.reduce((l, p, i) => l + (i ? Math.hypot(p[0] - way[i - 1][0], p[1] - way[i - 1][1]) : 0), 0); let gone = 0;
      const rows = way.map((p, i) => { gone += i ? Math.hypot(p[0] - way[i - 1][0], p[1] - way[i - 1][1]) : 0; const sink = 1.5 * sstep(long - SINK, long, gone); return section.map((y, j) => { const [x, z] = side(p, j - WIDE), d = detailAt(x, z, 0); return b.v(x, y - sink - 0.15 * sstep(WIDE - 8, WIDE, Math.abs(j - WIDE)) * sstep(0, 10, gone), z, colourAt(x, z, 0), d); }); });
      const a = b.pos.slice(rows[0][0] * 3, rows[0][0] * 3 + 3), up = (way[1][0] - a[0]) * (side([0, 0], 1)[1]) - (way[1][1] - z0) * (side([0, 0], 1)[0]) > 0;
      for (let i = 1; i < rows.length; i++) for (let j = 1; j < section.length; j++) { const [p, q, s, t] = [rows[i - 1][j - 1], rows[i][j - 1], rows[i - 1][j], rows[i][j]]; if (up) b.quad(p, q, s, t); else b.quad(p, s, q, t); }
    }
    if (b.tris) { const mesh = new THREE.Mesh(b.geometry(), landMat(0)); mesh.name = 'far land: ground by the shore'; group.add(mesh); stats.tris += b.tris; stats.draws++; }
  }
  // ---- roads: shoulders, edge lines, lanes, a double yellow centre line; poles and wires on one side
  if (roads.length) {
    const b = new Buf(), poleB = new Buf(), wires: number[] = [], ends: (() => void)[] = [];
    const asphalt = rgb('#4b4c4f'), gravel = rgb('#a39886'), white = rgb('#e8e6df'), yellow = rgb('#d8b23a'), wood = rgb('#6e5b47');
    // the roads of the world, and the ground they lie on: inside as it is, outside as the ring's
    const ways = [...m.entities.values()].flatMap((e) => { const d = e.shape && 'path' in e.shape && e.params?.surface !== false ? m.resolvedDef(e.def) : undefined; return d?.make.kind === 'gen' && d.make.gen === 'road/1' ? [{ line: centreLine(e.shape as { path: V2[] }) as V2[], w: num(e.params?.width, num(d.params.width?.default, 6)) }] : []; });
    const land = overLand((x, z) => m.terrain.sample(x, z)), laid = (x: number, z: number) => {
      if (insideRect(x, z)) return land(x, z);
      const ex = Math.max(rect[0] + 0.5, Math.min(rect[2] - 0.5, x)), ez = Math.max(rect[1] + 0.5, Math.min(rect[3] - 0.5, z)); return heightAt(x, z) + (m.terrain.sample(ex, ez) - base) * Math.exp(-Math.hypot(x - ex, z - ez) / 45);
    };
    /** Whether nothing stands on a stretch of ground `w` wide. */
    const freeOf = (line: V2[], w: number) => line.every((p, i) => {
      if (!i) return true;
      const [ax, az] = line[i - 1], dx = p[0] - ax, dz = p[1] - az, l = Math.hypot(dx, dz); if (l < 1) return true;
      for (let q = 0; q < l; q += 200) { const n = Math.min(200, l - q), box = { c: [ax + (dx * (q + n / 2)) / l, az + (dz * (q + n / 2)) / l] as V2, half: [n / 2, w / 2] as V2, yaw: Math.atan2(-dz, dx), y0: -1e3, y1: 1e3 }; for (const id of m.near([box])) if (m.footprintsOf(id).some((o) => obbOverlap(box, o))) return false; }
      return true;
    });
    for (const r of roads) {
      const k = r.w / 12.2, sh = 2.2 * k, ln = 3.6 * k, wl = 0.15, yl = 0.12, gap = 0.1, hw = r.w / 2;
      const prof: [number, RGB][] = r.lines ? [[sh, gravel], [wl, white], [ln, asphalt], [yl, yellow], [gap, asphalt], [yl, yellow], [ln, asphalt], [wl, white], [sh, gravel]] : [[sh, gravel], [ln * 2 + 2 * wl + 2 * yl + gap, asphalt], [sh, gravel]];
      let o = -hw; const bands = prof.map(([w, c]) => { const o0 = o; o += w; const col = c === gravel ? (x: number, z: number) => mix(gravel, colourAt(x, z, 0), 0.25) : () => c; return { o0, o1: o, col }; });
      bands[bands.length - 1].o1 = hw;
      // where a road of the world ends on its line, it goes on from there: over the ground inside in short steps, a lane at a time
      const { on, rest } = fromRoadEnds(r.path, rect, r.w, ways, (line) => freeOf(line, r.w));
      const lapped = ([[x, z], [ax, az]]: V2[]): V2 => { const l = Math.hypot(ax - x, az - z) || 1; return [x - (ax - x) / l, z - (az - z) / l]; };   // 1 m over the end of the world's road, a little above it: no bare line at the join
      const whole = (draw: (path: V2[], box: typeof rect, y?: typeof laid, step?: number, wide?: number) => void, box: typeof rect) => { draw(rest, box); for (const s of on) { draw(resample([lapped(s.inside), ...s.inside.slice(1)], 2), NOWHERE, laid, 3, 2.5); draw(s.out, NOWHERE, laid); } };
      const lanes = <T extends { o0: number; o1: number }>(of: T[], wide: number): T[] => of.flatMap((q) => { const n = Math.max(1, Math.ceil((q.o1 - q.o0) / wide)), at = (i: number) => q.o0 + ((q.o1 - q.o0) * i) / n; return n < 2 ? [q] : Array.from({ length: n }, (_, i) => ({ ...q, o0: at(i), o1: at(i + 1) })); });
      if (r.dashed) {
        // as core/street draws one inside the world (roads.mesh.ts): white lines at the edges, a dashed one in the middle, no shoulder
        // it reaches half its width in over the world's edge: a road that crosses the edge aslant ends square there, one corner short
        const box: typeof rect = [rect[0] + hw, rect[1] + hw, rect[2] - hw, rect[3] - hw];
        const e = hw - 0.41, line = rgb('#ece8dc'), dark = r.c, all = [-hw, -hw + 0.29, -e, -0.07, 0.07, e, hw - 0.29, hw], tone = (c: RGB) => () => c;
        const near = ([x, z]: V2) => Math.max(rect[0] - x, x - rect[2], rect[1] - z, z - rect[3]) < 400;
        whole((path, box, y, step, wide = Infinity) => {
          ribbon(b, path, lanes([dark, line, dark, null, dark, line, dark].flatMap((c, i) => (c ? [{ o0: all[i], o1: all[i + 1], col: tone(c) }] : [])), wide), 0.08, 0, 0, box, step, undefined, y);
          const pts = resample(path, 3);
          for (let i = 1, k = 0; i < pts.length; i = k) { k = i + 1; const fine = near(pts[i]); if (!fine) while (k < pts.length && !near(pts[k])) k++; ribbon(b, pts.slice(i - 1, k), [{ o0: -0.07, o1: 0.07, col: tone(fine && i % 2 ? r.middle : dark) }], 0.08, 0, 0, box, undefined, undefined, y); }
        }, box);
      } else whole((path, box, y, step, wide = Infinity) => ribbon(b, path, lanes(bands, wide), 0.08, 0, 0, box, step, undefined, y), rect);
      const worn = r.dashed ? r.c : mix(asphalt, gravel, 0.3);
      // from afar a road is as pale as the land round it: a dark line to the horizon would read as a scratch
      for (const run of r.ends) {
        const [x0, z0] = run[0], from = (x: number, z: number) => Math.hypot(x - x0, z - z0), col = (x: number, z: number) => mix(worn, colourAt(x, z, 0, farSea, [], 1), sstep(0, 5000, from(x, z)));
        const all = resample(run.filter(([x, z]) => from(x, z) < 7000), 150), wet = farSea ? all.findIndex(([x, z]) => inPoly(x, z, farSea.poly)) : -1, dry = wet < 0 ? all : all.slice(0, wet);   // it ends at a shore
        if (dry.length > 1) ends.push(() => ribbon(over, dry, [{ o0: -hw, o1: hw, col, det: ink }], 0.08, 0, 0, rect, Infinity));
      }
      yield;
      if (r.poles) {
        const off = r.poles.side * (hw + 4), H = r.poles.h;
        const pts = resample(r.path, 5); let acc = 0, next = 0, prevTop: [number, number, number][] | null = null;
        for (let i = 1; i < pts.length; i++) {
          const [ax, az] = pts[i - 1], [bx, bz] = pts[i], l = Math.hypot(bx - ax, bz - az); acc += l;
          if (acc < next) continue; next = acc + r.poles.every;
          const nx = -(bz - az) / l, nz = (bx - ax) / l, x = bx + nx * off, z = bz + nz * off;
          const far = Math.hypot(x - cx, z - cz) > R || insideRect(x, z);
          if (far) { prevTop = null; continue; }
          const y = heightAt(x, z);
          pole(poleB, x, y, z, H, Math.atan2(nz, nx), wood); stats.poles++;
          const tops: [number, number, number][] = [-1.05, 0, 1.05].map((u) => [x + nx * u, y + H - 0.55 + (u === 0 ? 0.55 : 0), z + nz * u]);
          if (prevTop) for (let w = 0; w < 3; w++) { const A = prevTop[w], B = tops[w]; for (let t = 0; t < 4; t++) { const t0 = t / 4, t1 = (t + 1) / 4, sag = (u: number) => -4 * 0.45 * u * (1 - u); wires.push(A[0] + (B[0] - A[0]) * t0, A[1] + (B[1] - A[1]) * t0 + sag(t0), A[2] + (B[2] - A[2]) * t0, A[0] + (B[0] - A[0]) * t1, A[1] + (B[1] - A[1]) * t1 + sag(t1), A[2] + (B[2] - A[2]) * t1); } }
          prevTop = tops;
        }
      }
    }
    if (goesOn) { over.add(b, cx, cz, OVER_M); for (const end of ends) { end(); yield; } b.within(cx, cz, R); }
    if (b.tris) { const mesh = new THREE.Mesh(b.geometry(), landMat(1 + strips.length)); mesh.name = 'far land: roads'; group.add(mesh); stats.tris += b.tris; stats.draws++; }
    if (poleB.tris) { const g = poleB.geometry(); const mesh = new THREE.Mesh(g, poleMat()); mesh.name = 'far land: poles'; group.add(mesh); stats.tris += poleB.tris; stats.draws++; }
    if (wires.length) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(wires, 3)); const lines = new THREE.LineSegments(g, wireMat()); lines.name = 'far land: wires'; lines.raycast = () => {}; group.add(lines); stats.draws++; }
  }
  // ---- shrub mounds: jittered grid inside shrubby strips/areas, clumped by noise, one instanced draw
  {
    const spots: { x: number; z: number; s: number; c: RGB }[] = [], CAP = 2000;
    const scatter = function* (bb: [number, number, number, number], p: Paint, inside: (x: number, z: number) => number, k: number): Generator<void> {
      if (!p.shrub || p.sh <= 0) return;
      const cell = 100 / Math.sqrt(p.sh);
      for (let z = bb[1]; z < bb[3] && spots.length < CAP; z += cell, yield) for (let x = bb[0]; x < bb[2] && spots.length < CAP; x += cell) {
        const jx = x + h01(Math.floor(x), Math.floor(z), k) * cell, jz = z + h01(Math.floor(x), Math.floor(z), k + 1) * cell;
        if (insideRect(jx, jz) || Math.hypot(jx - cx, jz - cz) > R - 30) continue;
        const w = inside(jx, jz); if (w <= 0) continue;
        if (vn(jx / 60, jz / 60, k + 2) * w < 0.42) continue;   // clumps
        const s = 0.8 + h01(Math.floor(jx), Math.floor(jz), k + 3) * 1.3;
        spots.push({ x: jx, z: jz, s, c: mix(p.shrub, p.mott[(h01(Math.floor(jx), Math.floor(jz), k + 4) * p.mott.length) | 0] ?? p.shrub, 0.25 * h01(Math.floor(jz), Math.floor(jx), k)) });
      }
    };
    for (const [i, s] of strips.entries()) yield* scatter(s.bb, s.p, (x, z) => { const d = lineDist(x, z, s.path, false); return d < s.w / 2 ? 1 - d / (s.w / 2) * 0.5 : 0; }, seed + 201 + i * 7);
    for (const [i, a] of areas.entries()) yield* scatter(a.bb, a.p, (x, z) => (inPoly(x, z, a.poly) ? 0.8 : 0), seed + 301 + i * 7);
    if (spots.length) {
      const geo = shrubGeometry(), inst = new THREE.InstancedMesh(geo, shrubMat(), spots.length), mtx = new THREE.Matrix4(), q = new THREE.Quaternion(), e = new THREE.Euler(), col = new THREE.Color();
      spots.forEach((sp, i) => { e.set(0, h01(i, 9) * 6.28, 0); q.setFromEuler(e); mtx.compose(new THREE.Vector3(sp.x, heightAt(sp.x, sp.z) - 0.15, sp.z), q, new THREE.Vector3(sp.s, sp.s * (0.45 + h01(i, 11) * 0.25), sp.s * (0.8 + h01(i, 12) * 0.4))); inst.setMatrixAt(i, mtx); inst.setColorAt(i, col.setRGB(sp.c[0], sp.c[1], sp.c[2])); });
      inst.instanceMatrix.needsUpdate = true; inst.computeBoundingSphere(); inst.name = 'far land: shrubs'; inst.castShadow = false; inst.receiveShadow = false;
      group.add(inst); stats.shrubs = spots.length; stats.tris += spots.length * 15; stats.draws++;
    }
  }
  // ---- the sea: one water polygon at its level (past the view's reach it goes on as `beyond`). In a world that says how
  // murky its sea is, it is one with the lake inside: named as water, so that the sky lies on both alike (WorldWaterDetail.ts)
  if (sea) {
    // up to the view's end it has the same bays as past it
    const shape = new THREE.Shape((open ? withinBox(open, cx, cz, NEAR_SEA_M) : sea.poly).map(([x, z]) => new THREE.Vector2(x, z)));
    const geo = new THREE.ShapeGeometry(shape); geo.rotateX(Math.PI / 2); geo.translate(0, sea.level, 0);
    if (sea.still) setWaterUv(geo, new Array<number>(geo.attributes.position.count * 2).fill(999));   // out here no shore is near enough to see its bed
    // the world's own lake at the same level goes on past the world's edge as far as its outline does, and its shore with it: this sea begins behind it,
    // half a metre in, or a row of dots shows between the two (6 m where the lake ends over the world's own, pale ground: from high up a pixel is that long)
    const without: typeof rect = lakeBox ? (seaEnds(lakeBox, rect).map((v, k) => (v === rect[k] ? v : v + (k < 2 ? 1 : -1) * ((k < 2 ? v > rect[k] : v < rect[k]) ? 6 : 0.5))) as typeof rect) : rect;
    const water = waterMesh(geo, waterMaterial({ color: sea.c, opacity: sea.murk, still: sea.still && { ...sea.still, without }, letGo: goesOn || largeGround([ex0, ez0, ex1, ez1]) ? { x: cx, z: cz, r: R } : null }), sea.one ? 'far land: sea water' : 'far land: sea');
    group.add(water); stats.tris += geo.index ? geo.index.count / 3 : 0; stats.draws++;
    if (goesOn) {
      yield;
      const on = levelBeyond(farSea!.poly, cx, cz, Math.min(hx, hz), sea.level), mat = beyond(waterMaterial({ color: sea.c, opacity: sea.murk * 0.99999, still: sea.still && { ...sea.still, without } }), base, true);   // of a material that nothing nearby wears: the page works on those (WorldWaterDetail.ts), and a copy would be worked on twice
      if (sea.still) setWaterUv(on, new Array<number>(on.attributes.position.count * 2).fill(999));   // the same still water as this side of the view's end, or a dull band lies below the horizon
      group.addEventListener('removed', () => mat.dispose());
      const p = on.attributes.position, blue = rgb(BED), n = over.pos.length / 3; for (let i = 0; i < p.count; i++) { over.v(p.getX(i), p.getY(i), p.getZ(i), blue); over.idx.push(n + i); }   // its bed, over the ground and over ways that run on under it
      past.add(putBeyond(waterMesh(on, mat, ''), 2, sea.one ? 'far land: sea water beyond' : 'far land: sea beyond')); stats.tris += on.attributes.position.count / 3; stats.draws++;
    }
  }
  yield;
  if (over.tris) { past.add(putBeyond(new THREE.Mesh(over.geometry(), beyondMat(base, true)), 1, 'far land: ways beyond')); stats.tris += over.tris; stats.draws++; }
  if (goesOn) group.add(past);
  group.userData.farLand = stats;
  disposeOnRemove(group);
  return group;
}
/** Split a straddling quad (a,c | d,e) into four and keep the parts outside the rectangle. */
function splitQuad(b: Buf, a: number, c: number, d: number, e: number, inside: (x: number, z: number) => boolean, depth: number) {
  const P = (k: number) => [b.pos[k * 3], b.pos[k * 3 + 1], b.pos[k * 3 + 2]] as const, C = (k: number): RGB => [b.col[k * 3], b.col[k * 3 + 1], b.col[k * 3 + 2]], D4 = (k: number) => b.det.slice(k * 4, k * 4 + 4);
  const lerpV = (k1: number, k2: number) => { const p1 = P(k1), p2 = P(k2), c1 = C(k1), c2 = C(k2), d1 = D4(k1), d2 = D4(k2); return b.v((p1[0] + p2[0]) / 2, (p1[1] + p2[1]) / 2, (p1[2] + p2[2]) / 2, mix(c1, c2, 0.5), [0, 1, 2, 3].map((i) => (d1[i] + d2[i]) / 2) as Det); };
  const ac = lerpV(a, c), de = lerpV(d, e), ad = lerpV(a, d), ce = lerpV(c, e), mid = lerpV(ad, ce);
  for (const [p, q, r, s] of [[a, ac, ad, mid], [ac, c, mid, ce], [ad, mid, d, de], [mid, ce, de, e]] as [number, number, number, number][]) {
    const ins = [p, q, r, s].map((k) => inside(b.pos[k * 3], b.pos[k * 3 + 2]));
    if (ins.every((v) => !v)) b.quad(p, r, q, s);
    else if (ins.some((v) => !v) && depth > 1) splitQuad(b, p, q, r, s, inside, depth - 1);
  }
}
/** A wooden utility pole with a crossarm (20 tris), arm across the road. */
function pole(b: Buf, x: number, y: number, z: number, h: number, yaw: number, wood: RGB) {
  const r = 0.16, ring = (yy: number, rr: number) => [0, 1, 2, 3].map((k) => { const a = (k / 4) * Math.PI * 2 + Math.PI / 4; return b.v(x + Math.cos(a) * rr, yy, z + Math.sin(a) * rr, wood); });
  const lo = ring(y - 0.3, r), hi = ring(y + h, r * 0.75);
  for (let k = 0; k < 4; k++) b.quad(lo[k], lo[(k + 1) % 4], hi[k], hi[(k + 1) % 4]);
  b.idx.push(hi[0], hi[2], hi[1], hi[0], hi[3], hi[2]);
  const ca = Math.cos(yaw), sa = Math.sin(yaw), ay = y + h - 0.55, L = 1.25, t = 0.07;
  const v = (u: number, dy: number, w: number) => b.v(x + ca * u - sa * w, ay + dy, z + sa * u + ca * w, mul(wood, 0.85));
  const box = [v(-L, -t, -t), v(L, -t, -t), v(-L, t, -t), v(L, t, -t), v(-L, -t, t), v(L, -t, t), v(-L, t, t), v(L, t, t)];
  b.quad(box[0], box[1], box[2], box[3]); b.quad(box[5], box[4], box[7], box[6]); b.quad(box[2], box[3], box[6], box[7]); b.quad(box[4], box[5], box[0], box[1]);
}
let shrubGeo: THREE.BufferGeometry | null = null;
/** A low dome (15 tris): five sides and a five-sided cap, unit radius, unit height. */
function shrubGeometry(): THREE.BufferGeometry {
  if (shrubGeo) return shrubGeo;
  const pos: number[] = [], P = (a: number, r: number, y: number) => [Math.cos(a) * r, y, Math.sin(a) * r];
  for (let k = 0; k < 5; k++) {
    const a0 = (k / 5) * Math.PI * 2, a1 = ((k + 1) / 5) * Math.PI * 2;
    const b0 = P(a0, 1, 0), b1 = P(a1, 1, 0), t0 = P(a0 + 0.3, 0.7, 0.6), t1 = P(a1 + 0.3, 0.7, 0.6);
    pos.push(...b0, ...t0, ...b1, ...b1, ...t0, ...t1, ...t0, ...[0, 1, 0], ...t1);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.computeVertexNormals();
  return (shrubGeo = g);
}

// ---------------------------------------------------------------- panorama/1
const DEG = Math.PI / 180;
/** Where a world's sea is, past the end of its drawing too (#10191, #10677): a corner farther than `OPEN_M` from the world's middle
 *  is where the drawing stops, and the sea and its shore go on past it. A border that leaves the shore straight out to sea (to a
 *  far corner that lies within the bearings of water, `wet`) is no shore: the sea goes on beside it as far as the bearings say.
 *  Null where there is no sea. */
const OPEN_M = 12_000, OPEN_TO_M = 3_000_000, SEA_POINTS = 48;
/** The bearings between which the world's panorama says there is water. */
function waterOf(m: WorldModel): { from: number; to: number } | null {
  for (const e of m.entities.values()) { const d = m.resolvedDef(e.def); if (d?.make.kind !== 'gen' || d.make.gen !== 'panorama/1') continue; const w = (e.params?.water ?? d.params.water?.default) as Record<string, unknown> | null | undefined; if (!w) return null; const from = num(w.from, 135); return { from, to: bearingAfter(from, num(w.to, 225)) }; }
  return null;
}
export function openSea(m: WorldModel, wet: { from: number; to: number } | null = null): V2[] | null {
  const [x0, z0, x1, z1] = m.ground().extent, mx = (x0 + x1) / 2, mz = (z0 + z1) / 2;
  const isFar = ([x, z]: V2) => Math.abs(x - mx) > OPEN_M || Math.abs(z - mz) > OPEN_M, open = (v: number, mid: number) => (Math.abs(v - mid) > OPEN_M ? mid + Math.sign(v - mid) * OPEN_TO_M : v);
  const past = ([x, z]: V2) => (((Math.atan2(x - mx, mz - z) / DEG - (wet?.from ?? 0)) % 360) + 360) % 360, span = wet ? wet.to - wet.from : 0;   // degrees past the first bearing
  for (const e of m.entities.values()) {
    const d = m.resolvedDef(e.def); if (d?.make.kind !== 'gen' || d.make.gen !== 'far-land/1') continue;
    const at = m.worldPose(e), pts = pointsOf(((e.params?.sea ?? d.params.sea?.default) as { pts?: unknown } | null | undefined)?.pts).map(([x, z]): V2 => [x + at.x, z + at.z]); if (pts.length < 3) continue;
    const out: V2[] = [];
    pts.forEach((a, i) => {
      const b = pts[(i + 1) % pts.length]; out.push([open(a[0], mx), open(a[1], mz)]); if (isFar(a) === isFar(b)) return;
      const [near, far] = isFar(a) ? [b, a] : [a, b], f = past(far); if (!(f > 3 && f < span - 3)) return;
      const n = past(near), end = (Math.min(n, 360 - n) <= Math.min(Math.abs(n - span), 360 - Math.abs(n - span)) ? wet!.from : wet!.to) * DEG; out.push([mx + Math.sin(end) * OPEN_TO_M, mz - Math.cos(end) * OPEN_TO_M]);
    });
    return out;
  }
  return null;
}
/** A phone draws no land past its view: in a large world, whose shore a compass bearing doesn't tell from high up or from its edge, the
 *  panorama's foot looks up where the sea is (#10191). At most `SEA_POINTS` corners, those kept that change the shore most. */
function footSea(m: WorldModel, wet: { from: number; to: number } | null): V2[] | null {
  const out = !landGoesOn() && largeGround(m.ground().extent) ? openSea(m, wet) : null;
  while (out && out.length > SEA_POINTS) {
    const area = (i: number) => { const a = out[(i || out.length) - 1], b = out[i], c = out[(i + 1) % out.length]; return Math.abs((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])); };
    let least = 0; for (let i = 1; i < out.length; i++) if (area(i) < area(least)) least = i;
    out.splice(least, 1);
  }
  return out;
}
/** `sea`: how many corners that sea has (0: water by bearing only). `relief`: ranges have slopes, and the light of the hour falls on
 *  them (#10774); `stands` is the slope's normal, none where a thing keeps the light it is painted with. */
const PANO_VERT = (sea: number, relief: boolean) => /* glsl */`
attribute vec3 color;
${relief ? 'attribute vec3 stands;\nvarying vec3 vStands;\nvarying float vTall;\n' : ''}${sea ? 'attribute vec3 water;\nvarying vec3 vWater;\n' : ''}attribute vec4 far;       // x: distance (m; < 0 = skirt row: fraction of the horizon distance), y: haze multiplier, z: depth layer, w: how much of it covers what lies behind (left out, it is 1); 2 more on a mountain's rock
uniform float uBase, uK, uSkirtMin, uSkyDepth;
varying vec3 vColor;
varying float vD, vHz, vW, vThere, vGoes, vRises;
varying vec3 vFarTo;
void main(){
  // orthographic views (maps) draw no panorama
  if (projectionMatrix[2][3] == 0.0) { gl_Position = vec4(2.0, 2.0, 2.0, 1.0); return; }
  float camH = max(cameraPosition.y - uBase, 0.5);
  float dHz = sqrt(camH / uK);                       // distance to the horizon of a smooth earth
  float D = far.x < 0.0 ? max(uSkirtMin, -far.x * dHz) : far.x;
  float hr = position.y - D * D * uK;                 // height on the curved earth (refraction folded into uK)
  float e = (hr - camH) / D;                          // tan of the elevation angle
  if (far.x > 0.0 && D > dHz) e = max(e, -2.0 * sqrt(camH * uK));   // beyond the horizon: only what rises above it
  float m22 = projectionMatrix[2][2], m32 = projectionMatrix[3][2], farP = m32 / (m22 + 1.0), R = farP * 0.8;
  vec3 wp = cameraPosition + vec3(position.x * R, e * R, position.z * R);
  vec4 p = projectionMatrix * viewMatrix * vec4(wp, 1.0);
  // a fixed depth just in front of the sky dome (sky-depth.ts), nearer ranges a hair in front of farther ones, the foot below
  // the horizon behind the land that goes on past the view (beyond.ts)
  float zn = ${FAR_DEPTH} + (far.z < 0.0 ? ${STACK.foot.toExponential()} : ${(relief ? STACK.ranges : 0).toExponential()} - far.z * ${RANGE_STEP.toExponential()});
  p.z = zn * p.w;
  gl_Position = p;
  vColor = color; vD = D; vHz = far.y; vW = far.z < 0.0 ? -far.z - 0.5 : 1.0; vThere = far.w; vGoes = far.z > 0.0 ? 0.0 : D; vRises = e + 2.0 * sqrt(camH * uK); vFarTo = wp - cameraPosition;${relief ? ' vStands = stands; vTall = position.y;' : ''}${sea ? ' vWater = water;' : ''}
}`;
const PANO_FRAG = (sea: number, relief: boolean) => /* glsl */`
uniform vec3 fogColor;
uniform float fogDensity;
uniform vec3 uHaze;
uniform float uVis, uLight, uNearCap;
uniform vec3 uGroundLit;
varying vec3 vColor;
varying float vD, vHz, vW, vThere, vGoes, vRises;
varying vec3 vFarTo;
${relief ? 'varying vec3 vStands;\nvarying float vTall;\nuniform vec3 uSunFar, uSkyLit, uSunAt, uRock;\nuniform float uShade;\n' : ''}${sea ? `varying vec3 vWater;
uniform vec2 uSea[${sea}];
uniform float uBase, uK;
// how much of the place where this ray meets the smooth earth is sea: 0 to 1, soft over the ground that one point covers
float seaThere(){
  float camH = max(cameraPosition.y - uBase, 0.5), l = max(length(vFarTo.xz), 1e-3), s = -vFarTo.y / l;
  vec2 at = cameraPosition.xz + vFarTo.xz / l * (2.0 * camH / max(s + sqrt(max(s * s - 4.0 * uK * camH, 0.0)), 1e-6)), soft = fwidth(at);
  float d = 1e18, side = -1.0; vec2 a = uSea[${sea - 1}] - at;
  for (int i = 0; i < ${sea}; i++) {
    vec2 b = uSea[i] - at, e = b - a, q = a + e * clamp(-dot(a, e) / max(dot(e, e), 1e-6), 0.0, 1.0);
    d = min(d, dot(q, q)); if ((a.y > 0.0) != (b.y > 0.0) && a.x - a.y * e.x / e.y > 0.0) side = -side;
    a = b;
  }
  return clamp(0.5 + side * sqrt(d) / max(soft.x + soft.y, 1.0), 0.0, 1.0);
}
` : ''}${FAR_SKY_GLSL}
${GRADE_PARS}
void main(){
  // ground in the skirt is lit like the far land (sun and sky light on a level surface); water and ranges follow the sky
  vec3 c = vColor * mix(uGroundLit, vec3(uLight), clamp(vW, 0.0, 1.0));${sea ? `
  float there = seaThere(); if (vWater.x >= 0.0) c = mix(vColor, vWater, there) * mix(uGroundLit, vec3(uLight), there);` : ''}
${relief ? `  vec3 air = uHaze * uLight; float thick = 1.0;
  if (dot(vStands, vStands) > 0.01) {
    // rock under the sun shows the colour of the land it stands in (never brighter than the sky, however pale the world has it), in its own shade the colour the world gives the range; the air
    // before it has something of the sky low down, as that is just now
    vec3 n = normalize(vStands); float grey = dot(vColor, vec3(0.2126, 0.7152, 0.0722));
    float dims = 1.0;   // under the look's own sky: as much as it dims all far land (rendering/look/sky/dome.ts)
    c = vColor * min(uSkyLit * (0.38 + 0.42 * n.y), vec3(uLight)) + (0.3 * vColor + uRock * grey * 3.75 / (1.0 + 14.7 * grey)) * uSunFar * (max(dot(n, uSunAt), 0.0) * smoothstep(uShade - 150.0, uShade + 450.0, vTall)); c *= dims;   // the earth's shadow climbs it from the foot
    if (uFarReach > 0.0) air = mix(air, uFarSky, 0.15);
    // toward a low sun the air itself shines, most where it lies thickest, low down: a range there is a pale shape, darkest along its crest
    float toSun = max(dot(normalize(vFarTo), uSunAt), 0.0); toSun *= toSun; toSun *= toSun * min(uSunFar.r * 3.0, 1.0);
    air += uSunFar * (0.45 * toSun * dims); thick += toSun * (0.3 + 1.75 * exp(-max(vTall, 0.0) / 450.0));
  }
` : ''}  // the long-range haze, then the scene's own air (the same exp² fog as every lit thing, up to the view's reach)
  float farF = (1.0 - exp(-vD / uVis)) * vHz;${relief ? '\n  farF = 1.0 - pow(1.0 - min(farF, 0.94), thick);' : ''}
  c = mix(c, ${relief ? 'air' : 'uHaze * uLight'}, clamp(farF, 0.0, 0.94));
  // the foot of a mountain is thin where the land before the horizon lies behind it; from the horizon's line up there is only sky
  // behind, and rock is solid (red walls 63 km off stood on a band of blue)
  gl_FragColor = vec4(c, vThere > 1.5 ? mix(min(vThere - 2.0, 1.0), 1.0, smoothstep(-0.004, 0.0, vRises)) : vThere);
  #include <colorspace_fragment>
  // three mixes fog after the output conversion (fog_fragment follows colorspace_fragment): do the same, so the
  // panorama's foot and the far land meet in one colour
  float fd = fogDensity * min(vD, uNearCap);
  gl_FragColor.rgb = mix(gl_FragColor.rgb, fogColor, 1.0 - exp(-fd * fd));
  // and with distance the foot goes over into what the land before it does (beyond.ts). A mountain does not: the world says what
  // haze lies before it, and canyon walls set past the stated sight stood there like blue glass
  gl_FragColor.rgb = mix(gl_FragColor.rgb, linearToOutputTexel(vec4(farEnd(vFarTo, uHaze * uLight, uVis, vGoes), 1.0)).rgb, farGone(vGoes));
  ${GRADE_GLSL}
}`;
/** #10837: the bearing `to` as the first one after `from`, whole turns further on where it lies before it. Reckoned, never counted up in
 *  steps: a world's data may say 1e9, and the page may not stand still for it. */
const bearingAfter = (from: number, to: number): number => { if (to > from) return to; const on = to + 360 * (Math.floor((from - to) / 360) + 1); return on > from && on < from + 360 ? on : from + 360; };
type Range = { from: number; to: number; d: number; h: number; rough: number; c: RGB; c2: RGB | null; bands: number; haze: number; seed: number; profile: number[] | null; foot: number };
const tmpV = new THREE.Vector3();
/** The panorama whose long haze is before the land just now: a new one stands before the old one goes. */
let airFrom: THREE.Object3D | null = null;
function buildPanorama(ctx: MeshCtx): THREE.Object3D | null {
  const P = ctx.params, m = ctx.model, seed = (ctx.entity.seed ?? 0) | 0;
  const isHex = (v: unknown): v is string => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v);
  const given: Range[] = (Array.isArray(P.ranges) ? P.ranges : []).flatMap((r, i) => {
    const o = r as Record<string, unknown>; if ([o.from, o.to].some((v) => typeof v === 'number' && !Number.isFinite(v))) return [];   // a bearing that is no number: no range
    const from = num(o.from, 0), to = Math.min(bearingAfter(from, num(o.to, from + 30)), from + 360); if (!(to > from)) return [];   // one turn is the most; so far out that a turn is lost in the rounding: none
    return [{ from, to, d: Math.max(2500, num(o.d, 15000)), h: Math.max(1, num(o.h, 500)), rough: Math.max(0, Math.min(1, num(o.rough, 0.5))), c: rgb(isHex(o.c) ? o.c : '#7d7a86'), c2: isHex(o.c2) ? rgb(o.c2) : null, bands: num(o.bands, 0.35), haze: Math.max(0, num(o.haze, 1)), seed: num(o.seed, seed + i * 17) | 0, profile: Array.isArray(o.profile) ? (o.profile as unknown[]).map((v) => Math.max(0, Math.min(1.5, num(v, 0.5)))) : null, foot: Math.max(0, Math.min(1, num(o.foothills, 0.5))) }];
  });
  // foothills: a lower, nearer front range under each range (`foothills` 0 = none), darker, its own ridges
  const ranges: (Range & { front?: boolean; wall?: boolean })[] = given.map((r) => ({ ...r, wall: r.rough < WALL }));   // the hills before a wall keep its light
  for (const r of given) if (r.foot > 0) ranges.push({ ...r, d: r.d * 0.9, h: r.h * 0.42 * r.foot * 0.9, c: mul(r.c, 0.86), c2: r.c2 ? mul(r.c2, 0.86) : null, seed: r.seed + 999, profile: null, rough: Math.min(1, r.rough + 0.2), front: true, wall: r.rough < WALL });
  ranges.sort((a, b) => b.d - a.d);   // far first; each nearer range a depth layer in front
  const wo = P.water as Record<string, unknown> | null | undefined;
  const water = wo ? { from: num(wo.from, 135), to: num(wo.to, 225), c: rgb(isHex(wo.c) ? wo.c : '#5d93b8'), far: rgb(isHex(wo.far) ? wo.far : '#a9c7dc') } : null;
  if (water) water.to = bearingAfter(water.from, water.to);
  const tcol = new THREE.Color(); terrainColorFor((m.state as { ground?: { palette?: string } }).ground?.palette)(tcol, m.constants.base, 0, m.constants.base, 0, 0);
  const ground: RGB = isHex(P.ground) ? rgb(P.ground) : [tcol.r, tcol.g, tcol.b];   // default: the terrain palette's plain
  const pos: number[] = [], col: number[] = [], far: number[] = [], goesOn = landGoesOn(), sea = footSea(m, water), wet: number[] = [];   // wet: each corner's water, below 0 on a range
  const dir = (b: number): [number, number] => [Math.sin(b * DEG), -Math.cos(b * DEG)];
  const stands: number[] = [], drawn: number[] = [], none: RGB = [0, 0, 0], up: RGB = [0, 1, 0];
  const vert = (b: number, y: number, c: RGB, D: number, hz: number, layer: number, there?: number, w?: RGB, n?: RGB) => { drawn.push(pos.length / 3); place(b, y, c, D, hz, layer, there, w, n); };
  const place = (b: number, y: number, c: RGB, D: number, hz: number, layer: number, there = 1, w?: RGB, n = none) => { if (sea) wet.push(...(w ?? [-1, -1, -1])); const [dx, dz] = dir(b); pos.push(dx, y, dz); col.push(c[0], c[1], c[2]); far.push(D, hz, layer); if (goesOn) { far.push(there); stands.push(n[0], n[1], n[2]); } };
  // ---- skirt below the horizon (layer 0): ground or water per bearing, rows by fraction of the horizon distance
  const inWater = (b: number) => { if (!water) return 0; const x = b < water.from ? b + 360 * Math.ceil((water.from - b) / 360) : b, t = x - water.from, span = water.to - water.from; return t > span ? 0 : sstep(0, 2.5, t) * sstep(0, 2.5, span - t); };
  const ROWS = [1, 0.62, 0.34, 0.16, 0.06, 0];
  const seaC = water ?? (sea && { c: rgb('#5d93b8'), far: rgb('#a9c7dc') });
  const corner = (b: number, f: number): [RGB, number, number, RGB] => { const w = sea ? 0 : inWater(b), wc = mix(seaC?.c ?? ground, seaC?.far ?? ground, Math.pow(f, 0.6)), gc = mul(ground, 0.97 + 0.06 * vn1(b / 7, seed)); return [mix(gc, wc, w), -(f || 0.0001), -(0.5 + w), wc]; };
  for (let s = 0; s < 360; s += 1) {
    const b0 = s, b1 = s + 1;
    for (let r = 1; r < ROWS.length; r++) {
      const [cA, fA, wA, sA] = corner(b0, ROWS[r - 1]), [cB, fB, wB, sB] = corner(b1, ROWS[r - 1]), [cC, fC, wC, sC] = corner(b0, ROWS[r]), [cD, fD, wD, sD] = corner(b1, ROWS[r]);
      vert(b0, 0, cA, fA, 1, wA, 1, sA); vert(b0, 0, cC, fC, 1, wC, 1, sC); vert(b1, 0, cB, fB, 1, wB, 1, sB);
      vert(b1, 0, cB, fB, 1, wB, 1, sB); vert(b0, 0, cC, fC, 1, wC, 1, sC); vert(b1, 0, cD, fD, 1, wD, 1, sD);
    }
  }
  // ---- ranges: rows foot → crest of flat-shaded facets. For shading only, each row sits nearer the eye the lower it is
  // (slopes ~25°) and spurs/gullies push it in and out, so facets tilt like real mountainsides; lit by a high sun from the SSW.
  const L = new THREE.Vector3(-0.32, 0.77, 0.56).normalize(), A = new THREE.Vector3(), B = new THREE.Vector3(), C = new THREE.Vector3(), N = new THREE.Vector3(), E1 = new THREE.Vector3();
  const FR = [0, 0.22, 0.45, 0.7, 1], FOOT = goesOn ? 0.4 : 1;   // down there the land it stands on comes through more and more: no edge between the two
  /** A range as its relief has it (ranges.ts): a sheet of facets that share their corners' slopes, so ridges and valleys are round. */
  const raise = (r: Range & { front?: boolean }, m: Relief, layer: number, held: boolean, strata: (y: number, b: number) => number) => {
    const first = pos.length / 3;
    for (let c = 0; c < m.columns; c++) for (let j = 0; j < m.rows; j++) {
      const i = c * m.rows + j, b = r.from + ((r.to - r.from) * c) / (m.columns - 1), [x, z] = dir(b), al = -m.along[i] * 2.2, inn = -m.into[i] * 2.2, l = Math.hypot(al, inn, 1);
      // slopes are drawn twice as steep as they are, or so far off they would hardly show; gullies lie deeper in shade than ridges; the air is thickest in the valleys and before what lies farther in
      const tone = 0.35 + 1.5 * m.ridge[i], air = r.haze * (0.5 + 0.3 * m.deep[i] + 1.3 * Math.exp(-m.high[i] / 0.09)), base = r.c2 ? mix(r.c, r.c2, strata(m.high[i] * r.h, b)) : r.c;
      place(b, m.up[i], mul(base, tone), r.d, air, layer, j || held ? 3 : 2 + FOOT, undefined, [(-z * al + x * inn) / l, 1 / l, (x * al + z * inn) / l]);
    }
    for (let c = 0; c < m.columns - 1; c++) for (let j = 0; j < m.rows - 1; j++) { const a = first + c * m.rows + j, b = a + m.rows; drawn.push(a, a + 1, b, b, a + 1, b + 1); }
  };
  ranges.forEach((r, li) => {
    const layer = li + 1, span = r.to - r.from, ang = (2200 / r.d) / DEG;   // a ridge every ~2.2 km, as an angle
    const n = Math.max(8, Math.ceil(span / 0.3)), bAt = (i: number) => r.from + (span * i) / n;
    const height = (b: number) => {
      // clamp: facet jitter can push a bearing just past either end, where a profile lookup would read outside its array (NaN facets)
      const t = Math.max(0, Math.min(1, (b - r.from) / span)), env = sstep(0, 0.06, t) * sstep(0, 0.06, 1 - t);
      let prof: number;
      if (r.profile && r.profile.length > 1) { const u = t * (r.profile.length - 1), k = Math.min(r.profile.length - 2, Math.floor(u)); prof = r.profile[k] + (r.profile[k + 1] - r.profile[k]) * (u - k); }
      else prof = 0.5 + 0.5 * vn1(b / (ang * 3), r.seed);
      let ridge = 0, amp = 0.5, f = 1, sum = 0;
      for (let o = 0; o < 6; o++) { ridge += Math.pow(1 - Math.abs(vn1((b / ang) * f, r.seed + o * 3) * 2 - 1), 1.6) * amp; sum += amp; amp *= 0.55; f *= 2.05; }
      return r.h * env * prof * Math.max(0.05, 1 - r.rough + r.rough * ((ridge / sum) * 1.7 - 0.3));
    };
    const relief = goesOn && !r.wall, grid: { b: number; y: number; rr: number }[][] = [];
    if (!relief) for (let i = 0; i <= n; i++) {
      const b = bAt(i), h = height(b), spur = (vn1((b / ang) * 5.3, r.seed + 41) - 0.5) * 1.4;
      grid.push(FR.map((f, k) => {
        const mid = k > 0 && k < FR.length - 1, jb = mid ? (h01(i, k, r.seed) - 0.5) * (span / n) * 0.8 : 0, jh = mid ? (h01(i, k + 7, r.seed) - 0.5) * 0.14 : 0;
        const y = k === 0 ? 0 : Math.max(0, height(b + jb) * Math.max(0, f + jh));
        return { b: b + jb, y, rr: r.d - (1 - Math.max(0, f)) * 2.1 * Math.max(h, 1) + spur * h * (mid ? 0.6 : 0.2) };
      }));
    }
    const P3 = (g: { b: number; y: number; rr: number }, out: THREE.Vector3) => { const [dx, dz] = dir(g.b); return out.set(dx * g.rr, g.y, dz * g.rr); };
    const held = goesOn && r.foot > 0 && !r.front;   // it stands on the slope of the hills before it: no plain shows between the two
    const hzOf = (k: number) => [1.15, 1.05, 1.0, 0.94, 0.88][k] * r.haze;
    const strata = (y: number, b: number) => r.c2 ? sstep(0.15, 0.85, 0.5 + 0.5 * Math.sin((y / Math.max(30, r.h * 0.11)) * 6.283 + vn1(b / (ang * 0.7), r.seed + 5) * 4)) * r.bands : 0;
    const facet = (a: { b: number; y: number; rr: number }, b2: { b: number; y: number; rr: number }, c: { b: number; y: number; rr: number }, ka: number, kb: number, kc: number) => {
      P3(a, A); P3(b2, B); P3(c, C); N.subVectors(B, A).cross(E1.subVectors(C, A)).normalize(); if (N.dot(A) > 0) N.negate();   // face the viewer
      const lit = 0.5 + 0.62 * Math.max(0, N.dot(L)) + 0.12 * Math.max(0, N.y), mb = (a.b + b2.b + c.b) / 3, my = (a.y + b2.y + c.y) / 3;
      const gully = 0.93 + 0.14 * vn1((mb / ang) * 7, r.seed + 11);
      let base = mix(r.c, mul(r.c, 1.15), Math.min(1, my / r.h));
      if (r.c2) base = mix(base, r.c2, strata(my, mb));
      const tone = (k: number): RGB => mul(base, lit * gully * (k === 0 ? 0.9 : 1));
      for (const [v, k] of [[a, ka], [b2, kb], [c, kc]] as const) vert(v.b, v.y, tone(k), r.d, hzOf(k), layer, goesOn ? (k || held ? 3 : 2 + FOOT) : 1);
    };
    if (relief) {
      raise(r, reliefOf(r, Float32Array.from({ length: n + 1 }, (_, i) => height(bAt(i)))), layer, held, strata);
    } else for (let i = 0; i < n; i++) for (let k = 0; k < FR.length - 1; k++) {
      const a = grid[i][k], b2 = grid[i + 1][k], c = grid[i][k + 1], d = grid[i + 1][k + 1];
      facet(a, c, b2, k, k + 1, k); facet(b2, c, d, k, k + 1, k + 1);
    }
    // what the range has shed lies before its foot, ever thinner over the plain, so that from high up it stands on the land and
    // does not end in a line (#10677). It reaches out as far as the range is high there, here more, there less.
    const FAN = [0, 0.3, 0.65, 1], cover = held ? [1, 0.85, 0.4, 0] : [FOOT, FOOT * 0.7, FOOT * 0.26, 0], fan = (i: number) => { const b = bAt(i), h = height(b), wide = held ? r.d * 0.11 * sstep(0, r.h * 0.3, h) : Math.min(r.d * 0.3, h * (3 + 7 * vn1((b / ang) * 1.7, r.seed + 61) * vn1((b / ang) * 6.1, r.seed + 67) * 2)); return { b, wide, thick: sstep(0, r.h * 0.12, h), c: mul(r.c, 0.86 * (0.93 + 0.14 * vn1((b / ang) * 7, r.seed + 11))) }; };
    if (goesOn) for (let i = 0; i < n; i++) for (let k = 0; k < FAN.length - 1; k++) {
      if (i % 3) continue; const p = fan(i), q = fan(Math.min(i + 3, n)), at = (e: typeof p, j: number) => vert(e.b, 0, e.c, r.d - e.wide * FAN[j], relief ? r.haze * 1.8 : hzOf(0), layer, cover[j] * e.thick, undefined, relief ? up : none);
      at(p, k); at(q, k); at(p, k + 1); at(q, k); at(q, k + 1); at(p, k + 1);
    }
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(col, 3)); g.setAttribute('far', new THREE.Float32BufferAttribute(far, goesOn ? 4 : 3)); if (goesOn) { g.setAttribute('stands', new THREE.Float32BufferAttribute(stands, 3)); g.setIndex(drawn); } if (sea) g.setAttribute('water', new THREE.Float32BufferAttribute(wet, 3));
  g.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e9);
  const haze = rgb(isHex(P.haze) ? P.haze : '#c6d6e2');
  const uniforms = THREE.UniformsUtils.merge([THREE.UniformsLib.fog, { uBase: { value: m.constants.base }, uK: { value: FALLS }, uSkirtMin: { value: 600 }, uHaze: { value: new THREE.Color(...haze) }, uVis: { value: num(P.visibility, 70000) }, uLight: { value: 1 }, uNearCap: { value: AIR_CAP_M }, uGroundLit: { value: new THREE.Color(1, 1, 1) } }]);
  const hour = { uSunLit: { value: new THREE.Color() }, uSunFar: { value: new THREE.Color() }, uSkyLit: { value: new THREE.Color(1, 1, 1) }, uSunAt: { value: new THREE.Vector3(0, 1, 0) }, uShade: { value: -600 }, uRock: { value: new THREE.Vector3(...mul(ground, 1 / Math.max(1e-3, ground[0] * 0.2126 + ground[1] * 0.7152 + ground[2] * 0.0722))) } }; if (goesOn) Object.assign(uniforms, hour);
  if (sea) (uniforms as Record<string, { value: unknown }>).uSea = { value: sea.map(([x, z]) => new THREE.Vector2(x, z)) };
  Object.assign(uniforms, FAR_SKY, { uSkyDepth: SKY_DEPTH }); (uniforms as Record<string, { value: unknown }>).uEdenGradeA = { value: GRADE_A }; (uniforms as Record<string, { value: unknown }>).uEdenGradeB = { value: GRADE_B };
  const mat = new THREE.ShaderMaterial({ vertexShader: PANO_VERT(sea?.length ?? 0, goesOn), fragmentShader: PANO_FRAG(sea?.length ?? 0, goesOn), uniforms, fog: true, side: THREE.DoubleSide, ...(goesOn && { blending: THREE.CustomBlending, blendSrcAlpha: THREE.OneFactor, blendDstAlpha: THREE.OneMinusSrcAlphaFactor }) });   // solid (drawn before the sky), but thin at the ranges' foot
  LONG_AIR.uFarHaze.value.setRGB(...haze); LONG_AIR.uFarVis.value = uniforms.uVis.value as number;   // the land under it has the same
  const mesh = new THREE.Mesh(g, mat);
  airFrom = mesh; mesh.name = 'panorama'; mesh.frustumCulled = false; mesh.renderOrder = 1e6 - 1; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
  mesh.castShadow = false; mesh.receiveShadow = false;
  // day and night: the panorama has no lights of its own; it follows the brightness of the sky colour (Daylight)
  const day = new THREE.Color('#a6bed0'), dayL = day.r * 0.2126 + day.g * 0.7152 + day.b * 0.0722;
  // level ground's light, as MeshStandardMaterial sees it (albedo/π × (sun·up + sky + ambient)); lights found once a second
  let lights: THREE.Light[] = [], found = -Infinity;
  const sun = new THREE.Vector3(), more = new THREE.Color(), lit = uniforms.uGroundLit.value as THREE.Color, tmp = new THREE.Color();
  mesh.onBeforeRender = (_r, scene) => {
    readSky(scene);
    const bg = scene.background as THREE.Color | null;
    const l = bg && (bg as THREE.Color).isColor ? (bg.r * 0.2126 + bg.g * 0.7152 + bg.b * 0.0722) / dayL : 1;
    uniforms.uLight.value = LONG_AIR.uFarLight.value = Math.max(0.05, Math.min(1.1, l));
    const now = performance.now();
    if (now - found > 1000) { found = now; lights = []; scene.traverse((o) => { const L = o as THREE.Light; if (L.isLight && L.visible) lights.push(L); }); }
    more.setRGB(0, 0, 0); lit.setRGB(0, 0, 0); hour.uSunLit.value.setRGB(0, 0, 0); hour.uSunFar.value.setRGB(0, 0, 0); let most = 0;   // uSunFar: a low sun's light is twice as warm out there, having come and gone through the air
    for (const L of lights) {
      if ((L as THREE.DirectionalLight).isDirectionalLight) { const d = L as THREE.DirectionalLight; sun.setFromMatrixPosition(d.matrixWorld).sub(tmpV.setFromMatrixPosition(d.target.matrixWorld)).normalize(); lit.add(tmp.copy(d.color).multiplyScalar(d.intensity * Math.max(0, sun.y))); if (d.castShadow && d.intensity > most) { most = d.intensity; hour.uSunAt.value.copy(sun); hour.uSunLit.value.copy(d.color).multiplyScalar(d.intensity / Math.PI); hour.uSunFar.value.copy(hour.uSunLit.value).multiply(d.color); hour.uShade.value = (d.userData.shadeM as number | undefined) ?? -600; } }
      else if ((L as THREE.HemisphereLight).isHemisphereLight) { lit.add(tmp.copy(L.color).multiplyScalar(L.intensity)); const share = (L.userData.skyShare as number | undefined) ?? 1; if (share > 0 && share < 1) more.add(tmp.multiplyScalar(1 / share - 1)); }
      else if ((L as THREE.AmbientLight).isAmbientLight) lit.add(tmp.copy(L.color).multiplyScalar(L.intensity));
    }
    if (!lights.length) lit.setRGB(Math.PI, Math.PI, Math.PI);
    lit.multiplyScalar(1 / Math.PI);
    // the sky's share: all that lights level ground but the sun, which is the light that throws the near ground's shadows
    const own = hour.uSunLit.value, y = Math.max(0, hour.uSunAt.value.y); hour.uSkyLit.value.setRGB(Math.max(0, lit.r - own.r * y), Math.max(0, lit.g - own.g * y), Math.max(0, lit.b - own.b * y)).add(more.multiplyScalar(1 / Math.PI));   // `more`: what a sky map lights the near ground with in the lamp's place
  };
  mesh.userData.panorama = { tris: drawn.length / 3, ranges: ranges.length };
  const group = new THREE.Group(); group.name = 'panorama'; group.add(mesh); group.userData.cameraTransparent = true;
  group.addEventListener('removed', () => { g.dispose(); mat.dispose(); if (airFrom === mesh) LONG_AIR.uFarVis.value = 0; });
  return group;
}

registerMesh({ gen: 'far-land/1', world: true, ground: 'edge', buildSteps: buildFarLand });
registerMesh({ gen: 'panorama/1', world: true, ground: 'none', build: buildPanorama });
