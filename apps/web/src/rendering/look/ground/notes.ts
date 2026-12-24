// #9942: what the page itself must know of the square seen from above (map.ts): how high the ground is, what stands where,
// and how near everything is to that. Stones and gathered sand ask. It used to be read back from the card, and every such
// read held the page for a tenth of a second while somebody walked. So the page works it out here, by the card's own
// rules and from the same meshes, a tile at a time, the nearest first. A tile stays until something in it changes: whoever
// walks on pays only for the strip ahead.
import * as THREE from 'three';
import { edge, type MapGround, type MapScales, type MapThing, type Region } from './map.ts';
import { meets, type Square } from './still.ts';

/** Squares along a tile, and how much finer things are drawn than the ground (as in map.ts). */
const N = 128, FINE = 2, M = N * FINE;
/** Squares round a tile that the blurs reach; how far the wide one goes; every so many squares a colour is kept. */
const PAD = 32, WIDE = 20, HUE = 4, HUES = N / HUE;
/** Metres: a thing that changed may reach so far beyond the square it was counted in. */
const BEYOND = 8;
/** Tiles drawn together, so that a large mesh is gone through once for all of them. */
const BATCH = 16;
const NONE = -30000;
const STANDS = 1, LIES = 2, PLANT = 4, TENDED = 8;

/** What is drawn into a tile. `split`: what lies or stands there, gathers sand, is a plant, is tended, and is swept. */
type Drawn = { heights: Float32Array; hues: Float32Array; split: Uint8Array | null; swept: Uint8Array | null; low: number; high: number };
type Tile = { drawn: Drawn; /** From which drawn tiles around the marks were made. */ from: (Drawn | null)[]; /** Covered, gathered, plants, tended; null: nothing at all. */ marks: Uint8Array | null; made: string; old: boolean };
type Page = { a: number; b: number; wide: number; cell: number; tiles: (Tile | null)[] };
type Solid = { mesh: THREE.Mesh; box: THREE.Box3 | null; id: string; ground: boolean; tended: boolean; plant: boolean };

/** Metres from a place to the nearest point of a square. */
const away = (s: Square, x: number, z: number) => Math.hypot(Math.max(s.x0 - x, 0, x - s.x1), Math.max(s.z0 - z, 0, z - s.z1));

/** Work since the last pause, over all meshes: many small ones are as much as a large one, and one large triangle as many small ones. */
let spent = 0;
const PAUSE = 256, BANDS = 8, pay = (n: number) => { spent += n; if (spent < PAUSE) return false; spent = 0; return true; };
/** Its numbers went to the card and were let go, as the page does with the copies it merges: it cannot be drawn here. */
const gone = (mesh: THREE.Mesh) => { const g = mesh.geometry, at = g.attributes.position as THREE.BufferAttribute, many = mesh as THREE.InstancedMesh; return !(at as unknown as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute && at.array.length < at.count * at.itemSize || !!g.index && !g.index.array.length || !!many.isInstancedMesh && many.instanceMatrix.array.length < many.count * 16; };
/** Every triangle of a mesh, in the world, between two heights, once for each of these tiles that it comes near; gives control back
 *  now and then. `each` says over how many squares it went. `up`: does it face the sky? */
function* triangles(mesh: THREE.Mesh, tiles: readonly number[], squares: readonly Square[], low: number, high: number, each: (p: Float64Array, k: number, s: Square, band: number, up: boolean, a: number, b: number, c: number) => number): Generator<void, void> {
  if (gone(mesh)) return;
  const near = (x0: number, z0: number, x1: number, z1: number) => { for (const k of tiles) { const s = squares[k]; if (x0 < s.x1 && x1 > s.x0 && z0 < s.z1 && z1 > s.z0) return true; } return false; };
  const g = mesh.geometry, at = g.attributes.position as THREE.BufferAttribute, index = g.index, raw = !(at as unknown as THREE.InterleavedBufferAttribute).isInterleavedBufferAttribute && at.array instanceof Float32Array && at.itemSize === 3 ? at.array : null;
  const corners = Math.min(index ? index.count : at.count, g.drawRange.start + g.drawRange.count), many = mesh as THREE.InstancedMesh, turned = mesh.matrixWorld.determinant() < 0, p = new Float64Array(9), v = new THREE.Vector3(), m = new THREE.Matrix4();
  const copies = many.isInstancedMesh ? many.instanceMatrix.array.slice(0, many.count * 16) : null; if (!g.boundingSphere) g.computeBoundingSphere(); // the page sorts its copies as the camera goes: all of them now, in one go
  for (let n = 0; n < (copies ? many.count : 1); n++) {
    const e = copies ? m.fromArray(copies, n * 16).premultiply(mesh.matrixWorld).elements : mesh.matrixWorld.elements;
    if (copies) {
      if (pay(1)) yield;
      const { center: o, radius } = g.boundingSphere!, r = radius * Math.sqrt(Math.max(e[0] ** 2 + e[1] ** 2 + e[2] ** 2, e[4] ** 2 + e[5] ** 2 + e[6] ** 2, e[8] ** 2 + e[9] ** 2 + e[10] ** 2)), x = e[0] * o.x + e[4] * o.y + e[8] * o.z + e[12], y = e[1] * o.x + e[5] * o.y + e[9] * o.z + e[13], z = e[2] * o.x + e[6] * o.y + e[10] * o.z + e[14];
      if (y + r <= low || y - r >= high || !near(x - r, z - r, x + r, z + r)) continue;
    }
    for (let k = g.drawRange.start; k + 2 < corners; k += 3) {
      if (pay(1)) yield;
      const a = index ? index.getX(k) : k, b = index ? index.getX(k + 1) : k + 1, c = index ? index.getX(k + 2) : k + 2;
      for (let q = 0; q < 3; q++) {
        const i = q === 0 ? a : q === 1 ? b : c; let x: number, y: number, z: number;
        if (raw) { x = raw[i * 3]; y = raw[i * 3 + 1]; z = raw[i * 3 + 2]; } else { v.fromBufferAttribute(at, i); x = v.x; y = v.y; z = v.z; }
        p[q * 3] = e[0] * x + e[4] * y + e[8] * z + e[12]; p[q * 3 + 1] = e[1] * x + e[5] * y + e[9] * z + e[13]; p[q * 3 + 2] = e[2] * x + e[6] * y + e[10] * z + e[14];
      }
      if (p[1] <= low && p[4] <= low && p[7] <= low || p[1] >= high && p[4] >= high && p[7] >= high) continue;
      const x0 = Math.min(p[0], p[3], p[6]), z0 = Math.min(p[2], p[5], p[8]), x1 = Math.max(p[0], p[3], p[6]), z1 = Math.max(p[2], p[5], p[8]); if (!near(x0, z0, x1, z1)) continue;
      const up = (p[5] - p[2]) * (p[6] - p[0]) - (p[3] - p[0]) * (p[8] - p[2]); if (Math.abs(up) <= 1e-10) continue;
      for (const n of tiles) {
        const s = squares[n]; if (x0 >= s.x1 || x1 <= s.x0 || z0 >= s.z1 || z1 <= s.z0) continue;
        const large = (Math.min(x1, s.x1) - Math.max(x0, s.x0)) * (Math.min(z1, s.z1) - Math.max(z0, s.z0)) > (s.x1 - s.x0) ** 2 / BANDS; // one floor slab fills whole tiles
        for (let band = large ? 0 : -1; band < (large ? BANDS : 0); band++) if (pay(each(p, n, s, band, up > 0 !== turned, a, b, c) / 32)) yield;
      }
    }
  }
}
/** The squares of a tile whose middles lie under a triangle: calls `at(i, j, height)`, and says how many.
 *  `band`: only this one of BANDS strips, or -1 for the whole tile. */
function fill(p: Float64Array, x0: number, z0: number, step: number, side: number, band: number, at: (i: number, j: number, y: number) => void): number {
  const ax = (p[0] - x0) / step - 0.5, az = (p[2] - z0) / step - 0.5, bx = (p[3] - x0) / step - 0.5, bz = (p[5] - z0) / step - 0.5, cx = (p[6] - x0) / step - 0.5, cz = (p[8] - z0) / step - 0.5;
  const all = (bx - ax) * (cz - az) - (bz - az) * (cx - ax); let many = 0; if (!all) return 0;
  const alongX = ((p[4] - p[1]) * (cz - az) - (p[7] - p[1]) * (bz - az)) / all, alongZ = ((p[7] - p[1]) * (bx - ax) - (p[4] - p[1]) * (cx - ax)) / all;
  const j1 = Math.min(band < 0 ? side : side * (band + 1) / BANDS, Math.ceil(Math.max(az, bz, cz)));
  for (let j = Math.max(band < 0 ? 0 : side * band / BANDS, Math.ceil(Math.min(az, bz, cz))); j < j1; j++) {
    let from = Infinity, to = -Infinity;
    if (az <= j !== bz <= j) { const x = ax + (j - az) * (bx - ax) / (bz - az); if (x < from) from = x; if (x > to) to = x; }
    if (bz <= j !== cz <= j) { const x = bx + (j - bz) * (cx - bx) / (cz - bz); if (x < from) from = x; if (x > to) to = x; }
    if (cz <= j !== az <= j) { const x = cx + (j - cz) * (ax - cx) / (az - cz); if (x < from) from = x; if (x > to) to = x; }
    const i0 = Math.max(0, Math.ceil(from)), i1 = Math.min(side, Math.ceil(to)); if (i1 > i0) many += i1 - i0; for (let i = i0; i < i1; i++) at(i, j, p[1] + alongX * (i - ax) + alongZ * (j - az));
  }
  return many;
}

export class GroundNotes {
  private shown: Page | null = null; private next: Page | null = null;
  private work: Generator<void, void> | null = null;
  private marked = '';
  /** For the probe: meshes gone through for the last square, those of them that could not be drawn, and the longest piece of work so far. */
  looked = 0; missed: string[] = []; longest = 0;
  /** Still at it? */
  get busy() { return !!this.work; }
  /** Begins the tiles of a square with `side` places to each side, as fine as the picture has them. Tiles in use are kept, but for those where something `changed` or other meshes lie now. */
  start(region: Region, side: number, grounds: readonly MapGround[], standing: readonly MapThing[], scales: MapScales, changed: readonly Square[], eye: { x: number; z: number }) {
    const { x, z, size } = region, cell = size / side, wide = cell * N, a = Math.floor((x - size / 2) / wide + 1e-6), b = Math.floor((z - size / 2) / wide + 1e-6), count = Math.max(Math.ceil((x + size / 2) / wide - 1e-6) - a, Math.ceil((z + size / 2) / wide - 1e-6) - b);
    const marked = `${cell}|${scales.contact}|${scales.gather}|${scales.growth}|${scales.border}|${scales.wind}`, had = this.next ?? this.shown; if (marked !== this.marked) { this.marked = marked; changed = [{ x0: -Infinity, z0: -Infinity, x1: Infinity, z1: Infinity }]; }
    this.next = { a, b, wide: count, cell, tiles: [] }; this.work = this.make(this.next, had && had.cell === cell ? had : null, grounds, standing, scales, changed.slice(), eye.x, eye.z);
  }
  /** Works until `until` (performance.now()). */
  step(until: number): void { let last = performance.now(); while (this.work) { if (this.work.next().done) this.work = null; const now = performance.now(); if (now - last > this.longest) this.longest = now - last; last = now; if (now >= until) break; } }
  /** The new square is the one in use from here on; tiles that are not done say so (`known`), and answer with what was there. */
  turn() { if (this.next) { this.shown = this.next; this.next = null; } }
  private *make(page: Page, had: Page | null, grounds: readonly MapGround[], standing: readonly MapThing[], scales: MapScales, changed: readonly Square[], x: number, z: number): Generator<void, void> {
    const { a, b, wide, cell } = page, length = cell * N, square = (k: number): Square => ({ x0: (a + k % wide) * length, z0: (b + Math.floor(k / wide)) * length, x1: (a + k % wide + 1) * length, z1: (b + Math.floor(k / wide) + 1) * length });
    const all = Array.from({ length: wide * wide }, (_, k) => k), squares = all.map(square), solids: Solid[] = [], box = (mesh: THREE.Mesh) => { if ((mesh as THREE.InstancedMesh).isInstancedMesh) return null; const g = mesh.geometry; if (!g.boundingBox) { pay(g.attributes.position.count / 32); g.computeBoundingBox(); } return g.boundingBox!.clone().applyMatrix4(mesh.matrixWorld); };
    this.looked = 0; this.missed = []; const note = (mesh: THREE.Mesh) => { this.looked++; if (gone(mesh)) this.missed.push(mesh.name || mesh.type); };
    for (const { mesh, tended } of grounds) { note(mesh); solids.push({ mesh, box: box(mesh), id: `${mesh.id}.${mesh.geometry.id}.${(mesh.geometry.attributes.position as THREE.BufferAttribute).version ?? 0}`, ground: true, tended, plant: false }); if (pay(2)) yield; }
    for (const { object: mesh, plant } of standing) { note(mesh); solids.push({ mesh, box: box(mesh), id: String(mesh.id), ground: false, tended: false, plant }); if (pay(2)) yield; }
    yield;
    const within = (s: Solid, q: Square) => !s.box || s.box.min.x < q.x1 && s.box.max.x > q.x0 && s.box.min.z < q.z1 && s.box.max.z > q.z0;
    const drawn = new Map<number, Drawn>(), made: string[] = [];
    for (const k of all) {
      made[k] = solids.filter((s) => within(s, squares[k])).map((s) => s.id).join(); yield;
      const i = had ? k % wide + a - had.a : -1, j = had ? Math.floor(k / wide) + b - had.b : -1, t = had && i >= 0 && j >= 0 && i < had.wide && j < had.wide ? had.tiles[j * had.wide + i] : null; if (!t) { page.tiles[k] = null; continue; }
      const old = t.old || t.made !== made[k] || changed.some((c) => meets(c, squares[k], BEYOND)); page.tiles[k] = old ? { ...t, old } : t; if (!old) drawn.set(k, t.drawn);
    }
    const order = all.slice().sort((p, q) => away(squares[p], x, z) - away(squares[q], x, z)), around = (k: number) => { const out: (number | null)[] = []; for (let q = -1; q <= 1; q++) for (let p = -1; p <= 1; p++) { const i = k % wide + p, j = Math.floor(k / wide) + q; out.push(i < 0 || j < 0 || i >= wide || j >= wide ? null : j * wide + i); } return out; };
    /** What is drawn around a tile; past the square's edge what was known when it was made. */
    const besides = (k: number, near: readonly (number | null)[]) => { const t = page.tiles[k], kept = t && t.drawn === drawn.get(k); return near.map((n, i) => n === null ? kept ? t.from[i] : null : drawn.get(n) ?? null); };
    const right = (t: Tile, from: readonly (Drawn | null)[]) => t.drawn === from[4] && t.from.every((d, i) => d === from[i]);
    for (const k of all) { const t = page.tiles[k]; if (t && !t.old && !right(t, besides(k, around(k)))) page.tiles[k] = { ...t, old: true }; }
    /** Marks for every tile whose neighbours are all drawn. */
    const mark = function* () {
      for (const k of order) {
        const near = around(k); if (near.some((n) => n !== null && !drawn.has(n))) continue;
        const from = besides(k, near), t = page.tiles[k]; if (t && !t.old && right(t, from)) continue;
        page.tiles[k] = { drawn: from[4]!, from, marks: yield* blurred(from, scales, cell), made: made[k], old: false }; yield;
      }
    };
    yield* mark();
    // tiles are drawn with those around them, which their marks need; at the very first only the nearest, so that something is known soon
    for (;;) {
      const batch: number[] = []; for (const k of order) { if (batch.length >= (drawn.size ? BATCH : 1)) break; for (const n of around(k)) if (n !== null && !drawn.has(n) && !batch.includes(n)) batch.push(n); }
      if (!batch.length) break;
      for (const [k, d] of yield* draw(batch, squares, solids, within, cell, drawn, page)) drawn.set(k, d);
      yield* mark();
    }
  }
  /** The square in use; before there is one, the one in the making answers as far as it has come. */
  private get page(): Page | null { return this.shown ?? this.next; }
  /** Is everything within so many metres of a place worked out, as far as the square goes? */
  knows(x: number, z: number, reach: number): boolean { return this.known({ x0: x - reach, z0: z - reach, x1: x + reach, z1: z + reach }); }
  known(at: Square): boolean {
    const p = this.page; if (!p) return false; const length = p.cell * N, i0 = Math.max(0, Math.floor(at.x0 / length + 1e-6) - p.a), i1 = Math.min(p.wide, Math.ceil(at.x1 / length - 1e-6) - p.a), j1 = Math.min(p.wide, Math.ceil(at.z1 / length - 1e-6) - p.b);
    for (let j = Math.max(0, Math.floor(at.z0 / length + 1e-6) - p.b); j < j1; j++) for (let i = i0; i < i1; i++) { const t = p.tiles[j * p.wide + i]; if (!t || t.old) return false; }
    return true;
  }
  /** The tile of a square counted from the middle of the world, and where in it. */
  private tile(i: number, j: number): Tile | null { const p = this.page; if (!p) return null; const a = Math.floor(i / N) - p.a, b = Math.floor(j / N) - p.b; return a < 0 || b < 0 || a >= p.wide || b >= p.wide ? null : p.tiles[b * p.wide + a]; }
  private level(i: number, j: number): number { const t = this.tile(i, j); return t ? t.drawn.heights[(j & N - 1) * N + (i & N - 1)] : NONE; }
  height(x: number, z: number): number | null {
    if (!this.page) return null; const u = x / this.page.cell - 0.5, v = z / this.page.cell - 0.5, i = Math.floor(u), j = Math.floor(v), a = this.level(i, j), b = this.level(i + 1, j), c = this.level(i, j + 1), d = this.level(i + 1, j + 1);
    if (Math.min(a, b, c, d) <= NONE) return null; const p = u - i, q = v - j; return (a * (1 - p) + b * p) * (1 - q) + (c * (1 - p) + d * p) * q;
  }
  /** Covered, gathered, plants or tended at the nearest square, 0 to 1. */
  mark(x: number, z: number, channel: 0 | 1 | 2 | 3): number { if (!this.page) return 0; const i = Math.floor(x / this.page.cell), j = Math.floor(z / this.page.cell), m = this.tile(i, j)?.marks; return m ? m[((j & N - 1) * N + (i & N - 1)) * 4 + channel] / 255 : 0; }
  stands(x: number, z: number): boolean { if (!this.page) return false; const i = Math.floor(x / this.page.cell), j = Math.floor(z / this.page.cell), s = this.tile(i, j)?.drawn.split; return !!s && s[((j & N - 1) * N + (i & N - 1)) * 4 + 1] > 80; }
  tint(x: number, z: number, out: THREE.Color): THREE.Color { if (!this.page) return out; const i = Math.floor(x / this.page.cell), j = Math.floor(z / this.page.cell), t = this.tile(i, j); if (!t) return out; const k = (((j & N - 1) >> 2) * HUES + ((i & N - 1) >> 2)) * 3, h = t.drawn.hues; return out.setRGB(h[k], h[k + 1], h[k + 2]); }
  /** Gives up what is being made. The next start makes everything new. */
  stop() { this.work = null; this.next = null; this.marked = ''; }
  dispose() { this.work = null; this.shown = this.next = null; }
}

/** Draws these tiles as the card does: the ground, then what is tended, then what a slab lying on the ground cuts. */
function* draw(batch: readonly number[], squares: readonly Square[], solids: readonly Solid[], within: (s: Solid, q: Square) => boolean, cell: number, before: ReadonlyMap<number, Drawn>, page: Page): Generator<void, Map<number, Drawn>> {
  const out = new Map<number, Drawn>(), codes = new Map<number, { code: Uint8Array; top: Float32Array }>();
  for (const k of batch) out.set(k, { heights: new Float32Array(N * N).fill(NONE), hues: new Float32Array(HUES * HUES * 3), split: null, swept: null, low: Infinity, high: -Infinity });
  const here = solids.filter((s) => batch.some((k) => within(s, squares[k]))); yield;
  for (const { mesh } of here.filter((s) => s.ground)) {
    const m = (Array.isArray(mesh.material) ? mesh.material[0] : mesh.material) as THREE.MeshStandardMaterial, own = m.color ?? new THREE.Color(1, 1, 1), colours = m.vertexColors ? mesh.geometry.attributes.color as THREE.BufferAttribute | undefined : undefined;
    yield* triangles(mesh, batch, squares, -Infinity, Infinity, (p, k, s, band, _up, a, b, c) => {
      const d = out.get(k)!, all = (p[3] - p[0]) * (p[8] - p[2]) - (p[5] - p[2]) * (p[6] - p[0]);
      return fill(p, s.x0, s.z0, cell, N, band, (i, j, y) => {
        const at = j * N + i; if (y <= d.heights[at]) return; d.heights[at] = y; if (y < d.low) d.low = y; if (y > d.high) d.high = y;
        if (i % HUE !== HUE / 2 || j % HUE !== HUE / 2) return;
        const h = ((j / HUE | 0) * HUES + (i / HUE | 0)) * 3; let r = 1, g = 1, l = 1;
        if (colours) { const x = s.x0 + (i + 0.5) * cell - p[0], z = s.z0 + (j + 0.5) * cell - p[2], q = (x * (p[8] - p[2]) - z * (p[6] - p[0])) / all, t = (z * (p[3] - p[0]) - x * (p[5] - p[2])) / all, mix = (n: 'getX' | 'getY' | 'getZ') => colours[n](a) * (1 - q - t) + colours[n](b) * q + colours[n](c) * t; r = mix('getX'); g = mix('getY'); l = mix('getZ'); }
        d.hues[h] = own.r * r; d.hues[h + 1] = own.g * g; d.hues[h + 2] = own.b * l;
      });
    });
    yield;
  }
  let low = Infinity, high = -Infinity; for (const d of out.values()) { low = Math.min(low, d.low); high = Math.max(high, d.high); }
  if (low > high) return out;
  /** The ground at a square of the finer grid of a tile, between the middles of its four; across the tile's border too. */
  const ground = (k: number, own: Float32Array, i: number, j: number) => {
    const u = (i + 0.5) / FINE - 0.5, v = (j + 0.5) / FINE - 0.5, a = Math.floor(u), b = Math.floor(v), p = u - a, q = v - b;
    const at = (x: number, z: number) => {
      if (x >= 0 && z >= 0 && x < N && z < N) return own[z * N + x];
      const c = k % page.wide + (x < 0 ? -1 : x >= N ? 1 : 0), r = Math.floor(k / page.wide) + (z < 0 ? -1 : z >= N ? 1 : 0), n = c < 0 || r < 0 || c >= page.wide || r >= page.wide ? -1 : r * page.wide + c, d = out.get(n) ?? before.get(n);
      return d ? d.heights[(z & N - 1) * N + (x & N - 1)] : own[Math.max(0, Math.min(N - 1, z)) * N + Math.max(0, Math.min(N - 1, x))];
    };
    return (at(a, b) * (1 - p) + at(a + 1, b) * p) * (1 - q) + (at(a, b + 1) * (1 - p) + at(a + 1, b + 1) * p) * q;
  };
  const coded = (k: number) => { let c = codes.get(k); if (!c) codes.set(k, c = { code: new Uint8Array(M * M), top: new Float32Array(M * M).fill(-Infinity) }); return c; };
  for (const { mesh } of here.filter((s) => s.tended)) { yield* triangles(mesh, batch, squares, low - 0.1, Infinity, (p, k, s, band) => { const h = out.get(k)!.heights, { code } = coded(k); return fill(p, s.x0, s.z0, cell / FINE, M, band, (i, j, y) => { if (y >= ground(k, h, i, j) - 0.04) code[j * M + i] |= TENDED; }); }); yield; }
  for (const { mesh, plant, box } of here.filter((s) => !s.ground)) {
    if (box && (box.min.y > high + 0.5 || box.max.y < low - 1.5)) continue;
    yield* triangles(mesh, batch, squares, low - 1.5, high + 0.5, (p, k, s, band, up) => {
      const d = out.get(k)!; if (Math.min(p[1], p[4], p[7]) > d.high + 0.5 || Math.max(p[1], p[4], p[7]) < d.low - 1.5) return 0; const { code, top } = coded(k);
      return fill(p, s.x0, s.z0, cell / FINE, M, band, (i, j, y) => {
        const at = j * M + i; if (y <= top[at] || y > d.high + 0.5 || y < d.low - 1.5) return; const g = ground(k, d.heights, i, j), over = y - g; if (g < -20000 || over > 0.5 || over < -1.5) return;
        top[at] = y; const stands = !up || over > 0.10; code[at] = code[at] & TENDED | (stands ? STANDS : 0) | (!up || over < -0.03 ? 0 : LIES) | (stands && plant ? PLANT : 0);
      });
    });
  }
  yield;
  for (const [k, { code }] of codes) {
    const d = out.get(k)!, split = new Uint8Array(N * N * 4), swept = new Uint8Array(N * N); let any = false;
    for (let j = 0; j < N; j++) { if (!(j & 31)) yield; for (let i = 0; i < N; i++) {
      let s = 0, l = 0, p = 0, t = 0; for (let v = 0; v < FINE; v++) for (let u = 0; u < FINE; u++) { const c = code[(j * FINE + v) * M + i * FINE + u]; if (!c) continue; if (c & STANDS) s++; if (c & LIES) l++; if (c & PLANT) p++; if (c & TENDED) t++; }
      if (!(s || l || p || t)) continue; any = true; const at = j * N + i, n = 1 / FINE ** 2; s *= n; l *= n; p *= n; t *= n;
      split[at * 4] = Math.round(Math.max(s, l) * 255); split[at * 4 + 1] = Math.round(s * (1 - 0.7 * p) * 255); split[at * 4 + 2] = Math.round(p * 255); split[at * 4 + 3] = Math.round(t * 255); swept[at] = Math.round(l * (1 - s) * 255);
    } }
    if (any) { d.split = split; d.swept = swept; } yield;
  }
  return out;
}

/** A blur's weights, as far as they count: `out[k]` for the squares `k - reach` away. */
const weights = (width: number) => { const out: number[] = []; let all = 0; for (let d = -WIDE; d <= WIDE; d++) { const w = Math.exp(-0.5 * d * d / (width * width)); out.push(w); all += w; } let cut = 0; while (cut < WIDE && out[cut] / all < 1e-5) cut++; return out.slice(cut, out.length - cut).map((w) => w / all); };
/** How near a tile's squares are to what is there: the card's two blurs, across and then along, over the tiles around. */
function* blurred(from: readonly (Drawn | null)[], scales: MapScales, cell: number): Generator<void, Uint8Array | null> {
  if (from.every((d) => !d?.split)) return null;
  const W = N + 2 * PAD, out = new Uint8Array(N * N * 4), swept = from[4]?.swept, own = new Float32Array(W * W), across = new Float32Array(W * W), sum = new Float32Array(N), held = new Uint8Array(W);
  const shift = [-Math.cos(scales.wind), -Math.sin(scales.wind)].map((w) => w * scales.gather * 0.45 / cell), su = Math.floor(shift[0]), sv = Math.floor(shift[1]), p = shift[0] - su, q = shift[1] - sv;
  for (let c = 0; c < 4; c++) {
    let any = false; own.fill(0); held.fill(0);
    for (let j = 0; j < W; j++) { const v = j - PAD, b = v < 0 ? 0 : v < N ? 3 : 6; for (let a = 0; a < 3; a++) { const s = from[b + a]?.split; if (!s) continue; const i0 = a === 0 ? 0 : a === 1 ? PAD : PAD + N, i1 = a === 0 ? PAD : a === 1 ? PAD + N : W; for (let i = i0; i < i1; i++) { const k = s[((v & N - 1) * N + (i - PAD & N - 1)) * 4 + c]; if (k) { own[j * W + i] = k; held[j] = 1; any = true; } } } }
    yield; if (!any) continue;
    const w = weights([scales.contact, scales.gather, scales.growth, edge(scales.border)][c] / cell), reach = (w.length - 1) / 2; across.fill(0);
    for (let j = 0; j < W; j++) { if (!(j & 31)) yield; if (held[j]) for (let k = 0; k < w.length; k++) { const by = w[k], at = j * W, d = k - reach; for (let i = WIDE; i < W - WIDE; i++) across[at + i] += own[at + i + d] * by; } }
    for (let j = 0; j < N; j++) {
      let some = false; sum.fill(0);
      for (let k = 0; k < w.length; k++) {
        const row = j + PAD + k - reach;
        if (c !== 1) { if (!held[row]) continue; some = true; const by = w[k], at = row * W + PAD; for (let i = 0; i < N; i++) sum[i] += across[at + i] * by; continue; }
        // what gathers is looked up a little into the wind
        if (!held[row + sv] && !held[row + sv + 1]) continue; some = true; const at = (row + sv) * W + PAD + su, a = w[k] * (1 - p) * (1 - q), b = w[k] * p * (1 - q), l = w[k] * (1 - p) * q, r = w[k] * p * q; for (let i = 0; i < N; i++) sum[i] += across[at + i] * a + across[at + i + 1] * b + across[at + W + i] * l + across[at + W + i + 1] * r;
      }
      if (some) for (let i = 0; i < N; i++) out[(j * N + i) * 4 + c] = Math.min(255, c === 1 ? 255 * (1 - Math.exp(-7 / 255 * sum[i])) * (1 - 0.8 / 255 * (swept ? swept[j * N + i] : 0)) : sum[i]) + 0.5; // a thin shell is a wall too; floors and mats stay swept
      if ((j & 15) === 15) yield;
    }
    yield;
  }
  return out;
}
