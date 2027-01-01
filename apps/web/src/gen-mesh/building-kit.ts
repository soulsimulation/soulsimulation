// Geometry kit for building/1's mesh half, ported from the first Eden's interiors kit: every part is accumulated as a
// flat-shaded, vertex-coloured triangle soup per (group, layer) and emitted as ONE mesh per pair, so a
// furnished storey costs a handful of draws. Groups are storeys ('level-0', 'level-1', …) and 'roof',
// so the interior view can hide the roof and the floors above the camera. Owner: L2.
import * as THREE from 'three';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import type { MaterialLib } from './materials.ts';
import { applyBuildingFinish } from '../ground/WorldEdenRealism.ts';
import { FOOT } from './building-foot.ts';
import { nightWindows } from './building-windows.ts';
import { giveUp } from './card-alone.ts';
import { isPackedColour, pack, packedColour, packedNormal, unpack, type Packed } from './packed.ts';

/** wall: walls, partitions · floor: slabs, boards, decks · roof · trim: frames, sills, rails, details · glass · glow (lamps, lit lantern). */
export type Layer = 'wall' | 'floor' | 'roof' | 'trim' | 'glass' | 'glow';
export type Col = THREE.ColorRepresentation;
const tmpC = new THREE.Color();
/** The colours read so far: a house names a few dozen, each very many times. */
const painted = new Map<string, THREE.Color>();
function paint(col: Col) {
  if (typeof col !== 'string') { tmpC.set(col); return; }
  let c = painted.get(col); if (!c) { if (painted.size > 999) painted.clear(); painted.set(col, c = new THREE.Color(col)); }
  tmpC.copy(c);
}
/** The four corners of the face being drawn, its two triangles, and the one loose triangle being drawn: written over each time. */
const Q = new Float64Array(12), TWO = [0, 1, 2, 0, 2, 3], TP = new Float32Array(9), TN = new Float32Array(9);
const oneTri = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(TP, 3)).setAttribute('normal', new THREE.BufferAttribute(TN, 3));
function corner(o: number, e: readonly number[], x: number, y: number, z: number) {
  const w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
  Q[o] = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w; Q[o + 1] = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w; Q[o + 2] = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
}

const unit = new Map<string, THREE.BufferGeometry>();
function prim(key: string, make: () => THREE.BufferGeometry) {
  let g = unit.get(key);
  if (!g) { const made = make(); g = made.index ? made.toNonIndexed() : made; if (g !== made) made.dispose(); unit.set(key, g); }
  return g;
}

const NONE = new Float32Array(0);
/** A growable float32 array: the values land rounded to float32 exactly as Float32BufferAttribute(number[]) rounds them. */
class F32 {
  a: Float32Array<ArrayBuffer>; n = 0;
  constructor(room = 768) { this.a = room ? new Float32Array(room) : NONE; }
  /** Room for `k` more numbers; the array they go into, from `n` on. The caller writes them itself: numbers handed over one call at a
   *  time are each an object to throw away in some engines. */
  room(k: number): Float32Array<ArrayBuffer> {
    if (this.n + k > this.a.length) { const b = new Float32Array(Math.max(768, this.a.length * 2, this.n + k)); b.set(this.a); this.a = b; }
    return this.a;
  }
  get length() { return this.n; }
  view() { return this.a.subarray(0, this.n); }
}
/** W2b: vertex ranges [from, to) of a buffer that are a building's outer face (its finish pattern goes there). */
type Buf = { p: F32; n: F32; c: F32; /** Its normals and colours as the card takes them, made in a worker; `n` and `c` are empty then. */ packed?: Packed; face?: number[]; /** Vertex ranges [from, to) that are the foot of its walls. */ foot?: number[]; pane?: Float32Array; topCeilingVertices?: number };
/** E2C: a glass buffer's per-vertex window pane (u, v metres from the pane's lower left, signed width (sign = which side of the
 *  face is outdoors, 0 = not a window pane), sill height above its storey floor), padded with zeros to the vertex count. */
function paneOf(b: Buf, verts: number): Float32Array {
  const need = verts * 4; let a = b.pane ?? new Float32Array(0);
  if (a.length < need) { const g = new Float32Array(Math.max(need, a.length * 2, 96)); g.set(a); a = g; }
  return (b.pane = a);
}
const paneView = (b: { p: F32; pane?: Float32Array }) => { const n = (b.p.length / 3) * 4, a = b.pane ?? new Float32Array(0); if (a.length >= n) return a.subarray(0, n); const g = new Float32Array(n); g.set(a); return g; };
/** Old Eden's building identity for one building: wall 0 running brick, 1 Flemish, 2 ashlar, 3 clapboard, 4 limewash;
 *  roof 0 clay tile, 1 slate, 2 shingle. */
export type Finish = { wall: number; roof: number; /** Its `wear`, .1, .2 or .3 (and more, which is drawn alike); left out: kept up. */ wear?: number };
const WALLS = ['running brick', 'Flemish brick', 'ashlar', 'clapboard', 'limewash'], ROOFS = ['clay tile', 'slate', 'shingle'];
/** One (group|layer) soup: positions, normals, colours (and W2b's outer-face vertex ranges). Normals and colours are three floats
 *  a corner, or both packed (packRaw). */
export type RawSoup = { k: string; p: Float32Array; n: Float32Array | Packed['n']; c: Float32Array | Uint16Array; face?: number[]; foot?: number[]; pane?: Float32Array; topCeilingVertices?: number };
/** The layers whose finish lays bricks, boards or tiles along the normal. */
const patterned = (layer: Layer) => layer === 'wall' || layer === 'floor' || layer === 'roof';
const f32 = (a: Float32Array) => { const x = new F32(0); x.a = a as Float32Array<ArrayBuffer>; x.n = a.length; return x; };
/** A packed soup as floats again: it is added to, or read. */
function floats(b: Buf) { const { n, c } = unpack(b.packed!); b.n = f32(n); b.c = f32(c); b.packed = undefined; }
/** The soups as the card takes them; one the card's small formats cannot hold stays as it is. Pure (building.worker.ts). */
export const packRaw = (raw: readonly RawSoup[]): RawSoup[] => raw.map((r) => { const p = r.n instanceof Float32Array && r.c instanceof Float32Array ? pack(r.n, r.c, patterned(r.k.split('|')[1] as Layer)) : null; return p ? { ...r, ...p } : r; });
export class Builder {
  readonly buf = new Map<string, Buf>();
  group = 'level-0';
  private enabled = true;
  /** `count`: nothing is drawn, only the corners of every soup are counted. `like`: a builder that counted the same drawing, so that
   *  every array is made once, as long as it will be (#8120: a house grown array by array left many times its own size behind). */
  constructor(count = false, like?: Builder) { this.count = count; this.like = like; this.slabs = like?.slabs ?? (count ? new Map() : undefined); }
  private readonly count: boolean; readonly like?: Builder;
  /** The slabs cut so far for a house that is counted first: each is cut once. */
  private readonly slabs?: Map<string, THREE.BufferGeometry>;
  /** Consume the same seeded detail choices while omitting an optional ornament's geometry. */
  optional(enabled: boolean, draw: () => void) { const was = this.enabled; this.enabled = was && enabled; try { draw(); } finally { this.enabled = was; } }
  /** W2: effect anchors (chimney smoke) in the builder's current frame; enabled ornaments only. */
  readonly anchors: [number, number, number][] = [];
  /** W2b: the building's finish (null = plain kit materials), and whether the parts drawn now are its outer face. */
  finish: Finish | null = null;
  facade = false;
  /** Draw `f` as the building's outer face (marked for the finish pattern; only the wall layer keeps the mark). */
  outer(f: () => void) { const was = this.facade; this.facade = true; try { f(); } finally { this.facade = was; } return this; }
  /** Draw `f` as the foot of the walls (wall layer): the finish lays it in dressed blocks. */
  foot(f: () => void) { const b = this.bufOf('wall'), from = b.p.length / 3; f(); if (b.p.length / 3 > from) (b.foot ??= []).push(from, b.p.length / 3); return this; }
  private mark(b: Buf, layer: Layer, from: number) { if (this.facade && layer === 'wall') { const to = b.p.length / 3, f = (b.face ??= []); if (f.length && f[f.length - 1] === from) f[f.length - 1] = to; else f.push(from, to); } }
  /** E2C: the window pane the next glass face() is (width, height, sill above the storey floor, outdoor side: +1 the face's
   *  front, -1 its back); null = plain glass. Read by the night-windows glass (rooms behind lit windows). */
  pane: { w: number; h: number; sill: number; out: number } | null = null;
  anchor(x: number, y: number, z: number) { if (this.enabled) { const v = new THREE.Vector3(x, y, z).applyMatrix4(this.m); this.anchors.push([v.x, v.y, v.z]); } }
  private m = new THREE.Matrix4(); private turn = new THREE.Matrix4(); /** The frames outside this one: `deep` of them; the rest are written over. */ private stack: THREE.Matrix4[] = []; private deep = 0;
  private l = new THREE.Matrix4(); private nm = new THREE.Matrix3(); private v = new THREE.Vector3(); private q = new THREE.Quaternion(); private s = new THREE.Vector3(); private t = new THREE.Vector3(); private e = new THREE.Euler();
  push(x: number, y: number, z: number, yaw = 0) { (this.stack[this.deep++] ??= new THREE.Matrix4()).copy(this.m); this.m.multiply(this.turn.makeRotationY(yaw).setPosition(x, y, z)); return this; }
  pop() { if (this.deep) this.m.copy(this.stack[--this.deep]); else this.m.identity(); return this; }
  at(x: number, y: number, z: number, yaw: number, f: () => void) { this.push(x, y, z, yaw); try { f(); } finally { this.pop(); } return this; }
  /** The soup drawn into last, so that a face does not put its name together again. */
  private last: { group: string; layer: Layer; b: Buf } | null = null;
  private bufOf(layer: Layer) {
    const l = this.last; if (l && l.layer === layer && l.group === this.group && !l.b.packed) return l.b;
    const k = `${this.group}|${layer}`; let b = this.buf.get(k);
    if (!b) { const room = this.count ? 0 : this.like?.buf.get(k)?.p.length; b = { p: new F32(room), n: new F32(room), c: new F32(room) }; this.buf.set(k, b); }
    if (b.packed) floats(b); this.last = { group: this.group, layer, b }; return b;
  }
  private add(g: THREE.BufferGeometry, cx: number, cy: number, cz: number, sx: number, sy: number, sz: number, col: Col, layer: Layer, rx = 0, ry = 0, rz = 0) {
    if (!this.enabled) return;
    if (this.count) { this.bufOf(layer).p.n += g.attributes.position.count * 3; return; }
    this.q.setFromEuler(this.e.set(rx, ry, rz, 'YXZ')); this.l.compose(this.t.set(cx, cy, cz), this.q, this.s.set(sx, sy, sz)); this.l.premultiply(this.m); this.nm.getNormalMatrix(this.l);
    const b = this.bufOf(layer), P = g.attributes.position as THREE.BufferAttribute, N = g.attributes.normal as THREE.BufferAttribute; paint(col);
    const count = P.count, o0 = b.p.n, p = b.p.room(count * 3), n = b.n.room(count * 3), c = b.c.room(count * 3);
    const cr = tmpC.r, cg = tmpC.g, cb = tmpC.b;
    if (P.normalized || N.normalized || P.itemSize !== 3 || N.itemSize !== 3 || (P as { isInterleavedBufferAttribute?: boolean }).isInterleavedBufferAttribute || (N as { isInterleavedBufferAttribute?: boolean }).isInterleavedBufferAttribute) {
      for (let i = 0, t = o0; i < count; i++, t += 3) {
        this.v.fromBufferAttribute(P, i).applyMatrix4(this.l).toArray(p, t); this.v.fromBufferAttribute(N, i).applyMatrix3(this.nm).normalize().toArray(n, t); c[t] = cr; c[t + 1] = cg; c[t + 2] = cb;
      }
    } else {
      // Vector3.fromBufferAttribute + applyMatrix4 / applyMatrix3 + normalize, inlined term for term (same operations, same order)
      const pa = P.array, na = N.array, e = this.l.elements, m = this.nm.elements;
      for (let i = 0, o = 0, t = o0; i < count; i++, o += 3, t += 3) {
        const x = pa[o], y = pa[o + 1], z = pa[o + 2], w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
        p[t] = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w; p[t + 1] = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w; p[t + 2] = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
        const u = na[o], v = na[o + 1], s = na[o + 2];
        const nx = m[0] * u + m[3] * v + m[6] * s, ny = m[1] * u + m[4] * v + m[7] * s, nz = m[2] * u + m[5] * v + m[8] * s;
        const k = 1 / (Math.sqrt(nx * nx + ny * ny + nz * nz) || 1);
        n[t] = nx * k; n[t + 1] = ny * k; n[t + 2] = nz * k; c[t] = cr; c[t + 1] = cg; c[t + 2] = cb;
      }
    }
    b.p.n = b.n.n = b.c.n = o0 + count * 3;
    this.mark(b, layer, o0 / 3);
  }
  /** Box by its bottom-centre (x, y = bottom, z), size and yaw. */
  box(x: number, y: number, z: number, w: number, h: number, d: number, col: Col, layer: Layer = 'trim', yaw = 0) { if (w > 1e-4 && h > 1e-4 && d > 1e-4) this.add(prim('box', () => new THREE.BoxGeometry(1, 1, 1)), x, y + h / 2, z, w, h, d, col, layer, 0, yaw, 0); return this; }
  /** Chamfered box: an octagonal prism scaled to the box (the Eden look for posts and newels, 32 tris). */
  rbox(x: number, y: number, z: number, w: number, h: number, d: number, col: Col, layer: Layer = 'trim', yaw = 0) { if (w > 1e-4 && h > 1e-4 && d > 1e-4) this.add(prim('oct', () => new THREE.CylinderGeometry(0.5 / Math.cos(Math.PI / 8), 0.5 / Math.cos(Math.PI / 8), 1, 8).rotateY(Math.PI / 8)), x, y + h / 2, z, w, h, d, col, layer, 0, yaw, 0); return this; }
  /** Rounded box with real fillets (108 tris): use sparingly. */
  roundBox(x: number, y: number, z: number, w: number, h: number, d: number, col: Col, layer: Layer = 'trim', yaw = 0) { if (w > 1e-4 && h > 1e-4 && d > 1e-4) this.add(prim('rbox', () => new RoundedBoxGeometry(1, 1, 1, 1, 0.18)), x, y + h / 2, z, w, h, d, col, layer, 0, yaw, 0); return this; }
  /** One planar quad (a, b, c, d counter-clockwise seen from its front) under the current transform; 2 tris, no geometry allocation. */
  face(a: THREE.Vector3Tuple, b: THREE.Vector3Tuple, c: THREE.Vector3Tuple, d: THREE.Vector3Tuple, col: Col, layer: Layer = 'wall') { return this.face4(a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2], d[0], d[1], d[2], col, layer); }
  /** The same by its twelve numbers: a wall has very many faces, and a list for every corner would be thrown away at once. */
  private face4(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, x2: number, y2: number, z2: number, x3: number, y3: number, z3: number, col: Col, layer: Layer) {
    if (!this.enabled) return this;
    const buf = this.bufOf(layer);
    if (this.count) { buf.p.n += 18; return this; }
    paint(col);
    // Vector3.applyMatrix4 on each corner, then subVectors/cross/normalize for the normal, inlined term for term
    const e = this.m.elements; corner(0, e, x0, y0, z0); corner(3, e, x1, y1, z1); corner(6, e, x2, y2, z2); corner(9, e, x3, y3, z3);
    const ax = Q[3] - Q[0], ay = Q[4] - Q[1], az = Q[5] - Q[2], bx = Q[6] - Q[0], by = Q[7] - Q[1], bz = Q[8] - Q[2];
    const cx = ay * bz - az * by, cy = az * bx - ax * bz, cz = ax * by - ay * bx, k = 1 / (Math.sqrt(cx * cx + cy * cy + cz * cz) || 1);
    const nx = cx * k, ny = cy * k, nz = cz * k, cr = tmpC.r, cg = tmpC.g, cb = tmpC.b;
    const o0 = buf.p.n, from = o0 / 3, pa = buf.p.room(18), na = buf.n.room(18), ca = buf.c.room(18);
    for (let i = 0, t = o0; i < 6; i++, t += 3) {
      const o = TWO[i] * 3; pa[t] = Q[o]; pa[t + 1] = Q[o + 1]; pa[t + 2] = Q[o + 2]; na[t] = nx; na[t + 1] = ny; na[t + 2] = nz; ca[t] = cr; ca[t + 1] = cg; ca[t + 2] = cb;
    }
    buf.p.n = buf.n.n = buf.c.n = o0 + 18;
    this.mark(buf, layer, from);
    if (layer === 'glass' && this.pane) {
      // corners a, b, c, d = lower left, lower right, upper right, upper left of the pane seen from the face's front
      const P = this.pane, a = paneOf(buf, from + 6), sw = P.w * (P.out < 0 ? -1 : 1);
      for (let k = 0; k < 6; k++) { const i = TWO[k], o = (from + k) * 4; a[o] = i === 1 || i === 2 ? P.w : 0; a[o + 1] = i > 1 ? P.h : 0; a[o + 2] = sw; a[o + 3] = P.sill; }
    }
    return this;
  }
  /**
   * A wall slab in a local frame (x along the wall, y up, z across): faces only where they can be seen —
   * both sides, the top and bottom when asked, the ends when they frame an opening (≈ 6–10 tris instead of 24).
   */
  wallSlab(x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, plus: Col, minus: Col, opts: { top?: Col; bottom?: Col; ends?: Col; endL?: boolean; endR?: boolean; /** W2b: which side is the outer face (1 plus, -1 minus); its reveals go with it */ outer?: number; /** how far that outer face goes past x0 and x1, to close a corner */ past?: number[] } = {}, layer: Layer = 'wall') {
    if (x1 - x0 < 1e-4 || y1 - y0 < 1e-4) return this;
    const out = opts.outer ?? 0, was = this.facade, l = x0 - (opts.past?.[0] ?? 0), r = x1 + (opts.past?.[1] ?? 0);
    const pl = out > 0 ? l : x0, pr = out > 0 ? r : x1, ml = out < 0 ? l : x0, mr = out < 0 ? r : x1;
    this.facade = was || out > 0; this.face4(pl, y0, z1, pr, y0, z1, pr, y1, z1, pl, y1, z1, plus, layer);
    this.facade = was || out < 0; this.face4(mr, y0, z0, ml, y0, z0, ml, y1, z0, mr, y1, z0, minus, layer);
    this.facade = was || out !== 0;
    if (opts.top) this.face4(x0, y1, z1, x1, y1, z1, x1, y1, z0, x0, y1, z0, opts.top, layer);
    if (opts.bottom) this.face4(x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1, opts.bottom, layer);
    if (opts.endL && opts.ends) this.face4(x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0, opts.ends, layer);
    if (opts.endR && opts.ends) this.face4(x1, y0, z1, x1, y0, z0, x1, y1, z0, x1, y1, z1, opts.ends, layer);
    this.facade = was;
    return this;
  }
  /** Box between two plan points (a wall run, a rail): from (ax, az) to (bx, bz), bottom y, height h, thickness d. */
  run(ax: number, az: number, bx: number, bz: number, y: number, h: number, d: number, col: Col, layer: Layer = 'trim') {
    const len = Math.hypot(bx - ax, bz - az); if (len < 1e-4) return this;
    return this.box((ax + bx) / 2, y, (az + bz) / 2, len, h, d, col, layer, Math.atan2(-(bz - az), bx - ax));
  }
  /** Tilted box: centre, size and Euler (YXZ: yaw, pitch, roll). */
  tilt(x: number, y: number, z: number, w: number, h: number, d: number, rx: number, rz: number, col: Col, layer: Layer = 'trim', ry = 0) { this.add(prim('box', () => new THREE.BoxGeometry(1, 1, 1)), x, y, z, w, h, d, col, layer, rx, ry, rz); return this; }
  /** Vertical cylinder (bottom at y); rTop ≠ rBot gives a frustum. */
  cyl(x: number, y: number, z: number, rTop: number, rBot: number, h: number, col: Col, layer: Layer = 'trim', seg = 8) { const r = Math.max(rTop, rBot, 1e-4); this.add(prim(`cyl${seg}:${(rTop / r).toFixed(3)}:${(rBot / r).toFixed(3)}`, () => new THREE.CylinderGeometry(rTop / r, rBot / r, 1, seg)), x, y + h / 2, z, r, h, r, col, layer); return this; }
  /** Horizontal cylinder along local X (ridges, logs). */
  cylX(x: number, y: number, z: number, r: number, len: number, col: Col, layer: Layer = 'trim', seg = 8, yaw = 0) { this.add(prim(`cylx${seg}`, () => new THREE.CylinderGeometry(1, 1, 1, seg).rotateZ(Math.PI / 2)), x, y, z, len, r, r, col, layer, 0, yaw, 0); return this; }
  /** Low-poly ball. */
  ball(x: number, y: number, z: number, rx: number, ry: number, rz: number, col: Col, layer: Layer = 'trim') { this.add(prim('ico0', () => new THREE.IcosahedronGeometry(1, 0)), x, y, z, rx, ry, rz, col, layer); return this; }
  /** Cone (bottom at y). */
  cone(x: number, y: number, z: number, r: number, h: number, col: Col, layer: Layer = 'roof', seg = 12) { this.add(prim(`cone${seg}`, () => new THREE.ConeGeometry(1, 1, seg)), x, y + h / 2, z, r, h, r, col, layer); return this; }
  /** Dome (upper hemisphere), base at y. */
  dome(x: number, y: number, z: number, r: number, h: number, col: Col, layer: Layer = 'roof', seg = 12) { this.add(prim(`dome${seg}`, () => new THREE.SphereGeometry(1, seg, Math.max(3, seg / 3), 0, Math.PI * 2, 0, Math.PI / 2)), x, y, z, r, h, r, col, layer); return this; }
  /** Triangular prism along local Z: width w (x), ridge height h, length d, bottom at y. */
  prism(x: number, y: number, z: number, w: number, h: number, d: number, col: Col, layer: Layer = 'roof', yaw = 0) {
    this.add(prim('prism', () => { const s = new THREE.Shape([new THREE.Vector2(-0.5, 0), new THREE.Vector2(0.5, 0), new THREE.Vector2(0, 1)]); const g = new THREE.ExtrudeGeometry(s, { depth: 1, bevelEnabled: false }); g.translate(0, 0, -0.5); return g; }), x, y, z, w, h, d, col, layer, 0, yaw, 0); return this;
  }
  /** A flat polygon slab (plan polygon, bottom y, thickness h). */
  slab(poly: [number, number][], y: number, h: number, col: Col, layer: Layer = 'floor') {
    if (poly.length < 3) return this;
    const key = this.slabs ? `${y} ${h} ${poly.join(' ')}` : '', had = this.slabs?.get(key);
    if (had) { this.add(had, 0, 0, 0, 1, 1, 1, col, layer); return this; }
    const shape = new THREE.Shape(poly.map(([x, z]) => new THREE.Vector2(x, -z)));
    const g0 = new THREE.ExtrudeGeometry(shape, { depth: h, bevelEnabled: false }); g0.rotateX(-Math.PI / 2); g0.translate(0, y, 0);
    const g = g0.index ? g0.toNonIndexed() : g0; if (g !== g0) g0.dispose(); g.computeVertexNormals();
    this.add(g, 0, 0, 0, 1, 1, 1, col, layer); if (this.slabs) this.slabs.set(key, g); else g.dispose(); return this;
  }
  /** Raw triangle (world-of-builder coordinates under the current transform). */
  tri(a: THREE.Vector3Tuple, b: THREE.Vector3Tuple, c: THREE.Vector3Tuple, col: Col, layer: Layer = 'roof') {
    // what BufferGeometry.computeVertexNormals gives one triangle, step for step: corners, direction and unit direction are float32 each
    for (let i = 0; i < 3; i++) { TP[i] = a[i]; TP[3 + i] = b[i]; TP[6 + i] = c[i]; }
    const ux = TP[6] - TP[3], uy = TP[7] - TP[4], uz = TP[8] - TP[5], vx = TP[0] - TP[3], vy = TP[1] - TP[4], vz = TP[2] - TP[5];
    TN[0] = uy * vz - uz * vy; TN[1] = uz * vx - ux * vz; TN[2] = ux * vy - uy * vx;
    const k = 1 / (Math.sqrt(TN[0] * TN[0] + TN[1] * TN[1] + TN[2] * TN[2]) || 1);
    for (let i = 0; i < 3; i++) TN[i] = TN[3 + i] = TN[6 + i] = TN[i] * k;
    this.add(oneTri, 0, 0, 0, 1, 1, 1, col, layer); return this;
  }
  quad(a: THREE.Vector3Tuple, b: THREE.Vector3Tuple, c: THREE.Vector3Tuple, d: THREE.Vector3Tuple, col: Col, layer: Layer = 'roof') { this.tri(a, b, c, col, layer); this.tri(a, c, d, col, layer); return this; }
  /** Called only at the generator's final ceiling slab emission. Later geometry
   * appended to this soup invalidates the whole-soup classification. */
  markTopCeiling() { const b = this.buf.get(`${this.group}|wall`); if (b) b.topCeilingVertices = b.p.length / 3; }
  tris(): number { let n = 0; for (const b of this.buf.values()) n += b.p.length / 9; return n; }
  /** Lane W1: the accumulated soups as plain arrays (to cross to or from a worker), in the order emit takes them. */
  raw(): RawSoup[] { const own = (x: F32) => (this.like && x.n === x.a.length ? x.a : x.a.slice(0, x.n)); return [...this.buf].map(([k, b]) => (b.packed && floats(b), { k, p: own(b.p), n: own(b.n), c: own(b.c), ...(b.face ? { face: b.face.slice() } : {}), ...(b.foot ? { foot: b.foot.slice() } : {}), ...(b.pane ? { pane: paneView(b).slice() } : {}), ...(b.topCeilingVertices !== undefined ? { topCeilingVertices: b.topCeilingVertices } : {}) })); }
  /** A builder holding soups made elsewhere (raw()), ready to emit exactly as the builder that made them would. */
  static fromRaw(raw: readonly RawSoup[]): Builder {
    const b = new Builder(), f = f32;
    for (const r of raw) b.buf.set(r.k, { p: f(r.p), ...(!(r.n instanceof Float32Array) && r.c instanceof Uint16Array ? { n: new F32(0), c: new F32(0), packed: { n: r.n, c: r.c } } : { n: f(r.n as Float32Array), c: f(r.c as Float32Array) }), ...(r.face ? { face: r.face.slice() } : {}), ...(r.foot ? { foot: r.foot.slice() } : {}), ...(r.pane ? { pane: r.pane.slice() } : {}), ...(r.topCeilingVertices !== undefined ? { topCeilingVertices: r.topCeilingVertices } : {}) });
    return b;
  }
  /** One mesh per (group, layer) under one THREE.Group per group. `again`: these soups as the worker gives them, made once more (card-alone.ts). */
  emit(materials: MaterialLib, again?: () => ReadonlyMap<string, RawSoup>): { groups: Map<string, THREE.Group>; draws: number; tris: number } {
    const groups = new Map<string, THREE.Group>(); let draws = 0, tris = 0;
    for (const [k, b] of this.buf) {
      if (!b.p.length) continue;
      const [gname, layer] = k.split('|') as [string, Layer];
      const face = b.face && this.finish ? b.face : null, pane = b.pane && layer === 'glass' ? paneView(b) : null;
      const small = b.packed ?? pack(b.n.view(), b.c.view(), patterned(layer));
      const g = sharedGeometry(soupKey(b, small, face, pane), () => {
        const g = new THREE.BufferGeometry();
        g.setAttribute('position', new THREE.Float32BufferAttribute(b.p.view(), 3));
        g.setAttribute('normal', small ? packedNormal(small.n) : new THREE.Float32BufferAttribute(b.n.view(), 3)); g.setAttribute('color', small ? packedColour(small.c) : new THREE.Float32BufferAttribute(b.c.view(), 3));
        if (face) { const f = new Float32Array(b.p.length / 3); for (let i = 0; i < face.length; i += 2) f.fill(1, face[i], face[i + 1]); for (let i = 0; i < (b.foot?.length ?? 0); i += 2) f.fill(FOOT, b.foot![i], b.foot![i + 1]); g.setAttribute('edenFace', new THREE.Float32BufferAttribute(f, 1)); }
        if (pane) g.setAttribute('edenPane', new THREE.Float32BufferAttribute(pane, 4));
        g.computeBoundingBox(); g.computeBoundingSphere();
        if (again) lightGivenUp(g, k, again);
        return g;
      });
      const mesh = new THREE.Mesh(g, materialFor(materials, layer, this.finish)); mesh.name = `${gname} ${layer}`;
      // Structural evidence comes from the builder layer, never a display-name guess.
      // Wall soups combine interior and exterior surfaces, so conservatively protect all facades.
      if (b.topCeilingVertices === b.p.length / 3) mesh.userData.contextStructure = { classification: 'roof', assembly: 'top-ceiling', exteriorFacade: false };
      else if (layer === 'roof' || layer === 'wall') mesh.userData.contextStructure = { classification: layer, exteriorFacade: layer === 'wall' };
      mesh.castShadow = layer !== 'glow' && layer !== 'glass'; mesh.receiveShadow = layer !== 'glow';
      if (layer === 'glass' || layer === 'glow') mesh.userData.cameraTransparent = true;
      let grp = groups.get(gname); if (!grp) { grp = new THREE.Group(); grp.name = gname; groups.set(gname, grp); }
      grp.add(mesh); draws++; tris += b.p.length / 9;
    }
    this.buf.clear(); this.last = null;
    return { groups, draws, tris };
  }
}

// Lane PERF-MATERIALS: one BufferGeometry per distinct soup, whatever building emitted it. Templates are per (def,
// params, paint), but their ornaments (chimneys, shutters, steps, sills) and plain storeys repeat across templates byte
// for byte: Eden 2026's 239 buildings held 3,906 geometries of 2,046 distinct contents. The key is the vertex data itself
// (two 32-bit FNV-1a hashes over the float bits, with the lengths), so a hit is the same picture. Past the cap the
// oldest geometry is released; a mesh still drawing it uploads it again (three re-creates disposed buffers), the same
// self-healing the template cap relied on.
export const SHARED_GEOMETRY_CAP = 4096;
/** #8120: how many are kept at most (a phone in a world with very many things: a few houses' worth; what is drawn is held by the picture). */
let geometryCap = SHARED_GEOMETRY_CAP;
export function capSharedGeometries(n = SHARED_GEOMETRY_CAP): void { geometryCap = n; }
const sharedGeometries = new Map<string, THREE.BufferGeometry>();
/** Give an array's memory back now, not when the browser next collects. It is empty afterwards: only for arrays nobody else holds. */
export function letGo(a: { buffer: ArrayBufferLike; byteLength: number } | undefined): void {
  const b = a?.buffer as (ArrayBuffer & { transfer?: (n: number) => ArrayBuffer }) | undefined; if (b && b.byteLength === a!.byteLength && b.byteLength > 0) b.transfer?.(0);
}
function fnv(h: number, a: Float32Array | Int8Array | Int16Array | Uint16Array): number {
  const u = new Uint32Array(a.buffer, a.byteOffset, a.byteLength / 4);
  for (let i = 0; i < u.length; i++) { const x = u[i]; h = Math.imul(h ^ (x & 0xffff), 16777619); h = Math.imul(h ^ (x >>> 16), 16777619); }
  return h >>> 0;
}
function soupKey(b: Buf, small: Packed | null, face: number[] | null, pane: Float32Array | null): string {
  const p = b.p.view(), n = small?.n ?? b.n.view(), c = small?.c ?? b.c.view();
  let h1 = fnv(fnv(fnv(2166136261, p), n), c), h2 = fnv(fnv(fnv(0x811c9dc5 ^ 0x5bd1e995, c), n), p);
  if (face) for (const f of face) { h1 = Math.imul(h1 ^ f, 16777619) >>> 0; h2 = Math.imul(h2 ^ (f + 7), 16777619) >>> 0; }
  if (pane) { h1 = fnv(h1, pane); h2 = fnv(h2 ^ 0x9e3779b9, pane); }
  return `${p.length}|${face ? face.length : '-'}|${pane ? pane.length : '-'}|${h1.toString(16)}|${h2.toString(16)}`;
}
/** A shape's normals and colours go once the card has them. Out here on purpose: a function made inside `emit` keeps what stands round it there, and
 *  that is the very numbers (#8120). */
function lightGivenUp(g: THREE.BufferGeometry, k: string, again: () => ReadonlyMap<string, RawSoup>): void {
  const c = g.attributes.color; giveUp(g.attributes.normal as THREE.BufferAttribute, () => again().get(k)!.n); giveUp(isPackedColour(c) ? c.data : c as THREE.BufferAttribute, () => again().get(k)!.c);
}
function sharedGeometry(key: string, make: () => THREE.BufferGeometry): THREE.BufferGeometry {
  let g = sharedGeometries.get(key);
  if (g) { sharedGeometries.delete(key); sharedGeometries.set(key, g); return g; }   // most recent last
  g = make(); g.userData.sharedKey = key; sharedGeometries.set(key, g);
  while (sharedGeometries.size > geometryCap) { const [k, old] = sharedGeometries.entries().next().value!; sharedGeometries.delete(k); if (geometryCap === SHARED_GEOMETRY_CAP) old.dispose(); }   // few are kept: most still stand in the picture, which lets each go itself (retainGeometry)
  return g;
}
/** Shared building geometries held (tests and probes). */
export const sharedGeometryCount = () => sharedGeometries.size;

let glow: THREE.Material | null = null;
const realismOff = typeof location !== 'undefined' && new URLSearchParams(location.search).get('realism') === '0';
/** W2b: with a finish, walls, roofs and floors take old Eden's building identity (WorldEdenRealism role 7): one cached
 *  material per wall pattern and per roof pattern (same program), so a building's finish costs no extra draws. */
function finished(lib: MaterialLib, kind: 'plaster' | 'tile' | 'wood' | 'paint', layer: 'wall' | 'roof' | 'floor' | 'trim', finish: Finish | null) {
  if (!finish || realismOff) return lib.get(kind, undefined, { vertexColors: true });
  const m = lib.get(kind, undefined, { vertexColors: true, buildingFinish: layer === 'floor' ? 'floor' : `${layer === 'wall' ? `wall-${finish.wall}` : layer === 'roof' ? `roof-${finish.roof}` : 'trim'}${finish.wear ? `-worn-${finish.wear}` : ''}` });
  if (!m.name) m.name = layer === 'wall' ? `building wall ${WALLS[finish.wall]}` : layer === 'roof' ? `building roof ${ROOFS[finish.roof]}` : `building ${layer}`;
  applyBuildingFinish(m, layer, finish); return m;
}
function materialFor(lib: MaterialLib, layer: Layer, finish: Finish | null): THREE.Material {
  switch (layer) {
    case 'wall': return finished(lib, 'plaster', 'wall', finish);
    case 'floor': return finished(lib, 'wood', 'floor', finish);
    case 'roof': return finished(lib, 'tile', 'roof', finish);
    case 'trim': return finished(lib, 'paint', 'trim', (finish?.wear ?? 0) < 0.3 ? finish : null); // from .3 on nothing of the kept-up look is left (WorldEdenRealism.ts)
    case 'glass': return nightWindows(lib.get('glass', undefined, { vertexColors: true, side: THREE.DoubleSide, buildingFinish: 'night-windows' }));
    case 'glow': return (glow ??= new THREE.MeshBasicMaterial({ vertexColors: true }));
  }
}

/** Deterministic PRNG (seeded per entity) for shutters, flowers, ivy. */
export function rng(seed: number) { let s = seed >>> 0 || 1; return () => { s = Math.imul(s ^ (s >>> 15), 2246822507) >>> 0; s = Math.imul(s ^ (s >>> 13), 3266489909) >>> 0; s = (s ^ (s >>> 16)) >>> 0; return s / 4294967296; }; }
export function hashStr(str: string) { let h = 2166136261; for (let i = 0; i < str.length; i++) h = Math.imul(h ^ str.charCodeAt(i), 16777619); return h >>> 0; }
/** Mix a hex colour toward another (0..1). */
export function mix(a: string, b: string, t: number): string { return '#' + new THREE.Color(a).lerp(new THREE.Color(b), t).getHexString(); }
