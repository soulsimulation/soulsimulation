/** The nearest place of another thing for each vertex of a shape (#9607): glaze gathers in the corner where a pane's seal
 *  meets the ceramic, and the ceramic alone does not know that there is a corner.
 *
 *  The place itself, not only how far it is: along a straight seal it is linear in the vertex, so between vertices a metre
 *  apart a pixel still finds its own distance, and the line of glaze has no beads (../ceramic/glaze.ts).
 *
 *  A generator in small pieces, as curvature.ts has it. The other thing is its faces: a strip five centimetres
 *  wide under the ceramic is as near in its middle as at its edges, and with the edges alone neighbours chose one or the other, a bite in the line each. */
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

const FACE = 15; // numbers a face
/** Four numbers a vertex: the way to the nearest place, in metres, and 1 where they touch down to 0 from `reach` metres on.
 *  A shape with triangles looks no farther from a vertex than its longest edge and a bit: a point in a triangle that close to the other thing
 *  has corners no farther than that, and the glaze asks for no more. A finer shape so takes less work a vertex. */
export function* beside(shape: Points, others: readonly Points[], reach: number): Generator<void, Float32Array> {
  const near = new Float32Array(4 * shape.count), a = new Float64Array(3), b = new Float64Array(3), e = new Float64Array(3), bit = reach / 6, step = reach / 2, slack = 0.6 * step;
  if (!(reach > 0) || !others.some((o) => o.count)) return near;
  yield;
  // faces: a corner, the two sides from it, the normal, and what a point's place on it is worked out with (a point alone: all nothing); each lies in every
  // cell that a point of it falls in, looked at every half cell: a chain a cell. No place on it is farther than `slack` from such a point.
  const total = others.reduce((n, o) => n + (o.corners ? o.corners / 3 : o.count), 0), seg = new Grown((n) => new Float64Array(n), FACE * total), chain = new Grown((n) => new Int32Array(n), 4 * total); // of a chain: the next, and its face
  const slots = 1 << Math.ceil(Math.log2(4 * total + 2)), first = new Int32Array(slots);
  yield;
  const slot = (x: number, y: number, z: number) => (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1), cell = (x: number) => Math.floor(x / reach);
  const lay = (length: number) => {
    const s = seg.length, parts = Math.ceil(length / step); seg.room(FACE); chain.room((parts + 1) * (parts + 2)); const { list } = seg, links = chain.list; seg.length += FACE;
    let uu = 0, uv = 0, vv = 0; for (let k = 0; k < 3; k++) { const u = b[k] - a[k], v = e[k] - a[k]; list[s + k] = a[k]; list[s + 3 + k] = u; list[s + 6 + k] = v; uu += u * u; uv += u * v; vv += v * v; }
    const flat = uu * vv - uv * uv; if (flat > 1e-9 * uu * vv) { const n = 1 / Math.sqrt(flat); for (let k = 0; k < 3; k++) { const l = (k + 1) % 3, m = (k + 2) % 3; list[s + 9 + k] = n * (list[s + 3 + l] * list[s + 6 + m] - list[s + 3 + m] * list[s + 6 + l]); } list[s + 12] = uu / flat; list[s + 13] = uv / flat; list[s + 14] = vv / flat; } // else a line or a point: its sides alone
    let before = -1; for (let p = 0; p <= parts; p++) for (let q = 0; q <= parts - p; q++) {
      const t = parts && p / parts, r = parts && q / parts, h = slot(cell(a[0] + t * list[s + 3] + r * list[s + 6]), cell(a[1] + t * list[s + 4] + r * list[s + 7]), cell(a[2] + t * list[s + 5] + r * list[s + 8]));
      if (h === before || (first[h] && links[first[h]] === s)) continue; before = h; const c = chain.length; links[c] = first[h]; links[c + 1] = s; chain.length += 2; first[h] = c + 1;
    }
  };
  for (const o of others) {
    if (!o.corners) for (let i = 0; i < o.count; i++) { o.at(i, a); b.set(a); e.set(a); lay(0); if (i % 256 === 255) yield; }
    else for (let c = 0; c + 2 < o.corners; c += 3) {
      o.at(o.corner!(c), a); o.at(o.corner!(c + 1), b); o.at(o.corner!(c + 2), e);
      const length = Math.max(Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]), Math.hypot(e[0] - a[0], e[1] - a[1], e[2] - a[2]), Math.hypot(e[0] - b[0], e[1] - b[1], e[2] - b[2])); if (length < 64 * reach) lay(length);
      if (c % 768 === 765) yield;
    }
  }
  if (!seg.length) return near; // every face too long to lay: without one the search would begin at the world's origin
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
  let least = 0, last = 0, found = 0; // the face found last: a vertex' neighbour mostly has the same or one beside it, and most cells need no look
  const side = (s: number, wx: number, wy: number, wz: number, dx: number, dy: number, dz: number) => { // w: from the point to the side's start
    const l = dx * dx + dy * dy + dz * dz; if (l) { const t = Math.min(1, Math.max(0, -(wx * dx + wy * dy + wz * dz) / l)); wx += t * dx; wy += t * dy; wz += t * dz; }
    const d = wx * wx + wy * wy + wz * wz; if (d < least) { least = d; found = s; best[0] = wx; best[1] = wy; best[2] = wz; }
  };
  const meet = (s: number) => {
    const wx = segs[s] - v[0], wy = segs[s + 1] - v[1], wz = segs[s + 2] - v[2], nx = segs[s + 9], ny = segs[s + 10], nz = segs[s + 11], h = wx * nx + wy * ny + wz * nz; if (h * h >= least) return; // its plane is farther already
    const ux = segs[s + 3], uy = segs[s + 4], uz = segs[s + 5], tx = segs[s + 6], ty = segs[s + 7], tz = segs[s + 8], wu = -(wx * ux + wy * uy + wz * uz), wv = -(wx * tx + wy * ty + wz * tz), p = segs[s + 14] * wu - segs[s + 13] * wv, q = segs[s + 12] * wv - segs[s + 13] * wu;
    if (segs[s + 14] && p >= 0 && q >= 0 && p + q <= 1) { least = h * h; found = s; best[0] = h * nx; best[1] = h * ny; best[2] = h * nz; return; }
    side(s, wx, wy, wz, ux, uy, uz); side(s, wx, wy, wz, tx, ty, tz); side(s, wx + ux, wy + uy, wz + uz, tx - ux, ty - uy, tz - uz);
  };
  for (let i = 0; i < shape.count; i++) {
    shape.at(i, v); const x = cell(v[0]), y = cell(v[1]), z = cell(v[2]); const most = Math.min(reach, Math.sqrt(own[i]) + bit) ** 2; least = most; meet(last);
    let far = Math.sqrt(least) + slack; far *= far;
    for (let c = 0; c < AROUND.length; c += 3) {
      const p = AROUND[c], q = AROUND[c + 1], r = AROUND[c + 2], ox = off(v[0], x, p), oy = off(v[1], y, q), oz = off(v[2], z, r); if (ox * ox + oy * oy + oz * oz >= far) continue;
      let k = first[slot(x + p, y + q, z + r)]; if (!k) continue;
      for (; k; k = links[k - 1]) meet(links[k]);
      far = Math.sqrt(least) + slack; far *= far;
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
