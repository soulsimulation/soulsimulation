// #9942: a rock that people walk round, as clay is worn by wind: one round body, folded into lobes with creases between them that run
// up it, no two sides alike, widest at the sand it lies in.
import * as THREE from 'three';
import { hash, smooth } from './stones.ts';

/** Smooth noise in space, 0 to 1. */
export function noise3(x: number, y: number, z: number, s: number): number {
  const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), u = smooth(0, 1, x - i), v = smooth(0, 1, y - j), w = smooth(0, 1, z - k), a = s + k * 131, b = a + 131;
  const low = (hash(i, j, a) * (1 - u) + hash(i + 1, j, a) * u) * (1 - v) + (hash(i, j + 1, a) * (1 - u) + hash(i + 1, j + 1, a) * u) * v;
  return low * (1 - w) + ((hash(i, j, b) * (1 - u) + hash(i + 1, j, b) * u) * (1 - v) + (hash(i, j + 1, b) * (1 - u) + hash(i + 1, j + 1, b) * u) * v) * w;
}
/** Triangles of a rock whose sheet has `n` cells a side. */
export const rockTriangles = (n: number) => 2 * n * n;
/** Cells a side for so many triangles. */
export const cellsFor = (triangles: number, least = 6) => Math.max(least, 2 * Math.floor(Math.sqrt(Math.max(0, triangles) / 2) / 2));

/** The triangles of a sheet of `n` by `n` cells; its diagonals run away from its middle. */
export function sheetIndex(n: number): number[] {
  const m = n + 1, index: number[] = []; for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const a = j * m + i, b = a + 1, c = a + m, d = c + 1; if ((i < n / 2) === (j < n / 2)) index.push(a, c, d, a, d, b); else index.push(a, c, b, b, c, d); } return index;
}
/** Gives such a sheet the attribute `hollow`: how far a point lies back from those around it, -1 to 1. */
export function hollowOf(g: THREE.BufferGeometry, n: number): void {
  const m = n + 1, pos = g.attributes.position.array, normal = g.attributes.normal, hollow = new Float32Array(m * m);
  for (let j = 1; j < n; j++) for (let i = 1; i < n; i++) { const o = j * m + i; let s = 0, l = 0; for (const e of [o - 2 * (i > 1 ? 1 : 0), o + 2 * (i < n - 1 ? 1 : 0), o - 2 * m * (j > 1 ? 1 : 0), o + 2 * m * (j < n - 1 ? 1 : 0)]) { const x = pos[e * 3] - pos[o * 3], y = pos[e * 3 + 1] - pos[o * 3 + 1], z = pos[e * 3 + 2] - pos[o * 3 + 2]; s += x * normal.getX(o) + y * normal.getY(o) + z * normal.getZ(o); l += Math.hypot(x, y, z); } hollow[o] = Math.max(-1, Math.min(1, 3 * s / (l || 1))); }
  g.setAttribute('hollow', new THREE.BufferAttribute(hollow, 1));
}
/** Runs a piece of work to its end. */
export function finish<T>(work: Generator<void, T>): T { for (;;) { const s = work.next(); if (s.done) return s.value; } }

export type Lump = { /** From its middle to its outline, each way. */ far: (way: number) => number; /** Over the middle: its top, the ground, and how deep it goes. */ top: number; ground: number; deep: number };
/** Round lobes, 1, and the creases between them, 0. */
const lobes = (x: number, y: number, z: number, s: number) => Math.min(1, Math.abs(noise3(x, y, z, s) - 0.5) * 3.6);
/** `n`: a sheet of n by n cells is laid over it, so it has no seam. It lies inside its outline everywhere. */
export function* lumpWork(seed: number, { far, top, ground, deep }: Lump, n: number): Generator<void, THREE.BufferGeometry> {
  const r = (k: number) => hash(k, seed, 3), high = top - ground, m = n + 1, pos = new Float32Array(m * m * 3), RIM = 0.94; let wide = 0; for (let k = 0; k < 16; k++) wide += far(k / 8 * Math.PI) / 16;
  const S = Math.min(1.3 * high, wide), step = 3.2 * wide / n, way = r(1) * 6.2832, lean = 0.10 + 0.22 * r(2), full = 2.1 + 0.7 * r(3), little = smooth(1.2, 2.4, 0.34 * S / step), slant = 0.10 + 0.20 * r(4), falls = r(5) * 6.2832;
  for (let j = 0; j < m; j++, yield) for (let i = 0; i < m; i++) {
    const a = i / n * 2 - 1, b = j / n * 2 - 1, ring = Math.max(Math.abs(a), Math.abs(b)), turn = ring === 0 ? 0 : Math.abs(a) >= Math.abs(b) ? (a > 0 ? 0 : Math.PI) + Math.PI / 4 * b / a : (b > 0 ? 0.5 : 1.5) * Math.PI - Math.PI / 4 * a / b;
    const down = Math.min(1, ring / RIM) * Math.PI / 2, out = Math.sin(down), up = Math.max(0, Math.cos(down)), k = (out ** full + up ** full) ** (-1 / full), R = far(turn), c = Math.cos(turn), s = Math.sin(turn);
    // high on one side and falling to the other; its top stands a little to one side of its foot
    const y = up * k * high * (1 - slant * (0.5 - 0.5 * out * k * Math.cos(turn - falls))), t = y / high; let x = c * out * k * R + Math.cos(way) * lean * wide * t * t, z = s * out * k * R + Math.sin(way) * lean * wide * t * t;
    const u = x / S, v = y / S * 0.6, w = z / S, bend = 0.5 * (noise3(u * 1.1, v * 1.1, w * 1.1, seed + 11) - 0.5), big = 1 - lobes(u * 1.15 + bend, v * 1.15, w * 1.15 + bend, seed + 23), small = 1 - lobes(u * 2.7 + bend, v * 2.7, w * 2.7 - bend, seed + 37);
    const back = S * (0.10 * (1 - smooth(0, 0.35 * high, y)) + 0.24 * (1 - noise3(u * 0.9 + 7, v * 1.5, w * 0.9, seed + 41)) + 0.22 * big ** 1.7 + 0.085 * little * small ** 1.8 + 0.03 * little * noise3(u * 7, v * 9, w * 7, seed + 43));
    const l = Math.hypot(x, y + 0.25 * high, z) || 1, by = Math.min(0.42, back / l); x -= x * by; z -= z * by; const over = Math.hypot(x, z) / (0.985 * far(Math.atan2(z, x))); if (over > 1) { x /= over; z /= over; }
    const o = (j * m + i) * 3; pos[o] = x; pos[o + 1] = ground + y - (y + 0.25 * high) * by * smooth(0, 0.2 * high, y) - (ring > RIM ? (ring - RIM) / (1 - RIM) * (deep + ground) : 0); pos[o + 2] = z;
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setIndex(sheetIndex(n)); g.computeVertexNormals(); yield; hollowOf(g, n); g.computeBoundingBox(); return g;
}
