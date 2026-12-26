import * as THREE from 'three';
import { shaderReach } from '../atmosphere/shader-reach.ts';
import { drawOrder } from '../draw-order.ts';
/** Copies drawn together (a world's trees, stones, chairs of one kind: one InstancedMesh) are drawn or left out together:
 *  three asks only whether one ball round them all is in view. So one stone at the edge of the picture had the card work
 *  through every stone of its kind in the world. Here the picture draws those near the view, and no others.
 *
 *  Only the picture of the given camera does. A copy behind the viewer still throws its shadow into the view, and a mirror
 *  looks elsewhere: the shadow maps, and whatever else draws the scene, find every copy. For that the shorter list takes the
 *  place of the whole one from `onBeforeRender` to `onAfterRender`, which three calls for the picture and not for shadows.
 *  Copies keep their order, so see-through ones lie over one another as before.
 *
 *  The shorter list has to be on the card by then, and three sends an attribute when it meets the mesh that owns it. A mesh
 *  beside it, with a material that is never drawn, owns it (`carrier`).
 *
 *  `?copies=all` draws them all. */
const OFF = typeof location !== 'undefined' && new URLSearchParams(location.search).get('copies') === 'all';
/** Kinds with fewer triangles than this in all copies cost less than sorting them out. */
const MIN_TRIANGLES = 10_000, MIN_COPIES = 4;
/** In a world whose copies come to fewer triangles than this in all, no lists are kept: there is next to nothing to spare. */
const WORTH = 300_000;
/** How often the scene is searched for new kinds, frames. */
const SEARCH = 120;
/** A list serves until the camera has gone this far (m) or turned this far (radians); what the camera may so come to see is on it. */
const STEP = 0.5, TURN = 0.04;
/** A growing plant reaches past its shape: a copy counts as this much larger, and by so many metres. What the wind bends or
 *  a shader moves reaches further yet (`shaderReach`). */
const GROWN = 1.25, OVER = 0.25;

type Kind = {
  mesh: THREE.InstancedMesh; carrier: THREE.InstancedMesh; matrix: THREE.InstancedBufferAttribute; colour: THREE.InstancedBufferAttribute | null; triangles: number;
  /** Of the whole list the shorter one was made from. */
  source: THREE.InstancedBufferAttribute | null; tint: THREE.InstancedBufferAttribute | null; shape: THREE.BufferGeometry | null; version: number; colourVersion: number; count: number; world: THREE.Matrix4;
  /** How far the shader moves a point one metre above the root: tells when that changes, or another material is worn. */
  moves: number;
  /** Middle and radius of each copy, in the world. */
  balls: Float32Array; kept: number; listed: number;
  /** The hooks its mesh wears for this. */
  before?: THREE.Object3D['onBeforeRender']; after?: THREE.Object3D['onAfterRender'];
  /** While the picture draws the shorter list: the whole one. */
  whole: { matrix: THREE.InstancedBufferAttribute; colour: THREE.InstancedBufferAttribute | null; count: number } | null;
};
const plainBefore = THREE.Object3D.prototype.onBeforeRender, plainAfter = THREE.Object3D.prototype.onAfterRender;
const place = new THREE.Matrix4(), ball = new THREE.Sphere(), projection = new THREE.Matrix4(), facing = new THREE.Quaternion(), at = new THREE.Vector3();
const trianglesOf = (g: THREE.BufferGeometry) => (g.index ?? g.attributes.position).count / 3;

/** Can the copies of this mesh be left out one by one? One that three is told never to leave out may have a shader that puts its
 *  copies elsewhere: `userData.copiesInView` says that each does stand where its matrix says. */
function sortable(m: THREE.InstancedMesh): boolean {
  const g = m.geometry;
  return m.isInstancedMesh && (m.frustumCulled || m.userData.copiesInView === true) && !m.morphTexture && !!g?.attributes.position && !Array.isArray(m.material)
    && m.onBeforeRender === plainBefore && m.onAfterRender === plainAfter
    && !drawOrder.materials.has(m.material as THREE.Material)   // sorted back to front, copy by copy (InstanceOrder.ts)
    && !Object.values(g.attributes).some((a) => (a as THREE.InstancedBufferAttribute).isInstancedBufferAttribute)   // more is known of each copy than its place and colour
    && m.count >= MIN_COPIES && m.count * trianglesOf(g) >= MIN_TRIANGLES;
}

export class ViewCopies {
  /** The carriers: in the scene, never drawn. */
  readonly group = new THREE.Group();
  /** Last frame: kinds, copies there are and copies drawn, triangles the picture was spared. Since the start: lists made, frames, and what `apply` took in all, ms. */
  readonly stats = { kinds: 0, copies: 0, drawn: 0, spared: 0, lists: 0, frames: 0, ms: 0 };
  /** Draw them all, as without this (`?copies=all`; `__soulsQuality.copies(true)`). */
  all = OFF;
  private readonly kinds = new Map<THREE.InstancedMesh, Kind>();
  private readonly dot = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(new Float32Array(9), 3));
  private readonly unseen = new THREE.MeshBasicMaterial({ name: 'copies in view: never drawn', visible: false });
  private readonly frustum = new THREE.Frustum();
  private readonly eye = new THREE.Vector3(Infinity, 0, 0);
  private readonly turned = new THREE.Quaternion();
  private readonly lens = new Float32Array(4);
  /** Counts up when the camera has gone far enough for new lists. */
  private view = 0;
  private frame = 0;
  private few = false;
  private readonly worth: number;
  private camera: THREE.Camera | null = null;
  /** `worth`: another limit than WORTH (tests). */
  constructor(worth = WORTH) { this.worth = worth; this.group.name = 'copies in view'; this.group.userData.cameraTransparent = true; }

  /** Right before the picture is drawn. */
  apply(scene: THREE.Object3D, camera: THREE.PerspectiveCamera) {
    if (this.all) return;
    const from = performance.now(); this.prepare(scene, camera); this.stats.frames++; this.stats.ms += performance.now() - from;
  }
  private prepare(scene: THREE.Object3D, camera: THREE.PerspectiveCamera) {
    if (this.frame++ % SEARCH === 0) this.search(scene);
    const s = this.stats; s.kinds = s.copies = s.drawn = s.spared = 0; if (!this.kinds.size || this.few) return;
    camera.updateMatrixWorld(); this.look(camera); this.camera = camera;
    for (const k of this.kinds.values()) {
      const m = k.mesh; if (!m.visible || !m.parent) continue;
      if (!k.colour !== !m.instanceColor || m.instanceMatrix.count * 4 > k.balls.length) { this.drop(k); if (sortable(m)) this.add(m); continue; }   // coloured, or grown, since it was found: from the next picture on
      this.sort(k); s.kinds++; s.copies += k.count; s.drawn += k.kept;
    }
  }
  /** Right after it, also when drawing failed. */
  restore() { if (!this.camera) return; this.camera = null; for (const k of this.kinds.values()) this.back(k); }
  dispose() { this.restore(); for (const k of [...this.kinds.values()]) this.drop(k); this.unseen.dispose(); this.dot.dispose(); this.group.removeFromParent(); }

  private search(scene: THREE.Object3D) {
    for (const k of [...this.kinds.values()]) { let top: THREE.Object3D = k.mesh; while (top.parent) top = top.parent; if (top !== scene || drawOrder.materials.has(k.mesh.material as THREE.Material)) this.drop(k); }
    scene.traverse((o) => { const m = o as THREE.InstancedMesh; if (m.isInstancedMesh && o.parent !== this.group && m.visible && !this.kinds.has(m) && sortable(m)) this.add(m); });
    let all = 0; for (const { mesh: m } of this.kinds.values()) all += m.count * trianglesOf(m.geometry);
    this.few = all < this.worth;
  }
  private add(m: THREE.InstancedMesh) {
    const room = m.instanceMatrix.count, carrier = new THREE.InstancedMesh(this.dot, this.unseen, 0);
    const list = (like: THREE.InstancedBufferAttribute) => { const a = new THREE.InstancedBufferAttribute(new Float32Array(room * like.itemSize), like.itemSize); a.setUsage(THREE.DynamicDrawUsage); return a; };
    const k: Kind = { mesh: m, carrier, matrix: list(m.instanceMatrix), colour: m.instanceColor && list(m.instanceColor), triangles: 0, source: null, tint: null, shape: null, version: -1, colourVersion: -1, count: 0, world: new THREE.Matrix4(), moves: 0, balls: new Float32Array(room * 4), kept: 0, listed: -1, whole: null };
    carrier.name = 'copies in view'; carrier.instanceMatrix = k.matrix; carrier.instanceColor = k.colour; carrier.frustumCulled = false; carrier.castShadow = carrier.receiveShadow = false; carrier.raycast = () => {}; carrier.matrixAutoUpdate = false; carrier.userData.undrawn = true;
    this.group.add(carrier); this.kinds.set(m, k);
    m.onBeforeRender = k.before = (_renderer, _scene, camera) => { if (camera === this.camera) this.shorten(k); };
    m.onAfterRender = k.after = () => this.back(k);
  }
  private drop(k: Kind) {
    this.back(k); this.kinds.delete(k.mesh);
    const m = k.mesh as Partial<THREE.InstancedMesh>; if (m.onBeforeRender === k.before) delete m.onBeforeRender; if (m.onAfterRender === k.after) delete m.onAfterRender;   // somebody may have put his own in their place since (a plant drawn grown)
    k.carrier.removeFromParent(); k.carrier.dispose();
  }

  /** The shorter list instead of the whole one: only while it still says where the copies are (some are moved after `apply`). */
  private shorten(k: Kind) {
    const m = k.mesh; if (k.whole || k.kept === k.count || this.kinds.get(m) !== k || !this.current(k)) return;
    k.whole = { matrix: m.instanceMatrix, colour: m.instanceColor, count: m.count };
    m.instanceMatrix = k.matrix; m.instanceColor = k.colour; m.count = k.kept;
    this.stats.spared += (k.count - k.kept) * k.triangles;   // here: three may leave out all of them by itself
  }
  private back(k: Kind) {
    const w = k.whole; if (!w) return; k.whole = null;
    k.mesh.instanceMatrix = w.matrix; k.mesh.instanceColor = w.colour; k.mesh.count = w.count;
  }
  private current(k: Kind) { const m = k.mesh; return k.source === m.instanceMatrix && k.tint === m.instanceColor && k.shape === m.geometry && k.version === m.instanceMatrix.version && k.count === m.count && (m.instanceColor?.version ?? -1) === k.colourVersion && k.moves === shaderReach(m.material as THREE.Material, 1) && k.world.equals(m.matrixWorld); }

  /** Has the camera gone far enough for new lists? The planes stand still in between. */
  private look(camera: THREE.PerspectiveCamera) {
    camera.getWorldQuaternion(facing); at.setFromMatrixPosition(camera.matrixWorld);
    const p = camera.projectionMatrix.elements, l = this.lens, same = Math.abs(l[0] - p[0]) < 1e-3 && Math.abs(l[1] - p[5]) < 1e-3 && Math.abs(l[2] - p[8]) < 1e-3 && Math.abs(l[3] - p[9]) < 1e-3;
    if (same && this.eye.distanceToSquared(at) <= STEP * STEP && this.turned.angleTo(facing) <= TURN) return;
    this.eye.copy(at); this.turned.copy(facing); l[0] = p[0]; l[1] = p[5]; l[2] = p[8]; l[3] = p[9];
    this.frustum.setFromProjectionMatrix(projection.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); this.view++;
  }
  private sort(k: Kind) {
    const known = this.current(k); if (known && k.listed === this.view) return;
    if (!known) this.measure(k);
    k.listed = this.view;
    const { mesh: m, balls: b } = k, planes = this.frustum.planes, from = m.instanceMatrix.array, to = k.matrix.array, eye = this.eye, tint = m.instanceColor?.array, tinted = k.colour?.array, size = k.colour?.itemSize ?? 0;
    let n = 0, moved = !known;
    for (let i = 0; i < k.count; i++) {
      const x = b[i * 4], y = b[i * 4 + 1], z = b[i * 4 + 2], r = b[i * 4 + 3]; if (r < 0) continue;   // taken out: no size
      const reach = r + STEP + TURN * Math.hypot(x - eye.x, y - eye.y, z - eye.z);
      let seen = true; for (let j = 0; j < 4 && seen; j++) { const { normal: { x: a, y: c, z: e }, constant } = planes[j]; seen = a * x + c * y + e * z + constant >= -reach; }   // the four sides: near and far are fitted later
      if (!seen) continue;
      const u = i * 16, w = n * 16; for (let j = 0; j < 16; j++) if (to[w + j] !== from[u + j]) { to[w + j] = from[u + j]; moved = true; }
      if (tinted && tint) for (let j = 0; j < size; j++) if (tinted[n * size + j] !== tint[i * size + j]) { tinted[n * size + j] = tint[i * size + j]; moved = true; }
      n++;
    }
    k.kept = n; if (!moved) return;
    this.stats.lists++;
    for (const a of [k.matrix, k.colour]) if (a) { a.clearUpdateRanges(); a.addUpdateRange(0, n * a.itemSize); a.needsUpdate = true; }
  }
  private measure(k: Kind) {
    const m = k.mesh, g = m.geometry; if (!g.boundingSphere) g.computeBoundingSphere();
    k.source = m.instanceMatrix; k.tint = m.instanceColor; k.shape = g; k.triangles = trianglesOf(g); k.version = m.instanceMatrix.version; k.colourVersion = m.instanceColor?.version ?? -1; k.count = m.count; k.world.copy(m.matrixWorld); k.moves = shaderReach(m.material as THREE.Material, 1);
    const { center, radius } = g.boundingSphere!, high = Math.max(2, (center.y + radius) / Math.max(radius, 1e-9));   // the top of a copy above its root, in its own radius
    for (let i = 0; i < m.count; i++) {
      m.getMatrixAt(i, place); const e = place.elements, none = !(e[0] || e[1] || e[2] || e[5] || e[10]);
      ball.copy(g.boundingSphere!).applyMatrix4(place.premultiply(m.matrixWorld));
      k.balls[i * 4] = ball.center.x; k.balls[i * 4 + 1] = ball.center.y; k.balls[i * 4 + 2] = ball.center.z; k.balls[i * 4 + 3] = none ? -1 : ball.radius * GROWN + OVER + (k.moves && shaderReach(m.material as THREE.Material, high * ball.radius));
    }
  }
}
