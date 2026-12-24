/** How near each vertex of a shape lies to another thing (#9607): glaze gathers in the corner where a pane's seal meets the
 *  ceramic, and the ceramic alone does not know that there is a corner. 1 where they touch, 0 from `reach` metres on.
 *
 *  A generator in small pieces, as curvature.ts has it. The other thing's points stand for it: they must lie closer
 *  together than `reach`, which a seal's do. */
export type Points = { count: number; at: (i: number, out: Float64Array) => void };

export function* beside(shape: Points, others: readonly Points[], reach: number): Generator<void, Float32Array> {
  const near = new Float32Array(shape.count), v = new Float64Array(3), total = others.reduce((n, o) => n + o.count, 0);
  if (!total || !(reach > 0)) return near;
  yield;
  // the others' points in cells of one reach, each cell a chain; a slot of `first` holds a point plus 1
  const p = new Float32Array(3 * total), chain = new Int32Array(total), slots = 1 << Math.ceil(Math.log2(2 * total + 2)), first = new Int32Array(slots);
  yield;
  const slot = (x: number, y: number, z: number) => (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1), cell = (x: number) => Math.floor(x / reach);
  let n = 0;
  for (const o of others) for (let i = 0; i < o.count; i++, n++) {
    o.at(i, v); p.set(v, 3 * n); const s = slot(cell(v[0]), cell(v[1]), cell(v[2])); chain[n] = first[s]; first[s] = n + 1; if (n % 512 === 511) yield;
  }
  for (let i = 0; i < shape.count; i++) {
    shape.at(i, v); const x = cell(v[0]), y = cell(v[1]), z = cell(v[2]); let least = reach * reach;
    for (let a = x - 1; a <= x + 1; a++) for (let b = y - 1; b <= y + 1; b++) for (let c = z - 1; c <= z + 1; c++) for (let k = first[slot(a, b, c)]; k; k = chain[k - 1]) {
      const q = 3 * k - 3, d = (p[q] - v[0]) ** 2 + (p[q + 1] - v[1]) ** 2 + (p[q + 2] - v[2]) ** 2; if (d < least) least = d;
    }
    near[i] = 1 - Math.sqrt(least) / reach; if (i % 32 === 31) yield;
  }
  return near;
}
