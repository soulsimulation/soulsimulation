/** Reads every glazed shape that comes on the screen, a little a frame (#9607): how it bends, what water draws down it, and
 *  how near what holds the panes is. The shader gets it as one vertex attribute, four signed bytes (curvature.ts).
 *
 *  A shape is read once. A holder (a seal, a bar) that comes later has only the nearness worked out, only for the shapes it
 *  touches, and only if none stood in its place before: so levels of detail that take turns are each read once, and then
 *  never again. Nearness only grows: glaze that gathered beside something does not run back.
 *
 *  Nothing here keeps a thing alive: a holder is let go when its geometry is disposed of or its mesh leaves the scene, and a
 *  shape is known by weak references. */
import * as THREE from 'three';
import { beside, type Points } from './beside.ts';
import { packed, sliced, squash } from './curvature.ts';

/** 0 flat, above 0 standing out, 0.5 at HALF (curvature.ts): for rims, for hollows; then rust, then nearness. An asset may
 *  bring its own (a glTF `_CURVATURE`, four numbers a vertex); one that has none reads 0 until it is worked out here. */
export const CURVATURE = '_curvature';
export type ShapeValues = { rims: number; hollows: number; drawn: number; beside: number };
export type Drawn = { object: THREE.Object3D; material: THREE.Material; geometry: THREE.BufferGeometry | null };
type Is = (material: THREE.Material, object: THREE.Object3D) => boolean;
type Shape = { mesh: WeakRef<THREE.Mesh>; box: THREE.Box3; seen: THREE.Box3[] };
type Work = { geometry: THREE.BufferGeometry; step: (ms: number) => boolean; end: () => void };

const point = new THREE.Vector3(), one = new THREE.Matrix4(), box = new THREE.Box3();
const inScene = (o: THREE.Object3D, scene: THREE.Object3D) => { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (p === scene) return true; return false; };
/** Drawn once where its matrix puts it: a merged batch has no shape of its own, and shapes in it come and go. */
const single = (o: THREE.Object3D) => (o as THREE.Mesh).isMesh && !(o as THREE.BatchedMesh).isBatchedMesh;
const place = (mesh: THREE.Mesh) => { const at = mesh.matrixWorld.clone(); if ((mesh as THREE.InstancedMesh).isInstancedMesh) { (mesh as THREE.InstancedMesh).getMatrixAt(0, one); at.multiply(one); } return at; };
const worldBox = (geometry: THREE.BufferGeometry, at: THREE.Matrix4) => { if (!geometry.boundingBox) geometry.computeBoundingBox(); return geometry.boundingBox!.clone().applyMatrix4(at); };
const points = (from: THREE.BufferGeometry, by: THREE.Matrix4): Points => { const { position } = from.attributes; return { count: position.count, at: (i, out) => { point.fromBufferAttribute(position, i).applyMatrix4(by); out[0] = point.x; out[1] = point.y; out[2] = point.z; } }; };

export class CeramicShapes {
  private readonly is: { glazed: Is; holder: Is };
  private readonly known = { glazed: new WeakMap<THREE.Material, boolean>(), holder: new WeakMap<THREE.Material, boolean>() };
  /** What holds the panes and is in the scene now. */
  private readonly holders = new Map<THREE.BufferGeometry, { mesh: THREE.Mesh; box: THREE.Box3; gone: () => void }>();
  private shapes = new WeakMap<THREE.BufferGeometry, Shape>();
  /** Looked at, and left alone: the asset brought its own, or it has no points. */
  private skipped = new WeakSet<THREE.BufferGeometry>();
  private readonly ours = new Set<WeakRef<THREE.BufferGeometry>>();
  private work: Work | null = null;
  constructor(glazed: Is, holder: Is) { this.is = { glazed, holder }; }

  /** Works for about `ms`; false once there is nothing left to do. */
  read(scene: THREE.Object3D, opaque: readonly Drawn[], v: ShapeValues, ms: number): boolean {
    const until = performance.now() + ms;
    this.look(scene, opaque, v.beside);
    do {
      if (!this.work && !(this.work = this.next(scene, opaque, v))) return false;
      if (this.work.step(until - performance.now())) { this.work.end(); this.work = null; }
    } while (performance.now() < until);
    return true;
  }
  /** Everything is to be read again (the values changed), or the look goes off. */
  forget() {
    for (const ref of this.ours) ref.deref()?.deleteAttribute(CURVATURE);
    this.ours.clear(); this.shapes = new WeakMap(); this.skipped = new WeakSet(); this.work = null;
    for (const geometry of [...this.holders.keys()]) this.drop(geometry);
  }
  /** How many holders are kept (for the test and the probe). */
  get held() { return this.holders.size; }

  private asks(what: 'glazed' | 'holder', material: THREE.Material, object: THREE.Object3D) {
    const known = this.known[what]; let is = known.get(material); if (is === undefined) known.set(material, is = this.is[what](material, object)); return is;
  }
  private drop(geometry: THREE.BufferGeometry) { const h = this.holders.get(geometry); if (h) { geometry.removeEventListener('dispose', h.gone); this.holders.delete(geometry); } }
  /** Holders that left go, holders that came are taken in. One with nothing drawn of it is a level on its way to the card
   *  (detail-levels.ts), and stands nowhere yet. */
  private look(scene: THREE.Object3D, opaque: readonly Drawn[], reach: number) {
    for (const [geometry, { mesh }] of this.holders) if (!inScene(mesh, scene) || mesh.geometry !== geometry) this.drop(geometry);
    if (reach > 0) for (const { object, material, geometry } of opaque) {
      if (!geometry || this.holders.has(geometry) || !this.asks('holder', material, object) || !single(object) || (object as THREE.InstancedMesh).isInstancedMesh || !geometry.drawRange.count || !geometry.attributes.position) continue;
      const gone = () => this.drop(geometry);
      geometry.addEventListener('dispose', gone);
      this.holders.set(geometry, { mesh: object as THREE.Mesh, box: worldBox(geometry, object.matrixWorld).expandByScalar(reach), gone });
    }
  }
  private next(scene: THREE.Object3D, opaque: readonly Drawn[], v: ShapeValues): Work | null {
    for (const { object, material, geometry } of opaque) {
      if (!geometry || this.shapes.has(geometry) || this.skipped.has(geometry) || !this.asks('glazed', material, object) || !(object as THREE.Mesh).isMesh || !geometry.drawRange.count) continue;
      if (!single(object) || !geometry.attributes?.position || geometry.attributes[CURVATURE]) { this.skipped.add(geometry); continue; }
      return this.whole(geometry, object as THREE.Mesh, v);
    }
    if (this.holders.size) for (const ref of this.ours) {
      const geometry = ref.deref(), shape = geometry && this.shapes.get(geometry), mesh = shape?.mesh.deref();
      if (!geometry || !shape) { this.ours.delete(ref); continue; }
      if (!mesh || !inScene(mesh, scene)) continue;
      const fresh = this.near(shape, v.beside); if (fresh.length) return this.gathered(geometry, mesh, shape, fresh, v.beside);
    }
    return null;
  }
  /** The holders a shape touches and has not been read with: neither they nor others in their place (their boxes agree). */
  private near(shape: Shape, reach: number) {
    const fresh: { points: Points; box: THREE.Box3 }[] = [];
    for (const [geometry, { mesh, box: around }] of this.holders) if (around.intersectsBox(shape.box) && !shape.seen.some((b) => Math.max(b.min.distanceTo(around.min), b.max.distanceTo(around.max)) < reach / 2)) fresh.push({ points: points(geometry, mesh.matrixWorld.clone()), box: around });
    return fresh;
  }
  private whole(geometry: THREE.BufferGeometry, mesh: THREE.Mesh, { rims, hollows, drawn, beside: reach }: ShapeValues): Work {
    const { index, attributes: { position } } = geometry, at = place(mesh), shape: Shape = { mesh: new WeakRef(mesh), box: worldBox(geometry, at), seen: [] }, own = points(geometry, at), near = this.near(shape, reach);
    shape.seen = near.map((h) => h.box);
    const step = sliced(packed({ vertices: position.count, triangles: Math.floor((index ?? position).count / 3), corner: (i) => index ? index.getX(i) : i, at: own.at },
      [rims, hollows], { source: (bend) => Math.min(1, Math.max(0, squash(bend, 0) - 0.14) * 4), metres: drawn }, beside(own, near.map((h) => h.points), reach)));
    this.shapes.set(geometry, shape);
    return { geometry, step, end: () => { geometry.setAttribute(CURVATURE, new THREE.BufferAttribute(step.value!, 4, true)); this.ours.add(new WeakRef(geometry)); } };
  }
  /** Only what came since: the nearness grows where a new holder is nearer. */
  private gathered(geometry: THREE.BufferGeometry, mesh: THREE.Mesh, shape: Shape, fresh: { points: Points; box: THREE.Box3 }[], reach: number): Work {
    const { array } = geometry.attributes[CURVATURE] as THREE.BufferAttribute, step = sliced(beside(points(geometry, place(mesh)), fresh.map((h) => h.points), reach));
    shape.seen.push(...fresh.map((h) => h.box));
    return { geometry, step, end: () => {
      const near = step.value!; let more = false;
      for (let i = 0; i < near.length; i++) { const n = Math.round(126 * near[i]); if (n > array[4 * i + 3]) { array[4 * i + 3] = n; more = true; } }
      if (more) geometry.attributes[CURVATURE].needsUpdate = true;
    } };
  }
}
