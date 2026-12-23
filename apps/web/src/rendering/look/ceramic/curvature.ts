/** How sharply a surface bends at each vertex, worked out from whatever shape is loaded (#9607): thin glaze breaks to the
 *  clay on what stands out (above 0) and pools in what goes in (below 0).
 *
 *  Pure arithmetic, a slice at a time: `step(ms)` until it returns true, then `values` (1/m; for each vertex one number a reach,
 *  and with a `run` one more: what water brought there, 0 to 1). Vertices at one
 *  place are one (a seam of a map, a hard edge); the normals are worked out here, so an asset's own do not matter; and
 *  the result is averaged over about `reaches` metres, so neither does the size of its triangles: a short reach finds rims
 *  and lips, a long one the crook where two limbs meet. */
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
export class Curvature {
  readonly values: Float32Array;
  private readonly work: Generator<void, void>;
  constructor(input: CurvatureInput, reaches: readonly number[], run?: Run) { this.values = new Float32Array(input.vertices * (reaches.length + (run ? 1 : 0))); this.work = this.run(input, reaches, run); }
  step(ms = Infinity): boolean {
    const until = ms === Infinity ? Infinity : performance.now() + ms;
    do if (this.work.next().done) return true; while (performance.now() < until);
    return false;
  }
  private *run({ vertices, at, triangles, corner }: CurvatureInput, reaches: readonly number[], water?: Run): Generator<void, void> {
    const wide = reaches.length + (water ? 1 : 0);
    // one number per place
    const place = new Int32Array(vertices), p = new Float64Array(vertices * 3), v = new Float64Array(3);
    const slots = 1 << Math.ceil(Math.log2(vertices * 2 + 2)), table = new Int32Array(slots).fill(-1), grid = new Int32Array(vertices * 3), g = [0, 0, 0];
    let n = 0;
    for (let i = 0; i < vertices; i++) {
      at(i, v); for (let c = 0; c < 3; c++) g[c] = Math.round(v[c] * 1000); // to the millimetre
      let h = (Math.imul(g[0], 73856093) ^ Math.imul(g[1], 19349663) ^ Math.imul(g[2], 83492791)) & (slots - 1), k = table[h];
      while (k >= 0 && (grid[3 * k] !== g[0] || grid[3 * k + 1] !== g[1] || grid[3 * k + 2] !== g[2])) { h = (h + 1) & (slots - 1); k = table[h]; }
      if (k < 0) { table[h] = k = n++; grid.set(g, 3 * k); p.set(v, 3 * k); }
      place[i] = k; if (i % 4096 === 4095) yield;
    }
    const normal = new Float64Array(n * 3), from = new Int32Array(triangles * 3), to = new Int32Array(triangles * 3);
    let edges = 0, length = 0;
    for (let t = 0; t < triangles; t++) {
      const a = place[corner(3 * t)], b = place[corner(3 * t + 1)], c = place[corner(3 * t + 2)];
      if (a === b || b === c || c === a) continue;
      const ux = p[3 * b] - p[3 * a], uy = p[3 * b + 1] - p[3 * a + 1], uz = p[3 * b + 2] - p[3 * a + 2], wx = p[3 * c] - p[3 * a], wy = p[3 * c + 1] - p[3 * a + 1], wz = p[3 * c + 2] - p[3 * a + 2];
      const x = uy * wz - uz * wy, y = uz * wx - ux * wz, z = ux * wy - uy * wx;
      for (const k of [a, b, c]) { normal[3 * k] += x; normal[3 * k + 1] += y; normal[3 * k + 2] += z; }
      for (const [i, j] of [[a, b], [b, c], [c, a]]) { from[edges] = i; to[edges++] = j; }
      length += Math.hypot(ux, uy, uz); if (t % 2048 === 2047) yield;
    }
    if (!edges) return;
    for (let k = 0; k < n; k++) { const l = Math.hypot(normal[3 * k], normal[3 * k + 1], normal[3 * k + 2]) || 1; normal[3 * k] /= l; normal[3 * k + 1] /= l; normal[3 * k + 2] /= l; }
    yield;
    // along an edge the normal turns by this much a metre; the mean over a vertex's edges is its mean curvature
    let now = new Float32Array(n), next = new Float32Array(n); const weight = new Float32Array(n);
    for (let e = 0; e < edges; e++) {
      const i = from[e], j = to[e], x = p[3 * j] - p[3 * i], y = p[3 * j + 1] - p[3 * i + 1], z = p[3 * j + 2] - p[3 * i + 2];
      const bend = ((normal[3 * j] - normal[3 * i]) * x + (normal[3 * j + 1] - normal[3 * i + 1]) * y + (normal[3 * j + 2] - normal[3 * i + 2]) * z) / Math.max(1e-8, x * x + y * y + z * z);
      now[i] += bend; now[j] += bend; weight[i]++; weight[j]++; if (e % 8192 === 8191) yield;
    }
    for (let k = 0; k < n; k++) if (weight[k]) now[k] /= weight[k];
    // k rounds over the neighbours reach about sqrt(k) edges
    const edge = length / (edges / 3), order = reaches.map((reach, r) => ({ r, rounds: Math.max(1, Math.min(90, Math.round((reach / edge) ** 2))) })).sort((x, y) => x.rounds - y.rounds);
    let round = 0;
    for (const { r, rounds } of order) {
      for (; round < rounds; round++) {
        next.fill(0);
        for (let e = 0; e < edges; e++) { next[from[e]] += now[to[e]]; next[to[e]] += now[from[e]]; if (e % 65536 === 65535) yield; }
        for (let k = 0; k < n; k++) next[k] = weight[k] ? 0.5 * now[k] + 0.5 * next[k] / weight[k] : 0;
        [now, next] = [next, now]; yield;
      }
      for (let i = 0; i < vertices; i++) this.values[i * wide + r] = now[place[i]];
      if (r || !water) continue;
      // from the highest place down, each hands on what it has to its neighbours below, by the steepest way
      const first = new Int32Array(n + 1), side = new Int32Array(edges * 2), carried = new Float32Array(n), order = new Uint32Array(n);
      for (let e = 0; e < edges; e++) { first[from[e] + 1]++; first[to[e] + 1]++; }
      for (let k = 0; k < n; k++) { first[k + 1] += first[k]; order[k] = k; carried[k] = water.source(now[k]); }
      const fill = first.slice(0, n); for (let e = 0; e < edges; e++) { side[fill[from[e]]++] = to[e]; side[fill[to[e]]++] = from[e]; }
      yield; order.sort((a, b) => p[3 * b + 1] - p[3 * a + 1] || a - b); yield;
      for (let o = 0; o < n; o++) {
        const k = order[o]; if (carried[k] < 0.01) continue;
        const way = (s: number) => { const j = side[s], drop = p[3 * k + 1] - p[3 * j + 1]; return drop > 0 ? drop / Math.hypot(p[3 * j] - p[3 * k], drop, p[3 * j + 2] - p[3 * k + 2]) : 0; };
        let best = 0; for (let s = first[k]; s < first[k + 1]; s++) best = Math.max(best, way(s));
        for (let s = first[k]; s < first[k + 1]; s++) {
          const steep = way(s); if (!steep) continue;
          const j = side[s], far = (p[3 * k + 1] - p[3 * j + 1]) / steep; carried[j] = Math.max(carried[j], carried[k] * Math.exp(-far / water.metres) * (steep / best) ** 4 * Math.min(1, 3 * steep));
        }
        if (o % 8192 === 8191) yield;
      }
      for (let i = 0; i < vertices; i++) this.values[i * wide + reaches.length] = carried[place[i]];
      yield;
    }
  }
}
