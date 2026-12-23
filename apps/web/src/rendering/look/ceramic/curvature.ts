/** How sharply a surface bends at each vertex, worked out from whatever shape is loaded (#9607): thin glaze breaks to the
 *  clay on what stands out (above 0) and pools in what goes in (below 0).
 *
 *  Pure arithmetic in small pieces: a generator that yields after at most some 25,000 array elements (well under a
 *  millisecond), however large the shape, so `sliced` can fit it between frames. No loop over a whole shape runs through,
 *  and no built-in one either (sort, fill, slice): the test counts. Vertices at one place are one (a seam of a map, a hard
 *  edge); the normals are worked out here, so an asset's own do not matter; and the result is averaged over about
 *  `reaches` metres, so neither does the size of its triangles: a short reach finds rims and lips, a long one the crook
 *  where two limbs meet. */
export type CurvatureInput = {
  vertices: number;
  /** World position (metres) of vertex i. */
  at: (i: number, out: Float64Array) => void;
  triangles: number;
  /** Vertex of corner i, three to a triangle. */
  corner: (i: number) => number;
};
/** What water carries off: how much of it lies at a vertex, from its bend over the first reach, and after how many metres of
 *  running down 1/e of it is left. */
export type Run = { source: (bend: number) => number; metres: number };

/** Runs a generator for about `ms` at a time; true once it is done, and then `value` is its result. */
export function sliced<T>(work: Generator<void, T>) {
  const step = (ms = Infinity): boolean => {
    const until = ms === Infinity ? Infinity : performance.now() + ms;
    do { const now = work.next(); if (now.done) { step.value = now.value; return true; } } while (until === Infinity || performance.now() < until);
    return false;
  };
  step.value = null as T | null;
  return step;
}

/** For each vertex one number a reach (1/m), and with `water` one more: what water brought there, 0 to 1. */
export function* bends({ vertices, at, triangles, corner }: CurvatureInput, reaches: readonly number[], water?: Run): Generator<void, Float32Array> {
  const wide = reaches.length + (water ? 1 : 0), values = new Float32Array(vertices * wide);
  yield; // between large arrays too: the browser clears each one
  // one number per place; a slot of the table holds it plus 1, 0 is empty
  const place = new Int32Array(vertices), p = new Float64Array(vertices * 3), v = new Float64Array(3);
  yield;
  const slots = 1 << Math.ceil(Math.log2(vertices * 2 + 2)), table = new Int32Array(slots);
  yield;
  const grid = new Int32Array(vertices * 3);
  yield;
  let n = 0;
  for (let i = 0; i < vertices; i++) {
    at(i, v); const x = Math.round(v[0] * 1000), y = Math.round(v[1] * 1000), z = Math.round(v[2] * 1000); // to the millimetre
    let h = (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1), k = table[h] - 1;
    while (k >= 0 && (grid[3 * k] !== x || grid[3 * k + 1] !== y || grid[3 * k + 2] !== z)) { h = (h + 1) & (slots - 1); k = table[h] - 1; }
    if (k < 0) { k = n++; table[h] = n; const a = 3 * k; grid[a] = x; grid[a + 1] = y; grid[a + 2] = z; p[a] = v[0]; p[a + 1] = v[1]; p[a + 2] = v[2]; }
    place[i] = k; if (i % 512 === 511) yield;
  }
  yield;
  const normal = new Float64Array(n * 3);
  yield;
  const from = new Int32Array(triangles * 3);
  yield;
  const to = new Int32Array(triangles * 3);
  yield;
  let edges = 0, length = 0;
  for (let t = 0; t < triangles; t++) {
    if (t % 128 === 127) yield;
    const i = place[corner(3 * t)], j = place[corner(3 * t + 1)], k = place[corner(3 * t + 2)];
    if (i === j || j === k || k === i) continue;
    const a = 3 * i, b = 3 * j, c = 3 * k, px = p[a], py = p[a + 1], pz = p[a + 2];
    const ux = p[b] - px, uy = p[b + 1] - py, uz = p[b + 2] - pz, wx = p[c] - px, wy = p[c + 1] - py, wz = p[c + 2] - pz;
    const x = uy * wz - uz * wy, y = uz * wx - ux * wz, z = ux * wy - uy * wx;
    normal[a] += x; normal[a + 1] += y; normal[a + 2] += z; normal[b] += x; normal[b + 1] += y; normal[b + 2] += z; normal[c] += x; normal[c + 1] += y; normal[c + 2] += z;
    from[edges] = i; to[edges++] = j; from[edges] = j; to[edges++] = k; from[edges] = k; to[edges++] = i;
    length += Math.hypot(ux, uy, uz);
  }
  if (!edges) return values;
  for (let a = 0; a < 3 * n; a += 3) { const l = Math.hypot(normal[a], normal[a + 1], normal[a + 2]) || 1; normal[a] /= l; normal[a + 1] /= l; normal[a + 2] /= l; if (a % 3072 === 3069) yield; }
  // along an edge the normal turns by this much a metre; the mean over a vertex's edges is its mean curvature
  let now = new Float32Array(n), next = new Float32Array(n); const weight = new Float32Array(n);
  yield;
  for (let e = 0; e < edges; e++) {
    const i = from[e], j = to[e], a = 3 * i, b = 3 * j, x = p[b] - p[a], y = p[b + 1] - p[a + 1], z = p[b + 2] - p[a + 2];
    const bend = ((normal[b] - normal[a]) * x + (normal[b + 1] - normal[a + 1]) * y + (normal[b + 2] - normal[a + 2]) * z) / Math.max(1e-8, x * x + y * y + z * z);
    now[i] += bend; now[j] += bend; weight[i]++; weight[j]++; if (e % 256 === 255) yield;
  }
  for (let k = 0; k < n; k++) { if (weight[k]) now[k] /= weight[k]; if (k % 4096 === 4095) yield; }
  // k rounds over the neighbours reach about sqrt(k) edges
  const edge = length / (edges / 3), order = reaches.map((reach, r) => ({ r, rounds: Math.max(1, Math.min(90, Math.round((reach / edge) ** 2))) })).sort((x, y) => x.rounds - y.rounds);
  let round = 0;
  for (const { r, rounds } of order) {
    for (; round < rounds; round++) {
      for (let k = 0; k < n; k++) { next[k] = 0; if (k % 4096 === 4095) yield; }
      for (let e = 0; e < edges; e++) { const i = from[e], j = to[e]; next[i] += now[j]; next[j] += now[i]; if (e % 1024 === 1023) yield; }
      for (let k = 0; k < n; k++) { next[k] = weight[k] ? 0.5 * now[k] + 0.5 * next[k] / weight[k] : 0; if (k % 2048 === 2047) yield; }
      [now, next] = [next, now];
    }
    for (let i = 0; i < vertices; i++) { values[i * wide + r] = now[place[i]]; if (i % 2048 === 2047) yield; }
    if (r || !water) continue;
    const carried = yield* drawn(n, p, from, to, edges, now, water);
    for (let i = 0; i < vertices; i++) { values[i * wide + reaches.length] = carried[place[i]]; if (i % 2048 === 2047) yield; }
  }
  return values;
}

/** From the highest place down, each hands on what it has to its neighbours below, by the steepest way. */
function* drawn(n: number, p: Float64Array, from: Int32Array, to: Int32Array, edges: number, bend: Float32Array, water: Run): Generator<void, Float32Array> {
  // each place's neighbours, one after another in `side`
  const first = new Int32Array(n + 1), at = new Int32Array(n), carried = new Float32Array(n);
  yield;
  const side = new Int32Array(edges * 2);
  yield;
  for (let e = 0; e < edges; e++) { first[from[e] + 1]++; first[to[e] + 1]++; if (e % 1024 === 1023) yield; }
  let high = -Infinity, low = Infinity;
  for (let k = 0; k < n; k++) { first[k + 1] += first[k]; at[k] = first[k]; carried[k] = water.source(bend[k]); const y = p[3 * k + 1]; if (y > high) high = y; if (y < low) low = y; if (k % 2048 === 2047) yield; }
  for (let e = 0; e < edges; e++) { const i = from[e], j = to[e]; side[at[i]++] = j; side[at[j]++] = i; if (e % 1024 === 1023) yield; }
  // by height, in two rounds of 2048 buckets: a four-millionth of the whole height is one step
  const BITS = 11, MASK = (1 << BITS) - 1, scale = ((1 << (2 * BITS)) - 1) / Math.max(1e-9, high - low), below = (k: number) => Math.floor((high - p[3 * k + 1]) * scale);
  let order = new Int32Array(n), sorted = new Int32Array(n);
  yield;
  for (let k = 0; k < n; k++) { order[k] = k; if (k % 4096 === 4095) yield; }
  for (const shift of [0, BITS]) {
    const start = new Int32Array(MASK + 2);
    for (let o = 0; o < n; o++) { start[((below(order[o]) >> shift) & MASK) + 1]++; if (o % 2048 === 2047) yield; }
    for (let b = 0; b < MASK; b++) start[b + 1] += start[b];
    for (let o = 0; o < n; o++) { const k = order[o]; sorted[start[(below(k) >> shift) & MASK]++] = k; if (o % 2048 === 2047) yield; }
    [order, sorted] = [sorted, order];
  }
  for (let o = 0; o < n; o++) {
    if (o % 64 === 63) yield;
    const k = order[o]; if (carried[k] < 0.01) continue;
    const x = p[3 * k], y = p[3 * k + 1], z = p[3 * k + 2], end = first[k + 1];
    let best = 0;
    for (let s = first[k]; s < end; s++) { const j = 3 * side[s], drop = y - p[j + 1]; if (drop > 0) best = Math.max(best, drop / Math.hypot(p[j] - x, drop, p[j + 2] - z)); }
    for (let s = first[k]; s < end; s++) {
      const j = side[s], drop = y - p[3 * j + 1]; if (drop <= 0) continue;
      const far = Math.hypot(p[3 * j] - x, drop, p[3 * j + 2] - z), steep = drop / far;
      carried[j] = Math.max(carried[j], carried[k] * Math.exp(-far / water.metres) * (steep / best) ** 4 * Math.min(1, 3 * steep));
    }
  }
  return carried;
}

/** Half of what the shader reads for a rim and for a hollow lies at this bend (1/m; 2 is a rod of 25 cm radius). */
const HALF = [2, 0.6];
export const squash = (bend: number, of: 0 | 1) => bend / (Math.abs(bend) + HALF[of]);
/** Four signed bytes a vertex: rim, hollow, rust, and how near what holds the panes is (`beside`, 0 to 126: 127 is what a shape without it reads). */
export function* packed(input: CurvatureInput, reaches: readonly [rims: number, hollows: number], water: Run, beside?: Generator<void, Float32Array>): Generator<void, Int8Array> {
  const from = yield* bends(input, reaches, water), near = beside && (yield* beside), n = input.vertices, values = new Int8Array(4 * n);
  yield;
  for (let i = 0; i < n; i++) { const a = 3 * i, b = 4 * i; values[b] = Math.round(127 * squash(from[a], 0)); values[b + 1] = Math.round(127 * squash(from[a + 1], 1)); values[b + 2] = Math.round(127 * from[a + 2]); if (near) values[b + 3] = Math.round(126 * near[i]); if (i % 2048 === 2047) yield; }
  return values;
}
