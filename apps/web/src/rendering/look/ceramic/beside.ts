/** The nearest place of another thing for each vertex of a shape (#9607): glaze gathers in the corner where a pane's seal
 *  meets the ceramic, and the ceramic alone does not know that there is a corner.
 *
 *  The place itself, not only how far it is: along a straight seal it is linear in the vertex, so between vertices a metre
 *  apart a pixel still finds its own distance, and the line of glaze has no beads (../ceramic/glaze.ts).
 *
 *  A generator in small pieces, as curvature.ts has it. The other thing is its points and those of its triangles' edges that
 *  are long: a swept seal has a metre between its rings. */
export type Points = { count: number; at: (i: number, out: Float64Array) => void; corners?: number; corner?: (i: number) => number };

/** Four numbers a vertex: the way to the nearest place, in metres, and 1 where they touch down to 0 from `reach` metres on. */
export function* beside(shape: Points, others: readonly Points[], reach: number): Generator<void, Float32Array> {
  const near = new Float32Array(4 * shape.count), a = new Float64Array(3), b = new Float64Array(3), long = reach / 8, step = reach / 2;
  if (!(reach > 0) || !others.some((o) => o.count)) return near;
  yield;
  // segments from a, along d (nothing: a point); each lies in every cell of one reach that a point of it, at least each half reach, falls in: a chain a cell
  const seg: number[] = [], chain: number[] = [], of: number[] = [];
  const total = others.reduce((n, o) => n + o.count, 0), slots = 1 << Math.ceil(Math.log2(4 * total + 2)), first = new Int32Array(slots);
  yield;
  const slot = (x: number, y: number, z: number) => (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1), cell = (x: number) => Math.floor(x / reach);
  const lay = (length: number) => {
    const s = seg.length / 6, parts = Math.ceil(length / step); seg.push(a[0], a[1], a[2], b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    for (let p = 0; p <= parts; p++) { const t = parts && p / parts, h = slot(cell(a[0] + t * (b[0] - a[0])), cell(a[1] + t * (b[1] - a[1])), cell(a[2] + t * (b[2] - a[2]))); chain.push(first[h]); of.push(s); first[h] = chain.length; }
  };
  for (const o of others) {
    for (let i = 0; i < o.count; i++) { o.at(i, a); b.set(a); lay(0); if (i % 256 === 255) yield; }
    if (o.corner) for (let c = 0; c + 2 < o.corners!; c += 3) {
      for (let k = 0; k < 3; k++) {
        const i = o.corner(c + k), j = o.corner(c + (k + 1) % 3); if (i > j) continue; // once from each side is enough
        o.at(i, a); o.at(j, b); const length = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); if (length > long && length < 64 * reach) lay(length);
      }
      if (c % 768 === 765) yield;
    }
  }
  const v = a, best = b;
  for (let i = 0; i < shape.count; i++) {
    shape.at(i, v); const x = cell(v[0]), y = cell(v[1]), z = cell(v[2]); let least = reach * reach;
    for (let p = x - 1; p <= x + 1; p++) for (let q = y - 1; q <= y + 1; q++) for (let r = z - 1; r <= z + 1; r++) for (let k = first[slot(p, q, r)]; k; k = chain[k - 1]) {
      const s = 6 * of[k - 1], dx = seg[s + 3], dy = seg[s + 4], dz = seg[s + 5]; let wx = seg[s] - v[0], wy = seg[s + 1] - v[1], wz = seg[s + 2] - v[2];
      const l = dx * dx + dy * dy + dz * dz;
      if (l) { const t = Math.min(1, Math.max(0, -(wx * dx + wy * dy + wz * dz) / l)); wx += t * dx; wy += t * dy; wz += t * dz; }
      const d = wx * wx + wy * wy + wz * wz; if (d < least) { least = d; best[0] = wx; best[1] = wy; best[2] = wz; }
    }
    if (least < reach * reach) { near.set(best, 4 * i); near[4 * i + 3] = 1 - Math.sqrt(least) / reach; }
    if (i % 32 === 31) yield;
  }
  return near;
}
