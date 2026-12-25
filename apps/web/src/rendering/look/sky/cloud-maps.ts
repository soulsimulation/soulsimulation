// The picture the look's clouds are cut from (clouds.ts): made here, once, for a computer that draws them. It tiles.
import * as THREE from 'three';

/** Pixels along one side. */
export const CLOUD_MAP_SIZE = 256;
const hash = (x: number, y: number, s: number) => { let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };

/** Soft waves, `cells` of them along one side: gradient noise, about -0.7 to 0.7, laid on `out` times `amount`. */
function waves(out: Float32Array, size: number, cells: number, seed: number, amount: number) {
  const gx = new Float32Array(cells * cells), gy = new Float32Array(cells * cells), step = size / cells;
  for (let i = 0; i < gx.length; i++) { const a = hash(i % cells, (i / cells) | 0, seed) * Math.PI * 2; gx[i] = Math.cos(a); gy[i] = Math.sin(a); }
  for (let y = 0, o = 0; y < size; y++) { const v = y / step, j = v | 0, fy = v - j, j1 = (j + 1) % cells, wy = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
    for (let x = 0; x < size; x++, o++) { const u = x / step, i = u | 0, fx = u - i, i1 = (i + 1) % cells, wx = fx * fx * fx * (fx * (fx * 6 - 15) + 10), a = j * cells + i, b = j * cells + i1, c = j1 * cells + i, d = j1 * cells + i1;
      const top = gx[a] * fx + gy[a] * fy, right = gx[b] * (fx - 1) + gy[b] * fy, low = gx[c] * fx + gy[c] * (fy - 1), far = gx[d] * (fx - 1) + gy[d] * (fy - 1), p = top + (right - top) * wx;
      out[o] += amount * (p + (low + (far - low) * wx - p) * wy); } }
}
/** Round heaps, `cells` along one side: 1 in the middle of each, 0 between them, laid on `out` times `amount`. */
function heaps(out: Float32Array, size: number, cells: number, seed: number, amount: number) {
  const px = new Float32Array(cells * cells), py = new Float32Array(cells * cells), step = size / cells;
  for (let i = 0; i < px.length; i++) { px[i] = hash(i % cells, (i / cells) | 0, seed); py[i] = hash(i % cells, (i / cells) | 0, seed + 1); }
  for (let y = 0, o = 0; y < size; y++) { const v = (y + 0.5) / step, j = v | 0;
    for (let x = 0; x < size; x++, o++) { const u = (x + 0.5) / step, i = u | 0; let near = 4;
      for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) { const c = ((j + dj + cells) % cells) * cells + (i + di + cells) % cells, ax = i + di + px[c] - u, ay = j + dj + py[c] - v, q = ax * ax + ay * ay; if (q < near) near = q; }
      out[o] += amount * (1 - Math.min(1, Math.sqrt(near))); } }
}
/** Spreads a channel evenly over 0 to 1, so that "the highest fifth of it" is a fifth of the sky. */
function even(v: Float32Array): Float32Array {
  let lo = Infinity, hi = -Infinity; for (const x of v) { if (x < lo) lo = x; if (x > hi) hi = x; }
  const BINS = 2048, count = new Float64Array(BINS + 1), k = BINS / Math.max(1e-6, hi - lo);
  for (const x of v) count[Math.min(BINS - 1, ((x - lo) * k) | 0) + 1]++;
  for (let i = 1; i <= BINS; i++) count[i] += count[i - 1];
  for (let i = 0; i < v.length; i++) { const t = (v[i] - lo) * k, b = Math.min(BINS - 1, t | 0); v[i] = (count[b] + (count[b + 1] - count[b]) * (t - b)) / v.length; }
  return v;
}
/** r: heaped clouds, large and small heaps in one; g: the small heaps on their rims; b: wide waves; a: threads, for what is torn. */
export function cloudMap(size = CLOUD_MAP_SIZE): THREE.DataTexture {
  const n = size * size, r = new Float32Array(n), g = new Float32Array(n), b = new Float32Array(n), a = new Float32Array(n);
  waves(r, size, 4, 11, 1.1); waves(r, size, 8, 12, 0.5); heaps(r, size, 8, 21, 0.42); heaps(r, size, 17, 23, 0.16); heaps(r, size, 34, 25, 0.05);
  heaps(g, size, 9, 31, 0.6); heaps(g, size, 19, 33, 0.4); heaps(g, size, 40, 35, 0.25);
  waves(b, size, 3, 41, 1); waves(b, size, 7, 42, 0.5); waves(b, size, 15, 43, 0.25);
  waves(a, size, 9, 51, 1); waves(a, size, 19, 52, 0.6); waves(a, size, 39, 53, 0.4); waves(a, size, 80, 54, 0.25);
  const data = new Uint8Array(n * 4);
  [r, g, b, a].forEach((v, c) => { even(v); for (let i = 0; i < n; i++) data[i * 4 + c] = Math.round(v[i] * 255); });
  const t = new THREE.DataTexture(data, size, size, THREE.RGBAFormat);
  t.name = 'look: clouds'; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.anisotropy = 4; t.needsUpdate = true;
  return t;
}
