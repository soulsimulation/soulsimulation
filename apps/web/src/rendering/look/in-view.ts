/** Copies drawn together, only those in view (#10723). The page draws a town's bushes, stones and cars as one lot of each, which costs one
 *  draw, and every copy of it goes through the graphics card wherever the camera looks: in Bombay Beach's street most of a million triangles
 *  stood behind the viewer. Smaller lots would each cost a draw. Here a lot keeps its one: beside it stands a second one, of the same shape
 *  and surface, that holds just the copies near the view, and the page's own picture takes that.
 *
 *  Nothing of the lot itself is touched. Shadows are thrown by all of it as ever, also by a tree behind the camera into the picture; rays,
 *  the still things' shadow (still-sun.ts) and every other camera find it whole. A lot begins only after it was really drawn in the page's
 *  picture (first-picture.ts may leave it out): its program is there then, nobody waits for one, and the first visit is as it was. */
import * as THREE from 'three';
import { takesPlace } from '../newly-come.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';

/** So far the camera may go (metres) and turn (radians, any way) before the copies are chosen again; that is also done once a copy has moved. A
 *  camera that stands costs nothing, and one that turns chooses a few times a second. */
const GOES_M = 4, TURNS = THREE.MathUtils.degToRad(5.6);
/** A lot whose copies move from picture to picture is drawn whole until it has been at rest for so many. */
const RESTS = 20;
/** Lots smaller than this are not worth a second one: copies, and triangles in all of them. */
const COPIES = 8, TRIANGLES = 4000;
/** The page's groups of lots: EntityInstancer.ts, ScatterPools.ts. */
const GROUPS = ['entity-instances', 'scatter pools'];

type Lot = { own: THREE.InstancedMesh; near: THREE.InstancedMesh; drawn: boolean; version: number; colours: number; count: number;
  /** Of each copy: its middle in the world, and how far it reaches; below 0: there is none. */ balls: Float32Array; /** Pictures until it is at rest. */ wait: number;
  /** For which view it was chosen, and how many copies that has. */ view: number; n: number; undo: () => void };
/** Hooks of lots that were let go, where somebody had wrapped them meanwhile (grown-plants.ts): they do nothing, and are as good as none. */
const idle = new WeakSet<object>();
const plain = THREE.Object3D.prototype, m = new THREE.Matrix4(), v = new THREE.Vector3(), ONE = new THREE.Vector3(1, 1, 1);
const trianglesOf = (g: THREE.BufferGeometry) => ((g.index ?? g.attributes.position)?.count ?? 0) / 3;
/** What carries more for each copy than its place and its colour, or lies in an order that shows, stays as it is. */
export function dividable(o: THREE.Object3D): o is THREE.InstancedMesh {
  const i = o as THREE.InstancedMesh, s = i.material as THREE.Material;
  return i.isInstancedMesh === true && !Array.isArray(s) && !s.transparent && s.visible && !i.morphTexture && !i.userData.undrawn && (i.onBeforeRender === plain.onBeforeRender || idle.has(i.onBeforeRender)) && (i.onAfterRender === plain.onAfterRender || idle.has(i.onAfterRender))
    && i.count >= COPIES && trianglesOf(i.geometry) * i.count >= TRIANGLES && !Object.values(i.geometry.attributes).some((a) => (a as THREE.InstancedBufferAttribute).isInstancedBufferAttribute);
}

const shown = (o: THREE.Object3D | null): boolean => { let q = o; while (q) { if (!q.visible) return false; q = q.parent; } return true; };

export class InView {
  /** Drawn, but no part of what stands in the world: whoever goes through the scene for its lamps, its ground or its walls passes it by,
   *  or each turn of the camera were a change of the scene. `userData.lookGround` says the same to those who go by `children`. */
  readonly group = Object.assign(new THREE.Group(), { name: 'copies in view', traverse() {}, traverseVisible() {} });
  private readonly lots = new Map<THREE.InstancedMesh, Lot>();
  private readonly planes = new Float32Array(20);
  private readonly frustum = new THREE.Frustum();
  private camera: THREE.PerspectiveCamera | null = null;
  private readonly eye = new THREE.Vector3(Infinity); private readonly way = new THREE.Quaternion(); private fov = 0; private aspect = 0; private zoom = 0;
  /** Counts up with every new choice of view. */ private view = 0;
  readonly stats = { lots: 0, copies: 0, near: 0, triangles: 0, spared: 0, chosen: 0 };

  /** Is the camera still where the last choice holds? */
  private holds(c: THREE.PerspectiveCamera): boolean {
    return c === this.camera && c.fov === this.fov && c.aspect === this.aspect && c.zoom === this.zoom && c.position.distanceToSquared(this.eye) < GOES_M ** 2 && c.quaternion.angleTo(this.way) < TURNS;
  }
  private look(c: THREE.PerspectiveCamera) {
    this.camera = c; this.eye.copy(c.position); this.way.copy(c.quaternion); ({ fov: this.fov, aspect: this.aspect, zoom: this.zoom } = c); this.view++;
    this.frustum.setFromProjectionMatrix(m.compose(c.position, c.quaternion, ONE).invert().premultiply(c.projectionMatrix));
    // the four sides and the near end; what lies too far is so little that asking costs more
    let k = 0; for (const p of [0, 1, 2, 3, 5]) { const { normal, constant } = this.frustum.planes[p]; normal.toArray(this.planes, k); this.planes[k + 3] = constant + GOES_M; k += 4; }
  }
  /** Before each draw, once all else has placed and hidden what it wants to. */
  frame(scene: THREE.Scene, camera: THREE.PerspectiveCamera, groups: readonly (THREE.Object3D | undefined)[]) {
    if (this.group.parent !== scene) scene.add(this.group);
    if (!this.holds(camera)) this.look(camera);
    for (const l of [...this.lots.values()]) { const { own, near } = l, s = own.material as THREE.Material; if (!own.parent || !groups.includes(own.parent) || near.geometry !== own.geometry || near.instanceMatrix.count < own.count || Array.isArray(s) || s.transparent) this.drop(l); }
    const s = this.stats; s.lots = s.copies = s.near = s.triangles = s.spared = 0;
    for (const g of groups) for (const o of g?.children ?? []) if (!this.lots.has(o as THREE.InstancedMesh) && dividable(o)) this.add(o);
    for (const l of this.lots.values()) {
      const { own, near } = l; if (l.version >= 0 && l.version !== own.instanceMatrix.version) l.wait = RESTS; else if (l.wait) l.wait--;
      if (!l.drawn || own.userData.undrawn || l.wait || !shown(own)) { near.visible = false; l.view = -1; l.version = own.instanceMatrix.version; continue; }
      if (!near.matrixWorld.equals(own.matrixWorld)) { near.matrixWorld.copy(own.matrixWorld); l.view = -1; }
      this.choose(l); near.count = l.n; near.visible = l.n > 0 && l.n < l.count;
      near.renderOrder = own.renderOrder; near.receiveShadow = own.receiveShadow; near.layers.mask = own.layers.mask; near.frustumCulled = own.frustumCulled; near.boundingSphere = own.boundingSphere;
      if (near.material !== own.material) near.material = own.material;
      const each = trianglesOf(own.geometry); s.lots++; s.copies += l.count; s.near += l.n; s.triangles += each * l.count; s.spared += each * (l.count - l.n);
    }
  }
  private add(own: THREE.InstancedMesh) {
    const near = new THREE.InstancedMesh(own.geometry, own.material, own.instanceMatrix.count), l: Lot = { own, near, drawn: false, version: -1, colours: -1, count: -1, balls: new Float32Array(), wait: 0, view: -1, n: 0, undo: () => {} };
    near.name = own.name; near.userData = { ...own.userData, lookGround: true };   // not a thing of the world (see `group`), but what its surface asks of a part, how it sways say, holds for it too
     near.count = 0; near.visible = near.castShadow = near.matrixAutoUpdate = near.matrixWorldAutoUpdate = false; near.raycast = () => {};
    takesPlace(near);
    let whole = -1, calls = -1, over = false; const back = () => { if (whole >= 0) { own.count = whole; whole = -1; } };
    const before: typeof own.onBeforeRender = (r, _s, camera) => {
      back(); if (over) return; calls = !l.drawn && camera === this.camera ? r.info.render.calls : -1;
      if (this.stands(l, camera)) { whole = own.count; own.count = 0; }   // the other one is drawn in its place, or none of it is in view
    };
    const after: typeof own.onAfterRender = (r) => { back(); if (calls >= 0 && r.info.render.calls > calls) l.drawn = true; calls = -1; };
    own.onBeforeRender = before; own.onAfterRender = after;
    near.onBeforeRender = (_r, _s, camera) => { near.count = this.stands(l, camera) ? l.n : 0; };
    l.undo = () => { back(); over = true; idle.add(before); idle.add(after); if (own.onBeforeRender === before) own.onBeforeRender = plain.onBeforeRender; if (own.onAfterRender === after) own.onAfterRender = plain.onAfterRender; near.removeFromParent(); near.dispose(); };
    this.lots.set(own, l); this.group.add(near);
  }
  /** Does the choice hold for this very draw? If not, the lot is drawn whole. */
  private stands(l: Lot, camera: THREE.Camera): boolean { return l.drawn && l.view === this.view && !l.own.userData.undrawn && l.n < l.count && l.own.count === l.count && l.own.instanceMatrix.version === l.version && this.holds(camera as THREE.PerspectiveCamera); }
  private choose(l: Lot) {
    const { own, near } = l, { instanceMatrix: at, instanceColor: colour } = own, moved = l.view < 0 || l.version !== at.version || l.count !== own.count, a = at.array;
    if (moved) this.measure(l);
    if (!moved && l.view === this.view && l.colours === (colour?.version ?? -1)) return;
    if (colour && !near.instanceColor) near.instanceColor = new THREE.InstancedBufferAttribute(new Float32Array(at.count * 3), 3);
    const { balls } = l, { planes, eye } = this, turned = Math.sin(TURNS), to = near.instanceMatrix.array, c = colour?.array, toC = near.instanceColor?.array; let n = 0;
    next: for (let i = 0, b = 0; i < l.count; i++, b += 4) {
      const x = balls[b], y = balls[b + 1], z = balls[b + 2], reach = balls[b + 3]; if (reach < 0) continue;
      const least = -reach - turned * (Math.hypot(x - eye.x, y - eye.y, z - eye.z) + GOES_M);   // a side of the view that turns by so much sinks by that at this distance, however wide the view is
      for (let p = 0; p < 20; p += 4) if (planes[p] * x + planes[p + 1] * y + planes[p + 2] * z + planes[p + 3] < least) continue next;
      for (let k = 0; k < 16; k++) to[n * 16 + k] = a[i * 16 + k];
      if (c && toC) for (let k = 0; k < 3; k++) toC[n * 3 + k] = c[i * 3 + k];
      n++;
    }
    for (const [x, size] of [[near.instanceMatrix, 16], [near.instanceColor, 3]] as const) if (x) { x.clearUpdateRanges(); x.addUpdateRange(0, Math.max(1, n) * size); x.needsUpdate = true; }
    l.n = n; l.view = this.view; l.colours = colour?.version ?? -1; this.stats.chosen++;
  }
  private measure(l: Lot) {
    const { own } = l, { geometry: g, matrixWorld } = own; if (!g.boundingSphere) g.computeBoundingSphere(); const { center, radius } = g.boundingSphere!;
    if (l.balls.length < own.count * 4) l.balls = new Float32Array(own.instanceMatrix.count * 4);
    for (let i = 0; i < own.count; i++) {
      own.getMatrixAt(i, m); m.premultiply(matrixWorld); v.copy(center).applyMatrix4(m).toArray(l.balls, i * 4);
      const reach = radius * m.getMaxScaleOnAxis(); l.balls[i * 4 + 3] = reach > 0 ? reach * 1.1 + 0.3 : -1;   // the wind bends it a little past its own shape
    }
    l.version = own.instanceMatrix.version; l.count = own.count;
  }
  private drop(l: Lot) { l.undo(); this.lots.delete(l.own); }
  dispose() { for (const l of [...this.lots.values()]) this.drop(l); this.group.removeFromParent(); }
}

export function inView(): LookFrame {
  let view: InView | null = null, groups: (THREE.Object3D | undefined)[] = [], turn = 0;
  const stop = () => { view?.dispose(); view = null; groups = []; turn = 0; };
  return {
    id: 'in-view', order: 900,   // after whoever hides a lot or puts his own plants in its place
    start() { const unask = lookProbe('__inView', () => view?.stats); return () => { unask(); stop(); }; },
    frame({ scene, camera, tier, early }: LookFrameContext) {
      if (tier !== 'full' || early) return;
      // a group that has left is looked for at once; one that a world does not have, now and then: it means going through the whole scene
      if (groups.some((g) => g && topOf(g) !== scene) || turn++ % 60 === 0 && GROUPS.some((_, k) => !groups[k])) groups = GROUPS.map((name) => scene.getObjectByName(name));
      (view ??= new InView()).frame(scene, camera, groups);
    },
  };
}
const topOf = (o: THREE.Object3D | undefined) => { let p = o; while (p?.parent) p = p.parent; return p; };
