/** The nearest place of another thing for each vertex of a shape (#9607): glaze gathers in the corner where a pane's seal
 *  meets the ceramic, and the ceramic alone does not know that there is a corner.
 *
 *  The place itself, not only how far it is: along a straight seal it is linear in the vertex, so between vertices a metre
 *  apart a pixel still finds its own distance, and the line of glaze has no beads (../ceramic/glaze.ts).
 *
 *  A generator in small pieces, as curvature.ts has it. The other thing is its points and those of its triangles' edges that
 *  are long: a swept seal has a metre between its rings. */
export type Points = { count: number; at: (i: number, out: Float64Array) => void; corners?: number; corner?: (i: number) => number };

/** A list of numbers that grows by a half in one copy of bytes: a plain array of a million takes a whole picture's time now and then. */
class Grown<A extends Float64Array | Int32Array> {
  length = 0; list: A; private make: (n: number) => A;
  constructor(make: (n: number) => A, start: number) { this.make = make; this.list = make(start); }
  room(more: number) { if (this.length + more > this.list.length) { const wider = this.make(Math.ceil(1.5 * (this.length + more))); wider.set(this.list); this.list = wider; } }
}
/** The cell itself and those around it, three numbers each, those that share a side first.
 *  A cell is one reach wide: on 1.1 million vertices looking into finer ones cost more than the points it spared. */
const STEPS = [-1, 0, 1], AROUND = Float64Array.from(STEPS.flatMap((x) => STEPS.flatMap((y) => STEPS.map((z) => [x, y, z]))).sort((a, b) => Math.hypot(...a) - Math.hypot(...b)).flat());

/** Four numbers a vertex: the way to the nearest place, in metres, and 1 where they touch down to 0 from `reach` metres on.
 *  A shape with triangles looks no farther from a vertex than its longest edge and a bit: a point in a triangle that close to the other thing
 *  has corners no farther than that, and the glaze asks for no more. A finer shape so takes less work a vertex. */
export function* beside(shape: Points, others: readonly Points[], reach: number): Generator<void, Float32Array> {
  const near = new Float32Array(4 * shape.count), a = new Float64Array(3), b = new Float64Array(3), long = reach / 8, bit = reach / 6, step = reach / 2;
  if (!(reach > 0) || !others.some((o) => o.count)) return near;
  yield;
  // segments from a, along d (nothing: a point); each lies in every cell that a point of it, at least each half cell, falls in: a chain a cell
  const total = others.reduce((n, o) => n + o.count, 0), seg = new Grown((n) => new Float64Array(n), 12 * total), chain = new Grown((n) => new Int32Array(n), 6 * total); // of a chain: the next, and its segment
  const slots = 1 << Math.ceil(Math.log2(4 * total + 2)), first = new Int32Array(slots);
  yield;
  const slot = (x: number, y: number, z: number) => (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1), cell = (x: number) => Math.floor(x / reach);
  const lay = (length: number) => {
    const s = seg.length, parts = Math.ceil(length / step); seg.room(6); chain.room(2 * parts + 2); const { list } = seg, links = chain.list; seg.length += 6;
    for (let k = 0; k < 3; k++) { list[s + k] = a[k]; list[s + 3 + k] = b[k] - a[k]; }
    for (let p = 0; p <= parts; p++) { const t = parts && p / parts, h = slot(cell(a[0] + t * (b[0] - a[0])), cell(a[1] + t * (b[1] - a[1])), cell(a[2] + t * (b[2] - a[2]))); const c = chain.length; links[c] = first[h]; links[c + 1] = s; chain.length += 2; first[h] = c + 1; }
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
  const own = new Float32Array(shape.count).fill(shape.corner ? 0 : reach * reach); // the longest edge at a vertex, squared
  yield;
  if (shape.corner) for (let c = 0; c + 2 < shape.corners!; c += 3) {
    for (let k = 0; k < 3; k++) {
      const i = shape.corner(c + k), j = shape.corner(c + (k + 1) % 3); shape.at(i, a); shape.at(j, b); const x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2], l = x * x + y * y + z * z;
      if (l > own[i]) own[i] = l; if (l > own[j]) own[j] = l;
    }
    if (c % 768 === 765) yield;
  }
  const v = a, best = b, segs = seg.list, links = chain.list, off = (x: number, c: number, d: number) => d < 0 ? x - c * reach : d > 0 ? (c + 1) * reach - x : 0;
  let least = 0, last = 0, found = 0; // the segment found last: a vertex' neighbour mostly has the same or one beside it, and most cells need no look
  const meet = (s: number) => {
    const dx = segs[s + 3], dy = segs[s + 4], dz = segs[s + 5], l = dx * dx + dy * dy + dz * dz; let wx = segs[s] - v[0], wy = segs[s + 1] - v[1], wz = segs[s + 2] - v[2];
    if (l) { const t = Math.min(1, Math.max(0, -(wx * dx + wy * dy + wz * dz) / l)); wx += t * dx; wy += t * dy; wz += t * dz; }
    const d = wx * wx + wy * wy + wz * wz; if (d < least) { least = d; found = s; best[0] = wx; best[1] = wy; best[2] = wz; }
  };
  for (let i = 0; i < shape.count; i++) {
    shape.at(i, v); const x = cell(v[0]), y = cell(v[1]), z = cell(v[2]); const most = Math.min(reach, Math.sqrt(own[i]) + bit) ** 2; least = most; meet(last);
    let far = Math.sqrt(least) + step / 2; far *= far; // a segment is found by a point of it up to half a step from its nearest
    for (let c = 0; c < AROUND.length; c += 3) {
      const p = AROUND[c], q = AROUND[c + 1], r = AROUND[c + 2], ox = off(v[0], x, p), oy = off(v[1], y, q), oz = off(v[2], z, r); if (ox * ox + oy * oy + oz * oz >= far) continue;
      let k = first[slot(x + p, y + q, z + r)]; if (!k) continue;
      for (; k; k = links[k - 1]) meet(links[k]);
      far = Math.sqrt(least) + step / 2; far *= far;
    }
    if (least < most) { near.set(best, 4 * i); near[4 * i + 3] = 1 - Math.sqrt(least) / reach; last = found; }
    if (i % 32 === 31) yield;
  }
  return near;
}

const FULL = 32767;
/** Of four 16-bit numbers the last at a place that touches: a shape without the attribute reads 1. */
const TOUCH = 0.99;
/** `beside` in 16 bits, turned into the shape's own axes (`turn`, by columns) and measured by its shortest (BESIDE, glaze.ts): by a longer
 *  one a way along the shortest would not fit. Where `into` has something nearer it stays. */
export function* written(shape: Points, others: readonly Points[], reach: number, t: ArrayLike<number>, into?: Int16Array): Generator<void, Int16Array> {
  const found = yield* beside(shape, others, reach), out = into ?? new Int16Array(found.length);
  yield;
  for (let i = 0; i < found.length; i += 4) {
    const w = Math.round(FULL * TOUCH * found[i + 3]);
    if (w > out[i + 3]) { for (let k = 0; k < 3; k++) out[i + k] = Math.round(FULL * Math.min(1, Math.max(-1, t[k] * found[i] + t[k + 3] * found[i + 1] + t[k + 6] * found[i + 2]))); out[i + 3] = w; }
    if (i % 8192 === 8188) yield;
  }
  return out;
}

/** The same work for a worker (beside.worker.ts): plain arrays, copied a little at a time. */
export type Plain = { at: Float32Array; index: Uint32Array };
export type Ask = { id: number; shape: Plain; others: Plain[]; reach: number; turn: number[]; into?: Int16Array };
export function* copied({ count, at, corners = 0, corner }: Points): Generator<void, Plain> {
  const out = new Float32Array(3 * count), p = new Float64Array(3); yield;
  const index = new Uint32Array(corner ? corners : 0); yield;
  for (let i = 0; i < count; i++) { at(i, p); out.set(p, 3 * i); if (i % 2048 === 2047) yield; }
  for (let i = 0; i < index.length; i++) { index[i] = corner!(i); if (i % 16384 === 16383) yield; }
  return { at: out, index };
}
const points = ({ at, index }: Plain): Points => ({ count: at.length / 3, corners: index.length, corner: (i) => index[i], at: (i, out) => { out[0] = at[3 * i]; out[1] = at[3 * i + 1]; out[2] = at[3 * i + 2]; } });
export function answered({ shape, others, reach, turn, into }: Ask): Int16Array {
  const work = written(points(shape), others.map(points), reach, turn, into); for (;;) { const now = work.next(); if (now.done) return now.value; }
}
