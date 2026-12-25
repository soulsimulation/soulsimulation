// #9942: a block of broken rock, large enough to walk round. It begins as a body cut by a few flat breaks. Its edges are worn, some
// more than others; softer beds in it lie back a little, pieces have flaked off its sides, and nothing on it is straight. It is
// widest where it stands, as what has lain in sand for long is.
import * as THREE from 'three';
import { hash, smooth } from './stones.ts';

/** Smooth noise in space, 0 to 1. */
export function noise3(x: number, y: number, z: number, s: number): number {
  const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), u = smooth(0, 1, x - i), v = smooth(0, 1, y - j), w = smooth(0, 1, z - k), a = s + k * 131, b = a + 131;
  const low = (hash(i, j, a) * (1 - u) + hash(i + 1, j, a) * u) * (1 - v) + (hash(i, j + 1, a) * (1 - u) + hash(i + 1, j + 1, a) * u) * v;
  return low * (1 - w) + ((hash(i, j, b) * (1 - u) + hash(i + 1, j, b) * u) * (1 - v) + (hash(i, j + 1, b) * (1 - u) + hash(i + 1, j + 1, b) * u) * v) * w;
}
const NEXT = [13, 4, 10, 12, 14, 16, 22, 1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25, 0, 2, 6, 8, 18, 20, 24, 26];
/** What a break leaves: each piece of the surface tilts a way of its own, with a low step to the next. */
export function broken(x: number, y: number, z: number, s: number): number {
  const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z); let near = 9, A = 0, B = 0, C = 0, D = 0;
  const u = x - i, v = y - j, w = z - k;
  for (const c of NEXT) { // its own cell first: most of the others are farther off than what that one holds
    const p = c % 3 - 1, q = Math.floor(c / 3) % 3 - 1, r = Math.floor(c / 9) - 1, fx = p === 0 ? 0 : p < 0 ? u : 1 - u, fy = q === 0 ? 0 : q < 0 ? v : 1 - v, fz = r === 0 ? 0 : r < 0 ? w : 1 - w; if (fx * fx + fy * fy + fz * fz >= near) continue;
    const a = i + p, b = j + q, e = k + r, d = s + e * 131, dx = u - p - hash(a, b, d), dy = v - q - hash(a, b, d + 1), dz = w - r - hash(a, b, d + 2), l = dx * dx + dy * dy + dz * dz;
    if (l < near) { near = l; A = a; B = b; C = e; D = dx * (hash(a, b, d + 3) - 0.5) + dy * (hash(a, b, d + 4) - 0.5) + dz * (hash(a, b, d + 5) - 0.5); }
  }
  return D + 0.22 * (hash(A, B, s + C * 131 + 6) - 0.5);
}
/** Where on its height, from -1 to 1, a body meets the ground; below that it only goes down. */
export const FOOT = -0.38;
/** Triangles of a rock whose sheet has `n` cells a side. */
export const rockTriangles = (n: number) => 2 * n * n;
/** Cells a side for so many triangles. */
export const cellsFor = (triangles: number, least = 6) => Math.max(least, 2 * Math.floor(Math.sqrt(Math.max(0, triangles) / 2) / 2));

/** `size`: its box in metres, the part in the ground too. `n`: one sheet of n by n cells is drawn over it, so it has no seam. `flat`:
 *  a slab, level on top, with broken sides. The attribute `hollow`: how far a point lies back from those around it, -1 to 1. `split`: this is
 *  one half of a rock that has come apart, and the other lies that way (along x or z). With the same seed the two are one stone.
 *  `share`: how much of the whole rock's length that half is. A single one (neither flat nor hard, little `crisp`) lies as rock does that broke
 *  long ago: a few large faces, steep sides, a top that is nearly level and round at its edge.
 *  `hard`: as rock lies in the open: a block tipped to one side, flat breaks with sharp edges, its beds to be seen. */
export function* rockWork(seed: number, size: THREE.Vector3, n: number, flat = false, crisp = 0.3, split?: readonly [number, number], hard = false, share = 0.5): Generator<void, THREE.BufferGeometry> {
  const r = (k: number, s: number) => hash(k, seed, s), cuts: number[] = [], cut = (x: number, y: number, z: number, at: number) => { const l = Math.hypot(x, y, z) * at; cuts.push(x / l, y / l, z / l); };
  const lies = !flat && !hard && crisp <= 1, sides = flat ? 7 + Math.floor(r(1, 4) * 4) : (lies ? 4 : 5) + Math.floor(r(1, 4) * 3), off = r(1, 5) * 6.2832, way = r(2, 9) * 6.2832, tip = 0.16 + 0.24 * r(5, 7);
  for (let k = 0; k < sides; k++) { const a = off + (k + 0.8 * (r(k, 6) - 0.5)) / sides * Math.PI * 2; const steep = k === Math.floor(r(6, 7) * sides); cut(Math.cos(a), flat ? 0.05 + 0.25 * r(k, 7) : hard ? 0.06 + 0.22 * r(k, 7) - tip * Math.cos(a - way) : lies ? 0.05 + (steep ? 0 : 0.30 * r(k, 7)) : steep ? 0.12 : 0.24 + 0.60 * r(k, 7) ** 1.4, Math.sin(a), (lies ? 0.80 : 0.72) + (lies ? 0.20 : 0.28) * r(k, 8)); } // one side stands, the others lean back
  // a slab lies level; a block is high on one side and slants to the other, and one of its upper corners is gone
  const slant = flat ? 0.08 * r(3, 9) : hard ? tip + 0.10 * r(3, 9) : lies ? 0.10 + 0.14 * r(3, 9) : 0.30 + 0.38 * r(3, 9); cut(Math.cos(way) * slant, 1, Math.sin(way) * slant, flat || hard || lies ? 0.80 + 0.12 * r(4, 9) : 0.66 + 0.12 * r(4, 9));
  if (!flat) { const a = way + 1.6 + 1.6 * r(6, 9); cut(Math.cos(a), (lies ? 0.45 : 0.75) + 0.35 * r(7, 9), Math.sin(a), (lies ? 0.80 : 0.74) + 0.10 * r(8, 9)); }
  for (let k = 0, more = flat ? 2 : lies ? 1 + Math.floor(r(5, 9) * 2) : 2 + Math.floor(r(5, 9) * 3); k < more; k++) { const a = off + 1 + (k + r(k, 10)) / more * Math.PI * 2; cut(Math.cos(a), 0.55 + 0.9 * r(k, 11), Math.sin(a), 0.92 + 0.22 * r(k, 12)); }
  // how far out the body reaches along (x, y, z), and which way it faces there: where two breaks meet the edge is worn, here more, there less
  const p = [0, 0, 0, 1, 0]; const at = (x: number, y: number, z: number, worn: number, mix = -1) => {
    let most = 0; for (let c = 0; c < cuts.length; c += 3) most = Math.max(most, cuts[c] * x + cuts[c + 1] * y + cuts[c + 2] * z);
    let sum = 0, a = 0, b = 0, e = 0, top = 0; for (let c = 0; c < cuts.length; c += 3) { const d = (cuts[c] * x + cuts[c + 1] * y + cuts[c + 2] * z) / most; if (d < 0.8) continue; const w = d ** (worn - 1), k = mix < 0 ? w : w * (0.15 + hash(c, mix, seed)); sum += w * d; top = Math.max(top, w * d); a += k * cuts[c]; b += k * cuts[c + 1]; e += k * cuts[c + 2]; }
    p[0] = a; p[1] = b; p[2] = e; p[3] = sum ** (-1 / worn) / most; p[4] = top / sum;
  };
  // what stands out farthest or highest goes first: no corner of an old rock is a horn
  for (let k = 0; k < (flat ? 3 : hard ? 2 : lies ? 5 : 6); k++) {
    let far = 0, out = 0, X = 0, Y = 1, Z = 0; for (let i = 0; i < 160; i++) { const y = 0.12 + 0.88 * i / 160, w = Math.sqrt(1 - y * y), t = i * 2.39996 + seed; at(Math.cos(t) * w, y, Math.sin(t) * w, 60); const reach = p[3] * (k % 2 ? 1 : 0.35 + y); if (reach > far) { far = reach; out = p[3]; X = Math.cos(t) * w; Y = y; Z = Math.sin(t) * w; } }
    cut(X + 0.3 * (r(k, 81) - 0.5), Y + 0.25 * r(k, 82), Z + 0.3 * (r(k, 83) - 0.5), out * (k % 2 ? 0.80 + 0.10 * r(k, 84) : 0.86 + 0.06 * r(k, 84)));
  }
  // pieces have come off along its edges and corners: first a few large ones, then many small
  for (const [many, s, least, most] of [[flat ? 7 : hard || lies ? 9 : 14, 21, 0.02, 0.10], [hard ? 24 : 60, 31, 0.006, 0.03]]) for (let k = 0, tries = 0; k < many && tries < many * 6; tries++) {
    const a = r(tries, s) * 6.2832, y = r(tries, s + 1) ** 1.3, w = Math.sqrt(1 - y * y), x = Math.cos(a) * w, z = Math.sin(a) * w; at(x, y, z, 30, tries + s * 1000); if (p[4] > 0.62) continue; k++;
    cut(p[0], p[1], p[2], (p[0] * x + p[1] * y + p[2] * z) / Math.hypot(p[0], p[1], p[2]) * p[3] * (1 - least - (most - least) * r(tries, s + 5) ** 2)); // between the faces that meet here, so it takes off no more than their edge
  }
  if (split) { // all of that was the whole rock's: seen from the middle of this half, and with the face where it came apart
    const [ex, ez] = split, rest = 1 - share, sx = 1 - rest * Math.abs(ex), sz = 1 - rest * Math.abs(ez); for (let c = 0; c < cuts.length; c += 3) {
      const l = Math.max(0.1, 1 + rest * (cuts[c] * ex + cuts[c + 2] * ez)); cuts[c] *= sx / l; cuts[c + 1] /= l; cuts[c + 2] *= sz / l;
      const near = Math.hypot(cuts[c], cuts[c + 1], cuts[c + 2]) * 0.8; if (near > 1) { cuts[c] /= near; cuts[c + 1] /= near; cuts[c + 2] /= near; } // no break of the other half goes through this one's middle
    }
    const t = 0.10 * (r(1, 95) - 0.5) * (ex + ez); cut(ex + t * ez, 0.03 + 0.06 * r(2, 95), ez + t * ex, 0.97);
  }
  const hx = size.x / 2, hy = size.y / 2, hz = size.z / 2, up = 1 - FOOT, S = Math.min(0.5, hx, hy * up, hz), step = Math.max(size.x, size.z) * 1.6 / n;
  // here and there a layer has come off one side, and its broken edge runs across; and softer beds lie back a little
  const ledges: number[][] = []; for (let k = 0; k < (flat ? 1 : 2); k++) { const a = r(k, 15) * 6.2832, y = 1.6 * (r(k, 16) - 0.3), l = Math.hypot(1, y); ledges.push([Math.cos(a) / l, y / l, Math.sin(a) / l, S * (0.35 + 0.8 * r(k, 17)), Math.min(0.06, S * (0.05 + 0.09 * r(k, 18)))]); }
  const large = 0.62 * S, little = 0.26 * S, bit = smooth(1.4, 2.6, little / step);
  const lean = [(r(8, 13) - 0.5) * 0.7, (r(9, 13) - 0.5) * 0.7], deep = 0.10 + 0.14 * r(7, 13), beds = (hard ? Math.min(0.045, 0.11 * S) : Math.min(0.03, 0.08 * S) * smooth(0.45, 0.7, r(6, 13))) * smooth(1, 2.2, 0.17 / step), rough = hard ? 0.45 : 1;
  const m = n + 1, pos = new Float32Array(m * m * 3), body = new Float32Array(m * m * 3), q = [0, 0, 0], RIM = 0.94;
  for (let j = 0; j < m; j++, yield) for (let i = 0; i < m; i++) {
    // the sheet's squares are laid round as rings, so none is much larger than another
    const a = i / n * 2 - 1, b = j / n * 2 - 1, ring = Math.max(Math.abs(a), Math.abs(b)), turn = ring === 0 ? 0 : Math.abs(a) >= Math.abs(b) ? (a > 0 ? 0 : Math.PI) + Math.PI / 4 * b / a : (b > 0 ? 0.5 : 1.5) * Math.PI - Math.PI / 4 * a / b;
    const down = Math.min(1, ring / RIM) * Math.PI / 2, x = Math.cos(turn) * Math.sin(down), y = Math.max(0, Math.cos(down)), z = Math.sin(turn) * Math.sin(down); at(x, y, z, (hard ? 3.5 : crisp > 1 ? 1.6 : 1 - 0.5 * smooth(0.25, 0.75, y)) * (21 + 96 * noise3(x * 1.9, y * 1.9, z * 1.9, seed + 19) ** 1.5)); q[0] = x * p[3] * hx; q[1] = y * p[3] * hy * up; q[2] = z * p[3] * hz;
    const o = (j * m + i) * 3, sharp = Math.hypot(p[0] / hx, p[1] / (hy * up), p[2] / hz) || 1; body[o] = p[0] / hx / sharp; body[o + 1] = p[1] / (hy * up) / sharp; body[o + 2] = p[2] / hz / sharp;
    let nx = x * hx, ny = y * hy * up, nz = z * hz; // always straight out from the middle of its foot: so no part can fold over another
    const l = Math.hypot(nx, ny, nz) || 1; nx /= l; ny /= l; nz /= l; const under = ring > RIM ? (ring - RIM) / (1 - RIM) : 0; const sunk = under * hy * (1 + FOOT); q[1] += FOOT * hy; // the skirt goes straight down from the foot, and there the breaks run out: a notch would be a slit in the sand
    const low = (0.2 + 0.8 * smooth(0, 0.35 * S, q[1] - FOOT * hy)) * (split ? 1 - 0.75 * smooth(0.15, 0.7, body[o] * split[0] + body[o + 2] * split[1]) : 1); // where a rock came apart it is smoother than outside
    const gx = q[0] - (split ? split[0] * hx : 0), gy = q[1], gz = q[2] - (split ? split[1] * hz : 0); // where that is in the whole rock
    let d = rough * S * (0.07 * (noise3(gx / S * 1.7, gy / S * 1.7, gz / S * 1.7, seed + 23) - 0.5) + 0.03 * (noise3(gx / S * 4.7, gy / S * 4.7, gz / S * 4.7, seed + 29) - 0.5));
    // some of its faces are smooth, some broken all over
    const torn = 0.25 + 0.75 * smooth(0.35, 0.65, noise3(gx / S * 0.8 + 9, gy / S * 0.8, gz / S * 0.8, seed + 47)); d += rough * torn * (0.5 * large * broken(gx / large, gy / large, gz / large, seed + 51) + (bit > 0 ? 0.45 * bit * little * broken(gx / little, gy / little, gz / little, seed + 61) : 0));
    if (beds > 0) { const h = (gx * lean[0] + gy + gz * lean[1] + 0.10 * noise3(gx * 2.3, gy * 2.3, gz * 2.3, seed + 37)) / deep, bed = Math.floor(h), f = h - bed; d -= beds * (hash(bed, seed, 41) * (1 - smooth(0.78, 1, f)) + hash(bed + 1, seed, 41) * smooth(0.78, 1, f)) * smooth(0.25, 0.6, noise3(gx * 1.3, gy * 1.3, gz * 1.3, seed + 43)) * (1 - 0.7 * ny * ny); }
    let back = 0; for (const f of ledges) back = Math.max(back, f[4] * smooth(-0.8, 0.8, (gx * f[0] + gy * f[1] + gz * f[2] - f[3] + 0.5 * S * (noise3(gx / S * 1.1, gy / S * 1.1, gz / S * 1.1, seed + 71) - 0.5)) / step)); d = Math.max((d - back) * low, -0.12 * Math.hypot(q[0], q[1] - FOOT * hy, q[2])); // no hole through a narrow one
    pos[o] = q[0] + nx * d; pos[o + 1] = q[1] + ny * d - sunk; pos[o + 2] = q[2] + nz * d;
  }
  const index: number[] = []; for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const a = j * m + i, b = a + 1, c = a + m, d = c + 1; if ((i < n / 2) === (j < n / 2)) index.push(a, c, d, a, d, b); else index.push(a, c, b, b, c, d); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setIndex(index); g.computeVertexNormals(); yield;
  // the faces that meet in an edge keep their own light up to it: averaged over a cell each way alone, a stone would be a potato
  const normal = g.attributes.normal; for (let i = 0; i < normal.count; i++) normal.setXYZ(i, normal.getX(i) + crisp * body[i * 3], normal.getY(i) + crisp * body[i * 3 + 1], normal.getZ(i) + crisp * body[i * 3 + 2]); g.normalizeNormals();
  yield; const hollow = new Float32Array(m * m);
  for (let j = 1; j < n; j++) for (let i = 1; i < n; i++) { const o = j * m + i; let s = 0, l = 0; for (const e of [o - 2 * (i > 1 ? 1 : 0), o + 2 * (i < n - 1 ? 1 : 0), o - 2 * m * (j > 1 ? 1 : 0), o + 2 * m * (j < n - 1 ? 1 : 0)]) { const x = pos[e * 3] - pos[o * 3], y = pos[e * 3 + 1] - pos[o * 3 + 1], z = pos[e * 3 + 2] - pos[o * 3 + 2]; s += x * normal.getX(o) + y * normal.getY(o) + z * normal.getZ(o); l += Math.hypot(x, y, z); } hollow[o] = Math.max(-1, Math.min(1, 3 * s / (l || 1))); }
  g.setAttribute('hollow', new THREE.BufferAttribute(hollow, 1)); g.computeBoundingBox(); return g;
}
/** Runs a piece of work to its end. */
export function finish<T>(work: Generator<void, T>): T { for (;;) { const s = work.next(); if (s.done) return s.value; } }
export const rockGeometry = (seed: number, size: THREE.Vector3, n: number, flat = false, crisp = 0.3): THREE.BufferGeometry => finish(rockWork(seed, size, n, flat, crisp));
/** A stone one lifts with a hand or two, as `stoneGeometry` makes them (half its length is 1), but with the edges and the
 *  skin of a rock. `plain`: the same stone from far off, with flat faces. */
export function lumpGeometry(seed: number, n: number, plain = false): THREE.BufferGeometry {
  const r = (s: number) => hash(1, seed, s), long = 0.15; let g = rockGeometry(seed, new THREE.Vector3(2, 1.35 + 0.35 * r(81), 1.35 + 0.6 * r(82)).multiplyScalar(long), n, false, 2.5); g.deleteAttribute('hollow'); if (plain) { g = g.toNonIndexed(); g.computeVertexNormals(); g.computeBoundingBox(); }
  const b = g.boundingBox!, wide = Math.max(b.max.x - b.min.x, b.max.z - b.min.z) / 2; g.translate(-(b.min.x + b.max.x) / 2, 0, -(b.min.z + b.max.z) / 2); g.scale(1 / wide, 1 / wide, 1 / wide); g.computeBoundingBox(); g.computeBoundingSphere(); return g;
}
