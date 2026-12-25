// The light volume goes over from one state of the lamps to the next, in the texture it is in (groups/volume.ts): swapped
// whole, the ground under a lamp that has moved on would change its brightness in one picture. No second texture, and no
// more is worked out and sent than what changes: a lamp's pool is a few hundred cells of a grid of hundreds of thousands.
import type { VolumeGrid } from './light-volume.ts';

/** The most a cell's light changes in one picture, as a share of the brighter of the two states: where a lamp comes to a dark place, it is all there after 1 / STEP pictures. */
export const STEP = 0.003;
/** A cell darker than this (1/m²) is taken for this bright: nobody sees a share of next to nothing. */
const DARK = 0.02;
/** Cells of one slice to hand to the card: x, y and z of the first, and how many there are along x and y. */
export type Piece = { x: number; y: number; z: number; nx: number; ny: number };
type Slice = { x0: number; x1: number; y0: number; y1: number; most: number; at: number; same: boolean };

export class VolumeFade {
  private readonly slices: (Slice | null)[]; private next = 0; private left: number; private seconds = 0;
  private readonly grid: VolumeGrid; private readonly shown: Uint16Array; private readonly to: Float32Array; private readonly half: Uint16Array;
  private readonly lasts: number; private readonly toHalf: (v: number) => number; private readonly fromHalf: (v: number) => number;
  /** `shown`: the half floats in the texture, written here as they change. `to` and `half`: what they are to become. */
  constructor(grid: VolumeGrid, shown: Uint16Array, to: Float32Array, half: Uint16Array, lasts: number, toHalf: (v: number) => number, fromHalf: (v: number) => number) {
    this.grid = grid; this.shown = shown; this.to = to; this.half = half; this.lasts = lasts; this.toHalf = toHalf; this.fromHalf = fromHalf;
    this.slices = Array.from({ length: grid.nz }, () => null); this.left = grid.nz;
  }
  get done() { return this.left === 0; }
  /** One picture further, for about `ms`: what `send` is given has changed. */
  step(dt: number, ms: number, send: (piece: Piece) => void) {
    const { nx, nz } = this.grid, until = performance.now() + ms, share = Math.min(1, (this.seconds += dt) / this.lasts);
    for (let n = 0; n < nz && this.left; n++) {
      const z = this.next, s = this.slices[z]; this.next = (z + 1) % nz;
      if (!s) { const first = this.slices[z] = this.begin(z); if (first.at === 1) this.left--; if (!first.same) send({ x: 0, y: 0, z, nx, ny: this.grid.ny }); }
      else if (s.at < 1 && (share === 1 || (share - s.at) * s.most > STEP / 3)) { this.further(z, s, Math.min(share, s.at + STEP / s.most)); if (s.at === 1) this.left--; send({ x: s.x0, y: s.y0, z, nx: s.x1 - s.x0 + 1, ny: s.y1 - s.y0 + 1 }); }
      if (performance.now() >= until) return;
    }
  }
  /** What changes too little to be seen is done at once; the rest lies in a rectangle. */
  private begin(z: number): Slice {
    const { nx, ny } = this.grid, { shown, half, to, fromHalf } = this, s: Slice = { x0: nx, x1: -1, y0: ny, y1: -1, most: 0, at: 1, same: true };
    for (let y = 0, q = z * ny * nx * 4; y < ny; y++) for (let x = 0; x < nx; x++, q += 4) {
      if (shown[q + 3] === half[q + 3] && shown[q] === half[q] && shown[q + 1] === half[q + 1] && shown[q + 2] === half[q + 2]) continue;
      s.same = false; let far = 0; for (let c = q; c < q + 4; c++) far = Math.max(far, Math.abs(to[c] - fromHalf(shown[c])));
      far /= Math.max(DARK, fromHalf(shown[q + 3]), to[q + 3]);
      if (far <= STEP) { for (let c = q; c < q + 4; c++) shown[c] = half[c]; continue; }
      s.most = Math.max(s.most, far); s.at = 0; s.x0 = Math.min(s.x0, x); s.x1 = Math.max(s.x1, x); s.y0 = Math.min(s.y0, y); s.y1 = Math.max(s.y1, y);
    }
    return s;
  }
  private further(z: number, s: Slice, at: number) {
    const { nx, ny } = this.grid, { shown, half, to, toHalf, fromHalf } = this, k = at >= 1 ? 1 : (at - s.at) / (1 - s.at);
    for (let y = s.y0; y <= s.y1; y++) for (let c = ((z * ny + y) * nx + s.x0) * 4, end = c + (s.x1 - s.x0 + 1) * 4; c < end; c++) {
      if (shown[c] !== half[c]) { if (k === 1) shown[c] = half[c]; else { const v = fromHalf(shown[c]); shown[c] = toHalf(v + (to[c] - v) * k); } }
    }
    s.at = at >= 1 ? 1 : at;
  }
}
