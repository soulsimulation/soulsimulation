// Instances of see-through bodies, drawn back to front (#9595). three sorts objects, never the instances inside one, so a
// pool of glass bodies draws in the order they were made. A material on `drawOrder` has its pools sorted by distance to the
// eye, farthest first, and the nearest few drawn with a rounder shape. A pool nobody asked for keeps its slots as they are.
import * as THREE from 'three';
import { drawOrder } from './draw-order.ts';
import { rounder } from './rounder.ts';

export { drawOrder };
/** Cosine of 5 degrees. */
const TURN = 0.996;
/** Cosine of how far from the middle of the view a body may stand and still be one of the nearest: about 70 degrees, well
 *  outside any picture. The others are not seen, so where they are in the order is no matter. */
const ASIDE = 0.35;
/** Bodies that float on their own are sorted again after this many frames, wherever the eye is. */
const AGAIN = 15;

const box = new THREE.Box3(), corner = new THREE.Vector3(), middle = new THREE.Vector3();
const copies = new WeakMap<THREE.BufferGeometry, Map<number, THREE.BufferGeometry>>();
/** Kept with its original: a lamp that dims moves its body to another pool of the same shape. */
function roundCopy(geometry: THREE.BufferGeometry, detail: number): THREE.BufferGeometry {
  let known = copies.get(geometry);
  if (!known) {
    const all = known = new Map<number, THREE.BufferGeometry>(); copies.set(geometry, all);
    const gone = () => { geometry.removeEventListener('dispose', gone); for (const g of all.values()) g.dispose(); copies.delete(geometry); }; geometry.addEventListener('dispose', gone);
  }
  let made = known.get(detail); if (!made) known.set(detail, made = rounder(geometry, detail));
  return made;
}

/** One pool's order: slot `i` of the pool lives at place `at(i)` of the mesh. */
export class InstanceOrder {
  private place = new Uint32Array(0);
  private slots = new Uint32Array(0);
  private depth = new Float32Array(0);
  private copy = new Float32Array(0);
  private readonly eye = new THREE.Vector3(Infinity, 0, 0);
  private readonly forward = new THREE.Vector3();
  private age = 0;
  private sorted = 0;
  /** The nearest instances, in the rounder shape, and the nearest of those in the roundest. */
  private readonly rounds: (THREE.InstancedMesh | null)[] = [null, null];
  constructor(capacity: number) { this.grow(capacity); }
  at(slot: number) { return this.place[slot]; }
  grow(capacity: number) {
    const from = this.place.length; if (capacity <= from) return;
    const place = new Uint32Array(capacity), slots = new Uint32Array(capacity);
    place.set(this.place); slots.set(this.slots);
    for (let i = from; i < capacity; i++) place[i] = slots[i] = i;
    this.place = place; this.slots = slots; this.depth = new Float32Array(capacity); this.copy = new Float32Array(capacity * 16);
  }
  /** Before a draw, with every instance placed: `count` slots are in use. True when the order changed. */
  update(mesh: THREE.InstancedMesh, count: number): boolean {
    let changed = false;
    if (count !== this.sorted || ++this.age >= AGAIN || this.eye.distanceToSquared(drawOrder.eye) > drawOrder.step ** 2 || this.forward.dot(drawOrder.forward) < TURN) changed = this.sort(mesh, count);
    this.nearest(mesh, count);
    return changed;
  }
  /** No allocation: it runs while the camera moves. */
  private sort(mesh: THREE.InstancedMesh, count: number): boolean {
    const { depth, slots, place } = this, m = mesh.instanceMatrix.array, { x, y, z } = this.eye.copy(drawOrder.eye), { x: fx, y: fy, z: fz } = this.forward.copy(drawOrder.forward);
    if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
    const { center: c, radius } = mesh.geometry.boundingSphere!;
    this.age = 0; this.sorted = count;
    for (let p = 0, q = 0; p < count; p++, q += 16) {
      const dx = m[q] * c.x + m[q + 4] * c.y + m[q + 8] * c.z + m[q + 12] - x, dy = m[q + 1] * c.x + m[q + 5] * c.y + m[q + 9] * c.z + m[q + 13] - y, dz = m[q + 2] * c.x + m[q + 6] * c.y + m[q + 10] * c.z + m[q + 14] - z;
      const d = dx * dx + dy * dy + dz * dz, size = (m[q] ** 2 + m[q + 1] ** 2 + m[q + 2] ** 2) * radius * radius;
      // an empty slot is a zero matrix. It and what stands beside or behind the eye come first, so the nearest bodies in view end the list
      depth[slots[p]] = size === 0 || (d > 4 * size && dx * fx + dy * fy + dz * fz < ASIDE * Math.sqrt(d)) ? Infinity : d;
    }
    let changed = false;
    // Shell's sort: in place, and one quick pass over a list that is nearly in order already
    for (let gap = count >> 1; gap > 0; gap >>= 1) for (let i = gap; i < count; i++) {
      const s = slots[i], d = depth[s]; let j = i;
      for (; j >= gap; j -= gap) { const o = slots[j - gap]; if (depth[o] > d || (depth[o] === d && o < s)) break; slots[j] = o; }
      if (j !== i) { slots[j] = s; changed = true; }
    }
    if (changed) { this.copy.set(m); for (let p = 0; p < count; p++) { this.move(m, place[slots[p]], p); place[slots[p]] = p; } mesh.instanceMatrix.needsUpdate = true; }
    return changed;
  }
  private move(m: THREE.TypedArray, from: number, to: number) { for (let k = 0, a = from * 16, b = to * 16; k < 16; k++) m[b + k] = this.copy[a + k]; }

  private nearest(mesh: THREE.InstancedMesh, count: number) {
    const { round: { count: most, within, detail }, finest } = drawOrder, last = (n: number) => this.depth[this.slots[count - 1 - n]];
    let n = 0, f = 0;
    if (most > 0 && mesh.parent) {
      while (n < most && n < count && last(n) <= within * within) n++;
      const m = mesh.instanceMatrix.array, r2 = mesh.geometry.boundingSphere!.radius ** 2, size2 = finest.size ** 2;
      for (; f < finest.count && f < n; f++) { const q = (count - 1 - f) * 16; if ((m[q] ** 2 + m[q + 1] ** 2 + m[q + 2] ** 2) * r2 < size2 * last(f)) break; }
      this.show(0, mesh, most, detail, count - n, n - f);
      if (finest.count > 0) this.show(1, mesh, finest.count, finest.detail, count - f, f); else this.drop(1);
    } else { this.drop(0); this.drop(1); }
    mesh.count = count - n;
  }
  /** `n` places of the pool from `first` on, in rounder shape `no`. Its mesh is made when the pool is first sorted, not when
   *  a body first comes near: a turn of the camera only copies matrices. */
  private show(no: number, mesh: THREE.InstancedMesh, most: number, detail: number, first: number, n: number) {
    let round = this.rounds[no]; const geometry = roundCopy(mesh.geometry, detail);
    if (!round || round.instanceMatrix.count !== most || round.geometry !== geometry) {
      this.drop(no);
      round = this.rounds[no] = new THREE.InstancedMesh(geometry, mesh.material, most);
      round.name = mesh.name; Object.assign(round.userData, mesh.userData);
      round.castShadow = mesh.castShadow; round.receiveShadow = mesh.receiveShadow; round.renderOrder = mesh.renderOrder; round.layers.mask = mesh.layers.mask;
      round.boundingSphere = new THREE.Sphere();
      mesh.parent!.add(round);
    }
    if (n) { const m = mesh.instanceMatrix.array, to = round.instanceMatrix.array; for (let k = 0, a = first * 16; k < n * 16; k++) to[k] = m[a + k]; round.instanceMatrix.needsUpdate = true; }
    round.count = n; round.visible = n > 0 && mesh.visible;
  }
  private drop(no: number) { const r = this.rounds[no]; if (!r) return; this.rounds[no] = null; r.removeFromParent(); r.dispose(); }

  /** Every instance back in its own slot, drawn by the pool's own mesh. */
  release(mesh: THREE.InstancedMesh, count: number) {
    const m = mesh.instanceMatrix.array;
    this.copy.set(m); for (let i = 0; i < count; i++) this.move(m, this.place[i], i);
    mesh.instanceMatrix.needsUpdate = true; mesh.count = count; this.dispose();
  }
  /** The rounder ones are the nearest, so they draw right after the rest: three sorts by the middle of the bounds. */
  bounds(mesh: THREE.InstancedMesh) {
    const s = mesh.boundingSphere; if (!s) return;
    this.rounds.forEach((r, i) => { if (!r) return; r.boundingSphere!.set(corner.copy(s.center).addScaledVector(drawOrder.forward, -1 - i), s.radius + 1 + i); r.frustumCulled = true; });
  }
  hide() { for (const r of this.rounds) if (r) r.visible = false; }
  dispose() { this.drop(0); this.drop(1); }
}

/** Pools whose bodies stand inside one another (a shell, the bubble in it) draw as one run, small shapes first: three sorts
 *  pools by the middle of their bounds, so they all get the same middle, a hair nearer the eye for a larger shape. */
export function nestPools(pools: readonly { mesh: THREE.InstancedMesh; order: InstanceOrder }[]) {
  box.makeEmpty();
  for (const { mesh: { boundingSphere: s } } of pools) { box.expandByPoint(corner.copy(s!.center).addScalar(s!.radius)); box.expandByPoint(corner.copy(s!.center).addScalar(-s!.radius)); }
  box.getCenter(middle);
  for (const { mesh, order } of pools) {
    const s = mesh.boundingSphere!, nearer = 0.01 * mesh.geometry.boundingSphere!.radius;
    corner.copy(middle).addScaledVector(drawOrder.forward, -nearer);
    s.radius += corner.distanceTo(s.center); s.center.copy(corner);
    order.bounds(mesh);
  }
}

drawOrder.make = (capacity) => new InstanceOrder(capacity);
drawOrder.nest = nestPools;
