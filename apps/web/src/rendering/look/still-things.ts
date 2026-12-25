/** Which things stand still, for whoever keeps a shadow of them (still-sun.ts). The page has a list of its own; three kinds of
 *  things that stand still are missing in it (#10211):
 *   - copies of one model that the page draws together, and large models of one piece, a whole building: held here until they
 *     turn out to move all the time;
 *   - a thing whose part is being exchanged, a far model for a near one: the page takes it out for some frames.
 *  Without them a tree would stand in full sun until one is near, and turn dark in one frame. */
import * as THREE from 'three';

/** How long a thing that left the page's list is still held while it stays where it was, ms. */
const GRACE = 500;
/** What changes in more than so many frames of a second moves; it is still again after a second without change. */
const LIVELY = 10, SECOND = 1000;
/** How often the scene is searched for new ones, ms. */
const SEARCH = 500;
/** From this many triangles on, a model of one piece counts as large. */
const LARGE = 100_000;

/** Copies the page draws in one go, of one model (InstancedMesh) or of several (BatchedMesh). */
type Many = THREE.InstancedMesh | THREE.BatchedMesh;
export const isMany = (o: THREE.Object3D): o is Many => (o as THREE.InstancedMesh).isInstancedMesh === true || (o as THREE.BatchedMesh).isBatchedMesh === true;
/** Counts up when any of them is moved. */
export const movesOf = (m: Many) => (m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).instanceMatrix.version : (m as unknown as { _matricesTexture: THREE.Texture | null })._matricesTexture?.version ?? 0;
export const countOf = (m: Many) => (m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).count : (m as THREE.BatchedMesh).instanceCount;

/** Places in the list of copies, taken out ones included. */
export const slotsOf = (m: Many) => (m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).count : (m as unknown as { _instanceInfo: unknown[] })._instanceInfo.length;
export const matricesOf = (m: Many): THREE.TypedArray | Float32Array => (m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).instanceMatrix.array : (m as unknown as { _matricesTexture: THREE.DataTexture | null })._matricesTexture?.image.data ?? new Float32Array();
const isLarge = (o: THREE.Object3D): o is THREE.Mesh => { const m = o as THREE.Mesh; return m.isMesh && !isMany(m) && !(m as THREE.SkinnedMesh).isSkinnedMesh && ((m.geometry?.index ?? m.geometry?.attributes.position)?.count ?? 0) > LARGE * 3; };

type Watched = { print: number; since: number; changes: number; last: number; moves: boolean };
/** One number for where a thing stands, how it is turned and how large it is. */
const WEIGHT = [3.1, 4.3, 5.3, 0, 6.1, 7.7, 8.9, 0, 9.7, 10.3, 11.3, 0, 11.9, 13.3, 17.1, 0];
export const printOf = ({ elements }: THREE.Matrix4) => elements.reduce((sum, v, i) => sum + v * WEIGHT[i], 0);
/** How a still thing stands in a map: where, with how many triangles, and where each copy of it is. */
export type Stand = { at: number; triangles: number; places?: ArrayLike<number> };
export const standOf = (o: THREE.Object3D, triangles: number): Stand => ({ at: printOf(o.matrixWorld), triangles, places: isMany(o) ? matricesOf(o).slice(0, slotsOf(o) * 16) : undefined });
/** Does a map that holds it as it was hold all there is of it now? A copy that was taken out since (shrunk to nothing) says nothing against it. */
export function holdsAll(was: Stand, now: Stand): boolean {
  if (was.at !== now.at) return false;
  const a = was.places, b = now.places; if (!a || !b) return now.triangles <= was.triangles;
  for (let i = 0; i < b.length; i++) if (a[i] !== b[i]) { const k = i - i % 16; if (b[k] || b[k + 5] || b[k + 10]) return false; i = k + 15; }
  return true;
}
const rootOf = (o: THREE.Object3D) => { let p = o; while (p.parent) p = p.parent; return p; };
export function shownIn(o: THREE.Object3D): boolean { for (let p = o.parent; p; p = p.parent) if (!p.visible) return false; return true; }

export class StillThings {
  private readonly copies = new Map<Many | THREE.Mesh, Watched>();
  private listed = new Map<THREE.Object3D, number>();
  private readonly kept = new Map<THREE.Object3D, { print: number; until: number }>();
  private roots: ReadonlySet<THREE.Object3D> = new Set();
  private searched = -Infinity;

  /** Every frame: true when what is held here is no longer as it was at the last `gather`. */
  changed(top: THREE.Object3D, now: number): boolean {
    let anew = false;
    for (const [o, k] of this.kept) if (now > k.until || printOf(o.matrixWorld) !== k.print || rootOf(o) !== top) { this.kept.delete(o); anew = true; }
    for (const [m, c] of this.copies) {
      const print = this.print(m, top); if (print === c.print) { if (c.moves && now - c.last > SECOND) { c.moves = false; c.changes = 0; anew = true; } continue; }
      if (now - c.since > SECOND) { c.since = now; c.changes = 0; }
      c.print = print; c.last = now; if (++c.changes > LIVELY && !c.moves) { c.moves = true; anew = true; }
      if (!c.moves) anew = true;
    }
    if (now - this.searched > SEARCH) { this.searched = now; if (this.search(top)) anew = true; }
    return anew;
  }
  /** Where it is and whether it is shown; of copies also how many, and each one's place. (A stand-in of copies that only the
   *  shadow pass sees is hidden by itself, so its own switch says nothing.) */
  private print(m: Many | THREE.Mesh, top: THREE.Object3D) { return rootOf(m) !== top || !shownIn(m) || (!isMany(m) && !m.visible) ? NaN_PRINT : printOf(m.matrixWorld) + (isMany(m) ? movesOf(m) * 0.37 + countOf(m) * 1009 : 0); }
  private search(top: THREE.Object3D): boolean {
    const seen = new Set<Many | THREE.Mesh>(); let anew = false;
    const walk = (o: THREE.Object3D) => {
      if (this.roots.has(o) || this.kept.has(o) || o.userData.movingThings) return;   // what can move throws its own shadow, also at rest: else each start of one would draw all the still ones anew (#10633)
      if ((isMany(o) || isLarge(o)) && (o as THREE.Mesh).castShadow) { seen.add(o); if (!this.copies.has(o)) { this.copies.set(o, { print: this.print(o, top), since: this.searched, changes: 0, last: this.searched, moves: false }); anew = true; } }
      for (const c of o.children) walk(c);
    };
    walk(top);
    for (const m of [...this.copies.keys()]) if (!seen.has(m)) { this.copies.delete(m); anew = true; }
    return anew;
  }
  /** All that stands still now: the page's list and what is held beside it. */
  gather(top: THREE.Object3D, roots: readonly THREE.Object3D[], now: number): THREE.Object3D[] {
    this.roots = new Set(roots);
    for (const [o, print] of this.listed) if (!this.roots.has(o) && !this.kept.has(o) && printOf(o.matrixWorld) === print && rootOf(o) === top) this.kept.set(o, { print, until: now + GRACE });
    for (const o of this.kept.keys()) if (this.roots.has(o)) this.kept.delete(o);
    this.listed = new Map(roots.map((o) => [o, printOf(o.matrixWorld)])); this.search(top);
    const copies = [...this.copies].filter(([m, c]) => !c.moves && c.print !== NaN_PRINT && !this.under(m)).map(([m]) => m);
    return [...roots, ...this.kept.keys(), ...copies].filter((o) => shownIn(o));
  }
  private under(o: THREE.Object3D) { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (this.roots.has(p) || this.kept.has(p)) return true; return false; }
}
const NaN_PRINT = -1;
