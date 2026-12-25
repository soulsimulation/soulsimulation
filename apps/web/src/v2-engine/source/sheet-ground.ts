// #10191: a large world's ground as the page holds it: from afar (far-ground.ts's sheets: a height every 32 m) for the whole
// world, and the full tiles of the squares near the camera. It answers whoever asks for the ground. Where a square's tiles
// are here it answers from them, as in a smaller world; elsewhere from the two triangles of the 32 m cell, the very ones the
// simple ground draws (FarGround.ts), so that what stands there stands on what is seen.
import { TILE_M, TILE_N, Terrain, tileKey, tileOf } from '@souls/ground';
import type { SquareForm } from '../../FarGround.ts';
import { BLOCK_M } from '../../ground-size.ts';
import { NO_GROUND, type GroundMsg, type Sheet } from './far-ground.ts';

/** A sheet's points and cells along a side, a cell's side, the sheet's; a square's cells, tiles and sheets' squares along a side. */
const CELLS = 64, POINTS = CELLS + 1, CELL_M = 32, SIDE_M = CELLS * CELL_M, IN = BLOCK_M / CELL_M, PER = BLOCK_M / TILE_M, SQUARES = SIDE_M / BLOCK_M;
/** From where on one sees that a thing stands on the full ground and not on its simple form, m. */
const ROUGH_M = 0.02;
const at = (x: number, z: number) => `${x},${z}`;

export class SheetGround {
  /** Asks the stream for squares (V2Bridge.wantGround). */
  ask: (squares: [number, number][]) => void = () => {};
  /** Hears of ground that is another than before: its tiles' keys, and whether full tiles came or a sheet changed. */
  on: ((tiles: Set<string>, what: 'sheet' | 'square') => void) | null = null;
  /** Files that did not come yet, by kind and place, with how often they were tried. */
  readonly late = new Map<string, number>();
  private readonly sheets = new Map<string, Sheet>();
  private readonly miss = new Map<string, number>();
  private readonly full = new Map<string, Map<string, Float32Array>>();
  private asked = '';
  // the tile asked for last: a square's mesh asks for the same one thousands of times in a row
  private lastX = NaN; private lastZ = NaN; private last: Float32Array | undefined;
  private tileAt(tx: number, tz: number): Float32Array | undefined {
    if (tx !== this.lastX || tz !== this.lastZ) { this.lastX = tx; this.lastZ = tz; this.last = this.full.get(at(Math.floor(tx / PER), Math.floor(tz / PER)))?.get(tileKey(tx, tz)); }
    return this.last;
  }
  private waiting: { squares: string[]; go: () => void }[] = [];

  receive(m: GroundMsg): void {
    if (m.t === 'late') { this.late.set(`${m.what} ${at(m.x, m.z)}`, m.tries); return; }
    if (m.t === 'square') {
      const key = at(m.x, m.z), tiles = new Map<string, Float32Array>(); this.late.delete(`square ${key}`);
      for (const [tx, tz, bytes] of m.tiles) {
        if (bytes.byteLength !== TILE_N * TILE_N * 4) continue;
        const mm = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), h = new Float32Array(TILE_N * TILE_N);
        for (let i = 0; i < h.length; i++) h[i] = mm.getInt32(i * 4, true) / 1000;
        tiles.set(tileKey(tx, tz), h);
      }
      this.full.set(key, tiles); this.lastX = NaN; this.waiting = this.waiting.filter((w) => { if (!w.squares.every((k) => this.full.has(k))) return true; w.go(); return false; });
      this.on?.(new Set(tiles.keys()), 'square'); return;
    }
    const changed = new Set<string>(), all = (x: number, z: number) => { for (let j = 0; j < PER; j++) for (let i = 0; i < PER; i++) changed.add(tileKey(x * PER + i, z * PER + j)); };
    for (const [x, z] of m.gone) { this.sheets.delete(at(x, z)); for (let j = 0; j < SQUARES; j++) for (let i = 0; i < SQUARES; i++) if (this.miss.delete(at(x * SQUARES + i, z * SQUARES + j))) all(x * SQUARES + i, z * SQUARES + j); }
    for (const s of m.sheets) {
      this.sheets.set(at(s.x, s.z), s); this.late.delete(`sheet ${at(s.x, s.z)}`);
      for (const q of s.squares) this.miss.set(at(q.x, q.z), q.miss / 1000);
      for (const [x, z] of s.changed) all(x, z);
    }
    if (changed.size) this.on?.(changed, 'sheet');
  }
  /** Whether each of these sheets is here. */
  has(names: readonly { x: number; z: number }[]): boolean { return names.every((n) => this.sheets.has(at(n.x, n.z))); }
  /** The ground's bounds, m: its cells with ground. Null while there is none. */
  covered(): [number, number, number, number] | null {
    let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
    for (const s of this.sheets.values()) for (let j = 0; j < POINTS; j++) for (let i = 0; i < POINTS; i++) if (s.heights[j * POINTS + i] !== NO_GROUND) {
      const x = s.x * SIDE_M + i * CELL_M, z = s.z * SIDE_M + j * CELL_M; x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z);
    }
    return x1 > x0 && z1 > z0 ? [x0, z0, x1, z1] : null;
  }
  /** How many squares' full tiles are here. */
  get size(): number { return this.full.size; }
  held(square: string): boolean { return this.full.has(square); }
  /** Whether a square's full ground can be told from its simple form by where things stand on it. */
  rough(square: string): boolean { return (this.miss.get(square) ?? 0) > ROUGH_M; }
  /** Of a square that is here in full, the tiles that make it `rough`: what lies only on the others lies as it did. */
  roughTiles(square: string): Set<string> {
    const out = new Set<string>(), full = this.full.get(square); if (!full || !this.rough(square)) return out;
    for (const [key, h] of full) {
      const [tx, tz] = key.split(',').map(Number);
      search: for (let j = 0; j < TILE_N; j++) for (let i = 0; i < TILE_N; i++) {
        const simple = this.height(tx * TILE_M + Math.min(i, TILE_M - 1e-3), tz * TILE_M + Math.min(j, TILE_M - 1e-3));
        if (simple === null || Math.abs(h[j * TILE_N + i] - simple) > ROUGH_M) { out.add(key); break search; }
      }
    }
    return out;
  }

  /** The squares whose full ground is wanted, nearest first; the tiles of all others are given back. */
  want(squares: readonly string[]): void {
    const there = squares.filter((k) => this.miss.has(k)), key = [...there].sort().join(' '); if (key === this.asked) return;
    this.asked = key; const kept = new Set(there); for (const k of this.full.keys()) if (!kept.has(k)) this.full.delete(k); this.lastX = NaN;
    this.ask(there.map((k) => k.split(',').map(Number) as [number, number]));
  }
  /** Asks for the squares within `r` of these places and waits until they are here, at most `ms`: the first picture's ground. */
  async first(places: readonly (readonly [number, number])[], r: number, ms: number): Promise<void> {
    const far = (k: string) => { const [x, z] = k.split(',').map(Number); return Math.min(...places.map(([px, pz]) => Math.hypot(Math.max(x * BLOCK_M - px, 0, px - (x + 1) * BLOCK_M), Math.max(z * BLOCK_M - pz, 0, pz - (z + 1) * BLOCK_M)))); };
    const near = [...this.miss.keys()].map((k) => [far(k), k] as const).filter(([d]) => d <= r).sort((a, b) => a[0] - b[0]).map(([, k]) => k);
    this.want(near); if (near.every((k) => this.full.has(k))) return;
    await new Promise<void>((go) => { const w = { squares: near, go }; this.waiting.push(w); setTimeout(() => { this.waiting = this.waiting.filter((x) => x !== w); go(); }, ms); });
  }

  /** The cell at (x, z) in its sheet, and where in the cell. */
  private cell(x: number, z: number): { s: Sheet; o: number; u: number; v: number } | null {
    const i = Math.floor(x / CELL_M), j = Math.floor(z / CELL_M), sx = Math.floor(i / CELLS), sz = Math.floor(j / CELLS), s = this.sheets.get(at(sx, sz)); if (!s) return null;
    const o = (j - sz * CELLS) * POINTS + i - sx * CELLS, h = s.heights; if (h[o] === NO_GROUND || h[o + 1] === NO_GROUND || h[o + POINTS] === NO_GROUND || h[o + POINTS + 1] === NO_GROUND) return null;
    return { s, o, u: x / CELL_M - i, v: z / CELL_M - j };
  }
  /** The simple form's height at a place, m; null where there is no ground. */
  height(x: number, z: number): number | null {
    const c = this.cell(x, z); if (!c) return null; const { o, u, v } = c, H = c.s.heights, p = H[o], q = H[o + 1], r = H[o + POINTS], t = H[o + POINTS + 1];
    return (u + v <= 1 ? p + (q - p) * u + (r - p) * v : t + (r - t) * (1 - u) + (q - t) * (1 - v)) / 1000;
  }
  private slopeAt(x: number, z: number, what: (s: Sheet, o: number) => number): number {
    const c = this.cell(x, z); if (!c) return 0; const { s, o, u, v } = c;
    return (what(s, o) * (1 - u) + what(s, o + 1) * u) * (1 - v) + (what(s, o + POINTS) * (1 - u) + what(s, o + POINTS + 1) * u) * v;
  }
  /** Height and steepest slope round a place, for its colour (rock shows where the ground is steep, however little of it). */
  readonly point = (x: number, z: number): [number, number] => [this.height(x, z) ?? 0, this.slopeAt(x, z, (s, o) => s.steepest[o] / 255)];
  /** What the simple ground draws of a square (FarGround.ts); null where there is none. */
  readonly form = (bx: number, bz: number): SquareForm | null => {
    const sx = Math.floor(bx / SQUARES), sz = Math.floor(bz / SQUARES), s = this.sheets.get(at(sx, sz)), miss = this.miss.get(at(bx, bz)); if (!s || miss === undefined) return null;
    const i0 = (bx - sx * SQUARES) * IN, j0 = (bz - sz * SQUARES) * IN, W = IN + 1, f: SquareForm = { height: new Float32Array(W * W), lean: new Float32Array(W * W * 2), steep: new Float32Array(W * W), low: new Float32Array(IN * IN), high: new Float32Array(IN * IN), miss };
    for (let j = 0; j < W; j++) for (let i = 0; i < W; i++) {
      const o = (j0 + j) * POINTS + i0 + i, k = j * W + i, h = s.heights[o]; f.height[k] = h === NO_GROUND ? NaN : h / 1000; f.steep[k] = s.steepest[o] / 255; f.lean[k * 2] = s.slopeX[o] / 1024; f.lean[k * 2 + 1] = s.slopeZ[o] / 1024;
      if (i < IN && j < IN) { const c = (j0 + j) * CELLS + i0 + i, none = s.heights[o] === NO_GROUND || s.heights[o + POINTS + 1] === NO_GROUND; f.low[j * IN + i] = none ? NaN : s.lowest[c] / 1000; f.high[j * IN + i] = none ? NaN : s.highest[c] / 1000; }
    }
    return f;
  };

  /** Makes a terrain answer from here. */
  fix(t: Terrain): void {
    const base = t.ground.base, { sample, slope } = Terrain.prototype;
    const here = (x: number, z: number) => { const [tx, tz] = tileOf(x, z); return !!this.tileAt(tx, tz); };
    const mine = {
      fixed: true,
      tile: (tx: number, tz: number) => {
        const got = this.tileAt(tx, tz); if (got) return got;
        const h = new Float32Array(TILE_N * TILE_N); for (let j = 0; j < TILE_N; j++) for (let i = 0; i < TILE_N; i++) h[j * TILE_N + i] = this.height(tx * TILE_M + Math.min(i, TILE_M - 1e-3), tz * TILE_M + Math.min(j, TILE_M - 1e-3)) ?? base; return h;
      },
      sample: (x: number, z: number) => (here(x, z) ? sample.call(t, x, z) : this.height(x, z) ?? base),
      slope: (x: number, z: number) => (here(x, z) ? slope.call(t, x, z) : Math.hypot(this.slopeAt(x, z, (s, o) => s.slopeX[o] / 1024), this.slopeAt(x, z, (s, o) => s.slopeZ[o] / 1024))),
      peek: (x: number, z: number) => mine.sample(x, z),
    };
    Object.assign(t, mine);
  }
}
