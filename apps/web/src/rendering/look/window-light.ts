/** Lit windows light the ground outside (#10198): what lamps inside a shell send out through its panes and its open doors.
 *
 *  It goes into the light volume's own cells (./light-volume.ts), the ones outside the shell, which are dark otherwise. So it
 *  costs no texture and no lookup. A cell there holds the light itself, x, y, z as red, green and blue, and w is less than
 *  nothing, minus the length of xyz: that is how a shader tells the two apart. Between them, in the wall, both go to 0.
 *
 *  A window is some flat pieces of about two metres. Each sends on the light that stands behind it inside, most of it the
 *  way that light was going, in the colour of the pane. Clay sends nothing, and nothing goes round a corner.
 *
 *  Pure arithmetic, a slice at a time like VolumeFill: `step(ms)` until it returns true. */
import type { ToHalf, VolumeBox, VolumeGrid } from './light-volume.ts';
import type { ShellPart } from './shell-mask.ts';

/** Some triangles of glass; `through(i, out)` writes the share of red, green and blue that corner i lets pass. */
export type PanePart = ShellPart & { through: (i: number, out: Float64Array) => void };
export type WindowLightOptions = {
  /** 1 is physical. */
  strength: number;
  /** Metres from a window to where its light has gone. */
  reach: number;
  /** The strongest it gets, in the volume's own measure: near it, more light adds less. 0: no such end. */
  limit: number;
};
type Mask = { at(x: number, y: number, z: number): number; outside(x: number, y: number, z: number): boolean };
type Piece = { x: number; y: number; z: number; nx: number; ny: number; nz: number; area: number; r: number; g: number; b: number };
/** Metres: about how large a flat piece of a window is, and how blunt its light is right in front of it. */
const PIECE = 2, SOFT = 1.2;

export class WindowLight {
  /** The pieces of glass and of open doorway that send light out. Ready once `step` has returned true. */
  readonly pieces: Piece[] = [];
  private readonly box: VolumeBox;
  private readonly grid: VolumeGrid;
  private readonly cells: Float32Array;
  private readonly mask: Mask;
  private readonly work: Generator<void, void>;
  /** `cells` are those of a finished VolumeFill, `half` the same as half floats. */
  constructor(box: VolumeBox, grid: VolumeGrid, cells: Float32Array, mask: Mask, panes: readonly PanePart[], options: WindowLightOptions, half: Uint16Array | null = null, toHalf: ToHalf | null = null) {
    this.box = box; this.grid = grid; this.cells = cells; this.mask = mask;
    this.work = this.run(panes, options, half, toHalf);
  }
  step(ms = Infinity): boolean {
    const until = ms === Infinity ? Infinity : performance.now() + ms;
    do if (this.work.next().done) return true; while (performance.now() < until);
    return false;
  }
  private *run(panes: readonly PanePart[], { strength, reach, limit }: WindowLightOptions, half: Uint16Array | null, toHalf: ToHalf | null): Generator<void, void> {
    yield* this.glass(panes);
    yield* this.doorways();
    const { box, grid: { nx, ny, nz, dx, dy, dz }, cells, mask } = this, r2 = reach * reach, lit = new Map<number, [number, number, number]>();
    for (const p of this.pieces) {
      // the light behind it: which way it goes, and how strong it is
      const deep = 1.6 * Math.max(dx, dy, dz), from = this.cell(p.x - p.nx * deep, p.y - p.ny * deep, p.z - p.nz * deep), w = from < 0 ? 0 : cells[from + 3];
      if (!(w > 0)) continue;
      const lx = cells[from], ly = cells[from + 1], lz = cells[from + 2];
      const range = (at: number, min: number, d: number, n: number) => [Math.max(0, Math.ceil((at - reach - min) / d - 0.5)), Math.min(n - 1, Math.floor((at + reach - min) / d - 0.5))];
      const [i0, i1] = range(p.x, box[0], dx, nx), [j0, j1] = range(p.y, box[1], dy, ny), [k0, k1] = range(p.z, box[2], dz, nz);
      for (let k = k0; k <= k1; k++) for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) {
        const x = box[0] + (i + 0.5) * dx - p.x, y = box[1] + (j + 0.5) * dy - p.y, z = box[2] + (k + 0.5) * dz - p.z, d2 = x * x + y * y + z * z;
        if (d2 >= r2) continue;
        const d = Math.sqrt(d2) || 1e-3, out = (x * p.nx + y * p.ny + z * p.nz) / d;
        if (out <= 0) continue;
        const at = (k * ny + j) * nx + i; let sum = lit.get(at);
        if (!sum) { if (!mask.outside(p.x + x, p.y + y, p.z + z)) continue; lit.set(at, sum = [0, 0, 0]); }
        // most of it goes on the way it came; level ground takes less of what comes in low
        const on = Math.max(0, 0.25 * w - 0.5 * (lx * x + ly * y + lz * z) / d), ground = 0.25 + 0.75 * Math.max(0, -y / d), end = 1 - d2 / r2;
        const s = strength * on * out * out * ground * p.area * end * end / (Math.PI * (d2 + SOFT * SOFT));
        sum[0] += s * p.r; sum[1] += s * p.g; sum[2] += s * p.b;
      }
      yield;
    }
    const side = (i: number, n: number) => Math.min(1, Math.min(i, n - 1 - i) / 2);
    let n = 0;
    for (const [at, [r, g, b]] of lit) {
      const whole = Math.hypot(r, g, b), e = side(at % nx, nx) * side(Math.floor(at / (nx * ny)), nz) / (limit > 0 ? 1 + whole / limit : 1), q = at * 4;
      cells[q] = r * e; cells[q + 1] = g * e; cells[q + 2] = b * e; cells[q + 3] = -whole * e;
      if (half && toHalf) for (let c = q; c < q + 4; c++) half[c] = toHalf(cells[c]);
      if (++n % 1024 === 0) yield;
    }
  }
  private cell(x: number, y: number, z: number): number {
    const { box, grid: { nx, ny, nz, dx, dy, dz } } = this, i = Math.floor((x - box[0]) / dx), j = Math.floor((y - box[1]) / dy), k = Math.floor((z - box[2]) / dz);
    return i < 0 || j < 0 || k < 0 || i >= nx || j >= ny || k >= nz ? -1 : ((k * ny + j) * nx + i) * 4;
  }
  /** The outer face of every pane that has the inside behind it and the open before it. */
  private *glass(panes: readonly PanePart[]): Generator<void, void> {
    const { grid: { dx, dy, dz }, mask } = this, off = 1.6 * Math.max(dx, dy, dz), a = new Float64Array(3), b = new Float64Array(3), c = new Float64Array(3), t = new Float64Array(3), pieces = new Map<string, Piece>();
    for (const [no, { triangles, corner, through }] of panes.entries()) for (let i = 0; i < triangles; i++) {
      if (i % 512 === 511) yield;
      corner(3 * i, a); corner(3 * i + 1, b); corner(3 * i + 2, c);
      const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2], vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
      let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx; const twice = Math.hypot(nx, ny, nz);
      if (!(twice > 1e-9)) continue;
      nx /= twice; ny /= twice; nz /= twice;
      const x = (a[0] + b[0] + c[0]) / 3, y = (a[1] + b[1] + c[1]) / 3, z = (a[2] + b[2] + c[2]) / 3;
      if (!mask.outside(x + nx * off, y + ny * off, z + nz * off) || !mask.at(x - nx * off, y - ny * off, z - nz * off)) continue;
      through(3 * i, t);
      add(pieces, `${no} ${Math.floor(x / PIECE)} ${Math.floor(y / PIECE)} ${Math.floor(z / PIECE)}`, twice / 2, x, y, z, nx, ny, nz, t);
    }
    this.take(pieces);
  }
  /** Where a cell inside and one in the open touch with no wall between them. The lowest cells are left out: they lie in the
   *  ground, which walls need not reach. */
  private *doorways(): Generator<void, void> {
    const { box, grid: { nx, ny, nz, dx, dy, dz }, mask } = this, clear = new Float64Array([1, 1, 1]), pieces = new Map<string, Piece>();
    for (let k = 0; k < nz; k++) {
      for (let j = 1; j < ny; j++) for (let i = 0; i < nx; i++) {
        const x = box[0] + (i + 0.5) * dx, y = box[1] + (j + 0.5) * dy, z = box[2] + (k + 0.5) * dz;
        if (!mask.at(x, y, z)) continue;
        for (const [sx, sz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) if (mask.outside(x + sx * dx, y, z + sz * dz)) {
          const at = [x + sx * dx / 2, y, z + sz * dz / 2];
          add(pieces, at.map((v) => Math.floor(v / PIECE)).join(' '), dy * (sx ? dz : dx), at[0], at[1], at[2], sx, 0, sz, clear);
        }
      }
      yield;
    }
    this.take(pieces);
  }
  private take(pieces: Map<string, Piece>) {
    for (const p of pieces.values()) {
      const long = Math.hypot(p.nx, p.ny, p.nz), k = 1 / p.area;
      // what faces every way at once, a thin tube of glass say, sends nothing any one way
      if (long < 0.3 * p.area) continue;
      this.pieces.push({ x: p.x * k, y: p.y * k, z: p.z * k, nx: p.nx / long, ny: p.ny / long, nz: p.nz / long, area: long, r: p.r * k, g: p.g * k, b: p.b * k });
    }
  }
}
/** Sums weighted by the area; `take` divides. */
function add(to: Map<string, Piece>, key: string, area: number, x: number, y: number, z: number, nx: number, ny: number, nz: number, [r, g, b]: Float64Array) {
  let p = to.get(key); if (!p) to.set(key, p = { x: 0, y: 0, z: 0, nx: 0, ny: 0, nz: 0, area: 0, r: 0, g: 0, b: 0 });
  p.area += area; p.x += x * area; p.y += y * area; p.z += z * area; p.nx += nx * area; p.ny += ny * area; p.nz += nz * area; p.r += r * area; p.g += g * area; p.b += b * area;
}
