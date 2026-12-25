/** Reads every glazed shape that comes on the screen, a little a frame (#9607): how it bends and what water draws down it
 *  (curvature.ts), and where the nearest of what holds the panes is (beside.ts). The shader gets each as a vertex attribute.
 *
 *  A shape is read once. A holder (a seal, a bar) that comes later is looked for only from the shapes it touches, and only if
 *  none stood in its place before: so levels of detail that take turns are each read once, and then never again. What a
 *  vertex has beside it is only ever replaced by something nearer: glaze that gathered there does not run back.
 *
 *  The long part, what is beside each vertex, is worked out in a worker (beside.worker.ts); here only its arrays are copied, a
 *  little a frame, in blocks where they lie plainly. Without one, or for a still picture, it is worked out here.
 *
 *  Nothing here keeps a thing alive: a holder is let go when its geometry is disposed of or its mesh leaves the scene, and a
 *  shape is known by weak references. */
import * as THREE from 'three';
import { copied, written, type Ask, type Plain, type Points } from './beside.ts';
import { packed, sliced, squash } from './curvature.ts';

/** 0 flat, above 0 standing out, 0.5 at HALF (curvature.ts): for rims, for hollows; then rust. An asset may bring its own (a
 *  glTF `_CURVATURE`); one that has none reads 0 until it is worked out here. */
export const CURVATURE = '_curvature';
/** The way to the nearest place of a holder, in the shape's own axes, 1 for `beside` metres of the world; and 1 where they
 *  touch, 0 where there is none. The last stays under TOUCH (beside.ts): a shape without the attribute reads 1. */
export const BESIDE = '_beside';
export type ShapeValues = { rims: number; hollows: number; drawn: number; beside: number };
export type Drawn = { object: THREE.Object3D; material: THREE.Material; geometry: THREE.BufferGeometry | null };
type Is = (material: THREE.Material, object: THREE.Object3D) => boolean;
type Shape = { mesh: WeakRef<THREE.Mesh>; box: THREE.Box3; seen: THREE.Box3[]; bent: boolean };
type Near = { points: Points; raw?: Plain; box: THREE.Box3 };
/** `waits`: another thread has it, there is nothing to do here; `here`: the same work on this one. */
type Work = { step: (ms: number) => boolean; end: () => void; waits?: () => boolean; here?: () => Work };
const ownWorker = (): Worker | null => { try { return typeof Worker === 'undefined' || typeof document === 'undefined' ? null : new Worker(new URL('./beside.worker.ts', import.meta.url), { type: 'module' }); } catch { return null; } };

const point = new THREE.Vector3(), one = new THREE.Matrix4();
const inScene = (o: THREE.Object3D, scene: THREE.Object3D) => { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (p === scene) return true; return false; };
/** Drawn once where its matrix puts it: a merged batch has no shape of its own, and shapes in it come and go. */
const single = (o: THREE.Object3D) => (o as THREE.Mesh).isMesh && !(o as THREE.BatchedMesh).isBatchedMesh;
const place = (mesh: THREE.Mesh) => { const at = mesh.matrixWorld.clone(); if ((mesh as THREE.InstancedMesh).isInstancedMesh) { (mesh as THREE.InstancedMesh).getMatrixAt(0, one); at.multiply(one); } return at; };
const worldBox = (geometry: THREE.BufferGeometry, at: THREE.Matrix4) => { if (!geometry.boundingBox) geometry.computeBoundingBox(); return geometry.boundingBox!.clone().applyMatrix4(at); };
const points = ({ index, attributes: { position } }: THREE.BufferGeometry, by: THREE.Matrix4): Required<Omit<Points, 'plain'>> => ({ count: position.count, corners: (index ?? position).count, corner: (i) => index ? index.getX(i) : i,
  at: (i, out) => { point.fromBufferAttribute(position, i).applyMatrix4(by); out[0] = point.x; out[1] = point.y; out[2] = point.z; } });
/** The same shape as it lies in memory, if it lies there plainly: then it is handed over in blocks and not corner by corner. */
export const rawOf = ({ index, attributes: { position: p } }: THREE.BufferGeometry, by?: THREE.Matrix4): Plain | undefined => {
  if (!(p as THREE.BufferAttribute).isBufferAttribute || !(p.array instanceof Float32Array) || p.itemSize !== 3 || p.normalized || p.array.length !== 3 * p.count || !(index?.array instanceof Uint32Array || index?.array instanceof Uint16Array)) return;
  return { at: p.array, index: index.array, by: by && [...by.elements] };
};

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
  private worker: Worker | null = null;
  private asked = 0;
  private make: () => Worker | null;
  constructor(glazed: Is, holder: Is, make = ownWorker) { this.is = { glazed, holder }; this.make = make; }

  /** Works for about `ms`; false once there is nothing left to do. What is nearest to `eye` comes first. */
  read(scene: THREE.Object3D, opaque: readonly Drawn[], v: ShapeValues, ms: number, eye?: THREE.Vector3): boolean {
    const from = performance.now(), more = this.some(scene, opaque, v, ms, from + ms, eye); this.longest = Math.max(this.longest, performance.now() - from); return more;
  }
  private some(scene: THREE.Object3D, opaque: readonly Drawn[], v: ShapeValues, ms: number, until: number, eye?: THREE.Vector3): boolean {
    if (ms === Infinity && this.work?.here) this.work = this.work.here();
    this.look(scene, opaque, v.beside);
    do {
      if (!this.work && !(this.work = this.next(scene, opaque, v, eye, ms === Infinity))) { this.leave(); return false; }
      if (this.work.step(until - performance.now())) { this.work.end(); this.work = null; } else if (this.work.waits?.()) return true;
    } while (performance.now() < until);
    return true;
  }
  /** The longest a frame spent here, in ms, and whether something is being worked out (for the probe). */
  longest = 0;
  get busy() { return !!this.work; }
  private leave() { this.worker?.terminate(); this.worker = null; }
  /** Everything is to be read again (the values changed), or the look goes off. */
  forget() {
    for (const ref of this.ours) { const g = ref.deref(); if (!g) continue; g.deleteAttribute(BESIDE); if (this.shapes.get(g)?.bent) g.deleteAttribute(CURVATURE); }
    this.ours.clear(); this.shapes = new WeakMap(); this.skipped = new WeakSet(); this.work = null; this.leave();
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
  private next(scene: THREE.Object3D, opaque: readonly Drawn[], v: ShapeValues, eye: THREE.Vector3 | undefined, now: boolean): Work | null {
    for (const { object, material, geometry } of opaque) {
      if (!geometry || this.shapes.has(geometry) || this.skipped.has(geometry) || !this.asks('glazed', material, object) || !(object as THREE.Mesh).isMesh || !geometry.drawRange.count) continue;
      if (!single(object) || !geometry.attributes?.position) { this.skipped.add(geometry); continue; }
      const mesh = object as THREE.Mesh, at = place(mesh), bent = !geometry.attributes[CURVATURE];
      this.shapes.set(geometry, { mesh: new WeakRef(mesh), box: worldBox(geometry, at), seen: [], bent }); this.ours.add(new WeakRef(geometry));
      if (bent) return this.bend(geometry, at, v);
    }
    if (!this.holders.size) return null;
    let first: { geometry: THREE.BufferGeometry; mesh: THREE.Mesh; shape: Shape; fresh: Near[] } | null = null, least = Infinity;
    for (const ref of this.ours) {
      const geometry = ref.deref(), shape = geometry && this.shapes.get(geometry), mesh = shape?.mesh.deref();
      if (!geometry || !shape) { this.ours.delete(ref); continue; }
      if (!mesh || !inScene(mesh, scene)) continue;
      const far = eye ? shape.box.distanceToPoint(eye) : 0; if (far >= least) continue;
      const fresh = this.near(shape, v.beside); if (fresh.length) { first = { geometry, mesh, shape, fresh }; least = far; }
    }
    return first && this.gather(first.geometry, place(first.mesh), first.shape, first.fresh, v.beside, now);
  }
  /** The holders a shape touches and has not been read with: neither they nor others in their place (their boxes agree). */
  private near(shape: Shape, reach: number) {
    const fresh: Near[] = [];
    for (const [geometry, { mesh, box: around }] of this.holders) if (around.intersectsBox(shape.box) && !shape.seen.some((b) => Math.max(b.min.distanceTo(around.min), b.max.distanceTo(around.max)) < reach / 2)) fresh.push({ points: points(geometry, mesh.matrixWorld.clone()), raw: rawOf(geometry, mesh.matrixWorld), box: around });
    return fresh;
  }
  private bend(geometry: THREE.BufferGeometry, by: THREE.Matrix4, { rims, hollows, drawn }: ShapeValues): Work {
    const { count, at, corners, corner } = points(geometry, by);
    const step = sliced(packed({ vertices: count, triangles: Math.floor(corners / 3), corner, at }, [rims, hollows], { source: (bend) => Math.min(1, Math.max(0, squash(bend, 0) - 0.14) * 4), metres: drawn }));
    return { step, end: () => { geometry.setAttribute(CURVATURE, new THREE.BufferAttribute(step.value!, 4, true)); } };
  }
  private gather(geometry: THREE.BufferGeometry, by: THREE.Matrix4, shape: Shape, fresh: Near[], reach: number, now: boolean): Work {
    const axes = new THREE.Vector3().setFromMatrixScale(by), { count } = geometry.attributes.position, turn = new THREE.Matrix3().setFromMatrix4(by).invert().multiplyScalar(Math.min(axes.x, axes.y, axes.z) / reach).elements;
    const own = points(geometry, by), others = fresh.map((h) => h.points), had = geometry.attributes[BESIDE]?.array as Int16Array | undefined; shape.seen.push(...fresh.map((h) => h.box));
    const end = (out: Int16Array) => { const a = geometry.attributes[BESIDE]; if (a) { if (out !== a.array) a.array.set(out); a.needsUpdate = true; } else if (out.length === 4 * count) geometry.setAttribute(BESIDE, new THREE.BufferAttribute(out, 4, true)); };
    const here = (): Work => { const step = sliced(written(own, others, reach, turn, had)); return { step, end: () => end(step.value!) }; };
    if (now || !(this.worker ??= this.make())) return here();
    const worker = this.worker, id = ++this.asked, copy = sliced(function* () { const all: Plain[] = []; for (const [p, raw] of [[own, rawOf(geometry, by)], ...fresh.map((h) => [h.points, h.raw])] as [Points, Plain?][]) all.push(yield* copied(p, raw)); return all; }());
    let sent = false, out: Int16Array | null = null, failed: Work | null = null;
    const fail = () => { if (this.worker === worker) { this.leave(); this.make = () => null; } failed = here(); };
    worker.onmessage = ({ data }: MessageEvent<{ id: number; out: Int16Array | null }>) => { if (data.id !== id) return; out = data.out; if (!out) fail(); };
    worker.onerror = fail;
    const step = (ms: number) => {
      if (failed) return failed.step(ms); if (sent) return !!out; if (!copy(ms)) return false;
      const [plain, ...rest] = copy.value!, ask: Ask = { id, shape: plain, others: rest, reach, turn, into: had?.slice() }; sent = true;
      try { worker.postMessage(ask, [...copy.value!.flatMap((p) => [p.at.buffer, p.index.buffer]), ...(ask.into ? [ask.into.buffer] : [])]); } catch { fail(); }
      return false;
    };
    return { step, end: () => failed ? failed.end() : end(out!), waits: () => sent && !out && !failed, here };
  }
}
