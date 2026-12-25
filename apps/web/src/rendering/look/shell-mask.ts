/** Which cells of a light volume lie inside a shell (#9600), worked out in the page from whatever shell is loaded.
 *
 *  The shell's triangles mark the cells they pass through. Then a ball as wide as `seal` is rolled in from outside the
 *  box: where it can go is outside, and what it cannot reach is inside. So arches and doors narrower than the ball are
 *  closed, a bay wider than it stays outside, and the ground under an overhang is outside too. Nothing here depends on how
 *  the shell is built or how fine its triangles are.
 *
 *  Pure arithmetic, a slice at a time like VolumeFill: `step(ms)` until it returns true. Or a worker does it (hall-away.ts), and the page
 *  makes one of the cells that came back: `known`. */
import type { HallPlan } from './hall-light.ts';
import type { VolumeBox, VolumeGrid } from './light-volume.ts';

/** Some triangles: `corner(i)` names the vertex at corner i (three to a triangle), `at(v, out)` writes where vertex v lies in the world. */
export type ShellPart = { triangles: number; corner: (i: number) => number; vertices: number; at: (v: number, out: Float64Array) => void };
const OUTSIDE = 0, WALL = 1, INSIDE = 2, FITS = 3;

/** What was worked out elsewhere: the cells, whether the shell is closed, and the plan of the hall in it (hall-light.ts), null if nothing is inside. */
export type KnownShell = { cells: Uint8Array; closed: boolean; plan: HallPlan | null };

export class ShellMask {
  /** Is there a place the ball would fit and cannot reach? If not (the shell is still loading, or too open), the box alone
   *  is all there is to go by; corners too tight for the ball do not count. */
  closed = false;
  readonly box: VolumeBox;
  readonly grid: VolumeGrid;
  /** Cells added at the sides and the top, so that the ball can go round a shell that fills the box. */
  private readonly pad: number;
  private readonly size: readonly [number, number, number];
  readonly cells: Uint8Array;
  /** The plan of the hall, if it came with the cells. Undefined: nobody has worked it out yet. */
  readonly plan?: HallPlan | null;
  private readonly work: Generator<void, void>;
  constructor(box: VolumeBox, grid: VolumeGrid, parts: readonly ShellPart[], seal: number, known?: KnownShell) {
    const radius = Math.max(0, seal / 2), pad = Math.ceil(radius / Math.min(grid.dx, grid.dy, grid.dz)) + 2;
    this.box = box; this.grid = grid; this.pad = pad; this.size = [grid.nx + 2 * pad, grid.ny + pad, grid.nz + 2 * pad];
    const all = this.size[0] * this.size[1] * this.size[2];
    if (known && known.cells.length !== all) throw Error('shell mask: these cells are of another box');
    this.cells = known?.cells ?? new Uint8Array(all); if (known) { this.closed = known.closed; this.plan = known.plan; }
    this.work = known ? [][Symbol.iterator]() as unknown as Generator<void, void> : this.run(parts, radius);
  }
  step(ms = Infinity): boolean {
    const until = ms === Infinity ? Infinity : performance.now() + ms;
    do if (this.work.next().done) return true; while (performance.now() < until);
    return false;
  }
  /** 1 in the open inside, 0 outside and in the shell itself: a wall's cell is read from both of its sides. */
  at(x: number, y: number, z: number): number { return this.cells[this.index(x, y, z)] >= INSIDE ? 1 : 0; }
  /** Inside, and room for the ball: a hall for certain. Creases on the shell's outer side are too tight for it and count as inside, too. */
  fits(x: number, y: number, z: number): boolean { return this.cells[this.index(x, y, z)] === FITS; }
  /** The same, but a wall's cell takes part by how much of what is around it is inside: 1 for a rib that stands inside,
   *  about a half where inside and outside meet. Kept dark, those cells would show as a stencil of squares on the wall. */
  share(x: number, y: number, z: number): number {
    const at = this.index(x, y, z), [nx, ny] = this.size, here = this.cells[at];
    if (here !== WALL) return here >= INSIDE ? 1 : 0;
    let inside = 0, outside = 0;
    for (let k = -1; k <= 1; k++) for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
      const near = this.cells[at + (k * ny + j) * nx + i]; if (near >= INSIDE) inside++; else if (near === OUTSIDE) outside++;
    }
    return inside && inside / (inside + outside);
  }
  outside(x: number, y: number, z: number): boolean { const i = this.index(x, y, z); return i < 0 || this.cells[i] === OUTSIDE; }

  private index(x: number, y: number, z: number): number {
    const { box, grid: { dx, dy, dz }, pad, size: [nx, ny, nz] } = this;
    const i = Math.floor((x - box[0]) / dx) + pad, j = Math.floor((y - box[1]) / dy), k = Math.floor((z - box[2]) / dz) + pad;
    return i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz ? -1 : (k * ny + j) * nx + i;
  }
  private *run(parts: readonly ShellPart[], radius: number): Generator<void, void> {
    const { cells, box, pad, grid: { dx, dy, dz }, size: [nx, ny, nz] } = this, half = Math.min(dx, dy, dz) / 2, row = nx * ny, out = new Float64Array(3);
    const cell = (x: number, y: number, z: number) => { // as `index`, without looking anything up: it is asked millions of times
      const i = Math.floor((x - box[0]) / dx) + pad, j = Math.floor((y - box[1]) / dy), k = Math.floor((z - box[2]) / dz) + pad; return i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz ? -1 : k * row + j * nx + i;
    };
    for (const { triangles, corner, vertices, at } of parts) {
      // each vertex once, six triangles share it; one with its corners in one cell, as most of a fine shell, is in that cell as a whole
      const where = new Float64Array(3 * vertices), cellOf = new Int32Array(vertices); yield;
      for (let v = 0; v < vertices; v++) { at(v, out); where[3 * v] = out[0]; where[3 * v + 1] = out[1]; where[3 * v + 2] = out[2]; cellOf[v] = cell(out[0], out[1], out[2]); if (v % 1024 === 1023) yield; }
      for (let t = 0; t < triangles; t++) {
        const u = corner(3 * t), v = corner(3 * t + 1), w = corner(3 * t + 2), i = cellOf[u], j = cellOf[v], k = cellOf[w]; let n = 1;
        if (i >= 0) cells[i] = WALL; if (j >= 0) cells[j] = WALL; if (k >= 0) cells[k] = WALL;
        if (i < 0 || i !== j || i !== k) {
          const ax = where[3 * u], ay = where[3 * u + 1], az = where[3 * u + 2], bx = where[3 * v], by = where[3 * v + 1], bz = where[3 * v + 2], cx = where[3 * w], cy = where[3 * w + 1], cz = where[3 * w + 2];
          n = Math.min(400, Math.max(1, Math.ceil(Math.sqrt(Math.max((ax - bx) ** 2 + (ay - by) ** 2 + (az - bz) ** 2, (bx - cx) ** 2 + (by - cy) ** 2 + (bz - cz) ** 2, (cx - ax) ** 2 + (cy - ay) ** 2 + (cz - az) ** 2)) / half))); // points no further apart than half a cell
          if (n > 1) for (let p = 0; p <= n; p++) for (let q = 0; q <= n - p; q++) { const r = n - p - q, at = cell((ax * p + bx * q + cx * r) / n, (ay * p + by * q + cy * r) / n, (az * p + bz * q + cz * r) / n); if (at >= 0) cells[at] = WALL; }
        }
        if (t % 2048 === 2047 || n > 60) yield;
      }
    }
    yield;
    const near = new Float32Array(cells.length), r2 = radius * radius;
    for (let i = 0; i < near.length; i++) near[i] = cells[i] === WALL ? 0 : Infinity;
    yield* spread(near, this.size, this.grid, radius);
    // where the ball's middle can be, from every side but below
    const reached = new Float32Array(cells.length).fill(Infinity), todo = new Int32Array(cells.length); let left = 0; // each cell is put there once
    const go = (i: number) => { if (reached[i] && near[i] > r2) { reached[i] = 0; todo[left++] = i; } };
    for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) {
      go((k * ny + ny - 1) * nx + i);
      if (k === 0 || k === nz - 1 || i === 0 || i === nx - 1) for (let j = 0; j < ny; j++) go((k * ny + j) * nx + i);
    }
    for (let n = 0; left;) {
      const at = todo[--left], i = at % nx, j = Math.floor(at / nx) % ny, k = Math.floor(at / row);
      if (i > 0) go(at - 1); if (i < nx - 1) go(at + 1); if (j > 0) go(at - nx); if (j < ny - 1) go(at + nx); if (k > 0) go(at - row); if (k < nz - 1) go(at + row);
      if (++n % 4096 === 0) yield;
    }
    for (let i = 0; i < near.length; i++) if (near[i] > r2 && reached[i] > 0) { this.closed = true; cells[i] = FITS; }
    yield;
    yield* spread(reached, this.size, this.grid, radius);
    for (let i = 0; i < cells.length; i++) if (cells[i] !== WALL) { if (reached[i] <= r2) cells[i] = OUTSIDE; else if (cells[i] !== FITS) cells[i] = INSIDE; }
  }
}

/** Every cell's squared distance (m²) to the nearest 0 of `d`, exact up to `radius` and larger than its square beyond. */
export function* spread(d: Float32Array, [nx, ny, nz]: readonly [number, number, number], { dx, dy, dz }: Pick<VolumeGrid, 'dx' | 'dy' | 'dz'>, radius: number): Generator<void, void> {
  let lines = 0;
  for (const [step, n, h] of [[1, nx, dx], [nx, ny, dy], [nx * ny, nz, dz]] as const) {
    const line = new Float32Array(n), most = Math.floor(radius / h);
    for (let block = 0; block < d.length; block += step * n) for (let from = block; from < block + step; from++) {
      let same = true; for (let i = 0; i < n; i++) { line[i] = d[from + i * step]; same &&= line[i] === line[0]; }
      if (!same) for (let i = 0; i < n; i++) { // a line of one value stays as it is
        let m = line[i];
        for (let k = 1; k <= most; k++) { const s = (k * h) ** 2; if (s >= m) break; if (i >= k && line[i - k] + s < m) m = line[i - k] + s; if (i + k < n && line[i + k] + s < m) m = line[i + k] + s; }
        d[from + i * step] = m;
      }
      if (++lines % 128 === 0) yield;
    }
  }
}
