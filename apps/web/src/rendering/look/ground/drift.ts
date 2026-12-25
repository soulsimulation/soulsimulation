// #9942: the sand that lies at walls, as a low mesh in tiles over the picture from above. A tile is worked out once, a few
// rows a frame, and again only when something near it was built, moved or taken away.
import * as THREE from 'three';
import type { GroundMap } from './map.ts';
import { meets, type Square } from './still.ts';
import { GROW_MS, noise, quiet, smooth } from './stones.ts';

/** Height of the sand gathered at a place, as a share of the most there is. */
export const gathered = (mark: number) => smooth(0.08, 0.85, mark);
/** Metres: sand lies up to this high at a wall's face, here more and there less, and falls from it as loose sand does, within the
 *  hand's breadths where no body can stand; farther out it hides no foot. */
export const AT_WALL = 0.2, UNDERFOOT = 0.05;
/** Metres to either side within which two things make a doorway: the way through stays swept. */
const PASSAGE = 1.8, WAYS = [[1, 0], [0, 1], [1, 1], [1, -1]] as const;
/** Metres round a tile that have a say in it: blurs, and the wind. */
const NEAR = 6;
const LEAST = 0.012, SINK = 0.016;

/** The squares `i0..i1`, `j0..j1` of the map: where the sand is at least a finger high. It sinks into the ground at its
 *  foot, and wears the ground's own look, so no border shows; neighbours meet with the same heights and slopes. */
export function* driftTile(map: GroundMap, most: number, i0: number, j0: number, i1: number, j1: number): Generator<void, THREE.BufferGeometry | null> {
  const r = map.region; if (!r || !map.ready || !(most > 0)) return null;
  const n = map.side, step = r.size / n, wide = i1 - i0 + 4, high = new Float32Array(wide * (j1 - j0 + 4)), ids = new Map<number, number>(), pos: number[] = [], normal: number[] = [], index: number[] = [];
  const x = (i: number) => r.x + ((i + 0.5) / n - 0.5) * r.size, z = (j: number) => r.z + ((j + 0.5) / n - 0.5) * r.size, stands = (i: number, j: number) => map.stands(i, j);
  // is something within two metres this way? and is this a way through: something on both sides, and nothing ahead or behind
  const near = (i: number, j: number, a: number, b: number) => { for (let k = 1; k <= Math.round(PASSAGE / step / Math.hypot(a, b)); k++) if (stands(i + a * k, j + b * k)) return true; return false; };
  const passage = (i: number, j: number) => WAYS.some(([a, b]) => near(i, j, a, b) && near(i, j, -a, -b) && !near(i, j, b, -a) && !near(i, j, -b, a));
  // the share of what stands about a place, nearer squares counting more: it falls evenly from inside a wall to half a metre before
  // it, however the wall runs across the squares, so the sand meets its face in a calm line and not in teeth
  const about = (i: number, j: number) => { let all = 0; for (let b = -2; b <= 2; b++) for (let a = -2; a <= 2; a++) if (stands(i + a, j + b)) all += (3 - Math.abs(a)) * (3 - Math.abs(b)); return all / 81; };
  // the wind takes it from the side it blows on and drops it behind
  const wx = map.wind.x * 2, wz = map.wind.y * 2, bank = (i: number, j: number, close: number) => {
    const lee = Math.max(-1, Math.min(1, 1.6 * (about(Math.round(i - wx), Math.round(j - wz)) - about(Math.round(i + wx), Math.round(j + wz))))), uneven = 0.6 * noise(x(i) / 3.1, z(j) / 3.1, 10) + 0.4 * noise(x(i) / 1.1, z(j) / 1.1, 11);
    return AT_WALL * Math.min(1, (0.70 + 0.28 * lee) * (0.10 + 1.75 * uneven)) * smooth(0.20, 0.66, close);
  };
  let any = false;
  for (let j = j0 - 1; j < j1 + 3; j++, yield) for (let i = i0 - 1; i < i1 + 3; i++) {
    const g = i < 0 || j < 0 || i >= n || j >= n ? 0 : map.mark(x(i), z(j), 1); if (g < 0.08) continue;
    const full = most * gathered(g) * (0.72 + 0.56 * noise(x(i) / 1.9, z(j) / 1.9, 9)), low = UNDERFOOT * (1 - Math.exp(-full / UNDERFOOT)), close = full > LEAST ? about(i, j) : 0, h = full <= LEAST || (!stands(i, j) || close <= 0.20) && passage(i, j) ? 0 : close > 0.20 ? Math.max(low, Math.min(full, bank(i, j, close))) : low;
    high[(j - j0 + 1) * wide + i - i0 + 1] = h; any ||= h >= LEAST;
  }
  if (!any) return null;
  const rise = (i: number, j: number) => high[(j - j0 + 1) * wide + i - i0 + 1] ?? 0, level = (i: number, j: number) => map.height(x(i), z(j));
  const id = (i: number, j: number): number => {
    const k = j * n + i; let v = ids.get(k); if (v !== undefined) return v;
    const y = level(i, j); if (y === null) { ids.set(k, -1); return -1; }
    const at = (a: number, b: number) => (level(a, b) ?? y) + rise(a, b), dx = at(i + 1, j) - at(i - 1, j), dz = at(i, j + 1) - at(i, j - 1), l = 1 / Math.hypot(dx, 2 * step, dz);
    normal.push(-dx * l, 2 * step * l, -dz * l); v = pos.push(x(i), y + rise(i, j) - SINK, z(j)) / 3 - 1; ids.set(k, v); return v;
  };
  for (let j = Math.max(1, j0); j < Math.min(n - 2, j1); j++, yield) for (let i = Math.max(1, i0); i < Math.min(n - 2, i1); i++) {
    if (Math.max(rise(i, j), rise(i + 1, j), rise(i, j + 1), rise(i + 1, j + 1)) < LEAST) continue;
    const a = id(i, j), b = id(i + 1, j), c = id(i, j + 1), d = id(i + 1, j + 1); if (a < 0 || b < 0 || c < 0 || d < 0) continue;
    index.push(a, c, b, b, c, d);
  }
  if (!index.length) return null;
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3)); g.setIndex(index); g.computeBoundingSphere(); return g;
}
/** The whole map at once. */
export function driftGeometry(map: GroundMap, most: number): THREE.BufferGeometry | null { const w = driftTile(map, most, 0, 0, map.side, map.side); for (;;) { const s = w.next(); if (s.done) return s.value; } }

type Tile = { at: Square; mesh: THREE.Mesh | null; /** Something near it changed since. */ old: boolean; /** Since when it rises out of the ground; 0: it stands. */ since: number };
export class Drift {
  readonly group = new THREE.Group();
  private tiles = new Map<string, Tile>();
  private work: { key: string; at: Square; rows: Generator<void, THREE.BufferGeometry | null> } | null = null;
  private touched: Square[] = [];
  private version = -1; private most = 0; private settled = false; /** For a tile the map has not worked out yet. */ private waits = false;
  private readonly wear: THREE.Material;
  constructor(wear: THREE.Material) { this.wear = wear; this.group.name = 'look ground drift'; this.group.userData.cameraTransparent = true; this.group.userData.lookGround = true;
    // stands for the tiles to come when their program is asked for ahead of time (askLaid in ../first-picture.ts); never drawn
    const g = new THREE.BufferGeometry(); for (const n of ['position', 'normal']) g.setAttribute(n, new THREE.Float32BufferAttribute(9, 3)); const like = new THREE.Mesh(g, wear); quiet(like, 'look ground drift'); like.visible = false; this.group.add(like);
  }
  /** Something changed in these squares of the world; the map that shows it comes later. */
  touch(where: readonly Square[]) { this.touched.push(...where); }
  private now = 0; private atOnce = true;
  /** Every frame: tiles that were not there before rise out of the ground (#10830). `atOnce`: they stand from the first. */
  rise(now: number, atOnce: boolean) { this.now = now; this.atOnce = atOnce; for (const t of this.tiles.values()) if (t.since) { const by = atOnce ? 1 : smooth(0, GROW_MS, now - t.since); if (t.mesh) t.mesh.position.y = (by - 1) * AT_WALL; if (by >= 1) t.since = 0; } }
  /** Works until `until`, on the tile nearest to `eye` first; true while something is left to do. */
  update(map: GroundMap, most: number, eye: { x: number; z: number }, until = Infinity): boolean {
    const r = map.region; if (!r || !map.ready) return false;
    if (map.version !== this.version || most !== this.most) { if (most !== this.most) this.clear(); for (const t of this.tiles.values()) t.old ||= this.touched.some((w) => meets(w, t.at, NEAR)); this.touched = []; this.version = map.version; this.most = most; this.work = null; this.settled = false; }
    while (!this.settled) {
      if (!this.work && !this.begin(map, eye)) { if (this.waits) break; this.settled = true; for (const [k, t] of this.tiles) if (!meets(t.at, { x0: r.x - r.size / 2, z0: r.z - r.size / 2, x1: r.x + r.size / 2, z1: r.z + r.size / 2 })) { this.drop(t); this.tiles.delete(k); } break; }
      const { key, at, rows } = this.work!, s = rows.next();
      if (s.done) { const had = this.tiles.get(key); if (had) this.drop(had); let mesh: THREE.Mesh | null = null; if (s.value) { mesh = new THREE.Mesh(s.value, this.wear); quiet(mesh, 'look ground drift'); mesh.frustumCulled = true; this.group.add(mesh); } const since = had ? had.since : this.atOnce || !mesh ? 0 : this.now; if (mesh && since) mesh.position.y = had?.mesh?.position.y ?? -AT_WALL; this.tiles.set(key, { at, mesh, old: false, since }); this.work = null; }
      if (performance.now() >= until) break;
    }
    return !this.settled;
  }
  /** Of the tiles that lie well inside the map and are not there yet, or are old, the nearest whose surroundings are worked out. */
  private begin(map: GroundMap, eye: { x: number; z: number }): boolean {
    const r = map.region!, side = r.size / 8, cells = map.side / 8, half = r.size / 2, first = (v: number) => Math.ceil((v - half + NEAR) / side), last = (v: number) => Math.floor((v + half - NEAR) / side);
    let next: { key: string; at: Square } | null = null, least = Infinity; this.waits = false;
    for (let b = first(r.z); b < last(r.z); b++) for (let a = first(r.x); a < last(r.x); a++) {
      const key = `${a},${b}`, had = this.tiles.get(key), far = Math.hypot((a + 0.5) * side - eye.x, (b + 0.5) * side - eye.z); if ((had && !had.old) || far >= least) continue;
      const at = { x0: a * side, z0: b * side, x1: (a + 1) * side, z1: (b + 1) * side };
      if (map.known({ x0: at.x0 - NEAR, z0: at.z0 - NEAR, x1: at.x1 + NEAR, z1: at.z1 + NEAR })) { least = far; next = { key, at }; } else this.waits = true;
    }
    if (!next) return false;
    const { at } = next, i = Math.round((at.x0 - r.x + half) / r.size * map.side), j = Math.round((at.z0 - r.z + half) / r.size * map.side);
    this.work = { ...next, rows: driftTile(map, this.most, i, j, i + cells, j + cells) }; return true;
  }
  private drop(t: Tile) { t.mesh?.removeFromParent(); t.mesh?.geometry.dispose(); }
  private clear() { for (const t of this.tiles.values()) this.drop(t); this.tiles.clear(); this.work = null; }
  dispose() { this.clear(); this.group.removeFromParent(); }
}
