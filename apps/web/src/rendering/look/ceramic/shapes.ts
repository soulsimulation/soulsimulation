/** Reads every glazed shape that comes on the screen, a little a frame (#9607): how it bends and what water draws down it
 *  (curvature.ts), and where the nearest of what holds the panes is (beside.ts). The shader gets each as a vertex attribute.
 *
 *  A shape is read once. A holder (a seal, a bar) that comes later is looked for only from the shapes it touches, and only if
 *  none stood in its place before: so levels of detail that take turns are each read once, and then never again. What a
 *  vertex has beside it is only ever replaced by something nearer: glaze that gathered there does not run back.
 *
 *  Nothing here keeps a thing alive: a holder is let go when its geometry is disposed of or its mesh leaves the scene, and a
 *  shape is known by weak references. */
import * as THREE from 'three';
import { beside, type Points } from './beside.ts';
import { packed, sliced, squash } from './curvature.ts';

/** 0 flat, above 0 standing out, 0.5 at HALF (curvature.ts): for rims, for hollows; then rust. An asset may bring its own (a
 *  glTF `_CURVATURE`); one that has none reads 0 until it is worked out here. */
export const CURVATURE = '_curvature';
/** The way to the nearest place of a holder, in the shape's own axes, 1 for `beside` metres of the world; and 1 where they
 *  touch, 0 where there is none. The last stays under TOUCH: a shape without the attribute reads 1. */
export const BESIDE = '_beside';
export const TOUCH = 0.99;
const FULL = 32767;
export type ShapeValues = { rims: number; hollows: number; drawn: number; beside: number };
export type Drawn = { object: THREE.Object3D; material: THREE.Material; geometry: THREE.BufferGeometry | null };
type Is = (material: THREE.Material, object: THREE.Object3D) => boolean;
type Shape = { mesh: WeakRef<THREE.Mesh>; box: THREE.Box3; seen: THREE.Box3[]; bent: boolean };
type Near = { points: Points; box: THREE.Box3 };
type Work = { step: (ms: number) => boolean; end: () => void };

const point = new THREE.Vector3(), one = new THREE.Matrix4();
const inScene = (o: THREE.Object3D, scene: THREE.Object3D) => { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (p === scene) return true; return false; };
/** Drawn once where its matrix puts it: a merged batch has no shape of its own, and shapes in it come and go. */
const single = (o: THREE.Object3D) => (o as THREE.Mesh).isMesh && !(o as THREE.BatchedMesh).isBatchedMesh;
const place = (mesh: THREE.Mesh) => { const at = mesh.matrixWorld.clone(); if ((mesh as THREE.InstancedMesh).isInstancedMesh) { (mesh as THREE.InstancedMesh).getMatrixAt(0, one); at.multiply(one); } return at; };
const worldBox = (geometry: THREE.BufferGeometry, at: THREE.Matrix4) => { if (!geometry.boundingBox) geometry.computeBoundingBox(); return geometry.boundingBox!.clone().applyMatrix4(at); };
const points = ({ index, attributes: { position } }: THREE.BufferGeometry, by: THREE.Matrix4): Required<Points> => ({ count: position.count, corners: (index ?? position).count, corner: (i) => index ? index.getX(i) : i,
  at: (i, out) => { point.fromBufferAttribute(position, i).applyMatrix4(by); out[0] = point.x; out[1] = point.y; out[2] = point.z; } });

export class CeramicShapes {
  private readonly is: { glazed: Is; holder: Is };
  private readonly known = { glazed: new WeakMap<THREE.Material, boolean>(), holder: new WeakMap<THREE.Material, boolean>() };
  /** What holds the panes and is in the scene now. */
  private readonly holders = new Map<THREE.BufferGeometry, { mesh: THREE.Mesh; box: THREE.Box3; gone: () => void }>();
  private shapes = new WeakMap<THREE.BufferGeometry, Shape>();
  /** Looked at, and left alone: it has no points, or is merged. */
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
    for (const ref of this.ours) { const g = ref.deref(); if (!g) continue; g.deleteAttribute(BESIDE); if (this.shapes.get(g)?.bent) g.deleteAttribute(CURVATURE); }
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
      if (!single(object) || !geometry.attributes?.position) { this.skipped.add(geometry); continue; }
      const mesh = object as THREE.Mesh, at = place(mesh), bent = !geometry.attributes[CURVATURE];
      this.shapes.set(geometry, { mesh: new WeakRef(mesh), box: worldBox(geometry, at), seen: [], bent }); this.ours.add(new WeakRef(geometry));
      if (bent) return this.bend(geometry, at, v);
    }
    if (this.holders.size) for (const ref of this.ours) {
      const geometry = ref.deref(), shape = geometry && this.shapes.get(geometry), mesh = shape?.mesh.deref();
      if (!geometry || !shape) { this.ours.delete(ref); continue; }
      if (!mesh || !inScene(mesh, scene)) continue;
      const fresh = this.near(shape, v.beside); if (fresh.length) return this.gather(geometry, place(mesh), shape, fresh, v.beside);
    }
    return null;
  }
  /** The holders a shape touches and has not been read with: neither they nor others in their place (their boxes agree). */
  private near(shape: Shape, reach: number) {
    const fresh: Near[] = [];
    for (const [geometry, { mesh, box: around }] of this.holders) if (around.intersectsBox(shape.box) && !shape.seen.some((b) => Math.max(b.min.distanceTo(around.min), b.max.distanceTo(around.max)) < reach / 2)) fresh.push({ points: points(geometry, mesh.matrixWorld.clone()), box: around });
    return fresh;
  }
  private bend(geometry: THREE.BufferGeometry, by: THREE.Matrix4, { rims, hollows, drawn }: ShapeValues): Work {
    const { count, at, corners, corner } = points(geometry, by);
    const step = sliced(packed({ vertices: count, triangles: Math.floor(corners / 3), corner, at }, [rims, hollows], { source: (bend) => Math.min(1, Math.max(0, squash(bend, 0) - 0.14) * 4), metres: drawn }));
    return { step, end: () => { geometry.setAttribute(CURVATURE, new THREE.BufferAttribute(step.value!, 4, true)); } };
  }
  private gather(geometry: THREE.BufferGeometry, by: THREE.Matrix4, shape: Shape, fresh: Near[], reach: number): Work {
    const axes = new THREE.Vector3().setFromMatrixScale(by), { count } = geometry.attributes.position, step = sliced(written(points(geometry, by), fresh.map((h) => h.points), reach, new THREE.Matrix3().setFromMatrix4(by).invert().multiplyScalar(Math.min(axes.x, axes.y, axes.z) / reach), geometry.attributes[BESIDE]?.array as Int16Array | undefined));
    shape.seen.push(...fresh.map((h) => h.box));
    return { step, end: () => { if (geometry.attributes[BESIDE]) geometry.attributes[BESIDE].needsUpdate = true; else if (step.value!.length === 4 * count) geometry.setAttribute(BESIDE, new THREE.BufferAttribute(step.value!, 4, true)); } };
  }
}

/** Into 16 bits, turned into the shape's own axes and measured by its shortest (BESIDE, glaze.ts): by a longer one a way along the shortest
 *  would not fit. Where `into` has something nearer it stays. */
function* written(shape: Points, others: readonly Points[], reach: number, turn: THREE.Matrix3, into?: Int16Array): Generator<void, Int16Array> {
  const found = yield* beside(shape, others, reach), out = into ?? new Int16Array(found.length), way = new THREE.Vector3();
  yield;
  for (let i = 0; i < found.length; i += 4) {
    const w = Math.round(FULL * TOUCH * found[i + 3]);
    if (w > out[i + 3]) { way.fromArray(found, i).applyMatrix3(turn).toArray(out, i); for (let k = 0; k < 3; k++) out[i + k] = Math.round(FULL * Math.min(1, Math.max(-1, way.getComponent(k)))); out[i + 3] = w; }
    if (i % 8192 === 8188) yield;
  }
  return out;
}
