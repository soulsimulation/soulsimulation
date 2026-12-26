// What grown shapes are made of (#9941): grids of points bent into petals, leaves and stems, gathered into one buffer. Plain
// arithmetic and arrays, no scene.
import * as THREE from 'three';

/** One point of a grid, filled in by the shape's own function. Metres in the plant's own coordinates. */
export type Point = {
  x: number; y: number; z: number;
  /** Linear colour, and how much open sky the point sees (1 all). */
  r: number; g: number; b: number; open: number;
  /** Place on the surface in metres (along, across), for veins and pores. */
  along: number; across: number;
  /** 0 light stops here .. 1 thin enough to glow through. */
  thin: number;
  /** 1 the waxy upper side .. 0 the matt underside. */
  upper: number;
  /** Cells round a closed tube (a multiple of 4, to 252): `across` then counts cells, and the pattern meets itself. 0: open. */
  cells: number;
};
/** What a surface is grown as: the shader draws its veins by it (plant-surface.ts). */
export const SKIN = { stem: 0, petal: 1, leaf: 2, bud: 3 } as const;
export type Skin = (typeof SKIN)[keyof typeof SKIN];

/** Deterministic numbers from a text: every viewer grows the same plant. */
export type Dice = { (): number; between(a: number, b: number): number; /** another, independent of how far this one has been read */ fork(of: string | number): Dice };
export function dice(seed: string): Dice {
  let h = 2166136261; for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 16777619);
  let a = h >>> 0;
  const next = (() => { a = (a + 0x6d2b79f5) >>> 0; let t = Math.imul(a ^ (a >>> 15), a | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }) as Dice;
  next(); next();
  next.between = (lo, hi) => lo + (hi - lo) * next();
  next.fork = (of) => dice(`${seed}/${of}`);
  return next;
}
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp = (x: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, x));
export const smooth = (a: number, b: number, x: number) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };

/** Colours in linear light. */
export type Rgb = readonly [number, number, number];
const parsed = new THREE.Color();
export const rgb = (css: string): Rgb => { parsed.set(css); return [parsed.r, parsed.g, parsed.b]; };
export function tint(p: Point, a: Rgb, b: Rgb, t: number, light = 1) { p.r = mix(a[0], b[0], t) * light; p.g = mix(a[1], b[1], t) * light; p.b = mix(a[2], b[2], t) * light; }
export function toward(p: Point, c: Rgb, t: number) { p.r = mix(p.r, c[0], t); p.g = mix(p.g, c[1], t); p.b = mix(p.b, c[2], t); }
export const blend = (a: Rgb, b: Rgb, t: number): Rgb => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];

const fresh = (): Point => ({ x: 0, y: 0, z: 0, r: 1, g: 1, b: 1, open: 1, along: 0, across: 0, thin: 0, upper: 1, cells: 0 });
const PER = 6;   // place and normal of each point of the grid in hand, before they are packed

/** Grids gathered into one indexed geometry, packed as they come: 28 bytes a point. Places are kept as fractions of
 *  `unit` metres, so whoever draws it scales it up by `unit`. Given no `room` it grows nothing and only counts the room. */
type V3 = [number, number, number];
type Numbers = Int16Array | Int8Array | Uint8Array;
/** A geometry as plain numbers, as a worker can hand it over. `share`: whole numbers that stand for 0 to 1. `radius`: round the middle of its box. */
export type Sheet = { parts: Record<string, { array: Numbers; size: number; share: boolean }>; index: Uint32Array; low: V3; high: V3; radius: number };
export class Growth {
  points = 0;
  corners = 0;
  readonly unit: number;
  private readonly to: { place: Int16Array; normal: Int8Array; color: Uint8Array; grain: Int16Array; leaf: Uint8Array; index: Uint32Array } | null;
  private at = new Float32Array(0);
  private readonly p = fresh();
  constructor(unit = 1, room?: { points: number; corners: number }) {
    this.unit = unit;
    this.to = room ? { place: new Int16Array(room.points * 4), normal: new Int8Array(room.points * 4), color: new Uint8Array(room.points * 4), grain: new Int16Array(room.points * 4), leaf: new Uint8Array(room.points * 4), index: new Uint32Array(room.corners) } : null;
  }

  /** `rows` x `around` cells. `at(u, v)`: u 0..1 along the rows, v 0..1 around. `closed`: v = 1 meets v = 0, and their
   *  normals agree. A row whose points all fall together is a tip. `phase`: 0..1, this part's own swing in the wind. `lit`: a blade
   *  among very many, seen from both sides and lit as the mass it is part of, which faces this way. */
  grid(rows: number, around: number, closed: boolean, skin: Skin, phase: number, at: (u: number, v: number, p: Point) => void, lit?: readonly [number, number, number]) {
    const first = this.points, wide = around + 1, count = (rows + 1) * wide, { to, p, unit } = this;
    this.points += count;
    if (!to) { this.corners += rows * around * (lit ? 12 : 6); return; }
    if (this.at.length < count * PER) this.at = new Float32Array(count * PER * 2);
    const a = this.at; p.cells = 0;
    const byte = (x: number) => Math.round(clamp(x) * 255), root = (x: number) => Math.round(Math.sqrt(clamp(x)) * 255), milli = (x: number) => Math.round(clamp(x, -32.767, 32.767) * 1000);
    for (let i = 0; i <= rows; i++) for (let j = 0; j <= around; j++) {
      at(i / rows, j / around, p);
      const n = i * wide + j, o = n * PER, q = (first + n) * 4;
      a[o] = p.x; a[o + 1] = p.y; a[o + 2] = p.z; a[o + 3] = a[o + 4] = a[o + 5] = 0;
      to.place[q] = Math.round(clamp(p.x / unit, -1, 1) * 32767); to.place[q + 1] = Math.round(clamp(p.y / unit, -1, 1) * 32767); to.place[q + 2] = Math.round(clamp(p.z / unit, -1, 1) * 32767);
      to.color[q] = root(p.r); to.color[q + 1] = root(p.g); to.color[q + 2] = root(p.b); to.color[q + 3] = byte(p.open);
      to.grain[q] = milli(p.along); to.grain[q + 1] = milli(p.cells ? p.across / 16 : p.across); to.grain[q + 2] = milli(p.y); to.grain[q + 3] = milli(phase);
      to.leaf[q] = byte(p.thin); to.leaf[q + 1] = byte(p.upper); to.leaf[q + 2] = byte(skin / 3); to.leaf[q + 3] = p.cells;
    }
    const begun = this.corners;
    for (let i = 0; i < rows; i++) for (let j = 0; j < around; j++) {
      const q = i * wide + j;
      this.face(to.index, first, q, q + wide, q + 1); this.face(to.index, first, q + 1, q + wide, q + wide + 1);
    }
    if (lit) {
      for (let c = begun, end = this.corners; c < end; c += 3) { to.index[this.corners++] = to.index[c]; to.index[this.corners++] = to.index[c + 2]; to.index[this.corners++] = to.index[c + 1]; }
      for (let n = 0; n < count; n++) for (let k = 0; k < 3; k++) to.normal[(first + n) * 4 + k] = Math.round(lit[k] * 127);
      return;
    }
    // one normal where v closes, and one for a whole tip
    const same = (x: number, y: number) => { const ox = x * PER + 3, oy = y * PER + 3; for (let k = 0; k < 3; k++) a[ox + k] = a[oy + k] = a[ox + k] + a[oy + k]; };
    if (closed) for (let i = 0; i <= rows; i++) same(i * wide, i * wide + around);
    for (const i of [0, rows]) {
      const o = i * wide * PER, half = o + (around >> 1) * PER;
      if (Math.abs(a[o] - a[half]) + Math.abs(a[o + 1] - a[half + 1]) + Math.abs(a[o + 2] - a[half + 2]) > 1e-5) continue;
      for (let k = 3; k < 6; k++) { let sum = 0; for (let j = 0; j < around; j++) sum += a[o + j * PER + k]; for (let j = 0; j <= around; j++) a[o + j * PER + k] = sum; }
    }
    // a flat blade of four sides: its edges take most of the upper face's way, or the whole blade would shade as if it were round
    if (closed && around === 4 && skin !== SKIN.stem) for (let i = 0; i <= rows; i++) for (const j of [0, 2, 4]) { const o = (i * wide + j) * PER + 3, t = (i * wide + 1) * PER + 3, size = (x: number) => Math.hypot(a[x], a[x + 1], a[x + 2]) || 1, f = size(o), h = size(t); for (let k = 0; k < 3; k++) a[o + k] = a[o + k] / f + (0.8 * a[t + k]) / h; }
    for (let n = 0; n < count; n++) { const o = n * PER, q = (first + n) * 4, l = 127 / (Math.hypot(a[o + 3], a[o + 4], a[o + 5]) || 1); for (let k = 0; k < 3; k++) to.normal[q + k] = Math.round(a[o + 3 + k] * l); }
  }
  /** Adds the face, and its normal (as long as the face is large) to its corners. */
  private face(index: Uint32Array, first: number, i: number, j: number, k: number) {
    const { at: a } = this, x = i * PER, y = j * PER, z = k * PER;
    const ux = a[y] - a[x], uy = a[y + 1] - a[x + 1], uz = a[y + 2] - a[x + 2], vx = a[z] - a[x], vy = a[z + 1] - a[x + 1], vz = a[z + 2] - a[x + 2];
    const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
    if (nx * nx + ny * ny + nz * nz < 1e-22) return;   // at a tip
    for (const o of [x, y, z]) { a[o + 3] += nx; a[o + 4] += ny; a[o + 5] += nz; }
    index[this.corners++] = first + i; index[this.corners++] = first + j; index[this.corners++] = first + k;
  }

  /** `color`: the square root of linear light, and openness. `grain`: along, across, height above the ground and phase, in
   *  thousandths: the last two are what wind needs (#9946). `leaf`: thin, upper, skin / 3, cells round (then `across` is in
   *  sixteenths of them). Its bounds come with it: nobody need read the points again. */
  data(): Sheet | null {
    const { to, points: n } = this; if (!to) return null;
    const { place } = to, low: V3 = [1, 1, 1], high: V3 = [-1, -1, -1]; let far = 0;
    for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { const x = place[i * 4 + k] / 32767; if (x < low[k]) low[k] = x; if (x > high[k]) high[k] = x; }
    const c = low.map((x, k) => (x + high[k]) / 2); for (let i = 0; i < n; i++) far = Math.max(far, (place[i * 4] / 32767 - c[0]) ** 2 + (place[i * 4 + 1] / 32767 - c[1]) ** 2 + (place[i * 4 + 2] / 32767 - c[2]) ** 2);
    const part = (x: Numbers, share: boolean) => ({ array: x.subarray(0, n * 4), size: 4, share });
    return { parts: { position: part(place, true), normal: part(to.normal, true), color: part(to.color, true), grain: part(to.grain, false), leaf: part(to.leaf, true) }, index: to.index.subarray(0, this.corners), low, high, radius: Math.sqrt(far) };
  }
}
