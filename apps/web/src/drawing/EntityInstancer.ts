// Instancing for static entity meshes (spec 29 WP1, 33 §5 L1): entities whose builder gives an
// `instanceKey` and that have no per-frame motion share one InstancedMesh per (key, part), so a
// village of 300 benches, lamps and trees costs a few draws. Easing is per instance.
import * as THREE from 'three';
import { drawOrder } from './draw-order.ts';
import type { InstanceOrder } from './InstanceOrder.ts';
import { comesNew, handOn, takesPlace, unseen } from '../rendering/newly-come.ts';
import { isShadowProxyMaterial, markShadowProxy } from '../gen-mesh/shadow-proxy.ts';

type Part = { geometry: THREE.BufferGeometry; material: THREE.Material | THREE.Material[]; local: THREE.Matrix4; castShadow: boolean; receiveShadow: boolean; windMode?: string; name: string };
type Pool = { key: string; /** The published kind it draws, for a look that draws the kind in its own way (rendering/look/grown-plants.ts). */ def: unknown; parts: Part[]; meshes: THREE.InstancedMesh[]; capacity: number; count: number; slots: Map<string, number>; free: number[]; radius: number; dirty: boolean;
  /** Per part, only while its material asks to be drawn back to front (InstanceOrder.ts). */ orders: (InstanceOrder | null)[] | null;
  /** Three numbers of each copy's own, where a part's material reads them (`userData.readsCopy`, gen-mesh/thing-wear.ts). */ own: Map<string, readonly number[]> | null };

const tmp = new THREE.Matrix4(), tmp2 = new THREE.Matrix4(), q = new THREE.Quaternion(), e = new THREE.Euler(), v = new THREE.Vector3(), sc = new THREE.Vector3();
const ZERO = new THREE.Matrix4().makeScale(0, 0, 0);
/** Where a slot's matrix is in part k's mesh. */
const at = (pool: Pool, k: number, slot: number) => pool.orders?.[k]?.at(slot) ?? slot;

/** True when an object can be instanced: only plain meshes (no sprites, no skinning, no animated pivots). */
export function instanceable(obj: THREE.Object3D): boolean {
  let ok = true;
  obj.traverse((o) => {
    if (o === obj) return;
    if ((o as THREE.Sprite).isSprite || (o as THREE.SkinnedMesh).isSkinnedMesh || (o as THREE.InstancedMesh).isInstancedMesh || o.userData.role) ok = false;
  });
  return ok;
}

export class EntityInstancer {
  readonly group = new THREE.Group();
  private pools = new Map<string, Pool>();
  /** PERF-BAKED-SHADOWS: changes whenever an instance is placed, moved or removed (the cached sun shadow redraws). */
  revision = 0;
  /** The kinds of the things to come, once the world is read and before any of them is made: work on a kind can begin then. */
  coming: (() => unknown[]) | null = null;
  constructor() { this.group.name = 'entity-instances'; this.group.userData.instancer = this; }

  /** Register a prototype object for a key (first time only); later calls reuse it. */
  ensure(key: string, proto: THREE.Object3D, def: unknown = null) {
    if (this.pools.has(key)) return;
    proto.updateMatrixWorld(true);
    const inv = new THREE.Matrix4().copy(proto.matrixWorld).invert();
    const parts: Part[] = [];
    proto.traverse((o) => {
      const m = o as THREE.Mesh; if (!m.isMesh) return;
      parts.push({ geometry: m.geometry, material: m.material, local: new THREE.Matrix4().multiplyMatrices(inv, m.matrixWorld), castShadow: m.castShadow, receiveShadow: m.receiveShadow, windMode: m.userData.edenWindMode, name: m.name });
    });
    // PERF-BATCH: the prototype's own radius; with every instance's position it bounds the pool (updateBounds)
    const box = new THREE.Box3().setFromObject(proto), radius = box.isEmpty() ? 1 : box.getBoundingSphere(new THREE.Sphere()).radius + box.getBoundingSphere(new THREE.Sphere()).center.length();
    const pool: Pool = { key, def, parts, meshes: [], capacity: 0, count: 0, slots: new Map(), free: [], radius, dirty: true, orders: null, own: null };
    this.pools.set(key, pool);
    this.grow(pool, 8); if (unseen(proto)) pool.meshes.forEach(comesNew);
  }
  has(key: string) { return this.pools.has(key); }
  /** Something of `key` takes the place of one that was seen (rendering/newly-come.ts). */
  takesPlace(key: string) { this.pools.get(key)?.meshes.forEach(takesPlace); }
  /** How far from its place an instance of `key` reaches, at scale 1. */
  radius(key: string) { return this.pools.get(key)?.radius ?? 0; }

  /** The three numbers the materials of `key` read for its copy `id`; they stay with it until it is removed. */
  own(key: string, id: string, numbers: readonly number[]) {
    const pool = this.pools.get(key); if (!pool) return;
    (pool.own ??= new Map()).set(id, numbers); const i = pool.slots.get(id); if (i !== undefined) this.number(pool, id, i);
  }
  /** Kept as the copies' colours: whatever moves copies about (WorldFarStandIns.ts) takes those along. */
  private number(pool: Pool, id: string, i: number) {
    const own = pool.own?.get(id); if (!own) return;
    for (const { instanceColor: c } of pool.meshes) if (c) { c.setXYZ(i, own[0], own[1], own[2]); c.needsUpdate = true; }
  }
  /** Place or move an instance: position, yaw (+ optional pitch/roll), uniform scale. */
  set(key: string, id: string, p: THREE.Vector3, yaw: number, s: number, tilt?: [number, number]) {
    const pool = this.pools.get(key); if (!pool) return;
    let i = pool.slots.get(id);
    if (i === undefined) { i = pool.free.pop() ?? pool.count++; if (i >= pool.capacity) this.grow(pool, pool.capacity * 2); pool.slots.set(id, i); this.number(pool, id, i); }
    e.set(tilt?.[0] ?? 0, yaw, tilt?.[1] ?? 0, 'YXZ'); q.setFromEuler(e);
    tmp.compose(p, q, sc.set(s, s, s));
    for (let k = 0; k < pool.parts.length; k++) { tmp2.multiplyMatrices(tmp, pool.parts[k].local); pool.meshes[k].setMatrixAt(at(pool, k, i), tmp2); pool.meshes[k].instanceMatrix.needsUpdate = true; }
    for (const m of pool.meshes) { m.count = pool.count; }
    pool.dirty = true; this.revision++;
  }
  remove(key: string, id: string) {
    const pool = this.pools.get(key); if (!pool) return;
    const i = pool.slots.get(id); if (i === undefined) return;
    pool.meshes.forEach((m, k) => { m.setMatrixAt(at(pool, k, i), ZERO); m.instanceMatrix.needsUpdate = true; });
    pool.slots.delete(id); pool.own?.delete(id); pool.free.push(i); pool.dirty = true; this.revision++;
    // #10998: nobody is drawn by it any more: no mesh of it is drawn. It stays, for the next to come or to come back.
    if (!pool.slots.size) { pool.count = 0; pool.free.length = 0; for (const m of pool.meshes) m.count = 0; }
  }
  /** PERF-BATCH: each pool's meshes get one bounding sphere around its placed instances, so a pool whose things are all
   *  off screen costs no draws (they were drawn always: Eden 2026 spent ~220 draws a frame on pools out of view). Call
   *  before rendering; a pool is re-measured only after a set or remove. */
  updateBounds() {
    if (drawOrder.materials.size || this.ordering) this.arrange();
    for (const pool of this.pools.values()) {
      if (!pool.dirty) continue; pool.dirty = false;
      const mesh0 = pool.meshes[0]; if (!mesh0) continue;
      let n = 0; v.set(0, 0, 0);
      for (const i of pool.slots.values()) { mesh0.getMatrixAt(at(pool, 0, i), tmp); v.x += tmp.elements[12]; v.y += tmp.elements[13]; v.z += tmp.elements[14]; n++; }
      if (!n) { for (const m of pool.meshes) { m.boundingSphere = null; m.frustumCulled = false; } continue; }
      v.divideScalar(n); let r = 0;
      for (const i of pool.slots.values()) { mesh0.getMatrixAt(at(pool, 0, i), tmp); const s = Math.hypot(tmp.elements[0], tmp.elements[1], tmp.elements[2]); r = Math.max(r, Math.hypot(tmp.elements[12] - v.x, tmp.elements[13] - v.y, tmp.elements[14] - v.z) + pool.radius * s); }
      for (const m of pool.meshes) { (m.boundingSphere ??= new THREE.Sphere()).set(v, r); m.frustumCulled = true; }
    }
    if (this.ordering) for (const pool of this.pools.values()) pool.orders?.forEach((o, k) => o?.bounds(pool.meshes[k]));
  }
  private ordering = false;
  /** Parts whose material asks for it draw back to front; the others keep their slots. */
  private arrange() {
    this.ordering = false;
    for (const pool of this.pools.values()) for (let k = 0; k < pool.meshes.length; k++) {
      const mesh = pool.meshes[k], material = pool.parts[k].material, order = pool.orders?.[k];
      if (!Array.isArray(material) && drawOrder.materials.has(material)) {
        this.ordering = true;
        ((pool.orders ??= pool.parts.map(() => null))[k] ??= drawOrder.make!(pool.capacity)).update(mesh, pool.count);
      } else if (order) { order.release(mesh, pool.count); pool.orders![k] = null; }
    }
  }
  /** The pools as they stand: read only. A pool that grows has new meshes. */
  placed(): Iterable<{ readonly key: string; readonly def: unknown; readonly meshes: readonly THREE.InstancedMesh[]; readonly slots: ReadonlyMap<string, number> }> { return this.pools.values(); }
  /** Where a thing of `key` stands (its own frame, whatever part of it). False: it is not here. */
  matrixOf(key: string, id: string, out: THREE.Matrix4): boolean {
    const pool = this.pools.get(key), i = pool?.slots.get(id); if (!pool?.meshes.length || i === undefined) return false;
    pool.meshes[0].getMatrixAt(at(pool, 0, i), out); out.multiply(tmp.copy(pool.parts[0].local).invert());
    return true;
  }
  /** The box round all parts of the copy that draws thing `id`, or null. */
  boxOf(id: string): THREE.Box3 | null {
    for (const pool of this.pools.values()) { const slot = pool.slots.get(id); if (slot !== undefined) return this.boxAt(pool, slot); }
    return null;
  }
  private boxAt(pool: Pool, slot: number): THREE.Box3 {
    const box = new THREE.Box3(), part = new THREE.Box3();
    pool.meshes.forEach((m, i) => {
      if (!m.geometry.boundingBox) m.geometry.computeBoundingBox();
      m.getMatrixAt(at(pool, i, slot), tmp); box.union(part.copy(m.geometry.boundingBox!).applyMatrix4(tmp.premultiply(m.matrixWorld)));
    });
    return box;
  }
  /** The thing drawn as copy `place` of one of these meshes (what a ray's hit on it names) and the box round all its parts,
   *  or null. */
  copyAt(mesh: THREE.Object3D, place: number): { id: string; box: THREE.Box3 } | null {
    for (const pool of this.pools.values()) {
      let k = pool.meshes.indexOf(mesh as THREE.InstancedMesh);
      if (k < 0) { k = pool.orders?.findIndex((o) => o?.round === mesh) ?? -1; if (k >= 0) place += pool.meshes[k].count; } // the nearest, in the rounder shape: the order's last
      if (k < 0) continue;
      for (const [id, slot] of pool.slots) if (at(pool, k, slot) === place) {
        return { id, box: this.boxAt(pool, slot) };
      }
      return null;
    }
    return null;
  }
  /** Draw calls this instancer adds (one per part per non-empty pool). */
  get draws() { let n = 0; for (const p of this.pools.values()) if (p.slots.size) n += p.parts.length; return n; }
  get instances() { let n = 0; for (const p of this.pools.values()) n += p.slots.size; return n; }

  private grow(pool: Pool, capacity: number) {
    const old = pool.meshes;
    pool.meshes = pool.parts.map((part, k) => {
      const m = new THREE.InstancedMesh(part.geometry, part.material, capacity);
      m.castShadow = part.castShadow; m.receiveShadow = part.receiveShadow; m.name = `instances:${pool.key}:${k}`; if (part.name) m.userData.part = `instances:${part.name}`; /* the key is a hash: this is what a look record can name */ if (part.windMode) m.userData.edenWindMode = part.windMode; // W2: plant parts sway
      m.frustumCulled = false;  // instances spread across the world; per-instance culling is not worth it at this scale
      if (isShadowProxyMaterial(part.material)) markShadowProxy(m);   // a prototype's shadow proxy: drawn only in the shadow pass
      for (let i = 0; i < capacity; i++) m.setMatrixAt(i, ZERO);
      if ([part.material].flat().some((x) => x.userData.readsCopy)) {
        m.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(capacity * 3), 3); if (old[k]?.instanceColor) (m.instanceColor.array as Float32Array).set(old[k].instanceColor!.array);
        m.userData.keepDetail = true;   // a flat card of it far off would take the numbers for a colour
      }
      if (old[k]) { for (let i = 0; i < pool.capacity; i++) { old[k].getMatrixAt(i, tmp); m.setMatrixAt(i, tmp); } handOn(old[k], m); this.group.remove(old[k]); old[k].dispose(); }
      pool.dirty = true;
      m.count = pool.count;
      this.group.add(m);
      return m;
    });
    pool.capacity = capacity; pool.orders?.forEach((o) => o?.grow(capacity));
  }
  dispose() { for (const p of this.pools.values()) { p.orders?.forEach((o) => o?.dispose()); for (const m of p.meshes) m.dispose(); } this.pools.clear(); this.group.clear(); }
}
export { v as _v };
