// #9942: did something get built, moved or taken away, and where? The picture from above is drawn again only for that. What
// moves by itself (a door, a drifting or turning thing) counts once it has kept still, and longer each time it moves on.
import * as THREE from 'three';

export type Square = { x0: number; z0: number; x1: number; z1: number };
type Seen = { /** What is counted, which may be an older place than where it is. */ as: string; at: Square; /** What it was at the last look. */ last: string; moves: number; since: number };
/** Metres: an instanced thing's copies are counted by squares of this side. */
const CELL = 32;
/** Milliseconds a thing must keep still before its next place counts, by how often it has moved. */
export const patience = (moves: number) => moves < 2 ? 0 : Math.min(600_000, 3000 * 2 ** moves);
const mix = (h: number, v: number) => Math.imul(h ^ v, 0x5bd1e995) ^ (h >>> 13);

export class Still {
  private seen = new Map<string, Seen>();
  private drawn = new Map<string, Square>();
  private pools = new WeakMap<THREE.InstancedMesh, { of: string; cells: Map<string, { hash: number; at: Square }> }>();
  private readonly box = new THREE.Box3(); private readonly at = new THREE.Vector3();
  /** Looks at everything. A shape's own number (`ground`) counts for ground, whose shape is edited in place. */
  look(meshes: readonly THREE.Mesh[], ground: number, now: number) {
    const next = new Map<string, Seen>();
    const note = (id: string, last: string, at: Square) => {
      const had = this.seen.get(id) ?? next.get(id); let s: Seen;
      if (!had) s = { as: last, at, last, moves: 0, since: now };
      else { s = had; if (had.last !== last) { s.moves++; s.last = last; s.since = now; } if (s.as !== last && now - s.since >= patience(s.moves)) { s.as = last; s.at = at; } }
      next.set(id, s);
    };
    meshes.forEach((mesh, i) => {
      const many = mesh as THREE.InstancedMesh, g = mesh.geometry; if (!g.boundingBox) g.computeBoundingBox();
      if (many.isInstancedMesh) { for (const [cell, { hash, at }] of this.cells(many)) note(`${mesh.id}/${cell}`, `${cell}/${g.attributes.position.count}/${hash}`, at); return; }
      const { min, max } = this.box.copy(g.boundingBox!).applyMatrix4(mesh.matrixWorld), r = (v: number) => Math.round(v * 2) / 2;
      note(String(mesh.id), `${r(min.x)},${r(min.y)},${r(min.z)},${r(max.x)},${r(max.y)},${r(max.z)}/${i < ground ? g.id : g.attributes.position.count}`, { x0: min.x, z0: min.z, x1: max.x, z1: max.z });
    });
    this.seen = next;
  }
  private cells(mesh: THREE.InstancedMesh) {
    const of = `${mesh.count}/${mesh.instanceMatrix.version}/${mesh.matrixWorld.elements[12]},${mesh.matrixWorld.elements[14]}`, had = this.pools.get(mesh); if (had?.of === of) return had.cells;
    const cells = new Map<string, { hash: number; at: Square }>(), m = mesh.instanceMatrix.array;
    for (let i = 0; i < mesh.count; i++) {
      const o = i * 16; if (Math.abs(m[o]) + Math.abs(m[o + 1]) + Math.abs(m[o + 2]) < 1e-5) continue; // a free place in a pool
      const { x, y, z } = this.at.set(m[o + 12], m[o + 13], m[o + 14]).applyMatrix4(mesh.matrixWorld), a = Math.floor(x / CELL), b = Math.floor(z / CELL), key = `${a},${b}`;
      let c = cells.get(key); if (!c) cells.set(key, c = { hash: 0, at: { x0: a * CELL, z0: b * CELL, x1: (a + 1) * CELL, z1: (b + 1) * CELL } });
      c.hash = (c.hash + mix(mix(mix(17, Math.round(x * 5)), Math.round(y * 5)), Math.round(z * 5))) | 0; // a sum: the page sorts copies as the camera goes
    }
    this.pools.set(mesh, { of, cells }); return cells;
  }
  private now() { const out = new Map<string, Square>(); for (const s of this.seen.values()) out.set(s.as, s.at); return out; }
  /** Where things are other than when `drew` was called last. */
  changed(): Square[] { const now = this.now(), out: Square[] = []; for (const [k, at] of now) if (!this.drawn.has(k)) out.push(at); for (const [k, at] of this.drawn) if (!now.has(k)) out.push(at); return out; }
  drew() { this.drawn = this.now(); }
  /** Is it on its way, or has it been a moment ago? It leaves no mark on the ground. */
  restless(mesh: THREE.Mesh) { const s = this.seen.get(String(mesh.id)); return !!s && s.as !== s.last; }
}
export const meets = (a: Square, b: Square, by = 0) => a.x0 - by < b.x1 && a.x1 + by > b.x0 && a.z0 - by < b.z1 && a.z1 + by > b.z0;
