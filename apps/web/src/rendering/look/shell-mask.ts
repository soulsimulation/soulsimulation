/** Which cells of a light volume lie inside a shell (#9600), worked out in the page from whatever shell is loaded.
 *
 *  The shell's triangles mark the cells they pass through. Then a ball as wide as `seal` is rolled in from outside the
 *  box: where it can go is outside, and what it cannot reach is inside. So arches and doors narrower than the ball are
 *  closed, a bay wider than it stays outside, and the ground under an overhang is outside too. Nothing here depends on how
 *  the shell is built or how fine its triangles are.
 *
 *  Pure arithmetic, a slice at a time like VolumeFill: `step(ms)` until it returns true. */
import type { VolumeBox, VolumeGrid } from './light-volume.ts';

/** Some triangles: `corner(i, out)` writes the world position of corner i (three to a triangle). */
export type ShellPart = { triangles: number; corner: (i: number, out: Float64Array) => void };
const OUTSIDE = 0, WALL = 1, INSIDE = 2, FITS = 3;

export class ShellMask {
  /** Is there a place the ball would fit and cannot reach? If not (the shell is still loading, or too open), the box alone
   *  is all there is to go by; corners too tight for the ball do not count. */
  closed = false;
  readonly box: VolumeBox;
  readonly grid: VolumeGrid;
  /** Cells added at the sides and the top, so that the ball can go round a shell that fills the box. */
  private readonly pad: number;
  private readonly size: readonly [number, number, number];
  private readonly cells: Uint8Array;
  private readonly work: Generator<void, void>;
  constructor(box: VolumeBox, grid: VolumeGrid, parts: readonly ShellPart[], seal: number) {
    const radius = Math.max(0, seal / 2), pad = Math.ceil(radius / Math.min(grid.dx, grid.dy, grid.dz)) + 2;
    this.box = box; this.grid = grid; this.pad = pad; this.size = [grid.nx + 2 * pad, grid.ny + pad, grid.nz + 2 * pad];
    this.cells = new Uint8Array(this.size[0] * this.size[1] * this.size[2]);
    this.work = this.run(parts, radius);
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
    const { cells, grid: { dx, dy, dz } } = this, half = Math.min(dx, dy, dz) / 2, a = new Float64Array(3), b = new Float64Array(3), c = new Float64Array(3);
    const longest = () => Math.sqrt(Math.max((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2, (b[0] - c[0]) ** 2 + (b[1] - c[1]) ** 2 + (b[2] - c[2]) ** 2, (c[0] - a[0]) ** 2 + (c[1] - a[1]) ** 2 + (c[2] - a[2]) ** 2));
    for (const { triangles, corner } of parts) for (let t = 0; t < triangles; t++) {
      corner(3 * t, a); corner(3 * t + 1, b); corner(3 * t + 2, c);
      const n = Math.min(400, Math.max(1, Math.ceil(longest() / half))); // points no further apart than half a cell
      for (let p = 0; p <= n; p++) for (let q = 0; q <= n - p; q++) {
        const r = n - p - q, i = this.index((a[0] * p + b[0] * q + c[0] * r) / n, (a[1] * p + b[1] * q + c[1] * r) / n, (a[2] * p + b[2] * q + c[2] * r) / n);
        if (i >= 0) cells[i] = WALL;
      }
      if (t % 512 === 511 || n > 60) yield;
    }
    yield;
    const near = new Float32Array(cells.length), r2 = radius * radius;
    for (let i = 0; i < near.length; i++) near[i] = cells[i] === WALL ? 0 : Infinity;
    yield* spread(near, this.size, this.grid, radius);
    // where the ball's middle can be, from every side but below
    const [nx, ny, nz] = this.size, row = nx * ny, reached = new Float32Array(cells.length).fill(Infinity), todo: number[] = [];
    const go = (i: number) => { if (reached[i] && near[i] > r2) { reached[i] = 0; todo.push(i); } };
    for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) {
      go((k * ny + ny - 1) * nx + i);
      if (k === 0 || k === nz - 1 || i === 0 || i === nx - 1) for (let j = 0; j < ny; j++) go((k * ny + j) * nx + i);
    }
    for (let n = 0; todo.length;) {
      const at = todo.pop()!, i = at % nx, j = Math.floor(at / nx) % ny, k = Math.floor(at / row);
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
    for (let from = 0; from < d.length; from++) {
      if (Math.floor(from / step) % n) { from += step * (n - 1) - 1; continue; } // on to the next line's first cell
      for (let i = 0; i < n; i++) line[i] = d[from + i * step];
      for (let i = 0; i < n; i++) {
        let m = line[i];
        for (let k = 1; k <= most; k++) { const s = (k * h) ** 2; if (s >= m) break; if (i >= k && line[i - k] + s < m) m = line[i - k] + s; if (i + k < n && line[i + k] + s < m) m = line[i + k] + s; }
        d[from + i * step] = m;
      }
      if (++lines % 128 === 0) yield;
    }
  }
}
