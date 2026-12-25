// #9942: a rock that people walk round, as it lies on Mars: a few beds, one on another, each a broad slab with its own broken outline. The
// upper ones are smaller or stand out a hand over the one below, and one side of the top has gone. Each slab is a sheet of its own whose
// lines run along its edges, so an edge is an edge and no row of teeth.
import * as THREE from 'three';
import { broken, noise3 } from './rock.ts';
import { hash, smooth } from './stones.ts';

type Point = readonly [number, number];
/** What is left of a level outline where `x * a + z * b <= d`. */
export function clip(line: readonly Point[], a: number, b: number, d: number): Point[] {
  const out: Point[] = []; for (let i = 0; i < line.length; i++) { const p = line[i], q = line[(i + 1) % line.length], u = p[0] * a + p[1] * b - d, v = q[0] * a + q[1] * b - d; if (u <= 0) out.push(p); if (u < 0 !== v < 0 && u !== v) { const t = u / (u - v); out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]); } }
  return out;
}
const long = (p: Point, q: Point) => Math.hypot(q[0] - p[0], q[1] - p[1]);
/** Without sides shorter than `least`: the two ends of one become its middle, which lies inside or on the line. */
function plain(line: Point[], least: number): Point[] {
  for (let guard = 0; line.length > 4 && guard < 64; guard++) { let k = 0; for (let i = 1; i < line.length; i++) if (long(line[i], line[(i + 1) % line.length]) < long(line[k], line[(k + 1) % line.length])) k = i; const p = line[k], q = line[(k + 1) % line.length]; if (long(p, q) >= least) break; const mid: Point = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]; line = line.flatMap((v, i) => i === k ? [mid] : i === (k + 1) % line.length ? [] : [v]); }
  return line;
}
export type Layers = {
  /** How far it may reach each way from its middle, evenly round from +x towards +z. */ reach: ArrayLike<number>;
  /** Over the middle: its top, the ground, and how deep it goes. */ top: number; ground: number; deep: number;
  /** How high the whole rock is over the ground, when this is a piece of it: both have the same beds. */ whole: number;
  /** The side it broke from the rest of the rock, in its own frame. */ split?: readonly [number, number];
};
/** One of them is much the thickest: beds of one height would be a pile of plates. The lowest is no sheet that the sand hides. Where the beds of a rock `whole` metres high end, over the ground, from the lowest up. */
export function bedsOf(seed: number, whole: number): number[] {
  const n = whole < 0.35 ? 2 : hash(2, seed, 5) < 0.6 ? 3 : 4, main = Math.floor(hash(3, seed, 5) * n), thick = Array.from({ length: n }, (_, i) => (i === main ? 1.15 : i ? 0.45 : 0.8) + 0.55 * hash(i, seed, 7)), all = thick.reduce((a, b) => a + b, 0); let at = 0;
  return thick.map((v) => (at += v) / all * whole);
}
/** `triangles`: about so many. The attribute `hollow` is as `rockWork` has it. */
export function* layeredWork(seed: number, { reach, top, ground, deep, whole, split }: Layers, triangles: number): Generator<void, THREE.BufferGeometry> {
  const r = (k: number, s: number) => hash(k, seed, s), W = reach.length, far = (way: number) => { const at = ((way / (Math.PI * 2) * W) % W + W) % W, i = Math.floor(at); return reach[i % W] + (reach[(i + 1) % W] - reach[i % W]) * (at - i); };
  let wide = 0; for (let k = 0; k < W; k++) wide = Math.max(wide, reach[k]);
  let all: Point[] = [[-9 * wide, -9 * wide], [9 * wide, -9 * wide], [9 * wide, 9 * wide], [-9 * wide, 9 * wide]]; for (let k = 0; k < W; k++) all = clip(all, Math.cos(k / W * Math.PI * 2), Math.sin(k / W * Math.PI * 2), reach[k] - 0.012);
  const ends = bedsOf(seed, whole), tops = ends.map((v) => v + ground).filter((v, i) => i === 0 || v <= top + 1e-3), sides = 5 + Math.floor(2 * r(1, 11)), off = r(2, 11) * 6.2832, away = (way: number) => split ? Math.cos(way) * split[0] + Math.sin(way) * split[1] : -1;
  let lost = 1 + Math.floor(r(3, 11) * (ends.length - 1)); while (lost > 1 && whole - ends[lost - 1] < 0.3 * whole) lost--; // no mere sheet
  const side = r(4, 11) * 6.2832, how = 0.30 + 0.35 * r(5, 11), slope = 0.07 + 0.08 * r(6, 11), dip = [slope * Math.cos(6.2832 * r(7, 11)), slope * Math.sin(6.2832 * r(7, 11))]; // where the top broke off, and how it all lies: no boulder lies level. The whole stone leans that way, and its lower edge goes under the sand
  const sunk = 0.35 * wide * slope;
  const middle: boolean[] = [], pos: number[] = [], hollow: number[] = [], index: number[] = [], down = tops.map((v, b) => Math.max(2, Math.min(8, Math.round((v - (b ? tops[b - 1] : ground)) / 0.06)))), sheet = Math.max(28, Math.floor(triangles / 2 / down.reduce((a, n) => a + n + 6, 0)));
  for (const [b, high] of tops.entries()) {
    const inner = down[b] - 1, rows = down[b] + 7, low = b ? tops[b - 1] : ground, thick = high - low; let line = all; for (let k = 0; k < W; k++) { const x = Math.cos(k / W * Math.PI * 2), z = Math.sin(k / W * Math.PI * 2), more = -(dip[0] * x + dip[1] * z) * (high - ground); if (more > 0) line = clip(line, x, z, reach[k] - 0.012 - more); } // leaning, it stays within its outline
    for (let k = 0; k < sides; k++) { const way = off + (k + 0.7 * (r(k, 13) - 0.5)) / sides * Math.PI * 2; if (away(way) > 0.6) continue; line = clip(line, Math.cos(way), Math.sin(way), far(way) * (0.97 - 0.10 * r(k, 14) - (r(k * 7 + b, 15) < 0.55 ? 0.012 * r(k * 7 + b, 16) : 0.10 * r(k * 7 + b, 16)))); }
    if (b >= lost && away(side) < 0.6) { const more = side + 0.5 * (r(b, 17) - 0.5) * (b - lost); line = clip(line, Math.cos(more), Math.sin(more), far(side) * (how - 0.12 * (b - lost))); }
    if (wide > 0.6) for (let k = 0; k < 2; k++) { const way = 6.2832 * r(k + b * 5, 35); if (away(way) < 0.5) { let most = 0; for (const p of line) most = Math.max(most, p[0] * Math.cos(way) + p[1] * Math.sin(way)); line = clip(line, Math.cos(way), Math.sin(way), most - wide * (0.05 + 0.10 * r(k + b * 5, 36))); } } // the one or other corner has gone from this bed alone
    if (line.length < 3) continue; line = plain(line, 0.09 * wide + 0.05).flatMap((p, k, l) => { const q = l[(k + 1) % l.length], d = long(p, q), t = 0.3 + 0.4 * r(k + b * 11, 37), into = d < 0.45 * wide ? 0 : Math.min(0.09, 0.10 * d) * r(k + b * 11, 38); let mx = 0, mz = 0; for (const v of l) { mx += v[0] / l.length; mz += v[1] / l.length; }
      const x = p[0] + (q[0] - p[0]) * t, z = p[1] + (q[1] - p[1]) * t, e = into / (Math.hypot(mx - x, mz - z) || 1), side_ = away(Math.atan2(q[0] - p[0], p[1] - q[1])); return Math.abs(side_) > 0.9 && split || !into ? [p] : [p, [x + (mx - x) * e, z + (mz - z) * e] as Point]; }); // no break runs straight for a metre
    const n = line.length;
    let cx = 0, cz = 0; for (const p of line) { cx += p[0] / n; cz += p[1] / n; }
    // corners are off, and along each side pieces have broken away: flat bits, with a step from one to the next
    let round = 0; for (let k = 0; k < n; k++) round += long(line[k], line[(k + 1) % n]); const step = round / sheet, ring: { x: number; z: number; nx: number; nz: number; lean: number; edge: number }[] = [], leans = line.map((_, k) => b ? -0.16 + 0.42 * r(k + b * 9, 21) : 0.02 + 0.30 * r(k, 21));
    for (let k = 0; k < n; k++) {
      const p = line[k], q = line[(k + 1) % n], l = long(p, q), ux = (q[0] - p[0]) / l, uz = (q[1] - p[1]) / l, off0 = Math.min(0.28 * l, 0.03 + 0.12 * r(k + b * 9, 23)), off1 = Math.min(0.28 * l, 0.03 + 0.12 * r((k + 1) % n + b * 9, 23)), turned = (p[0] - cx) * uz - (p[1] - cz) * ux > 0 ? 1 : -1, nx = uz * turned, nz = -ux * turned, open = away(Math.atan2(nz, nx)) > 0.9;
      const many = Math.max(1, Math.round((l - off0 - off1) / step)); for (let i = 0; i <= many; i++) {
        const s = off0 + (l - off0 - off1) * i / many, cell = 0.20 + 0.10 * r(k, 25), c = s / cell, j = Math.floor(c), f = c - j, bit = (m: number, t: number) => r(m + k * 17 + b * 131, 27) ** 2 + 0.5 * (r(m + k * 17 + b * 131, 29) - 0.5) * (t - 0.5), rim = smooth(0.88, 1, f), back = (open ? 0.25 : 1) * Math.min(0.022, 0.16 * thick + 0.01) * Math.max(0, bit(j, f) * (1 - rim) + bit(j + 1, f - 1) * rim);
        ring.push({ x: p[0] + ux * s - nx * back, z: p[1] + uz * s - nz * back, nx, nz, lean: open ? 0.03 : leans[k], edge: 0.6 + 0.9 * r(j + k * 17 + b * 131, 31) });
      }
    }
    const M = ring.length, first = pos.length / 3, worn = Math.min(0.32 * thick, b === tops.length - 1 || b === lost - 1 ? 0.10 : 0.015 + 0.05 * r(b, 33));
    const lie = (x: number, z: number) => dip[0] * x + dip[1] * z, skin = (x: number, z: number) => 0.035 * Math.min(1, thick * 4) * (noise3(x * 3.1, b * 5.3, z * 3.1, seed + 41) - 0.5) + 0.012 * (noise3(x * 9, b * 3.7, z * 9, seed + 43) - 0.5);
    for (let j = 0; j < rows; j++, yield) for (const [i, p] of ring.entries()) {
      const e = Math.min(worn * p.edge, 0.4 * thick), to = Math.hypot(p.x - cx, p.z - cz) || 1, inward = (d: number): Point => { const t = Math.min(0.6, d / to); return [p.x + (cx - p.x) * t, p.z + (cz - p.z) * t]; }, tip = Math.min(0.12, Math.max(0, p.lean) * thick), under = Math.min(0.06, Math.max(0, -p.lean) * thick);
      let at: Point, y: number, h = 0;
      if (j < 3) { const t = [0, 0.45, 0.8][j], c = inward(tip + e); at = [cx + (c[0] - cx) * t, cz + (c[1] - cz) * t]; y = high; }
      else if (j === 3) { at = inward(tip + e); y = high; }
      else if (j === 4) { at = inward(tip + 0.3 * e); y = high - 0.3 * e; h = -0.5; }
      else if (j === 5) { at = inward(tip); y = high - e; h = -0.3; }
      else if (j < 6 + inner) { const t = (j - 5) / (inner + 1); at = inward((1 - t) * tip + t * t * under); y = high - e - (thick - e) * t; }
      else if (j === 6 + inner) { at = inward(b ? under : 0); y = b ? low + 0.012 : ground - deep * 0.3; h = b ? 0.5 : 0; } // the lowest has no rim that curls up out of the sand
      else { at = b ? inward(under + 0.14) : inward(0); y = b ? low - 0.015 : -deep; h = b ? 0.7 : 0; }
      let [x, z] = at; const last = j === rows - 1;
      if (j > 4 && !last) { const d = (p.lean === 0.03 ? 0.4 : 1) * Math.min(0.10, 0.03 + 0.25 * thick) * (Math.max(0, 0.22 - broken(x / 0.26, y / 0.15, z / 0.26, seed + 51 + b)) + 1.2 * Math.max(0, 0.18 - broken(x / 0.7, y / 0.4, z / 0.7, seed + 57 + b))); const o = Math.hypot(x - cx, z - cz) || 1, m = Math.min(d / o, 0.4); x += (cx - x) * m; z += (cz - z) * m; } // the face of a break: flat bits that tilt each their way. It lies in, never out
      const up = Math.max(0, y - ground); y += (last && !b ? 0 : lie(x, z) - sunk) + (j < 5 ? skin(x, z) : 0); x -= dip[0] * up; z -= dip[1] * up; pos.push(x, y, z); hollow.push(h); middle.push(j === 0);
      if (j) { const a = first + (j - 1) * M + i, c = first + (j - 1) * M + (i + 1) % M; if (j > 1) index.push(a, c, a + M); index.push(c, c + M, a + M); }
    }
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('hollow', new THREE.Float32BufferAttribute(hollow, 1)); g.setIndex(index); g.computeVertexNormals();
  const q = g.attributes.normal, one = new THREE.Vector3(); for (let i = 0; i < q.count; i++) if (middle[i]) { one.set(-dip[0], 1, -dip[1]).normalize(); q.setXYZ(i, one.x, one.y, one.z); } // the middle of a top is one point many times
  g.computeBoundingBox(); return g;
}
