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
const PER = 17;   // numbers kept for each point while growing

/** Grids gathered into one indexed geometry. */
export class Growth {
  private at = new Float32Array(PER * 2048);
  private corners = new Uint32Array(6 * 2048);
  points = 0;
  private indices = 0;
  private readonly p = fresh();
  get triangles() { return this.indices / 3; }

  /** `rows` x `around` cells. `at(u, v)`: u 0..1 along the rows, v 0..1 around. `closed`: v = 1 meets v = 0, and their
   *  normals agree. A row whose points all fall together is a tip. `phase`: 0..1, this part's own swing in the wind. */
  grid(rows: number, around: number, closed: boolean, skin: Skin, phase: number, at: (u: number, v: number, p: Point) => void) {
    const first = this.points, wide = around + 1, count = (rows + 1) * wide;
    this.room(count, rows * around * 6);
    const { p, at: a } = this; p.cells = 0;
    for (let i = 0; i <= rows; i++) for (let j = 0; j <= around; j++) {
      at(i / rows, j / around, p);
      const o = (first + i * wide + j) * PER;
      a[o] = p.x; a[o + 1] = p.y; a[o + 2] = p.z; a[o + 3] = a[o + 4] = a[o + 5] = 0;
      a[o + 6] = p.r; a[o + 7] = p.g; a[o + 8] = p.b; a[o + 9] = p.open; a[o + 10] = p.along; a[o + 11] = p.across; a[o + 12] = p.thin; a[o + 13] = p.upper; a[o + 14] = skin; a[o + 15] = phase; a[o + 16] = p.cells;
    }
    for (let i = 0; i < rows; i++) for (let j = 0; j < around; j++) {
      const q = first + i * wide + j;
      this.face(q, q + wide, q + 1); this.face(q + 1, q + wide, q + wide + 1);
    }
    this.points += count;
    // one normal where v closes, and one for a whole tip
    const same = (x: number, y: number) => { const ox = x * PER + 3, oy = y * PER + 3; for (let k = 0; k < 3; k++) a[ox + k] = a[oy + k] = a[ox + k] + a[oy + k]; };
    if (closed) for (let i = 0; i <= rows; i++) same(first + i * wide, first + i * wide + around);
    for (const i of [0, rows]) {
      const o = (first + i * wide) * PER, half = o + (around >> 1) * PER;
      if (Math.abs(a[o] - a[half]) + Math.abs(a[o + 1] - a[half + 1]) + Math.abs(a[o + 2] - a[half + 2]) > 1e-5) continue;
      for (let k = 3; k < 6; k++) { let sum = 0; for (let j = 0; j < around; j++) sum += a[o + j * PER + k]; for (let j = 0; j <= around; j++) a[o + j * PER + k] = sum; }
    }
  }
  /** Adds the face, and its normal (as long as the face is large) to its corners. */
  private face(i: number, j: number, k: number) {
    const { at: a } = this, x = i * PER, y = j * PER, z = k * PER;
    const ux = a[y] - a[x], uy = a[y + 1] - a[x + 1], uz = a[y + 2] - a[x + 2], vx = a[z] - a[x], vy = a[z + 1] - a[x + 1], vz = a[z + 2] - a[x + 2];
    const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
    if (nx * nx + ny * ny + nz * nz < 1e-22) return;   // at a tip
    for (const o of [x, y, z]) { a[o + 3] += nx; a[o + 4] += ny; a[o + 5] += nz; }
    this.corners[this.indices++] = i; this.corners[this.indices++] = j; this.corners[this.indices++] = k;
  }
  private room(points: number, indices: number) {
    if ((this.points + points) * PER > this.at.length) { const n = new Float32Array(Math.max(this.at.length * 2, (this.points + points) * PER)); n.set(this.at); this.at = n; }
    if (this.indices + indices > this.corners.length) { const n = new Uint32Array(Math.max(this.corners.length * 2, this.indices + indices)); n.set(this.corners); this.corners = n; }
  }

  /** 48 bytes a point. `color`: linear colour and openness. `grain`: along, across, height above the ground and phase, in
   *  metres and 0..1: the last two are what wind needs (#9946). `leaf`: thin, upper, skin / 3, cells round. */
  geometry(): THREE.BufferGeometry {
    const n = this.points, { at: a } = this, position = new Float32Array(n * 3), normal = new Int16Array(n * 4), color = new Uint16Array(n * 4), grain = new Float32Array(n * 4), leaf = new Uint8Array(n * 4);
    const word = (x: number) => Math.round(clamp(x) * 65535), byte = (x: number) => Math.round(clamp(x) * 255);
    for (let i = 0; i < n; i++) {
      const o = i * PER, l = 32767 / (Math.hypot(a[o + 3], a[o + 4], a[o + 5]) || 1);
      for (let k = 0; k < 3; k++) { position[i * 3 + k] = a[o + k]; normal[i * 4 + k] = Math.round(a[o + 3 + k] * l); }
      for (let k = 0; k < 4; k++) color[i * 4 + k] = word(a[o + 6 + k]);
      grain[i * 4] = a[o + 10]; grain[i * 4 + 1] = a[o + 11]; grain[i * 4 + 2] = a[o + 1]; grain[i * 4 + 3] = a[o + 15];
      leaf[i * 4] = byte(a[o + 12]); leaf[i * 4 + 1] = byte(a[o + 13]); leaf[i * 4 + 2] = byte(a[o + 14] / 3); leaf[i * 4 + 3] = a[o + 16];
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(position, 3)); g.setAttribute('normal', new THREE.BufferAttribute(normal, 4, true));
    g.setAttribute('color', new THREE.BufferAttribute(color, 4, true)); g.setAttribute('grain', new THREE.BufferAttribute(grain, 4)); g.setAttribute('leaf', new THREE.BufferAttribute(leaf, 4, true));
    g.setIndex(new THREE.BufferAttribute(this.corners.slice(0, this.indices), 1));
    return g;
  }
}
