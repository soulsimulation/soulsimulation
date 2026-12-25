/** Light of many lamps in one low 3D grid (#9599): any number of lamps costs one texture lookup per pixel.
 *
 *  A cell holds xyz, the strength-weighted direction towards the light, and w, the strength (both in 1/m², before the
 *  record's `strength`). A surface with normal n receives w/4 + dot(xyz, n)/2, never below 0: three quarters of a lamp
 *  it faces, a quarter of one beside it, nothing of one behind it.
 *
 *  Pure arithmetic: no three.js, no scene. groups/volume.ts finds the lamps, uploads the grid and patches the materials. */
export type VolumeBox = readonly [number, number, number, number, number, number];
export type VolumeLamp = {
  x: number; y: number; z: number;
  /** 1: an ordinary lamp. */
  weight: number;
  /** `published`: a light the page also paints into its ground map. `subject`: one the look record names. */
  from: 'published' | 'subject';
  /** How large the body is that glows, metres; of a published light nobody knows it. */
  radius?: number;
  /** Of a published light with a colour of its own. The volume has one colour for all lamps and does not read it. */
  color?: string;
};
export type VolumeOptions = {
  /** Metres per cell, about: the box is cut into whole cells. */
  cell: number;
  /** A lamp lights nothing beyond this many metres. */
  reach: number;
  /** Metres: how blunt the peak at a lamp is. Under a cell's width, a lamp's pool would depend on where the cells fall. */
  soft: number;
  /** A cell never holds more than this strength: crowded lamps add up, but level off. */
  limit: number;
  /** 0 (dark) to 1 at a cell's centre, for light that must stay on one side of a wall. */
  mask?: (x: number, y: number, z: number) => number;
};
/** How much light a lamp gives at a distance, for who asks lamp by lamp: the parts it falls off in, at most two, and where crowded ones level off. */
export type LampLaw = { falls: readonly { strength: number; reach: number; soft: number }[]; limit: number };
export const lampLaw = ({ reach, soft, limit }: Pick<VolumeOptions, 'reach' | 'soft' | 'limit'>): LampLaw => ({ falls: [{ strength: 1, reach, soft }], limit });
export const lampGives = ({ falls }: LampLaw, weight: number, d2: number): number => { let s = 0; for (const { strength, reach, soft } of falls) { const w = Math.max(0, 1 - d2 / (reach * reach)); s += strength * w * w / (d2 + soft * soft); } return weight * s; };
/** Writes the finished numbers for the card (three's half floats), a slice at a time with the rest. */
export type ToHalf = (value: number) => number;
export type VolumeGrid = { nx: number; ny: number; nz: number; dx: number; dy: number; dz: number };

/** 1M cells are 8 MB on the card: a larger box gets larger cells. */
const MOST_CELLS = 1 << 20;
export function volumeGrid(box: VolumeBox, cell: number): VolumeGrid {
  const w = box[3] - box[0], h = box[4] - box[1], d = box[5] - box[2];
  if (!(w > 0 && h > 0 && d > 0 && cell > 0 && Number.isFinite(w * h * d))) throw Error('light volume: the box must be min x, y, z, max x, y, z');
  const size = Math.max(cell, Math.cbrt(w * h * d / MOST_CELLS) * 1.02), n = (m: number) => Math.max(2, Math.ceil(m / size));
  const nx = n(w), ny = n(h), nz = n(d);
  return { nx, ny, nz, dx: w / nx, dy: h / ny, dz: d / nz };
}

const LUT = 2048;
/** Fills the grid a slice at a time, so a page can spread it over frames: `step(ms)` until it returns true, then `cells`. */
export class VolumeFill {
  readonly grid: VolumeGrid;
  /** x, y, z, w per cell, x fastest, then y, then z. Ready once `step` has returned true. */
  readonly cells: Float32Array;
  /** The same as half floats, when a converter was given. */
  readonly half: Uint16Array | null;
  private readonly toHalf: ToHalf | null;
  private readonly box: VolumeBox;
  private readonly lamps: readonly VolumeLamp[];
  private readonly options: VolumeOptions;
  private readonly fall = new Float32Array(LUT + 1);
  private readonly pull = new Float32Array(LUT + 1);
  private lamp = 0;
  private slice = 0;
  constructor(box: VolumeBox, lamps: readonly VolumeLamp[], options: VolumeOptions, toHalf: ToHalf | null = null) {
    this.box = box; this.lamps = lamps; this.options = options; this.grid = volumeGrid(box, options.cell);
    this.cells = new Float32Array(this.grid.nx * this.grid.ny * this.grid.nz * 4);
    this.toHalf = toHalf; this.half = toHalf && new Uint16Array(this.cells.length);
    const r2 = options.reach ** 2, s2 = Math.max(1e-4, options.soft ** 2);
    for (let i = 0; i <= LUT; i++) {
      const d2 = r2 * i / LUT, window = 1 - i / LUT;
      this.fall[i] = window * window / (d2 + s2);
      // the direction shortens near the lamp, where a cell sees it on every side
      this.pull[i] = this.fall[i] / Math.sqrt(d2 + s2 / 4);
    }
  }
  step(ms = Infinity): boolean {
    const until = ms === Infinity ? Infinity : performance.now() + ms;
    while (this.lamp < this.lamps.length) { this.add(this.lamps[this.lamp++]); if (performance.now() >= until) return false; }
    while (this.slice < this.grid.nz) { this.finish(this.slice++); if (performance.now() >= until) return this.slice >= this.grid.nz; }
    return true;
  }
  private add({ x, y, z, weight }: VolumeLamp) {
    const { cells, fall, pull, box } = this, { nx, ny, nz, dx, dy, dz } = this.grid, { reach } = this.options, r2 = reach * reach, scale = LUT / r2;
    const low = (at: number, min: number, d: number) => Math.max(0, Math.ceil((at - reach - min) / d - 0.5)), high = (at: number, min: number, d: number, n: number) => Math.min(n - 1, Math.floor((at + reach - min) / d - 0.5));
    for (let k = low(z, box[2], dz), k1 = high(z, box[2], dz, nz); k <= k1; k++) {
      const pz = z - (box[2] + (k + 0.5) * dz);
      for (let j = low(y, box[1], dy), j1 = high(y, box[1], dy, ny); j <= j1; j++) {
        const py = y - (box[1] + (j + 0.5) * dy), yz = py * py + pz * pz, left = r2 - yz;
        if (left <= 0) continue;
        const half = Math.sqrt(left), i0 = Math.max(0, Math.ceil((x - half - box[0]) / dx - 0.5)), i1 = Math.min(nx - 1, Math.floor((x + half - box[0]) / dx - 0.5));
        for (let i = i0, q = ((k * ny + j) * nx + i0) * 4; i <= i1; i++, q += 4) {
          const px = x - (box[0] + (i + 0.5) * dx), at = Math.min(LUT, (px * px + yz) * scale) | 0, p = weight * pull[at];
          cells[q] += px * p; cells[q + 1] += py * p; cells[q + 2] += pz * p; cells[q + 3] += weight * fall[at];
        }
      }
    }
  }
  /** Level off, mask, and fade to nothing at the sides and the top, so light never ends in a line on the ground. The
   *  bottom stays: the ground often lies just above it. */
  private finish(k: number) {
    const { cells, box, half, toHalf } = this, { nx, ny, nz, dx, dy, dz } = this.grid, { limit, mask } = this.options, edge = (i: number, n: number) => Math.min(1, Math.min(i, n - 1 - i) / 2);
    for (let j = 0, q = k * ny * nx * 4; j < ny; j++) for (let i = 0; i < nx; i++, q += 4) {
      const w = cells[q + 3];
      if (!w) continue;
      let s = limit / (limit + w) * edge(i, nx) * edge(k, nz) * Math.min(1, (ny - 1 - j) / 2);
      if (s && mask) s *= Math.max(0, Math.min(1, mask(box[0] + (i + 0.5) * dx, box[1] + (j + 0.5) * dy, box[2] + (k + 0.5) * dz)));
      cells[q] *= s; cells[q + 1] *= s; cells[q + 2] *= s; cells[q + 3] = w * s;
      if (half && toHalf && s) for (let c = q; c < q + 4; c++) half[c] = toHalf(cells[c]);
    }
  }
}

export type LampCluster = { x: number; y: number; z: number; weight: number; count: number };
/** Lamps gathered into groups at most about `size` metres wide, heaviest first: where a few real lights stand in for many. */
export function lampClusters(lamps: readonly VolumeLamp[], size: number): LampCluster[] {
  const cells = new Map<string, LampCluster>();
  for (const { x, y, z, weight } of lamps) {
    const key = `${Math.floor(x / size)},${Math.floor(y / size)},${Math.floor(z / size)}`, c = cells.get(key);
    if (!c) { cells.set(key, { x, y, z, weight, count: 1 }); continue; }
    const t = weight / (c.weight + weight);
    c.x += (x - c.x) * t; c.y += (y - c.y) * t; c.z += (z - c.z) * t; c.weight += weight; c.count++;
  }
  return [...cells.values()].sort((a, b) => b.weight - a.weight);
}
