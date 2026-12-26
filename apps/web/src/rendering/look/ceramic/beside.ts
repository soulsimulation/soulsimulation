/** The nearest place of another thing for each vertex of a shape (#9607): glaze gathers in the corner where a pane's seal
 *  meets the ceramic, and the ceramic alone does not know that there is a corner.
 *
 *  The place itself, not only how far it is: along a straight seal it is linear in the vertex, so between vertices a metre
 *  apart a pixel still finds its own distance, and the line of glaze has no beads (../ceramic/glaze.ts).
 *
 *  A generator in small pieces, as curvature.ts has it. The other thing is its faces: a strip five centimetres
 *  wide under the ceramic is as near in its middle as at its edges, and with the edges alone neighbours chose one or the other, a bite in the line each. */
/** `plain`: the same places as `at` gives, one after another, where they lie so already. */
export type Points = { count: number; at: (i: number, out: Float64Array) => void; corners?: number; corner?: (i: number) => number; plain?: Float32Array };

/** A list of numbers that grows by a half in one copy of bytes: a plain array of a million takes a whole picture's time now and then. */
class Grown<A extends Float64Array | Int32Array> {
  length = 0; list: A; private make: (n: number) => A;
  constructor(make: (n: number) => A, start: number) { this.make = make; this.list = make(start); }
  room(more: number) { if (this.length + more > this.list.length) { const wider = this.make(Math.ceil(1.5 * (this.length + more))); wider.set(this.list); this.list = wider; } }
}
/** Which cell of `size` metres each of `count` places lies in, and the places sorted by cell: `of[from[c]]` to `of[from[c + 1] - 1]`
 *  lie in cell c. Only cells that hold something count, found again by `cell`; -1: nothing lies there. */
function* sorted(count: number, size: number, at: ArrayLike<number>): Generator<void, { cells: number; from: Int32Array; of: Int32Array; cell: (x: number, y: number, z: number) => number }> {
  const slots = 1 << Math.ceil(Math.log2(2 * count + 2)), table = new Int32Array(slots), cellOf = new Int32Array(count), keys = new Grown((n) => new Int32Array(n), 3 * Math.min(count, 4096)); let cells = 0;
  yield;
  const find = (x: number, y: number, z: number) => { let h = (Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791)) & (slots - 1); for (let c; (c = table[h]); h = (h + 1) & (slots - 1)) { const k = 3 * c - 3; if (keys.list[k] === x && keys.list[k + 1] === y && keys.list[k + 2] === z) return h; } return h; };
  for (let i = 0; i < count; i++) {
    const x = Math.floor(at[3 * i] / size), y = Math.floor(at[3 * i + 1] / size), z = Math.floor(at[3 * i + 2] / size), h = find(x, y, z);
    if (!table[h]) { keys.room(3); keys.list[keys.length] = x; keys.list[keys.length + 1] = y; keys.list[keys.length + 2] = z; keys.length += 3; table[h] = ++cells; }
    cellOf[i] = table[h] - 1; if (i % 2048 === 2047) yield;
  }
  const from = new Int32Array(cells + 1), of = new Int32Array(count); yield;
  for (let i = 0; i < count; i++) { from[cellOf[i] + 1]++; if (i % 8192 === 8191) yield; }
  for (let c = 0; c < cells; c++) { from[c + 1] += from[c]; if (c % 8192 === 8191) yield; }
  for (let i = count - 1; i >= 0; i--) { of[--from[cellOf[i] + 1]] = i; if (i % 8192 === 0) yield; } // from[c + 1] is now where c begins
  for (let c = 0; c < cells; c++) { from[c] = from[c + 1]; if (c % 8192 === 8191) yield; }
  from[cells] = count; return { cells, from, of, cell: (x, y, z) => table[find(x, y, z)] - 1 };
}

const FACE = 15, PIECE = 5; // numbers a face; numbers a piece of one: its middle, how far it reaches from there, whose it is
/** Four numbers a vertex: the way to the nearest place, in metres, and 1 where they touch down to 0 from `reach` metres on.
 *  A shape with triangles looks no farther from a vertex than its longest edge and a bit: a point in a triangle that close to the other thing
 *  has corners no farther than that, and the glaze asks for no more. A finer shape so takes less work a vertex.
 *
 *  Vertices are taken cell by cell. What may be near a cell is gathered once into one short list, and a vertex goes through
 *  that: a million of them so take a second and not several (#10581). */
export function* beside(shape: Points, others: readonly Points[], reach: number): Generator<void, Float32Array> {
  const near = new Float32Array(4 * shape.count), a = new Float64Array(3), b = new Float64Array(3), e = new Float64Array(3), bit = reach / 6, step = reach / 2, slack = 0.6 * step;
  if (!(reach > 0) || !others.some((o) => o.count)) return near;
  yield;
  // faces: a corner, the two sides from it, the normal, and what a point's place on it is worked out with (a point alone: all nothing); each is one
  // piece about its middle, or several half a cell apart if it is long. No place on it is farther than `slack` from the middle of such a piece.
  const total = others.reduce((n, o) => n + (o.corners ? o.corners / 3 : o.count), 0), seg = new Grown((n) => new Float64Array(n), FACE * total), pieces = new Grown((n) => new Float64Array(n), PIECE * total);
  yield;
  const lay = (length: number) => {
    const s = seg.length, parts = Math.ceil(length / step); seg.room(FACE); pieces.room(PIECE * (parts + 1) * (parts + 2) / 2); const { list } = seg, own = pieces.list; seg.length += FACE;
    let uu = 0, uv = 0, vv = 0; for (let k = 0; k < 3; k++) { const u = b[k] - a[k], v = e[k] - a[k]; list[s + k] = a[k]; list[s + 3 + k] = u; list[s + 6 + k] = v; uu += u * u; uv += u * v; vv += v * v; }
    const flat = uu * vv - uv * uv; if (flat > 1e-9 * uu * vv) { const n = 1 / Math.sqrt(flat); for (let k = 0; k < 3; k++) { const l = (k + 1) % 3, m = (k + 2) % 3; list[s + 9 + k] = n * (list[s + 3 + l] * list[s + 6 + m] - list[s + 3 + m] * list[s + 6 + l]); } list[s + 12] = uu / flat; list[s + 13] = uv / flat; list[s + 14] = vv / flat; } // else a line or a point: its sides alone
    if (parts <= 2) { // whole: about the middle of its corners
      const x = (a[0] + b[0] + e[0]) / 3, y = (a[1] + b[1] + e[1]) / 3, z = (a[2] + b[2] + e[2]) / 3, p = pieces.length; pieces.length += PIECE;
      own[p] = x; own[p + 1] = y; own[p + 2] = z; own[p + 3] = Math.sqrt(Math.max((a[0] - x) ** 2 + (a[1] - y) ** 2 + (a[2] - z) ** 2, (b[0] - x) ** 2 + (b[1] - y) ** 2 + (b[2] - z) ** 2, (e[0] - x) ** 2 + (e[1] - y) ** 2 + (e[2] - z) ** 2)); own[p + 4] = s; return;
    }
    for (let p = 0; p <= parts; p++) for (let q = 0; q <= parts - p; q++) { const t = p / parts, r = q / parts, k = pieces.length; pieces.length += PIECE; for (let c = 0; c < 3; c++) own[k + c] = a[c] + t * list[s + 3 + c] + r * list[s + 6 + c]; own[k + 3] = slack; own[k + 4] = s; }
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
  const at = shape.plain ?? new Float64Array(3 * shape.count), own = new Float32Array(shape.count).fill(shape.corner ? 0 : reach * reach); // the longest edge at a vertex, squared
  yield;
  if (!shape.plain) for (let i = 0; i < shape.count; i++) { shape.at(i, a); (at as Float64Array).set(a, 3 * i); if (i % 2048 === 2047) yield; }
  if (shape.corner) for (let c = 0; c + 2 < shape.corners!; c += 3) {
    for (let k = 0; k < 3; k++) {
      const i = shape.corner(c + k), j = shape.corner(c + (k + 1) % 3), x = at[3 * i] - at[3 * j], y = at[3 * i + 1] - at[3 * j + 1], z = at[3 * i + 2] - at[3 * j + 2], l = x * x + y * y + z * z;
      if (l > own[i]) own[i] = l; if (l > own[j]) own[j] = l;
    }
    if (c % 6144 === 6141) yield;
  }
  // the pieces by cell, each with its numbers beside the next one's
  const many = pieces.length / PIECE, middles = new Float64Array(3 * many), widest = { value: 0 }; yield;
  for (let i = 0; i < many; i++) { for (let k = 0; k < 3; k++) middles[3 * i + k] = pieces.list[PIECE * i + k]; widest.value = Math.max(widest.value, pieces.list[PIECE * i + 3]); if (i % 4096 === 4095) yield; }
  const by = yield* sorted(many, reach, middles), cells = yield* sorted(shape.count, step, at), segs = seg.list, of = pieces.list, list = new Grown((n) => new Float64Array(n), 1024);
  let vx = 0, vy = 0, vz = 0, bx = 0, by1 = 0, bz = 0, least = 0, last = 0, found = 0; // the face found last: a vertex' neighbour mostly has the same or one beside it
  const side = (s: number, wx: number, wy: number, wz: number, dx: number, dy: number, dz: number) => { // w: from the point to the side's start
    const l = dx * dx + dy * dy + dz * dz; if (l) { const t = Math.min(1, Math.max(0, -(wx * dx + wy * dy + wz * dz) / l)); wx += t * dx; wy += t * dy; wz += t * dz; }
    const d = wx * wx + wy * wy + wz * wz; if (d < least) { least = d; found = s; bx = wx; by1 = wy; bz = wz; }
  };
  const meet = (s: number) => {
    const wx = segs[s] - vx, wy = segs[s + 1] - vy, wz = segs[s + 2] - vz, nx = segs[s + 9], ny = segs[s + 10], nz = segs[s + 11], h = wx * nx + wy * ny + wz * nz; if (h * h >= least) return; // its plane is farther already
    const ux = segs[s + 3], uy = segs[s + 4], uz = segs[s + 5], tx = segs[s + 6], ty = segs[s + 7], tz = segs[s + 8], wu = -(wx * ux + wy * uy + wz * uz), wv = -(wx * tx + wy * ty + wz * tz), p = segs[s + 14] * wu - segs[s + 13] * wv, q = segs[s + 12] * wv - segs[s + 13] * wu;
    if (segs[s + 14] && p >= 0 && q >= 0 && p + q <= 1) { least = h * h; found = s; bx = h * nx; by1 = h * ny; bz = h * nz; return; }
    side(s, wx, wy, wz, ux, uy, uz); side(s, wx, wy, wz, tx, ty, tz); side(s, wx + ux, wy + uy, wz + uz, tx - ux, ty - uy, tz - uz);
  };
  let work = 0;
  for (let c = 0; c < cells.cells; c++) {
    // the cell's own box, and the farthest any vertex in it looks
    let x0 = Infinity, y0 = Infinity, z0 = Infinity, x1 = -Infinity, y1 = -Infinity, z1 = -Infinity, look = 0; const begin = cells.from[c], end = cells.from[c + 1];
    for (let k = begin; k < end; k++) { const i = cells.of[k], x = at[3 * i], y = at[3 * i + 1], z = at[3 * i + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (z < z0) z0 = z; if (z > z1) z1 = z; if (own[i] > look) look = own[i]; }
    look = Math.min(reach, Math.sqrt(look) + bit); const far = look + widest.value; list.length = 0;
    for (let z = Math.floor((z0 - far) / reach); z <= Math.floor((z1 + far) / reach); z++) for (let y = Math.floor((y0 - far) / reach); y <= Math.floor((y1 + far) / reach); y++) for (let x = Math.floor((x0 - far) / reach); x <= Math.floor((x1 + far) / reach); x++) {
      const n = by.cell(x, y, z); work++; if (n < 0) continue; list.room(PIECE * (by.from[n + 1] - by.from[n]));
      for (let k = by.from[n]; k < by.from[n + 1]; k++) {
        const p = PIECE * by.of[k], px = of[p], py = of[p + 1], pz = of[p + 2], r = of[p + 3], dx = px < x0 ? x0 - px : px > x1 ? px - x1 : 0, dy = py < y0 ? y0 - py : py > y1 ? py - y1 : 0, dz = pz < z0 ? z0 - pz : pz > z1 ? pz - z1 : 0, most = (look + r) * SURE;
        work++; if (dx * dx + dy * dy + dz * dz > most * most) continue; const l = list.length, to = list.list; to[l] = px; to[l + 1] = py; to[l + 2] = pz; to[l + 3] = r * SURE; to[l + 4] = of[p + 4]; list.length += PIECE;
      }
    }
    const some = list.list, n = list.length; if (n) for (let k = begin; k < end; k++) {
      const i = cells.of[k]; vx = at[3 * i]; vy = at[3 * i + 1]; vz = at[3 * i + 2]; const most = Math.min(reach, Math.sqrt(own[i]) + bit) ** 2; least = most; meet(last);
      let left = Math.sqrt(least) * SURE;
      for (let l = 0; l < n; l += PIECE) { const dx = some[l] - vx, dy = some[l + 1] - vy, dz = some[l + 2] - vz, t = left + some[l + 3]; if (dx * dx + dy * dy + dz * dz >= t * t) continue; const was = least; meet(some[l + 4]); if (least !== was) left = Math.sqrt(least) * SURE; }
      if (least < most) { near[4 * i] = bx; near[4 * i + 1] = by1; near[4 * i + 2] = bz; near[4 * i + 3] = 1 - Math.sqrt(least) / reach; last = found; }
      work += n / PIECE; if (work > 8192) { work = 0; yield; }
    }
    work += end - begin; if (work > 8192) { work = 0; yield; }
  }
  return near;
}
/** A hair more than 1: what lies at the very edge of a ball is not left out by a rounding. */
const SURE = 1 + 1e-9;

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

/** The same work for a worker (beside.worker.ts): plain arrays, copied a little at a time. `by`: a matrix the places are still to be put through. */
export type Plain = { at: Float32Array; index: Uint32Array | Uint16Array; by?: number[] };
export type Ask = { id: number; shape: Plain; others: Plain[]; reach: number; turn: number[]; into?: Int16Array };
/** `raw`: how the shape lies in the page's memory. It goes over as it is, in blocks, and the worker does the arithmetic. */
export function* copied({ count, at, corners = 0, corner }: Points, raw?: Plain): Generator<void, Plain> {
  if (raw) { const { by } = raw, same = { at: new Float32Array(raw.at.length), index: raw.index instanceof Uint16Array ? new Uint16Array(raw.index.length) : new Uint32Array(raw.index.length) };
    yield; for (const k of ['at', 'index'] as const) for (let i = 0; i < raw[k].length; i += BLOCK) { same[k].set(raw[k].subarray(i, i + BLOCK), i); yield; } return { ...same, by }; }
  const out = new Float32Array(3 * count), p = new Float64Array(3); yield;
  const index = new Uint32Array(corner ? corners : 0); yield;
  for (let i = 0; i < count; i++) { at(i, p); out.set(p, 3 * i); if (i % 2048 === 2047) yield; }
  for (let i = 0; i < index.length; i++) { index[i] = corner!(i); if (i % 16384 === 16383) yield; }
  return { at: out, index };
}
const BLOCK = 1 << 17; // numbers in one go: half a megabyte
/** As three's Vector3.applyMatrix4 does it, step for step: the page and the worker must agree to the last bit. */
function placed({ at, by: e }: Plain): Float32Array {
  if (e) for (let i = 0; i < at.length; i += 3) { const x = at[i], y = at[i + 1], z = at[i + 2], w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]); at[i] = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w; at[i + 1] = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w; at[i + 2] = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w; }
  return at;
}
const points = (of: Plain): Points => { const at = placed(of), { index } = of; return { count: at.length / 3, corners: index.length, corner: (i) => index[i], at: (i, out) => { out[0] = at[3 * i]; out[1] = at[3 * i + 1]; out[2] = at[3 * i + 2]; }, plain: at }; };
export function answered({ shape, others, reach, turn, into }: Ask): Int16Array {
  const work = written(points(shape), others.map(points), reach, turn, into); for (;;) { const now = work.next(); if (now.done) return now.value; }
}
