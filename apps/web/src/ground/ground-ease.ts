// #11471: ground that a creator shapes comes in over half a second, and all that lies on it goes along: the squares' points,
// what is laid on them (roads, scrub, stones) and the grass. There is one height for all: while it comes, the terrain itself
// has the heights in between, so whoever asks for the ground (feet, seats, the camera) gets that of the picture.
// ground-maker.ts begins it in the frame in which it exchanges the squares, and tells the listeners when it has come.
import type * as THREE from 'three';
import { TILE_M, TILE_N } from '@souls/ground';
import type { GroundChange } from '../v2-engine/ground-versions.ts';

/** How long it takes, ms, and the most ground that comes so, in cells of 1 m²: a larger piece is there at once. */
export const EASE_MS = 500, EASE_MOST = 60_000;
/** Heights in an array that go along: where each is, what it was, and how far it goes. */
type Part = { attr: { needsUpdate: boolean; addUpdateRange?(start: number, count: number): void } | null; array: Float32Array; at: Uint32Array; was: Float32Array; by: Float32Array };
type Tile = { from: Float32Array; to: Float32Array; mid: Float32Array; box: [number, number, number, number]; x: number; z: number; t0: number; k: number; parts: Part[] };
/** Points in an array: `stride` apart, x first at `offset`. */
export type Points = { attr: Part['attr']; array: Float32Array; stride: number; offset: number; count: number };

const soft = (t: number) => { const u = Math.min(1, Math.max(0, t)); return u * u * (3 - 2 * u); };
/** The height at (u, v) m in a tile, between its four corners. */
const inTile = (h: Float32Array, u: number, v: number) => { const i = Math.min(TILE_M - 1, Math.floor(u)), j = Math.min(TILE_M - 1, Math.floor(v)), a = u - i, b = v - j, k = j * TILE_N + i; return (h[k]! * (1 - a) + h[k + 1]! * a) * (1 - b) + (h[k + TILE_N]! * (1 - a) + h[k + TILE_N + 1]! * a) * b; };

/** The height at (x, z) m on the tile that lies there. */
export const heightAt = (h: Float32Array, x: number, z: number): number => inTile(h, x - Math.floor(x / TILE_M) * TILE_M, z - Math.floor(z / TILE_M) * TILE_M);

export class GroundEase {
  private readonly tiles = new Map<string, Tile>();
  get busy(): boolean { return this.tiles.size > 0; }
  /** The heights in between of a tile that is on its way. */
  tile(key: string): Float32Array | undefined { return this.tiles.get(key)?.mid; }
  /** Begins at `now` (ms), from the heights seen till then (`was`; a tile still on its way: those in between). False, and
   *  nothing begun, where the piece is too large or a tile has gone. */
  begin(changes: GroundChange, was: (tx: number, tz: number) => Float32Array, now: number): boolean {
    const next: [string, Tile][] = []; let cells = 0;
    for (const [key, to] of changes) {
      if (!to) return false;
      const [tx, tz] = key.split(',').map(Number) as [number, number], from = was(tx, tz); let i0 = TILE_N, j0 = TILE_N, i1 = -1, j1 = -1;
      for (let k = 0; k < to.length; k++) if (to[k] !== from[k]) { const i = k % TILE_N, j = (k - i) / TILE_N; i0 = Math.min(i0, i); i1 = Math.max(i1, i); j0 = Math.min(j0, j); j1 = Math.max(j1, j); }
      if (i1 < 0) { next.push([key, null as unknown as Tile]); continue; }
      cells += (i1 - i0 + 1) * (j1 - j0 + 1);
      next.push([key, { from, to, mid: from.slice(), box: [i0, j0, i1, j1], x: tx * TILE_M, z: tz * TILE_M, t0: now, k: 0, parts: [] }]);
    }
    if (cells > EASE_MOST) return false;
    for (const [key, t] of next) if (t) this.tiles.set(key, t); else this.tiles.delete(key);
    return this.busy;
  }
  /** Points that lie on the ground go along with it from here on. `there`: they have the height they come to (a square just
   *  made), not the one they have now. */
  add(p: Points, there = false): void {
    for (const t of this.tiles.values()) {
      const [i0, j0, i1, j1] = t.box, x0 = t.x + i0 - 1, x1 = t.x + i1 + 1, z0 = t.z + j0 - 1, z1 = t.z + j1 + 1, at: number[] = [], was: number[] = [], by: number[] = [];
      for (let n = 0, o = p.offset; n < p.count; n++, o += p.stride) {
        const x = p.array[o]!, z = p.array[o + 2]!; if (x < x0 || x > x1 || z < z0 || z > z1) continue;
        const u = x - t.x, v = z - t.z; if (u < 0 || v < 0 || u > TILE_M || v > TILE_M) continue;
        // on the line between two tiles each has the point; both take it to the same height
        const goes = inTile(t.to, u, v) - inTile(t.from, u, v); if (!goes) continue;
        at.push(o + 1); was.push(p.array[o + 1]! - goes * (there ? 1 : t.k)); by.push(goes);
      }
      if (at.length) t.parts.push({ attr: p.attr, array: p.array, at: Uint32Array.from(at), was: Float32Array.from(was), by: Float32Array.from(by) });
    }
  }
  /** Brings the ground to where it is at `now`; true once it has all come. */
  step(now: number): boolean {
    for (const [key, t] of this.tiles) {
      const k = t.k = soft((now - t.t0) / EASE_MS), [i0, j0, i1, j1] = t.box;
      for (let j = j0; j <= j1; j++) for (let i = i0, n = j * TILE_N + i0; i <= i1; i++, n++) t.mid[n] = k === 1 ? t.to[n]! : t.from[n]! + (t.to[n]! - t.from[n]!) * k;
      for (const p of t.parts) {
        let lo = Infinity, hi = 0;
        for (let n = 0; n < p.at.length; n++) { const o = p.at[n]!; p.array[o] = p.was[n]! + p.by[n]! * k; if (o < lo) lo = o; if (o > hi) hi = o; }
        if (p.attr) { p.attr.addUpdateRange?.(lo, hi - lo + 1); p.attr.needsUpdate = true; }
      }
      if (k === 1) this.tiles.delete(key);
    }
    return !this.busy;
  }
}
/** The points of a mesh whose own frame is the world's. */
export const pointsOf = (m: THREE.Mesh): Points | null => { const a = m.geometry?.getAttribute('position') as THREE.BufferAttribute | undefined; return a?.array instanceof Float32Array && a.itemSize === 3 && !(a as { isInterleavedBufferAttribute?: boolean }).isInterleavedBufferAttribute ? { attr: a, array: a.array, stride: 3, offset: 0, count: a.count } : null; };
/** Where the copies of a mesh stand. */
export const copiesOf = (m: THREE.InstancedMesh): Points => ({ attr: m.instanceMatrix, array: m.instanceMatrix.array as Float32Array, stride: 16, offset: 12, count: m.count });
