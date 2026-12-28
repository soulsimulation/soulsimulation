// A small vertex-colour geometry builder for L3's mesh halves: everything an entity draws merges
// into one or two BufferGeometries (few draw calls), low-poly with rounded silhouettes (blobs,
// chamfered kerbs and caps, many-sided posts) — the Eden look, never voxel. Owner: L3.
import { inPoly } from './block-test.ts';
import * as THREE from 'three';

export type V3 = [number, number, number];
export type RGB = [number, number, number];
const tmpC = new THREE.Color();
export function rgb(hex: string, f = 1): RGB { tmpC.set(hex); return [Math.min(1, tmpC.r * f), Math.min(1, tmpC.g * f), Math.min(1, tmpC.b * f)]; }
export function mix(a: RGB, b: RGB, t: number): RGB { return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]; }
export function scale(c: RGB, f: number): RGB { return [Math.min(1, c[0] * f), Math.min(1, c[1] * f), Math.min(1, c[2] * f)]; }
/** Deterministic hash → [0,1). */
export function h01(a: number, b = 0, c = 0): number { let h = (Math.imul(a | 0, 374761393) + Math.imul(b | 0, 668265263) + Math.imul(c | 0, 2147483647)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h = (h ^ (h >>> 16)) >>> 0; return h / 4294967296; }
export const hf = (x: number, z: number, k = 0) => h01(Math.floor(x * 97.3), Math.floor(z * 89.1), k);

let ico1: Float32Array | null = null, ico0: Float32Array | null = null;
function icoPositions(detail: 0 | 1): Float32Array {
  if (detail === 1) return (ico1 ??= (new THREE.IcosahedronGeometry(1, 1).attributes.position.array as Float32Array));
  return (ico0 ??= (new THREE.IcosahedronGeometry(1, 0).attributes.position.array as Float32Array));
}

/** From this many corners on a mesh stores equal ones once (`Soup.settle`). The largest in Eden and Mars has 61,000. */
const SHARE_FROM = 100_000;
/** #10191: corners equal in place, normal and colour, bit for bit, are kept once, and the triangles name them: the same
 *  picture from a third of the memory where a large ground is painted (5.3 million corners in a town of 2 km, 1.2 of them
 *  different). */
class SharedCorners {
  private data = new Float32Array(9 << 10); private bits = new Uint32Array(this.data.buffer); private n = 0;
  private index = new Uint32Array(1 << 12); count = 0;
  private table = new Int32Array(1 << 11).fill(-1);
  private hash(o: number): number { const b = this.bits; let h = 0; for (let k = 0; k < 9; k++) h = Math.imul(h ^ b[o + k], 0x9e3779b1) ^ h >>> 15; return (h ^ h >>> 13) >>> 0; }
  private find(o: number): number { // the slot of the corner at `o`, or the empty one where it belongs
    const { bits: b, table: t } = this, mask = t.length - 1; let s = this.hash(o) & mask;
    for (; t[s] >= 0; s = s + 1 & mask) { const q = t[s] * 9; let k = 0; while (k < 9 && b[q + k] === b[o + k]) k++; if (k === 9) break; }
    return s;
  }
  /** Where the next corner goes, and room for `n` more triangle corners. */
  private next(): number { const o = this.n * 9; if (o === this.data.length) { const to = new Float32Array(o * 2); to.set(this.data); this.data = to; this.bits = new Uint32Array(to.buffer); } return o; }
  private more(n: number) { if (this.count + n > this.index.length) { const to = new Uint32Array((this.count + n) * 2); to.set(this.index.subarray(0, this.count)); this.index = to; } }
  take(pos: readonly number[], nor: readonly number[], col: readonly number[]) {
    this.more(pos.length / 3);
    for (let i = 0; i < pos.length; i += 3) {
      let o = this.next();
      for (let k = 0; k < 3; k++) { this.data[o + k] = pos[i + k]; this.data[o + 3 + k] = nor[i + k]; this.data[o + 6 + k] = col[i + k]; }
      const s = this.find(o); if (this.table[s] >= 0) { this.index[this.count++] = this.table[s]; continue; }
      this.table[s] = this.index[this.count++] = this.n++;
      if (this.n * 2 > this.table.length) { this.table = new Int32Array(this.table.length * 2).fill(-1); for (let q = 0; q < this.n; q++) { o = q * 9; this.table[this.find(o)] = q; } }
    }
  }
  /** #10581: a corner its maker names by the number it gets, so nobody has to look for it. */
  corner(p: V3, c: RGB): number { const o = this.next(), d = this.data; d[o] = p[0]; d[o + 1] = p[1]; d[o + 2] = p[2]; d[o + 6] = c[0]; d[o + 7] = c[1]; d[o + 8] = c[2]; return this.n++; }
  face(a: number, b: number, c: number) { this.more(3); this.index[this.count++] = a; this.index[this.count++] = b; this.index[this.count++] = c; }
  /** Every corner's normal from the triangles round it, a larger one counting more; straight up where they are a square centimetre or less. */
  slope() {
    const { data: d, index, n } = this; for (let o = 3; o < n * 9; o += 9) d[o] = d[o + 1] = d[o + 2] = 0;
    for (let t = 0; t < this.count; t += 3) {
      const a = index[t] * 9, b = index[t + 1] * 9, c = index[t + 2] * 9, ux = d[b] - d[a], uy = d[b + 1] - d[a + 1], uz = d[b + 2] - d[a + 2], vx = d[c] - d[a], vy = d[c + 1] - d[a + 1], vz = d[c + 2] - d[a + 2];
      const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx; for (let k = 0; k < 3; k++) { const o = index[t + k] * 9; d[o + 3] += x; d[o + 4] += y; d[o + 5] += z; }
    }
    for (let o = 3; o < n * 9; o += 9) { const l = Math.sqrt(d[o] * d[o] + d[o + 1] * d[o + 1] + d[o + 2] * d[o + 2]); if (l > 1e-4) { d[o] /= l; d[o + 1] /= l; d[o + 2] /= l; } else { d[o] = d[o + 2] = 0; d[o + 1] = 1; } }
  }
  geometry(): THREE.BufferGeometry {
    const g = new THREE.BufferGeometry(), { n, data } = this;
    ['position', 'normal', 'color'].forEach((name, a) => { const to = new Float32Array(n * 3); for (let i = 0, o = a * 3; i < to.length; i += 3, o += 9) { to[i] = data[o]; to[i + 1] = data[o + 1]; to[i + 2] = data[o + 2]; } g.setAttribute(name, new THREE.BufferAttribute(to, 3)); });
    g.setIndex(new THREE.BufferAttribute(this.index.slice(0, this.count), 1)); return g;
  }
}

export class Soup {
  pos: number[] = []; nor: number[] = []; col: number[] = [];
  private shared: SharedCorners | null = null;
  /** #10581: with `facets` each of its triangles is flat and the shader works out the normal it is lit by, so triangles that
   *  meet share their corners whatever their slopes: the same picture from a quarter of the memory. For ground, not for round things. */
  readonly facets: boolean;
  constructor(facets = false) { this.facets = facets; }
  /** The corners of ground that is laid as a net: who lays it names them. */
  net(): SharedCorners { return this.shared ??= new SharedCorners(); }
  get tris() { return ((this.shared?.count ?? 0) + this.pos.length / 3) / 3; }
  /** Called now and then while a large mesh is made: once it has `SHARE_FROM` corners more, equal ones are put together. */
  settle(last = false) {
    if (this.pos.length < SHARE_FROM * 3 && !(last && this.shared)) return;
    (this.shared ??= new SharedCorners()).take(this.pos, this.nor, this.col); this.pos = []; this.nor = []; this.col = [];
  }
  /** One triangle; flat normal unless given per-vertex normals. */
  tri(a: V3, b: V3, c: V3, color: RGB | [RGB, RGB, RGB], normals?: [V3, V3, V3]) {
    let n: [V3, V3, V3];
    if (normals) n = normals;
    else {
      const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2], vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
      let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx; const l = Math.hypot(nx, ny, nz) || 1; nx /= l; ny /= l; nz /= l;
      const f: V3 = [nx + 0, ny + 0, nz + 0]; n = [f, f, f];   // + 0: no minus zero, or equal corners of flat ground would not be found equal
    }
    const cs = (Array.isArray(color[0]) ? color : [color, color, color]) as [RGB, RGB, RGB];
    for (let k = 0; k < 3; k++) { const p = [a, b, c][k]; this.pos.push(p[0], p[1], p[2]); this.nor.push(n[k][0], n[k][1], n[k][2]); this.col.push(cs[k][0], cs[k][1], cs[k][2]); }
  }
  /** Quad a-b-c-d (counter-clockwise seen from the front). */
  quad(a: V3, b: V3, c: V3, d: V3, color: RGB | [RGB, RGB, RGB, RGB]) {
    const cs = (Array.isArray(color[0]) ? color : [color, color, color, color]) as [RGB, RGB, RGB, RGB];
    this.tri(a, b, c, [cs[0], cs[1], cs[2]]); this.tri(a, c, d, [cs[0], cs[2], cs[3]]);
  }
  /** Upward quad from four ground points (x, y, z) wound so the normal faces up. */
  topQuad(a: V3, b: V3, c: V3, d: V3, color: RGB | [RGB, RGB, RGB, RGB]) {
    const ny = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
    if (ny >= 0) this.quad(a, b, c, d, color); else { const cs = (Array.isArray(color[0]) ? color : [color, color, color, color]) as [RGB, RGB, RGB, RGB]; this.quad(a, d, c, b, [cs[0], cs[3], cs[2], cs[1]]); }
  }
  /** Oriented box (centre, size, yaw), optional chamfer on the top edges (rounded look at 12–28 tris). */
  box(c: V3, size: V3, yaw: number, color: RGB, chamfer = 0, top?: RGB) {
    const [w, h, d] = size, co = Math.cos(yaw), si = Math.sin(yaw);
    const P = (x: number, y: number, z: number): V3 => [c[0] + x * co + z * si, c[1] + y, c[2] - x * si + z * co];
    const hx = w / 2, hz = d / 2, y0 = -h / 2, y1 = h / 2, k = Math.min(chamfer, hx * 0.9, hz * 0.9, h * 0.45);
    const tc = top ?? color, sc = scale(color, 0.92);
    if (k <= 0.001) {
      this.quad(P(-hx, y1, hz), P(hx, y1, hz), P(hx, y1, -hz), P(-hx, y1, -hz), tc);
      this.quad(P(-hx, y0, hz), P(hx, y0, hz), P(hx, y1, hz), P(-hx, y1, hz), sc);
      this.quad(P(hx, y0, -hz), P(-hx, y0, -hz), P(-hx, y1, -hz), P(hx, y1, -hz), sc);
      this.quad(P(hx, y0, hz), P(hx, y0, -hz), P(hx, y1, -hz), P(hx, y1, hz), color);
      this.quad(P(-hx, y0, -hz), P(-hx, y0, hz), P(-hx, y1, hz), P(-hx, y1, -hz), color);
      this.quad(P(-hx, y0, -hz), P(hx, y0, -hz), P(hx, y0, hz), P(-hx, y0, hz), scale(color, 0.7));
      return;
    }
    const ym = y1 - k;
    // top (inset), chamfers, sides up to ym
    this.quad(P(-hx + k, y1, hz - k), P(hx - k, y1, hz - k), P(hx - k, y1, -hz + k), P(-hx + k, y1, -hz + k), tc);
    this.quad(P(-hx, ym, hz), P(hx, ym, hz), P(hx - k, y1, hz - k), P(-hx + k, y1, hz - k), mix(tc, sc, 0.5));
    this.quad(P(hx, ym, -hz), P(-hx, ym, -hz), P(-hx + k, y1, -hz + k), P(hx - k, y1, -hz + k), mix(tc, sc, 0.5));
    this.quad(P(hx, ym, hz), P(hx, ym, -hz), P(hx - k, y1, -hz + k), P(hx - k, y1, hz - k), mix(tc, color, 0.5));
    this.quad(P(-hx, ym, -hz), P(-hx, ym, hz), P(-hx + k, y1, hz - k), P(-hx + k, y1, -hz + k), mix(tc, color, 0.5));
    this.quad(P(-hx, y0, hz), P(hx, y0, hz), P(hx, ym, hz), P(-hx, ym, hz), sc);
    this.quad(P(hx, y0, -hz), P(-hx, y0, -hz), P(-hx, ym, -hz), P(hx, ym, -hz), sc);
    this.quad(P(hx, y0, hz), P(hx, y0, -hz), P(hx, ym, -hz), P(hx, ym, hz), color);
    this.quad(P(-hx, y0, -hz), P(-hx, y0, hz), P(-hx, ym, hz), P(-hx, ym, -hz), color);
  }
  /** Box spanning two points (a beam, a rail, a kerb segment): width w, height h, centred on the line, bottom at a/b y. */
  beam(a: V3, b: V3, w: number, h: number, color: RGB, chamfer = 0) {
    const dx = b[0] - a[0], dz = b[2] - a[2], len = Math.hypot(dx, dz);
    if (len < 1e-4) return;
    const dy = b[1] - a[1];
    if (Math.abs(dy) < 0.05 * len) { this.box([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + h / 2, (a[2] + b[2]) / 2], [len, h, w], Math.atan2(-dz, dx), color, chamfer); return; }
    // sloped: a parallelepiped following the slope
    const nx = -dz / len * w / 2, nz = dx / len * w / 2;
    const A0: V3 = [a[0] + nx, a[1], a[2] + nz], A1: V3 = [a[0] - nx, a[1], a[2] - nz], B0: V3 = [b[0] + nx, b[1], b[2] + nz], B1: V3 = [b[0] - nx, b[1], b[2] - nz];
    const up = (p: V3): V3 => [p[0], p[1] + h, p[2]];
    this.topQuad(up(A0), up(B0), up(B1), up(A1), color);
    this.quad(A0, B0, up(B0), up(A0), scale(color, 0.9)); this.quad(B1, A1, up(A1), up(B1), scale(color, 0.9));
    this.quad(A1, A0, up(A0), up(A1), scale(color, 0.85)); this.quad(B0, B1, up(B1), up(B0), scale(color, 0.85));
  }
  /** Vertical cylinder (or frustum) from base point up h, n sides, smooth-shaded sides, flat cap. */
  cyl(base: V3, r: number, h: number, color: RGB, n = 7, rTop = r, cap = true) {
    for (let i = 0; i < n; i++) {
      const a0 = (i / n) * Math.PI * 2, a1 = ((i + 1) / n) * Math.PI * 2;
      const c0 = Math.cos(a0), s0 = Math.sin(a0), c1 = Math.cos(a1), s1 = Math.sin(a1);
      const p00: V3 = [base[0] + c0 * r, base[1], base[2] + s0 * r], p01: V3 = [base[0] + c1 * r, base[1], base[2] + s1 * r];
      const p10: V3 = [base[0] + c0 * rTop, base[1] + h, base[2] + s0 * rTop], p11: V3 = [base[0] + c1 * rTop, base[1] + h, base[2] + s1 * rTop];
      const n0: V3 = [c0, 0, s0], n1: V3 = [c1, 0, s1];
      this.tri(p00, p11, p01, color, [n0, n1, n1]); this.tri(p00, p10, p11, color, [n0, n0, n1]);
      if (cap && rTop > 0.001) this.tri([base[0], base[1] + h, base[2]], p11, p10, scale(color, 1.08), [[0, 1, 0], [0, 1, 0], [0, 1, 0]]);
    }
  }
  /** Cylinder between two arbitrary points (wires, braces, poles at an angle). */
  rod(a: V3, b: V3, r: number, color: RGB, n = 5) {
    const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]); const len = d.length(); if (len < 1e-5) return;
    d.divideScalar(len);
    const ref = Math.abs(d.y) < 0.9 ? new THREE.Vector3(0, 1, 0) : new THREE.Vector3(1, 0, 0);
    const u = new THREE.Vector3().crossVectors(d, ref).normalize(), v = new THREE.Vector3().crossVectors(d, u);
    for (let i = 0; i < n; i++) {
      const a0 = (i / n) * Math.PI * 2, a1 = ((i + 1) / n) * Math.PI * 2;
      const o0 = u.clone().multiplyScalar(Math.cos(a0)).add(v.clone().multiplyScalar(Math.sin(a0))), o1 = u.clone().multiplyScalar(Math.cos(a1)).add(v.clone().multiplyScalar(Math.sin(a1)));
      const A0: V3 = [a[0] + o0.x * r, a[1] + o0.y * r, a[2] + o0.z * r], A1: V3 = [a[0] + o1.x * r, a[1] + o1.y * r, a[2] + o1.z * r];
      const B0: V3 = [b[0] + o0.x * r, b[1] + o0.y * r, b[2] + o0.z * r], B1: V3 = [b[0] + o1.x * r, b[1] + o1.y * r, b[2] + o1.z * r];
      const n0: V3 = [o0.x, o0.y, o0.z], n1: V3 = [o1.x, o1.y, o1.z];
      this.tri(A0, B1, A1, color, [n0, n1, n1]); this.tri(A0, B0, B1, color, [n0, n0, n1]);
    }
  }
  /** Cone from base up h (n sides). */
  cone(base: V3, r: number, h: number, color: RGB, n = 7, tip?: RGB) {
    const t: V3 = [base[0], base[1] + h, base[2]], tc = tip ?? scale(color, 1.12);
    for (let i = 0; i < n; i++) {
      const a0 = (i / n) * Math.PI * 2, a1 = ((i + 1) / n) * Math.PI * 2, c0 = Math.cos(a0), s0 = Math.sin(a0), c1 = Math.cos(a1), s1 = Math.sin(a1);
      const k = r / Math.hypot(r, h), ny = r / h * k;
      this.tri([base[0] + c0 * r, base[1], base[2] + s0 * r], t, [base[0] + c1 * r, base[1], base[2] + s1 * r], [color, tc, color], [[c0, ny, s0], [(c0 + c1) / 2, ny, (s0 + s1) / 2], [c1, ny, s1]]);
    }
  }
  /** A rounded blob (icosahedron, detail 1 = 80 tris; 0 = 20), radii per axis, smooth-shaded, with seeded jitter. */
  blob(c: V3, r: V3, color: RGB, detail: 0 | 1 = 1, jitter = 0.12, seed = 0, shade = true) {
    const P = icoPositions(detail);
    const vtx: V3[] = [];
    for (let i = 0; i < P.length; i += 3) {
      const x = P[i], y = P[i + 1], z = P[i + 2];
      const j = 1 + (h01(Math.round(x * 1000) + seed * 7, Math.round(y * 1000), Math.round(z * 1000)) - 0.5) * 2 * jitter;
      vtx.push([c[0] + x * r[0] * j, c[1] + y * r[1] * j, c[2] + z * r[2] * j]);
    }
    for (let i = 0; i < vtx.length; i += 3) {
      const ns = [0, 1, 2].map((k) => { const p = vtx[i + k]; const nx = (p[0] - c[0]) / r[0], ny = (p[1] - c[1]) / r[1], nz = (p[2] - c[2]) / r[2], l = Math.hypot(nx, ny, nz) || 1; return [nx / l, ny / l, nz / l] as V3; }) as [V3, V3, V3];
      const cs = shade ? ns.map((n) => scale(color, 0.82 + 0.28 * (n[1] * 0.5 + 0.5))) as [RGB, RGB, RGB] : color;
      this.tri(vtx[i], vtx[i + 1], vtx[i + 2], cs, ns);
    }
  }
  /** Merge another soup in. */
  add(o: Soup) { if (o.shared) throw new Error('a soup whose corners are shared already cannot be added to another'); this.pos.push(...o.pos); this.nor.push(...o.nor); this.col.push(...o.col); }
  /** Its geometry, or none where there is no triangle. */
  made(): THREE.BufferGeometry | null { return this.tris ? this.geometry() : null; }
  geometry(): THREE.BufferGeometry {
    this.settle(true); if (this.facets) this.shared?.slope(); const g = this.shared?.geometry() ?? new THREE.BufferGeometry();
    if (!this.shared) {
      g.setAttribute('position', new THREE.Float32BufferAttribute(this.pos, 3));
      g.setAttribute('normal', new THREE.Float32BufferAttribute(this.nor, 3));
      g.setAttribute('color', new THREE.Float32BufferAttribute(this.col, 3));
    }
    g.computeBoundingSphere(); g.computeBoundingBox();
    return g;
  }
}

let vcMat: THREE.MeshStandardMaterial | null = null;
/** The shared vertex-colour material for L3 meshes (matte, Eden palette lives in the vertices). */
export function vertexMaterial(): THREE.MeshStandardMaterial {
  return (vcMat ??= new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.9, metalness: 0, side: THREE.DoubleSide }));
}
let facetMat: THREE.MeshStandardMaterial | null = null;
/** The same for a soup of facets. Its corners' normals only keep the shadows that fall on it off itself. */
export function facetMaterial(): THREE.MeshStandardMaterial { if (!facetMat) { facetMat = vertexMaterial().clone(); facetMat.flatShading = true; } return facetMat; }
/**
 * The drawing order of a ground painted on the land, between 0 and 1: the one laid later (`born`, the step it was made in) after,
 * so over, the earlier ones; of those laid in one step the smaller over the wider. Where two overlap they are at one height, and
 * the one drawn last is seen; without this, distance and chance would say which. It hangs on nothing but the ground itself, so
 * laying, moving or taking away one changes no other.
 */
export function layerOf(poly: [number, number][], born: number): number { return (Math.max(0, born) + 1 - Math.log2(1 + wideOf(poly)) / 64) / 2 ** 40; }
export function soupMesh(s: Soup, name: string, opts: { shadow?: boolean; receive?: boolean; layer?: number } = {}): THREE.Mesh | null {
  return s.tris ? groundMesh(s.geometry(), s.facets, name, opts) : null;
}
/** The same of corners made elsewhere (soft-ahead.ts). */
export function groundMesh(g: THREE.BufferGeometry, facets: boolean, name: string, opts: { shadow?: boolean; receive?: boolean; layer?: number } = {}): THREE.Mesh {
  const m = new THREE.Mesh(g, facets ? facetMaterial() : vertexMaterial());
  m.name = name; m.castShadow = opts.shadow ?? true; m.receiveShadow = opts.receive ?? true; m.renderOrder = opts.layer ?? 0; m.userData.cameraTransparent = true;
  if (m.geometry.index) m.userData.keepDetail = true;   // drawn whole at every distance, as without shared corners
  return m;
}

// ---------- draping ----------

type Sample = (x: number, z: number) => number;
/** Metres along one square of the land as it is drawn (WorldEntityLayer.ts, `TERRAIN_STEP`). */
const LAND_M = 2;
/** What lies on the ground is lifted to the land as drawn by this much at most: at a steep edge that land stands metres over the ground, and a walker's feet would be under the way. */
const LIFT_M = 0.1;
/** The height of the ground, or of the land as it is drawn where that is higher: it is made of squares of `LAND_M`, each halved from
 *  (x + 2, z) to (x, z + 2), and on a hill it, and what is painted on it, stand over the finer ground here and there. What lies on
 *  both is laid by this (#10581). */
export function overLand(sample: Sample): Sample {
  // the squares asked for last, 16 by 16 of them: a way is made place by place, and comes back to a square within a few steps
  const at = new Int32Array(512).fill(0x7fffffff), high = new Float64Array(1024);
  return (x, z) => {
    const i = Math.floor(x / LAND_M), k = Math.floor(z / LAND_M), u = x / LAND_M - i, v = z / LAND_M - k, n = (i & 15) * 16 + (k & 15), o = n * 4;
    if (at[n * 2] !== i || at[n * 2 + 1] !== k) { const X = i * LAND_M, Z = k * LAND_M; at[n * 2] = i; at[n * 2 + 1] = k; high[o] = sample(X, Z); high[o + 1] = sample(X + LAND_M, Z); high[o + 2] = sample(X, Z + LAND_M); high[o + 3] = sample(X + LAND_M, Z + LAND_M); }
    const b = high[o + 1], c = high[o + 2], corner = u + v <= 1 ? high[o] : high[o + 3];
    const own = sample(x, z);
    return Math.min(own + LIFT_M, Math.max(own, u + v <= 1 ? corner + (b - corner) * u + (c - corner) * v : corner + (c - corner) * (1 - u) + (b - corner) * (1 - v)));
  };
}
/** How far (px, pz) is from the piece of an outline from a to c. */
function pieceAway(px: number, pz: number, a: [number, number], c: [number, number]): number {
  const vx = c[0] - a[0], vz = c[1] - a[1], n = vx * vx + vz * vz; let t = n ? ((px - a[0]) * vx + (pz - a[1]) * vz) / n : 0; t = t < 0 ? 0 : t > 1 ? 1 : t;
  return Math.hypot(px - a[0] - vx * t, pz - a[1] - vz * t);
}
function distEdge(px: number, pz: number, poly: [number, number][]) { let b = Infinity; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) b = Math.min(b, pieceAway(px, pz, poly[j], poly[i])); return b; }
type Outline = [number, number][];
/** One side of a Sutherland–Hodgman clip: what of `inp` lies at or beyond `at` along x (0) or z (1); `up` keeps the larger side. */
function clipSide(inp: Outline, axis: 0 | 1, at: number, up: boolean): Outline {
  const out: Outline = [], other = 1 - axis;
  for (let i = 0; i < inp.length; i++) {
    const cur = inp[i], prev = inp[(i + inp.length - 1) % inp.length], inCur = up ? cur[axis] >= at : cur[axis] <= at, inPrev = up ? prev[axis] >= at : prev[axis] <= at;
    if (inCur !== inPrev) { const t = (at - prev[axis]) / (cur[axis] - prev[axis]), v = prev[other] + (cur[other] - prev[other]) * t; out.push(axis ? [v, at] : [at, v]); }
    if (inCur) out.push(cur);
  }
  return out;
}
/** What of `inp` lies in one half of the square of `cell` m at (x, z), halved from (x + cell, z) to (x, z + cell): the one farther out, or the other. */
function clipSlant(inp: Outline, x: number, z: number, cell: number, upper: boolean): Outline {
  const out: Outline = [], over = ([px, pz]: [number, number]) => (upper ? px - x + (pz - z) - cell : cell - (px - x) - (pz - z));
  for (let i = 0; i < inp.length; i++) {
    const cur = inp[i], prev = inp[(i + inp.length - 1) % inp.length], c = over(cur), p = over(prev);
    if ((c >= 0) !== (p >= 0)) { const t = p / (p - c); out.push([prev[0] + (cur[0] - prev[0]) * t, prev[1] + (cur[1] - prev[1]) * t]); }
    if (c >= 0) out.push(cur);
  }
  return out;
}
const wideOf = (p: Outline) => { let sum = 0; for (let i = 0, j = p.length - 1; i < p.length; j = i++) sum += (p[j][0] - p[0][0]) * (p[i][1] - p[0][1]) - (p[i][0] - p[0][0]) * (p[j][1] - p[0][1]); return Math.abs(sum / 2); };
/** How many cells of a drape share one short list of the outline's pieces that can be nearest. */
const NEAR_CELLS = 16;
/**
 * Drape a polygon on the ground as a dense mesh: a grid of `cell` m clipped to the polygon (proper
 * interior triangulation, so it follows hills and hollows), each vertex at ground + lift.
 * `color(x, z, edge)` gives the vertex colour (edge = distance to the outline, for soft borders).
 */
export function drapeArea(s: Soup, poly: [number, number][], cell: number, sample: Sample, lift: number, color: (x: number, z: number, edge: number) => RGB) {
  for (const _ of drapeAreaSteps(s, poly, cell, sample, lift, color)) { /* every row now */ }
}
/**
 * #7047: drapeArea a row of cells per step (a wide lawn at 1.5 m cells was seconds of a slowed phone in one task).
 * #10191: a grid point's height and colour are asked for once, not once per cell round it; a cell the outline's strip does
 * not reach costs one comparison; and a point is measured against the pieces of the outline that can be nearest to it only.
 * #10526: with `far`, `far.cells` by `far.cells` of them are one, where the ground under them is flat and the outline is
 * farther away than `far.edge` (nearer to it `color` may still ask how far). A flat of a square kilometre has no more to show.
 * With `far.bend` that is also done near the outline, and in squares half and a quarter as wide, wherever `color` is nowhere farther than that from what the
 * two triangles show.
 */
export function* drapeAreaSteps(s: Soup, poly: [number, number][], cell: number, sample: Sample, lift: number, color: (x: number, z: number, edge: number) => RGB, far?: { cells: number; edge: number; bend?: number }): Generator<void> {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const [x, z] of poly) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
  const xs: number[] = [], n = poly.length; for (let gx = Math.floor(x0 / cell) * cell; gx < x1; gx += cell) xs.push(gx);
  const nx = xs.length; if (!nx) return; xs.push(xs[nx - 1] + cell);
  // the outline clipped to each column of cells, and how far along z that reaches
  const strips: Outline[] = [], lo = new Float64Array(nx), hi = new Float64Array(nx);
  for (let i = 0; i < nx; i++) {
    const strip = strips[i] = clipSide(clipSide(poly, 0, xs[i], true), 0, xs[i] + cell, false);
    lo[i] = Infinity; hi[i] = -Infinity; for (const [, z] of strip) { if (z < lo[i]) lo[i] = z; if (z > hi[i]) hi[i] = z; }
  }
  // distEdge over the pieces that can be nearest: a piece farther from the middle of the block than the nearest one by more than its width never is
  const wide = NEAR_CELLS * cell, reach = wide * Math.SQRT2 * 1.001; let row = 0, near: (Outline | undefined)[] = [];
  const edgeAt = (x: number, z: number, i: number): number => {
    const k = Math.floor(i / NEAR_CELLS); let list = near[k];
    if (!list) {
      const cx = xs[k * NEAR_CELLS] + wide / 2, cz = row + wide / 2, d = poly.map((c, m) => pieceAway(cx, cz, poly[(m + n - 1) % n], c)), most = Math.min(...d) + reach;
      list = near[k] = []; for (let m = 0; m < n; m++) if (d[m] <= most) list.push(poly[(m + n - 1) % n], poly[m]);
    }
    let b = Infinity; for (let m = 0; m < list.length; m += 2) b = Math.min(b, pieceAway(x, z, list[m], list[m + 1])); return b;
  };
  /** One line of grid points: inside or not, and what was asked about them. */
  type Points = { z: number; inside: Uint8Array; at: (V3 | undefined)[]; col: (RGB | undefined)[]; id: number[] };
  const points = (z: number): Points => {
    const inside = new Uint8Array(nx + 1), cross: number[] = [];   // inPoly for the whole line: where the outline crosses it
    for (let i = 0, j = n - 1; i < n; j = i++) { const [xi, zi] = poly[i], [xj, zj] = poly[j]; if ((zi > z) !== (zj > z)) cross.push(((xj - xi) * (z - zi)) / (zj - zi) + xi); }
    cross.sort((a, b) => a - b); for (let i = 0, k = 0; i <= nx; i++) { while (k < cross.length && cross[k] <= xs[i]) k++; inside[i] = (cross.length - k) & 1; }
    return { z, inside, at: [], col: [], id: [] };
  };
  const asks = color.length > 2;   // how far the outline is costs more than all else about a point: only for a colour that takes it
  const V = (x: number, z: number): V3 => [x, sample(x, z) + lift, z];
  const P = (l: Points, i: number) => (l.at[i] ??= V(xs[i], l.z)), K = (l: Points, i: number) => (l.col[i] ??= color(xs[i], l.z, asks ? edgeAt(xs[i], l.z, i) : 0));
  const net = s.facets ? s.net() : null, I = (l: Points, i: number) => (l.id[i] ??= net!.corner(P(l, i), K(l, i)));
  /** The ground between two lines and two columns, as two triangles: halved as the land's own squares are (WorldEntityLayer.ts,
   *  `sectorMeshSteps`), so ground laid in squares of that size lies `lift` over the land everywhere and is never pierced by it. */
  const four = (a: Points, b: Points, i: number, j: number) => {
    if (net) { const p = I(a, j), t = I(b, i); net.face(p, I(a, i), t); net.face(p, t, I(b, j)); }
    else s.topQuad(P(a, j), P(a, i), P(b, i), P(b, j), [K(a, j), K(a, i), K(b, i), K(b, j)]);
  };
  const W = far?.cells ?? 1, one = new Uint8Array(nx * W), bend = far?.bend, sizes: number[] = []; for (let w = W; w > 1; w = bend === undefined ? 1 : w / 2) sizes.push(w);
  let ahead: Points[] = [];
  /** What lies between the four corners of a square, on its two triangles. */
  const between = (a: number, b: number, c: number, d: number, p: number, q: number) => (p + q <= 1 ? a + (d - a) * p + (b - a) * q : c + (b - c) * (1 - p) + (d - c) * (1 - q));
  /** The next `W` lines, and which of their squares are drawn as one: the largest first, then what is left in squares half as wide. */
  const together = (gz: number, first: Points) => {
    ahead = [first]; for (let k = 1; k <= W; k++) ahead.push(points(gz + k * cell));
    one.fill(0);
    for (const w of sizes) for (let r = 0; r < W; r += w) for (let i = 0; i + w <= nx; i += w) {
      if (one[r * nx + i]) continue;
      let all = true; for (let k = 0; all && k <= w; k++) for (let u = 0; u <= w; u++) if (!ahead[r + k].inside[i + u]) { all = false; break; }
      if (!all) continue;
      const from = edgeAt(xs[i] + (w * cell) / 2, gz + (r + w / 2) * cell, i), near = from < Math.max(w * cell, far!.edge) + w * cell * 0.72;
      if (near && (bend === undefined || from <= w * cell * 0.72)) continue;
      const A = ahead[r], B = ahead[r + w], a = P(A, i), b = P(B, i), c = P(B, i + w), d = P(A, i + w);
      let flat = true; for (let k = 0; flat && k <= w; k++) for (let u = 0; u <= w; u++) if (Math.abs(P(ahead[r + k], i + u)[1] - between(a[1], b[1], c[1], d[1], u / w, k / w)) > 0.005) { flat = false; break; }
      if (flat && bend !== undefined) {   // and its colour runs as evenly
        const ka = K(A, i), kb = K(B, i), kc = K(B, i + w), kd = K(A, i + w);
        for (let k = 0; flat && k <= w; k++) for (let u = 0; flat && u <= w; u++) { const is = K(ahead[r + k], i + u); for (let e = 0; e < 3; e++) if (Math.abs(is[e] - between(ka[e], kb[e], kc[e], kd[e], u / w, k / w)) > bend) { flat = false; break; } }
      }
      if (!flat) continue;
      four(A, B, i, i + w); for (let k = 0; k < w; k++) one.fill(1, (r + k) * nx + i, (r + k) * nx + i + w);
    }
  };
  const start = Math.floor(z0 / cell) * cell; let below = points(start), rows = 0;
  for (let gz = start; gz < z1; gz += cell) {
    if (gz !== start) { s.settle(); yield; }
    if (rows++ % NEAR_CELLS === 0) { row = gz; near = []; }
    if (W > 1 && (rows - 1) % W === 0) together(gz, below);
    const top = gz + cell, a = below, b = below = W > 1 ? ahead[((rows - 1) % W) + 1] : points(top), cz = gz + cell / 2;
    for (let i = 0; i < nx; i++) {
      if (W > 1 && one[((rows - 1) % W) * nx + i]) continue;
      if (hi[i] < gz || lo[i] > top) continue;
      if (a.inside[i] && a.inside[i + 1] && b.inside[i] && b.inside[i + 1] && edgeAt(xs[i] + cell / 2, cz, i) > cell * 0.72) {
        four(a, b, i, i + 1); continue;
      }
      const piece = clipSide(clipSide(strips[i], 1, gz, true), 1, top, false);
      if (piece.length < 3) continue;
      // Where the outline cuts a cell, the piece keeps to the two triangles whole cells have. So two grounds that lie one over the
      // other are at the same height everywhere, and the one drawn last (`layerOf`) is the one seen.
      if (wideOf(piece) > cell * cell * 0.99999) { four(a, b, i, i + 1); continue; }
      const pa = P(a, i), pb = P(b, i), pc = P(b, i + 1), pd = P(a, i + 1);
      for (const upper of [true, false]) {
        const part = clipSlant(piece, xs[i], gz, cell, upper); if (part.length < 3 || wideOf(part) < 1e-6) continue;
        const at = part.map(([x, z]): V3 => { const u = (x - xs[i]) / cell, v = (z - gz) / cell; return [x, upper ? pc[1] + (pb[1] - pc[1]) * (1 - u) + (pd[1] - pc[1]) * (1 - v) : pa[1] + (pd[1] - pa[1]) * u + (pb[1] - pa[1]) * v, z]; }), col = part.map(([x, z]) => color(x, z, asks ? edgeAt(x, z, i) : 0));
        const ids = net && at.map((p, k) => net.corner(p, col[k]));
        for (let k = 1; k < part.length - 1; k++) {
          const A = at[0], B = at[k], C = at[k + 1], up = (B[2] - A[2]) * (C[0] - A[0]) >= (B[0] - A[0]) * (C[2] - A[2]);
          if (net && ids) net.face(ids[0], ids[up ? k : k + 1], ids[up ? k + 1 : k]);
          else if (up) s.tri(A, B, C, [col[0], col[k], col[k + 1]]); else s.tri(A, C, B, [col[0], col[k + 1], col[k]]);
        }
      }
    }
  }
}
export { inPoly, distEdge };
