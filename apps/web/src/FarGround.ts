// #10191: the ground of a large world. Every square of 256 m has a simple form, heights every 32 m, and one number: how far
// that form misses the real ground. All simple squares together are one mesh over the whole world, there from the first
// picture on; the real ground (2 m, WorldEntityLayer's sectors) is made for the squares near the camera, and for those
// farther off whose miss the eye would still see. In the frame in which a square's real ground appears, its simple one
// goes, and the other way round: never both, never neither.
// Pure geometry and numbers: no model, no DOM (FarGround.test.ts). A file of its own that only a large world's page loads;
// what every page asks (is this ground large?) is in ground-size.ts.
import * as THREE from 'three';
import { BLOCK_M, blocksOf, type Blocks, type Extent } from './ground-size.ts';

/** The simple form's step; its cells along a square's side. */
export const FAR_STEP_M = 32, FAR_CELLS = BLOCK_M / FAR_STEP_M;
/** Real ground at least this near, however well the simple form fits: what stands, walks and drapes there needs it. */
export const REAL_WITHIN_M = 400;
/** The simple form is drawn while its miss is under so many points of the screen. */
export const MISS_PX = 1;
/** Real ground goes again beyond this many times the distance at which it came. */
export const KEEP_RATIO = 1.3;

/** What is drawn of a square, where the world gives it ready (a sheet: v2-engine/source/sheet-ground.ts): at its 9 by 9
 *  corners the height (NaN: no ground), the mean slope to +x and +z and the steepest round each; in its 8 by 8 cells the
 *  lowest and highest height; and how far the simple form misses. */
export type SquareForm = { height: Float32Array; lean: Float32Array; steep: Float32Array; low: Float32Array; high: Float32Array; miss: number };
/** The ground as this file reads it: a 64 m tile's heights, 65 by 65, a metre apart, edges shared; or, where the whole ground
 *  is not in the page, each square's form and a place's height and steepest slope. */
export type TileSource = { extent: Extent; tile: (tx: number, tz: number) => ArrayLike<number>; form?: (x: number, z: number) => SquareForm | null; point?: (x: number, z: number) => [number, number] };
const TILE = 64, ROW = TILE + 1, PER = BLOCK_M / TILE, HALF = FAR_STEP_M;
/** Colours places: `at` has x, height, z and slope of each, `rgb` gets linear colours; `done` when they are final. */
export type Colourer = (at: Float64Array, done: (rgb: Float32Array) => void) => void;
/** A square that changed: its bounds, lowest and highest ground, and whether its real ground is drawn now. */
export type GroundChange = { n: number; x0: number; z0: number; x1: number; z1: number; low: number; high: number; real: boolean };
/** Raw values of the 32 m cells, on the world's own grid (rows from the first cell). */
export type GroundCells = { x: number; z: number; step: number; nx: number; nz: number; low: Float32Array; high: Float32Array };
/** Places a corner's mean colour is taken from, each way round it (m): the middles of 8 m squares. */
const AROUND = [-12, -4, 4, 12];
/** The corners have the ground's mean colour round them, as the real ground's corners have theirs. A picture over the whole
 *  world, a point every so many metres, holds how much each place differs from what its corners give: what is a few metres
 *  wide (a vein, a track, a shore) shows from far off, where corners 32 m apart would lose it. First 8 m, then 4. */
const POINT_M = 4, POINTS = BLOCK_M / POINT_M, SAME = THREE.DataUtils.toHalfFloat(1);

/** Corners of a square's simple form: 9 by 9 on the ground, then a wall's foot under each corner of its edge. */
const TOP = (FAR_CELLS + 1) ** 2, FOOT = FAR_CELLS * 4, CORNERS = TOP + FOOT, INDICES = (FAR_CELLS ** 2 * 2 + FOOT * 2) * 3;
/** The edge once round, as corner numbers, with the ground on its left hand (so that the wall faces out). */
const RIM: number[] = [];
for (let i = 0; i < FAR_CELLS; i++) RIM.push(i);
for (let j = 0; j < FAR_CELLS; j++) RIM.push(j * (FAR_CELLS + 1) + FAR_CELLS);
for (let i = FAR_CELLS; i > 0; i--) RIM.push(FAR_CELLS * (FAR_CELLS + 1) + i);
for (let j = FAR_CELLS; j > 0; j--) RIM.push(j * (FAR_CELLS + 1));

export class FarGround {
  readonly blocks: Blocks;
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
  /** A square's largest miss, lowest and highest ground, in metres; in rows from the first square. */
  readonly miss: Float32Array; readonly low: Float32Array; readonly high: Float32Array;
  readonly stats = { blocks: 0, hidden: 0, sharp: 0 };
  /** Each place's colour over what its corners give there (1: the same), rows from the world's first corner; and the squares
   *  that have it only every 8 m. */
  readonly picture: THREE.DataTexture;
  private readonly blurred = new Set<number>();
  private readonly hidden = new Set<number>();
  /** Heights at the corners, one grid over the whole world (rows of `gw`); NaN outside the ground. */
  private readonly grid: Float32Array; private readonly gw: number; private readonly gh: number;
  private readonly tiles: readonly [number, number, number, number];
  /** Per cell, from the real ground in it: the mean slope to +x and +z of its four quarters, and its steepest (rise over run). */
  private readonly lean: Float32Array; private readonly steepest: Float32Array;
  /** The same at the corners, where the source gives forms: mean slope to +x and +z, steepest slope. */
  private readonly corners: Float32Array | null;
  private readonly position: THREE.BufferAttribute; private readonly normal: THREE.BufferAttribute; private readonly color: THREE.BufferAttribute; private readonly steep: THREE.BufferAttribute; private readonly index: THREE.BufferAttribute;
  private readonly cells: GroundCells;
  /** The last changes, oldest first; `count` goes up with each (the mesh's `userData.changes`). */
  readonly changes: { count: number; list: GroundChange[] } = { count: 0, list: [] };
  private readonly source: TileSource;

  constructor(source: TileSource, material: THREE.MeshStandardMaterial) {
    this.source = source; const { extent } = source, b = this.blocks = blocksOf(extent), n = b.nx * b.nz;
    this.tiles = [Math.floor(extent[0] / TILE), Math.floor(extent[1] / TILE), Math.ceil(extent[2] / TILE) - 1, Math.ceil(extent[3] / TILE) - 1];
    this.miss = new Float32Array(n); this.low = new Float32Array(n); this.high = new Float32Array(n);
    this.gw = b.nx * FAR_CELLS + 1; this.gh = b.nz * FAR_CELLS + 1; this.grid = new Float32Array(this.gw * this.gh).fill(NaN);
    const cx = b.nx * FAR_CELLS, cz = b.nz * FAR_CELLS; this.lean = new Float32Array(source.form ? 0 : cx * cz * 8); this.steepest = new Float32Array(source.form ? 0 : cx * cz); this.corners = source.form ? new Float32Array(this.gw * this.gh * 3) : null;
    this.cells = { x: b.x * BLOCK_M, z: b.z * BLOCK_M, step: FAR_STEP_M, nx: cx, nz: cz, low: new Float32Array(cx * cz).fill(NaN), high: new Float32Array(cx * cz).fill(NaN) };
    const g = new THREE.BufferGeometry();
    this.position = new THREE.BufferAttribute(new Float32Array(n * CORNERS * 3), 3); this.normal = new THREE.BufferAttribute(new Float32Array(n * CORNERS * 3), 3); this.index = new THREE.BufferAttribute(new Uint32Array(n * INDICES), 1);
    this.color = new THREE.BufferAttribute(new Float32Array(n * CORNERS * 3), 3); this.steep = new THREE.BufferAttribute(new Uint8Array(n * CORNERS), 1, true);
    g.setAttribute('position', this.position); g.setAttribute('normal', this.normal); g.setAttribute('color', this.color); g.setAttribute('_steep', this.steep); g.setIndex(this.index);
    const uv = new Float32Array(n * CORNERS * 2);
    for (let k = 0; k < n; k++) for (let c = 0; c < CORNERS; c++) { const [i, j] = this.corner(k, c), o = (k * CORNERS + c) * 2; uv[o] = i / (this.gw - 1); uv[o + 1] = j / (this.gh - 1); }
    g.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
    const map = this.picture = new THREE.DataTexture(new Uint16Array(n * POINTS * POINTS * 4).fill(SAME), b.nx * POINTS, b.nz * POINTS, THREE.RGBAFormat, THREE.HalfFloatType); map.magFilter = THREE.LinearFilter; map.minFilter = THREE.LinearMipmapLinearFilter; map.generateMipmaps = true; map.anisotropy = 8; map.needsUpdate = true;
    material.map = map;
    this.mesh = new THREE.Mesh(g, material); this.mesh.name = 'far ground'; this.mesh.userData.farGround = true; this.mesh.userData.cells = this.cells; this.mesh.userData.changes = this.changes; this.mesh.receiveShadow = true; this.mesh.matrixAutoUpdate = false;
    this.stats.blocks = n;
  }
  /** Reads the ground and lays the simple form out, a row of squares a step; `only`: the squares these tiles touch. */
  *lay(colours: Colourer, only?: Iterable<string>): Generator<void> {
    const { nx, nz, x: bx, z: bz } = this.blocks, all: number[] = [];
    if (only) {
      const touched = new Set<number>();
      for (const key of only) { const [tx, tz] = key.split(',').map(Number), i = Math.floor(tx / PER) - bx, j = Math.floor(tz / PER) - bz; if (i >= 0 && j >= 0 && i < nx && j < nz) touched.add(j * nx + i); }
      all.push(...touched);
    } else for (let k = 0; k < nx * nz; k++) all.push(k);
    for (let i = 0; i < all.length; i++) { this.read(all[i]); if (i % nx === nx - 1) yield; }
    // a corner on a square's edge is its neighbours' too
    const write = new Set<number>(); for (const k of all) for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) { const i = k % nx + di, j = Math.floor(k / nx) + dj; if (i >= 0 && j >= 0 && i < nx && j < nz) write.add(j * nx + i); }
    const blocks = [...write].sort((a, b) => a - b);
    for (let i = 0; i < blocks.length; i++) { this.write(blocks[i]); if (i % (nx * 4) === nx * 4 - 1) yield; }
    this.mesh.geometry.computeBoundingSphere(); this.mesh.geometry.computeBoundingBox();
    for (let i = 0; i < blocks.length; i += nx) { this.paint(blocks.slice(i, i + nx), colours); yield; }
    if (only) for (const k of all) this.changed(k);
  }
  private has(tx: number, tz: number) { return tx >= this.tiles[0] && tz >= this.tiles[1] && tx <= this.tiles[2] && tz <= this.tiles[3]; }
  /** One square from its tiles: the corners' heights exactly, then what the simple form leaves out of the rest. */
  private read(k: number) {
    const { nx, x: bx, z: bz } = this.blocks, { cells } = this, bi = k % nx, bj = Math.floor(k / nx), Q = HALF / 2; let miss = 0, low = Infinity, high = -Infinity;
    if (this.source.form && this.corners) {
      const f = this.source.form(bx + bi, bz + bj), W = FAR_CELLS + 1;
      for (let j = 0; j < W; j++) for (let i = 0; i < W; i++) {
        const g = (bj * FAR_CELLS + j) * this.gw + bi * FAR_CELLS + i, o = j * W + i; if (f && !Number.isNaN(f.height[o])) { this.grid[g] = f.height[o]; this.corners[g * 3] = f.lean[o * 2]; this.corners[g * 3 + 1] = f.lean[o * 2 + 1]; this.corners[g * 3 + 2] = f.steep[o]; }
        if (i === FAR_CELLS || j === FAR_CELLS) continue;
        const cell = (bj * FAR_CELLS + j) * cells.nx + bi * FAR_CELLS + i, c = j * FAR_CELLS + i, lo = f ? f.low[c] : NaN, hi = f ? f.high[c] : NaN; cells.low[cell] = lo; cells.high[cell] = hi; if (lo < low) low = lo; if (hi > high) high = hi;
      }
      this.miss[k] = f?.miss ?? 0; this.low[k] = low; this.high[k] = high; return;
    }
    for (let tj = 0; tj < PER; tj++) for (let ti = 0; ti < PER; ti++) {
      const tx = (bx + bi) * PER + ti, tz = (bz + bj) * PER + tj; if (!this.has(tx, tz)) continue;
      const t = this.source.tile(tx, tz), gi = bi * FAR_CELLS + ti * 2, gj = bj * FAR_CELLS + tj * 2;
      for (let j = 0; j <= 2; j++) for (let i = 0; i <= 2; i++) this.grid[(gj + j) * this.gw + gi + i] = t[j * HALF * ROW + i * HALF];
      for (let j = 0; j < 2; j++) for (let i = 0; i < 2; i++) {
        const o = j * HALF * ROW + i * HALF, a = t[o], b = t[o + HALF], c = t[o + HALF * ROW], d = t[o + HALF * ROW + HALF], cell = (gj + j) * cells.nx + gi + i; let lo = Infinity, hi = -Infinity, steep = 0;
        for (let v = 0; v <= HALF; v++) for (let u = 0; u <= HALF; u++) {
          const at = o + v * ROW + u, y = t[at], s = u / HALF, r = v / HALF, off = Math.abs(y - (s + r <= 1 ? a + (b - a) * s + (c - a) * r : d + (c - d) * (1 - s) + (b - d) * (1 - r)));
          if (off > miss) miss = off; if (y < lo) lo = y; if (y > hi) hi = y;
          if (u < HALF && v < HALF) { const dx = t[at + 1] - y, dz = t[at + ROW] - y, l = dx * dx + dz * dz; if (l > steep) steep = l; }
        }
        cells.low[cell] = lo; cells.high[cell] = hi; this.steepest[cell] = Math.sqrt(steep); if (lo < low) low = lo; if (hi > high) high = hi;
        for (let q = 0; q < 4; q++) { // the mean slope of each quarter: what it rises from side to side
          const f = o + (q >> 1) * Q * ROW + (q & 1) * Q; let x = 0, z = 0;
          for (let e = 0; e <= Q; e++) { const w = e === 0 || e === Q ? 0.5 : 1; x += w * (t[f + e * ROW + Q] - t[f + e * ROW]); z += w * (t[f + Q * ROW + e] - t[f + e]); }
          this.lean[(cell * 4 + q) * 2] = x / (Q * Q); this.lean[(cell * 4 + q) * 2 + 1] = z / (Q * Q);
        }
      }
    }
    this.miss[k] = miss; this.low[k] = low; this.high[k] = high;
  }
  /** A square's corners from what was read: place, the real ground's mean normal round each, its steepest slope there. */
  private write(k: number) {
    const { nx, x: bx, z: bz } = this.blocks, { cells } = this, p = this.position.array as Float32Array, n = this.normal.array as Float32Array, s = this.steep.array as Uint8Array, foot = this.miss[k] + 0.05;
    for (let c = 0; c < CORNERS; c++) {
      const [i, j] = this.corner(k, c), y = this.grid[j * this.gw + i], o = (k * CORNERS + c) * 3, h = Number.isNaN(y) ? 0 : y; let x = 0, z = 0, m = 0, steep = 0;
      if (this.corners && !Number.isNaN(y)) { const g = (j * this.gw + i) * 3; x = this.corners[g]; z = this.corners[g + 1]; steep = this.corners[g + 2]; m = 1; }
      else if (!this.corners) for (let q = 0; q < 4; q++) { // the quarter of each cell round the corner that touches it
        const ci = i - 1 + (q & 1), cj = j - 1 + (q >> 1); if (ci < 0 || cj < 0 || ci >= cells.nx || cj >= cells.nz) continue;
        const cell = cj * cells.nx + ci; if (Number.isNaN(cells.low[cell])) continue;
        x += this.lean[(cell * 4 + 3 - q) * 2]; z += this.lean[(cell * 4 + 3 - q) * 2 + 1]; m++; steep = Math.max(steep, this.steepest[cell]);
      }
      p[o] = bx * BLOCK_M + i * FAR_STEP_M; p[o + 1] = h - (c < TOP ? 0 : foot); p[o + 2] = bz * BLOCK_M + j * FAR_STEP_M;
      if (m) { x /= m; z /= m; } const l = Math.hypot(x, 1, z); n[o] = -x / l; n[o + 1] = 1 / l; n[o + 2] = -z / l; s[k * CORNERS + c] = Math.round(255 * Math.min(1, steep));
    }
    this.fill(k); this.send(k, this.position, this.normal, this.steep, this.index);
  }
  /** A corner's place in the world's grid (a wall's foot: the corner above it). */
  private corner(k: number, c: number): [number, number] {
    const top = c < TOP ? c : RIM[c - TOP], w = FAR_CELLS + 1; return [(k % this.blocks.nx) * FAR_CELLS + top % w, Math.floor(k / this.blocks.nx) * FAR_CELLS + Math.floor(top / w)];
  }
  private send(k: number, ...what: THREE.BufferAttribute[]) { for (const a of what) { const n = a.array.length / (this.blocks.nx * this.blocks.nz); a.addUpdateRange(k * n, n); a.needsUpdate = true; } }
  /** One place of the real ground as `Colourer` wants it: x, height, z, slope. */
  private sample(at: Float64Array, o: number, px: number, pz: number) {
    const [tx0, tz0, tx1, tz1] = this.tiles, x = Math.min(Math.max(px, tx0 * TILE), (tx1 + 1) * TILE - 1), z = Math.min(Math.max(pz, tz0 * TILE), (tz1 + 1) * TILE - 1); at[o] = x; at[o + 2] = z;
    if (this.source.point) { [at[o + 1], at[o + 3]] = this.source.point(x, z); return; }
    const tx = Math.floor(x / TILE), tz = Math.floor(z / TILE), t = this.source.tile(tx, tz), v = (z - tz * TILE) * ROW + x - tx * TILE, y = t[v];
    at[o + 1] = y; at[o + 3] = Math.hypot(t[v + 1] - y, t[v + ROW] - y);
  }
  /** Points of a square's picture from (i, j), `wide` each way: the colour there over what the two triangles give. */
  private point(k: number, i: number, j: number, wide: number, rgb: Float32Array, q: number) {
    const out = this.picture.image.data as unknown as Uint16Array, row = this.blocks.nx * POINTS, first = (Math.floor(k / this.blocks.nx) * POINTS + j) * row + (k % this.blocks.nx) * POINTS + i, per = FAR_STEP_M / POINT_M, W = FAR_CELLS + 1;
    const u = (i + wide / 2) / per, v = (j + wide / 2) / per, ci = Math.floor(u), cj = Math.floor(v), s = u - ci, r = v - cj, a = (k * CORNERS + cj * W + ci) * 3, b = a + 3, c = a + W * 3, d = c + 3, col = this.color.array;
    for (let e = 0; e < 3; e++) {
      const mean = s + r <= 1 ? col[a + e] + (col[b + e] - col[a + e]) * s + (col[c + e] - col[a + e]) * r : col[d + e] + (col[c + e] - col[d + e]) * (1 - s) + (col[b + e] - col[d + e]) * (1 - r), half = THREE.DataUtils.toHalfFloat(Math.min(16, rgb[q + e] / Math.max(mean, 1e-4)));
      for (let y = 0; y < wide; y++) for (let x = 0; x < wide; x++) out[(first + y * row + x) * 4 + e] = half;
    }
  }
  /** Sends a square's part of the picture. */
  private sendPicture(k: number) {
    const wide = this.blocks.nx * POINTS, from = Math.floor(k / this.blocks.nx) * POINTS * wide + (k % this.blocks.nx) * POINTS;
    for (let j = 0; j < POINTS; j++) this.picture.addUpdateRange((from + j * wide) * 4, POINTS * 4);
    this.picture.needsUpdate = true;
  }
  /** Gives the nearest square that has its colours only every 8 m the finer ones, those drawn now first; false when none is left. */
  sharpen(eye: { x: number; y: number; z: number }, colours: Colourer): boolean {
    let k = -1, near = Infinity; for (const b of this.blurred) { const d = this.distance(b, eye.x, eye.y, eye.z) + (this.hidden.has(b) ? 1e6 : 0); if (d < near) { near = d; k = b; } }
    if (k < 0) return false;
    this.blurred.delete(k); const { nx, x: bx, z: bz } = this.blocks, i0 = (k % nx) * POINTS, j0 = Math.floor(k / nx) * POINTS, at = new Float64Array(POINTS * POINTS * 4);
    for (let j = 0; j < POINTS; j++) for (let i = 0; i < POINTS; i++) this.sample(at, (j * POINTS + i) * 4, bx * BLOCK_M + (i0 + i + 0.5) * POINT_M, bz * BLOCK_M + (j0 + j + 0.5) * POINT_M);
    colours(at, (rgb) => {
      if (this.blurred.has(k)) return; // laid anew meanwhile
      for (let j = 0; j < POINTS; j++) for (let i = 0; i < POINTS; i++) this.point(k, i, j, 1, rgb, (j * POINTS + i) * 3);
      this.sendPicture(k);
    });
    this.stats.sharp = this.blocks.nx * this.blocks.nz - this.blurred.size; return true;
  }
  /** The corners' colours: the mean of the real ground's round each, by the same rule; and the picture's first form. */
  private paint(blocks: readonly number[], colours: Colourer) {
    const N = AROUND.length, each = N * N, at = new Float64Array(blocks.length * TOP * each * 4), wide = this.blocks.nx * POINTS; let o = 0;
    for (const k of blocks) for (let c = 0; c < TOP; c++) {
      const [i, j] = this.corner(k, c), cx = this.blocks.x * BLOCK_M + i * FAR_STEP_M, cz = this.blocks.z * BLOCK_M + j * FAR_STEP_M;
      for (const dz of AROUND) for (const dx of AROUND) { this.sample(at, o, cx + dx, cz + dz); o += 4; }
    }
    colours(at, (rgb) => {
      const out = this.color.array as Float32Array, two = 8 / POINT_M;
      blocks.forEach((k, n) => {
        this.blurred.add(k);
        for (let c = 0; c < TOP; c++) for (let e = 0; e < 3; e++) { let sum = 0; for (let q = 0; q < each; q++) sum += rgb[((n * TOP + c) * each + q) * 3 + e]; out[(k * CORNERS + c) * 3 + e] = sum / each; }
        for (let r = 0; r < FOOT; r++) for (let e = 0; e < 3; e++) out[(k * CORNERS + TOP + r) * 3 + e] = out[(k * CORNERS + RIM[r]) * 3 + e];
        for (let c = 0; c < TOP; c++) for (let q = 0; q < each; q++) { // every 8 m of it, two points wide
          const i = (c % (FAR_CELLS + 1)) * 4 + q % N - 2, j = Math.floor(c / (FAR_CELLS + 1)) * 4 + Math.floor(q / N) - 2;
          if (i >= 0 && j >= 0 && i * two < POINTS && j * two < POINTS) this.point(k, i * two, j * two, two, rgb, ((n * TOP + c) * each + q) * 3);
        }
        this.send(k, this.color); this.sendPicture(k);
      });
    });
  }
  /** The square's triangles into its own stretch of the index, or none of them. */
  private fill(k: number) {
    const ix = this.index.array as Uint32Array, from = k * INDICES, v = k * CORNERS, w = FAR_CELLS + 1, { nx, x: bx, z: bz } = this.blocks; let o = from;
    ix.fill(0, from, from + INDICES); if (this.hidden.has(k)) return;
    const there = (i: number, j: number) => this.has((bx + k % nx) * PER + (i >> 1), (bz + Math.floor(k / nx)) * PER + (j >> 1));
    for (let j = 0; j < FAR_CELLS; j++) for (let i = 0; i < FAR_CELLS; i++) { if (!there(i, j)) continue; const a = v + j * w + i, b = a + 1, c = a + w, d = c + 1; ix[o++] = a; ix[o++] = c; ix[o++] = b; ix[o++] = b; ix[o++] = c; ix[o++] = d; }
    for (let r = 0; r < FOOT; r++) {
      const s = (r + 1) % FOOT, side = Math.floor(r / FAR_CELLS), along = r % FAR_CELLS, last = FAR_CELLS - 1;
      if (!(side === 0 ? there(along, 0) : side === 1 ? there(last, along) : side === 2 ? there(last - along, last) : there(0, last - along))) continue;
      const a = v + RIM[r], b = v + RIM[s], af = v + TOP + r, bf = v + TOP + s; ix[o++] = a; ix[o++] = b; ix[o++] = af; ix[o++] = b; ix[o++] = bf; ix[o++] = af;
    }
  }
  private place(key: string): number | null {
    const [x, z] = key.split(',').map(Number), i = x - this.blocks.x, j = z - this.blocks.z; return i < 0 || j < 0 || i >= this.blocks.nx || j >= this.blocks.nz ? null : j * this.blocks.nx + i;
  }
  /** Leaves a square's simple form out (its real ground is drawn from this frame on), or draws it again. */
  hide(key: string, hidden: boolean) {
    const k = this.place(key); if (k === null || this.hidden.has(k) === hidden) return;
    if (hidden) this.hidden.add(k); else this.hidden.delete(k);
    this.fill(k); this.send(k, this.index); this.stats.hidden = this.hidden.size; this.changed(k);
  }
  private changed(k: number) {
    const x0 = (this.blocks.x + k % this.blocks.nx) * BLOCK_M, z0 = (this.blocks.z + Math.floor(k / this.blocks.nx)) * BLOCK_M, { list } = this.changes;
    list.push({ n: ++this.changes.count, x0, z0, x1: x0 + BLOCK_M, z1: z0 + BLOCK_M, low: this.low[k], high: this.high[k], real: this.hidden.has(k) }); if (list.length > 128) list.shift();
  }
  isHidden(key: string) { const k = this.place(key); return k !== null && this.hidden.has(k); }
  missOf(key: string) { const k = this.place(key); return k === null ? 0 : this.miss[k]; }
  /** How far the eye is from a square's own box. */
  distance(k: number, x: number, y: number, z: number): number {
    const x0 = (this.blocks.x + k % this.blocks.nx) * BLOCK_M, z0 = (this.blocks.z + Math.floor(k / this.blocks.nx)) * BLOCK_M;
    return Math.hypot(Math.max(x0 - x, 0, x - x0 - BLOCK_M), Math.max(this.low[k] - y, 0, y - this.high[k]), Math.max(z0 - z, 0, z - z0 - BLOCK_M));
  }
  /** The squares that need their real ground, nearest first, seen from there; `perM`: points of the screen that a metre fills
   *  at a metre's distance. `had`: squares that have it now, which keep it a little longer. */
  wanted(eye: { x: number; y: number; z: number }, perM: number, had?: { has(square: string): boolean }): string[] {
    const out: [number, string][] = [], { nx, nz, x: bx, z: bz } = this.blocks;
    for (let k = 0; k < nx * nz; k++) {
      if (this.low[k] > this.high[k]) continue; // no ground there
      const d = this.distance(k, eye.x, eye.y, eye.z), key = `${bx + k % nx},${bz + Math.floor(k / nx)}`, far = Math.max(REAL_WITHIN_M, this.miss[k] * perM / MISS_PX);
      if (d <= far * (had?.has(key) ? KEEP_RATIO : 1)) out.push([d, key]);
    }
    return out.sort((a, b) => a[0] - b[0]).map(([, key]) => key);
  }
  dispose() { this.mesh.geometry.dispose(); this.picture.dispose(); }
}
