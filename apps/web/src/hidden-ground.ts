/** #10581: the ground lies in sheets one over the other: the land, on it a wide ground painted on it, on that a lawn, each a net of
 * triangles over the same squares of 2 m, and the one laid last is the one seen (gen-mesh/soup.ts, `layerOf`). In a world that is
 * painted all over, the triangles below are half of all the ground has. They are left out of the picture here: a mesh gets a shorter
 * list of triangles while a picture is drawn and its own back right after, so whoever picks, builds or measures sees all of it.
 *
 * What is left out must be hidden for certain: a square, halved as the nets halve it, that a sheet laid later fills to its edges at
 * the same height; of the land, which lies a little lower, a square's width along the sheet's rim stays, where one looks in under it.
 * As soon as such a sheet is taken away, hidden or changed, all it covered is back in the same picture; the new
 * lists are worked out a little a frame. */
import * as THREE from 'three';

/** Metres of a square, squares along a tile, and how much of a frame the work may take (ms). */
const CELL = 2, SIDE = 128, BUDGET = 1.5;
/** Frames between two looks for new sheets, and frames without a change before anything is worked out. */
const LOOK = 120, REST = 20;
/** A sheet is never drawn away for being small on the screen from this radius on (WorldEntityLayer `cullPx`), and how far a sheet may lie over the land. */
const WIDE = 8, OVER = 0.1, SAME = 1e-3;
/** A list of its own is worth its memory from this share of the triangles on. */
const WORTH = 0.1;

type Sheet = { mesh: THREE.Mesh; order: number; geometry: THREE.BufferGeometry; pos: THREE.BufferAttribute; versions: [number, number]; box: THREE.Box3; index: THREE.BufferAttribute; can: boolean; cover: boolean; short: THREE.BufferGeometry | 'none' | null };
/** Of a tile of `SIDE` squares: which sheet is the last over each half square (its place in the row of those that cover, from 1), how
 *  high its corners lie, and which squares have whole ones on all eight sides. */
type Tile = { top: Uint16Array; high: Float32Array; deep: Uint8Array | null };

/** The land's own meshes, and what is painted on it in squares of the same size. */
const orderOf = (m: THREE.Mesh) => (m.name.startsWith('entity-terrain') ? 0 : m.userData.laid === true && m.renderOrder > 0 && m.renderOrder < 1 ? m.renderOrder : -1);
/** It lies where its corners say: neither it nor what it hangs on is moved, turned or stretched. */
const still = (m: THREE.Mesh) => {
  const e = m.matrixWorld.elements; for (let i = 0; i < 16; i++) if (e[i] !== (i % 5 ? 0 : 1)) return false;
  for (let o: THREE.Object3D | null = m; o; o = o.parent) if (o.position.x || o.position.y || o.position.z || o.quaternion.w !== 1 || o.scale.x !== 1 || o.scale.y !== 1 || o.scale.z !== 1) return false; return true;
};
const shownIn = (m: THREE.Object3D, root: THREE.Object3D) => { let o: THREE.Object3D | null = m; for (; o && o !== root; o = o.parent) if (!o.visible) return false; return o === root; };
const within = (m: THREE.Object3D, root: THREE.Object3D) => { let o: THREE.Object3D | null = m; while (o && o !== root) o = o.parent; return o === root; };
const solid = (m: THREE.Mesh) => { const x = m.material as THREE.Material; return !Array.isArray(x) && x.visible && !x.transparent && !x.alphaTest && !x.alphaHash && x.opacity === 1 && x.depthWrite && !(x as THREE.MeshStandardMaterial).wireframe; };

export class HiddenGround {
  private readonly sheets = new Map<THREE.Mesh, Sheet>();
  private frame = 0; private rested = 0; private work: Generator<void> | null = null; private stale = false;
  private readonly swapped: Sheet[] = []; private readonly off: THREE.Mesh[] = [];
  /** Of the last picture: triangles left out; and how often the lists were worked out. */
  readonly stats = { left: 0, sheets: 0, made: 0 };

  /** Once a frame, before anything is hidden for the picture. */
  follow(root: THREE.Object3D) {
    if (this.frame++ % LOOK === 0) this.look(root);
    for (const s of this.sheets.values()) {
      const m = s.mesh, g = m.geometry;
      if (g !== s.geometry || g.attributes.position !== s.pos || g.index !== s.index || s.pos.version !== s.versions[0] || s.index.version !== s.versions[1] || (s.order && m.renderOrder !== s.order) || !still(m) || !within(m, root)) { this.uncover(s); this.drop(s, !within(m, root) || g.attributes.position !== s.pos); this.sheets.delete(m); this.frame = 0; continue; }
      if (!s.can) continue; const covers = solid(m) && shownIn(m, root); if (covers === s.cover) continue;
      if (covers) { s.cover = true; this.again(); } else this.uncover(s);
    }
    if (!this.stale) return;
    if (this.rested++ < REST) return;
    this.work ??= this.sort(); const until = performance.now() + BUDGET;
    do if (this.work.next().done) { this.work = null; this.stale = false; this.stats.made++; break; } while (performance.now() < until);
  }
  private look(root: THREE.Object3D) {
    root.traverse((o) => {
      const m = o as THREE.Mesh; if (!m.isMesh || this.sheets.has(m) || Array.isArray(m.material)) return;
      const order = orderOf(m), g = m.geometry, pos = g?.attributes.position as THREE.BufferAttribute | undefined; if (order < 0 || !g.index || !pos || !(pos.array instanceof Float32Array) || pos.itemSize !== 3 || g.groups.length || !still(m)) return;
      if (!g.boundingBox) g.computeBoundingBox(); const box = g.boundingBox!.clone();
      const can = order > 0 && Math.max(box.max.x - box.min.x, box.max.z - box.min.z) >= WIDE * 2;
      this.sheets.set(m, { mesh: m, order, geometry: g, pos, index: g.index, versions: [pos.version, g.index.version], box, can, cover: can && solid(m) && shownIn(m, root), short: null });
      this.again();
    });
    this.stats.sheets = this.sheets.size;
  }
  private again() { this.stale = true; this.rested = 0; this.work = null; }
  /** Its corners are the mesh's own and stay on the card: only the list goes. When the mesh goes too, or gets other corners, they go: three frees them only for a list it has drawn, and that may be this one alone. */
  private drop(s: Sheet, gone = false) { const g = s.short; s.short = null; if (!g || g === 'none') return; if (!gone) for (const k of Object.keys(g.attributes)) g.deleteAttribute(k); g.dispose(); }
  /** What it covered is whole again at once. */
  private uncover(s: Sheet) {
    this.again(); if (!s.cover) return; s.cover = false;
    for (const o of this.sheets.values()) if (o.order < s.order && o.box.min.x < s.box.max.x && o.box.max.x > s.box.min.x && o.box.min.z < s.box.max.z && o.box.max.z > s.box.min.z) this.drop(o);
  }

  /** Every sheet's list anew, a piece a step. A list in use stays until its successor is there: only more can be hidden. */
  private *sort(): Generator<void> {
    const tiles = new Map<string, Tile>(), covers = [...this.sheets.values()].filter((s) => s.cover).sort((a, b) => a.order - b.order).slice(-65535); let done = 0;
    const tile = (x: number, z: number, make: boolean) => { const i = Math.floor(x / (CELL * SIDE)), k = Math.floor(z / (CELL * SIDE)), key = `${i},${k}`; let t = tiles.get(key); if (!t && make) tiles.set(key, t = { top: new Uint16Array(SIDE * SIDE * 2), high: new Float32Array((SIDE + 1) ** 2).fill(NaN), deep: null }); return t; };
    let last: Tile | undefined, lx = NaN, lz = NaN;   // neighbours share their tile
    /** The tile at a point, the place of its half square there, and the square's first corner in it. */
    const at = (x: number, z: number, make: boolean) => {
      const tx = Math.floor(x / (CELL * SIDE)), tz = Math.floor(z / (CELL * SIDE)); if (tx !== lx || tz !== lz || !last && make) { last = tile(x, z, make); lx = tx; lz = tz; } if (!last) return -1;
      const u = x / CELL - tx * SIDE, v = z / CELL - tz * SIDE, i = Math.floor(u), k = Math.floor(v), out = u - i + v - k - 1; return Math.abs(out) < 1e-3 ? -1 : (k * SIDE + i) * 2 + (out > 0 ? 1 : 0);   // on the line between the halves: a square halved the other way
    };
    /** Where a corner's height stands in a tile, or -1 when it is no corner of a square. */
    const corner = (x: number, z: number) => { const u = x / CELL - lx * SIDE, v = z / CELL - lz * SIDE; return Number.isInteger(u) && Number.isInteger(v) ? v * (SIDE + 1) + u : -1; };
    /** How high the last sheet lies over a point of a half square that it fills. */
    const plane = (h: number, x: number, z: number) => {
      const i = (h >> 1) % SIDE, k = Math.floor((h >> 1) / SIDE), u = x / CELL - lx * SIDE - i, v = z / CELL - lz * SIDE - k, H = last!.high, o = k * (SIDE + 1) + i, b = H[o + 1], c = H[o + SIDE + 1];
      if (h & 1) { const d = H[o + SIDE + 2]; return d + (c - d) * (1 - u) + (b - d) * (1 - v); } return H[o] + (b - H[o]) * u + (c - H[o]) * v;
    };
    for (let nth = 1; nth <= covers.length; nth++) {
      const s = covers[nth - 1];
      const p = s.pos.array as Float32Array, I = s.index.array; last = undefined; lx = NaN;
      for (let f = 0; f < I.length; f += 3) {
        if (++done % 1024 === 0) yield;
        const a = I[f] * 3, b = I[f + 1] * 3, c = I[f + 2] * 3, x0 = Math.min(p[a], p[b], p[c]), z0 = Math.min(p[a + 2], p[b + 2], p[c + 2]);
        // half a whole square: its three corners are corners of the net, and it is as large as one
        if (Math.abs((p[b] - p[a]) * (p[c + 2] - p[a + 2]) - (p[c] - p[a]) * (p[b + 2] - p[a + 2])) !== CELL * CELL || Math.max(p[a], p[b], p[c]) - x0 !== CELL || Math.max(p[a + 2], p[b + 2], p[c + 2]) - z0 !== CELL) continue;
        const h = at((p[a] + p[b] + p[c]) / 3, (p[a + 2] + p[b + 2] + p[c + 2]) / 3, true), qa = corner(p[a], p[a + 2]), qb = corner(p[b], p[b + 2]), qc = corner(p[c], p[c + 2]); if (h < 0 || qa < 0 || qb < 0 || qc < 0) continue;
        const { top, high } = last!; let same = true; for (const [q, y] of [[qa, p[a + 1]], [qb, p[b + 1]], [qc, p[c + 1]]]) if (Number.isNaN(high[q])) high[q] = y; else if (Math.abs(high[q] - y) > SAME) same = false;
        if (same) top[h] = nth;
      }
      yield;
    }
    for (const [key, t] of tiles) {
      const [tx, tz] = key.split(',').map(Number), deep = new Uint8Array(SIDE * SIDE), whole = (i: number, k: number) => { const di = Math.floor(i / SIDE), dk = Math.floor(k / SIDE), o = di || dk ? tiles.get(`${tx + di},${tz + dk}`) : t, q = ((k - dk * SIDE) * SIDE + i - di * SIDE) * 2; return o !== undefined && o.top[q] > 0 && o.top[q + 1] > 0; };
      // squares in a row that are whole, with the ones above and below them: three such columns side by side
      for (let k = 0; k < SIDE; k++) { let run = 0; for (let i = -1; i <= SIDE; i++) { run = whole(i, k - 1) && whole(i, k) && whole(i, k + 1) ? run + 1 : 0; if (run >= 3) deep[k * SIDE + i - 1] = 1; } if (k % 32 === 31) yield; }
      t.deep = deep;
    }
    for (const s of [...this.sheets.values()]) {
      const p = s.pos.array as Float32Array, I = s.index.array, keep = new Uint32Array(I.length); let n = 0; last = undefined; lx = NaN;
      for (let f = 0; f < I.length; f += 3) {
        if (++done % 1024 === 0) yield;
        const a = I[f] * 3, b = I[f + 1] * 3, c = I[f + 2] * 3, h = at((p[a] + p[b] + p[c]) / 3, (p[a + 2] + p[b + 2] + p[c + 2]) / 3, false); let hid = false;
        if (h >= 0 && last!.top[h] > 0 && covers[last!.top[h] - 1].order > s.order && (s.order > 0 || last!.deep![h >> 1]) && Math.max(p[a], p[b], p[c]) - Math.min(p[a], p[b], p[c]) <= CELL && Math.max(p[a + 2], p[b + 2], p[c + 2]) - Math.min(p[a + 2], p[b + 2], p[c + 2]) <= CELL) {
          hid = true;
          for (const o of [a, b, c]) { const q = corner(p[o], p[o + 2]); const y = q < 0 ? plane(h, p[o], p[o + 2]) : last!.high[q]; if (q < 0 && !s.order) hid = false; const d = y - p[o + 1]; if (s.order ? Math.abs(d) > SAME : !(d > 0 && d < OVER)) hid = false; }
        }
        if (Math.abs((p[b] - p[a]) * (p[c + 2] - p[a + 2]) - (p[c] - p[a]) * (p[b + 2] - p[a + 2])) < 1e-6) hid = true;   // a cut along the slant leaves empty ones, and nothing of the ground stands upright
        if (!hid) { keep[n] = I[f]; keep[n + 1] = I[f + 1]; keep[n + 2] = I[f + 2]; n += 3; }
      }
      if (this.sheets.get(s.mesh) !== s) continue;
      if (I.length - n < I.length * WORTH) { this.drop(s); continue; }
      if (!n) { this.drop(s); s.short = 'none'; continue; }
      if (s.short && s.short !== 'none') { const had = s.short.index!.array; let q = had.length === n ? 0 : -1; while (q >= 0 && q < n && had[q] === keep[q]) q++; if (q === n) { yield; continue; } }   // the same as before: it, its place on the card and its simpler levels stay
      this.drop(s);
      const g = new THREE.BufferGeometry(); for (const [k, v] of Object.entries(s.geometry.attributes)) g.setAttribute(k, v); g.setIndex(new THREE.BufferAttribute(keep.slice(0, n), 1));
      g.boundingBox = s.geometry.boundingBox; g.boundingSphere = s.geometry.boundingSphere; g.name = `${s.geometry.name || 'ground'}, what is seen of it`; s.short = g; yield;
    }
  }

  /** Right before the picture is drawn, and before simpler levels are chosen (WorldMeshLod). */
  apply() {
    let left = 0;
    for (const s of this.sheets.values()) { const m = s.mesh, g = s.short; if (!g || m.geometry !== s.geometry) continue; left += s.index.count / 3; if (g === 'none') { if (m.visible) { m.visible = false; this.off.push(m); } } else { left -= g.index!.count / 3; m.geometry = g; this.swapped.push(s); } }
    this.stats.left = left;
  }
  /** Right after it. */
  restore() { for (const s of this.swapped) s.mesh.geometry = s.geometry; for (const m of this.off) m.visible = true; this.swapped.length = this.off.length = 0; }
  dispose() { this.restore(); for (const s of this.sheets.values()) this.drop(s, true); this.sheets.clear(); this.work = null; }
}
