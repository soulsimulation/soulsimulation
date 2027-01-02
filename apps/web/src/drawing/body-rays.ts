// A ray against bodies that bones move. Three's own search works a corner out for each triangle it stands at, and every bone's matrix again for
// each of them: one look at ten people round a table took 15 ms (#12300). Here each body is first passed or not by a box round where its bones
// are now; one that isn't passed has each corner worked out once, and is then searched as any mesh is. The same
// hits, to the last digit, and none lost to a pose: three keeps the ball round a body as it stood when first asked.
import * as THREE from 'three';

/** How far from each bone its own corners lie, in the bone's measure: wherever the bones go, a corner lies among the balls of this size round
 *  those that move it. `null`: a shape of which that can't be said (its weights don't make one whole). */
type Reach = { position: unknown; version: number; bind: THREE.Matrix4; far: Float64Array } | null;
const REACH = new WeakMap<THREE.BufferGeometry, WeakMap<readonly THREE.Matrix4[], Reach>>();
const skinnedRaycast = THREE.SkinnedMesh.prototype.raycast, vertexAt = THREE.SkinnedMesh.prototype.getVertexPosition, boneAt = THREE.SkinnedMesh.prototype.applyBoneTransform;
/** A hair more than the numbers say, for what rounding takes (m). */
const SLACK = 1e-3;

function reachOf(m: THREE.SkinnedMesh): Reach {
  const g = m.geometry, position = g.attributes.position as THREE.BufferAttribute, inverses = m.skeleton.boneInverses;
  let by = REACH.get(g); if (!by) REACH.set(g, by = new WeakMap());
  const had = by.get(inverses); if (had === null) return null;
  if (had && had.position === position && had.version === position.version && had.bind.equals(m.bindMatrix)) return had;
  const far = new Float64Array(inverses.length).fill(-1), index = g.attributes.skinIndex as THREE.BufferAttribute, weight = g.attributes.skinWeight as THREE.BufferAttribute, at = new THREE.Vector3(), v = new THREE.Vector3();
  let made: Reach = { position, version: position.version, bind: m.bindMatrix.clone(), far };
  for (let i = 0; i < position.count && made; i++) {
    at.fromBufferAttribute(position, i).applyMatrix4(m.bindMatrix); let whole = 0;
    for (let k = 0; k < 4; k++) { const w = weight.getComponent(i, k); if (w === 0) continue; const b = index.getComponent(i, k); whole += w; if (w < 0 || !inverses[b]) { whole = NaN; break; } far[b] = Math.max(far[b], v.copy(at).applyMatrix4(inverses[b]).length()); }
    if (!(Math.abs(whole - 1) < 1e-4)) made = null;
  }
  by.set(inverses, made); return made;
}

export class BodyRays {
  private readonly box = new THREE.Box3(); private readonly hit = new THREE.Vector3(); private readonly at = new THREE.Vector3(); private readonly moved = new THREE.Matrix4(); private readonly bone = new THREE.Matrix4();
  private readonly base = new THREE.Vector4(); private readonly part = new THREE.Vector4(); private readonly matrices: THREE.Matrix4[] = []; private corners = new Float64Array(0);
  private readonly proxy = new THREE.Mesh(new THREE.BufferGeometry());
  /** Whether the bones alone say where its corners are, and three's own search is the one it answers with. */
  takes(o: THREE.Object3D): o is THREE.SkinnedMesh {
    const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.raycast !== skinnedRaycast || m.getVertexPosition !== vertexAt || m.applyBoneTransform !== boneAt) return false;
    const a = m.geometry.attributes; return !!m.skeleton && !!a.position && !!a.skinIndex && !!a.skinWeight && !(m.geometry.morphAttributes.position && m.morphTargetInfluences);
  }
  /** Whether the ray certainly goes by it: it misses the box round all its bones' balls, or comes to it past its end. */
  passes(m: THREE.SkinnedMesh, raycaster: THREE.Raycaster): boolean {
    const reach = reachOf(m); if (!reach) return false;
    const bones = m.skeleton.bones, box = this.box.makeEmpty(); this.moved.multiplyMatrices(m.matrixWorld, m.bindMatrixInverse);
    for (let b = 0; b < reach.far.length; b++) { const far = reach.far[b]; if (far < 0) continue; if (!bones[b]) return false;
      this.bone.multiplyMatrices(this.moved, bones[b].matrixWorld); const r = far * this.stretch(this.bone) + SLACK, e = this.bone.elements; if (!Number.isFinite(r + e[12] + e[13] + e[14])) return false;
      box.min.set(Math.min(box.min.x, e[12] - r), Math.min(box.min.y, e[13] - r), Math.min(box.min.z, e[14] - r)); box.max.set(Math.max(box.max.x, e[12] + r), Math.max(box.max.y, e[13] + r), Math.max(box.max.z, e[14] + r)); }
    const { ray } = raycaster; if (box.containsPoint(ray.origin)) return false;
    return !ray.intersectBox(box, this.hit) || this.hit.distanceTo(ray.origin) > raycaster.far;
  }
  /** The most a matrix lengthens anything, or a little more where its axes don't stand square. */
  private stretch(m: THREE.Matrix4): number {
    const e = m.elements, x = e[0] ** 2 + e[1] ** 2 + e[2] ** 2, y = e[4] ** 2 + e[5] ** 2 + e[6] ** 2, z = e[8] ** 2 + e[9] ** 2 + e[10] ** 2, most = Math.max(x, y, z);
    const askew = Math.abs(e[0] * e[4] + e[1] * e[5] + e[2] * e[6]) + Math.abs(e[0] * e[8] + e[1] * e[9] + e[2] * e[10]) + Math.abs(e[4] * e[8] + e[5] * e[9] + e[6] * e[10]);
    return Math.sqrt(most + 2 * askew);
  }
  /** What `m.raycast` answers: each corner once, in three's own steps (SkinnedMesh.applyBoneTransform). */
  over(m: THREE.SkinnedMesh, raycaster: THREE.Raycaster, out: THREE.Intersection[]): void {
    if (m.material === undefined || this.passes(m, raycaster)) return;
    const g = m.geometry, position = g.attributes.position as THREE.BufferAttribute, index = g.attributes.skinIndex as THREE.BufferAttribute, weight = g.attributes.skinWeight as THREE.BufferAttribute, { bones, boneInverses } = m.skeleton, n = position.count;
    while (this.matrices.length < bones.length) this.matrices.push(new THREE.Matrix4());
    for (let b = 0; b < bones.length; b++) this.matrices[b].multiplyMatrices(bones[b].matrixWorld, boneInverses[b]);
    if (this.corners.length < n * 3) this.corners = new Float64Array(n * 3);
    const corners = this.corners, { at, base, part } = this, box = this.box.makeEmpty();
    for (let i = 0; i < n; i++) {
      at.fromBufferAttribute(position, i); base.set(at.x, at.y, at.z, 1).applyMatrix4(m.bindMatrix); at.set(0, 0, 0);
      for (let k = 0; k < 4; k++) { const w = weight.getComponent(i, k); if (w !== 0) at.addScaledVector(part.copy(base).applyMatrix4(this.matrices[index.getComponent(i, k)]) as unknown as THREE.Vector3, w); }
      at.applyMatrix4(m.bindMatrixInverse); box.expandByPoint(at); corners[i * 3] = at.x; corners[i * 3 + 1] = at.y; corners[i * 3 + 2] = at.z;
    }
    // searched as a mesh whose corners stand there; what it answers is the body's
    const own = this.proxy.geometry, from = out.length; own.attributes = { ...g.attributes, position: new THREE.BufferAttribute(corners.subarray(0, n * 3), 3) }; own.index = g.index; own.groups = g.groups; own.drawRange = g.drawRange;
    own.boundingBox = box.expandByScalar(SLACK); own.boundingSphere ??= new THREE.Sphere(new THREE.Vector3(), Infinity);
    this.proxy.material = m.material; this.proxy.matrixWorld = m.matrixWorld; this.proxy.raycast(raycaster, out); for (let i = from; i < out.length; i++) out[i].object = m;
    own.attributes = {}; own.index = null;   // nothing is held here for a body that goes
  }
}
