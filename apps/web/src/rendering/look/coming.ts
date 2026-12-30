/** What takes the place of something seen (#11800): the Souls' composed bodies in place of their markers, and with them the models they hold.
 *  Such a thing may not be left out of a picture, and nobody had asked for its programs before that draw, so the page stood for a second just
 *  after its cover. Behind the cover such a thing is put there at once, and the first picture has it. After it whoever has one asks here first
 *  (`comesSoon` in ../newly-come.ts) and puts it there when the answer comes. Meanwhile the pictures hold one triangle without size for each such
 *  material. It counts as new: it is left out of the page's picture and of the sun's shadows until the driver has made its programs beside the
 *  running page. */
import * as THREE from 'three';
import { comesNew, comesSoon } from '../newly-come.ts';
import { isShadowProxyMaterial } from '../../gen-mesh/shadow-proxy.ts';
import { kindOf, type FirstPicture } from './first-picture.ts';

/** So long at most a marker stays for this; then the thing is put there and the page waits for its program, as three does. Less than a new thing
 *  may be left out (LEFT_OUT_MS in first-picture.ts), or the page would wait for the triangle. */
export const WAITS_MS = 2500;
/** So wide the page takes what has no size, metres: the shadows of small things are left out (WorldShadowDetail.ts). */
const WIDE = 100;

export class Coming {
  readonly group = new THREE.Group();
  private queue: { mesh: THREE.Mesh; on: THREE.Object3D | null }[] = [];
  private waits: (() => void)[] = [];
  private readonly had = new WeakMap<THREE.Material, Set<string>>();
  private opened = false; private since = 0; private frames = 0;
  constructor() { this.group.name = 'look: kinds still to come'; this.group.userData.toCome = true; }

  /** From now until `end` whoever has such a thing says so; those named behind the cover are the first after it. */
  begin() { comesSoon.ready = this.ready; }
  /** The first picture was whole: from now on they wait. */
  open() { this.opened = true; }
  /** `on`: a model many share that hangs on this; nobody waits for it alone, whoever has a body waits for it too. After the cover such a
   *  model has its programs made before it is drawn (gen-mesh/glb-instances.ts). */
  private readonly ready = (mesh: THREE.Mesh, on: THREE.Object3D | null = null): Promise<void> | null => {
    if (on ? !this.opened : this.isNew(mesh)) this.queue.push({ mesh, on });
    return on || !this.opened || !this.queue.length && !this.group.children.length ? null : new Promise((there) => { this.waits.push(there); });
  };
  private isNew(mesh: THREE.Mesh) { const kind = kindOf(mesh); return [mesh.material].flat().some((m) => !this.had.get(m)?.has(kind)); }
  /** Before each picture after the cover. `may`: the first ones belong to what comes into view in them. True: shadows are wanted in this one. */
  show(scene: THREE.Scene, camera: THREE.Camera, may: boolean, now: number): boolean {
    if (!this.queue.length && !this.group.children.length) return false;
    this.since ||= now; if (now - this.since >= WAITS_MS) { this.queue = []; this.letGo(); return false; }
    if (!may) return false;
    for (const { mesh, on } of this.queue) {
      if (isShadowProxyMaterial(mesh.material) || on && shown(on, scene)) continue; // it is drawn itself, or beside the picture
      const kind = kindOf(mesh); for (const material of [mesh.material].flat()) {
        let kinds = this.had.get(material); if (!kinds) this.had.set(material, kinds = new Set());
        if (!kinds.has(kind) && !((material as THREE.MeshPhysicalMaterial).transmission > 0)) { kinds.add(kind); const o = sizeless(mesh, material); comesNew(o); this.group.add(o); this.frames = 0; }
      }
    }
    this.queue = []; if (!this.group.children.length) { this.letGo(); return false; }
    this.group.position.copy(camera.position); if (this.group.parent !== scene) scene.add(this.group); // beside the camera nothing is too far away for its shadow
    return true;
  }
  /** After it. Where no light throws a shadow none is waited for. */
  drawn(first: Pick<FirstPicture, 'owes'>) {
    if (!this.group.parent || ++this.frames < 2) return;
    for (const o of [...this.group.children] as THREE.Mesh[]) if (!first.owes(o)) drop(o);
    if (!this.group.children.length && !this.queue.length) this.letGo();
  }
  private letGo() { this.since = 0; for (const o of [...this.group.children] as THREE.Mesh[]) drop(o); this.group.removeFromParent(); const { waits } = this; this.waits = []; for (const there of waits) there(); }
  /** Nothing is left out here: everything is put there at once, as without all this. */
  end() { if (comesSoon.ready === this.ready) comesSoon.ready = null; this.opened = false; this.queue = []; this.letGo(); }
}

/** The material is the thing's own and stays, and with it the programs. */
function drop(o: THREE.Mesh) { o.removeFromParent(); o.geometry.dispose(); if ((o as THREE.InstancedMesh).isInstancedMesh) (o as THREE.InstancedMesh).dispose(); (o as THREE.SkinnedMesh).skeleton?.dispose(); }
function shown(o: THREE.Object3D | null, scene: THREE.Scene): boolean { for (; o; o = o.parent) { if (o === scene) return true; if (!o.visible) return false; } return false; }
/** Another thing with the same programs: drawn the same way, with a shape that brings the same along, all of it in one point. */
export function sizeless(like: THREE.Mesh, material: THREE.Material): THREE.Mesh {
  const geometry = new THREE.BufferGeometry(), { isInstancedMesh, instanceColor } = like as THREE.InstancedMesh;
  for (const [name, { array, itemSize, normalized }] of Object.entries(like.geometry.attributes)) geometry.setAttribute(name, new THREE.BufferAttribute(new (array.constructor as Float32ArrayConstructor)(itemSize * 3), itemSize, normalized));
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), WIDE);
  let o: THREE.Mesh;
  if (isInstancedMesh) { const many = o = new THREE.InstancedMesh(geometry, material, 1); if (instanceColor) many.setColorAt(0, new THREE.Color()); }
  else if ((like as THREE.SkinnedMesh).isSkinnedMesh) { const bone = new THREE.Bone(), body = o = new THREE.SkinnedMesh(geometry, material); body.add(bone); body.bind(new THREE.Skeleton([bone])); }
  else o = new THREE.Mesh(geometry, material);
  o.name = like.name; Object.assign(o.userData, like.userData, { toCome: true }); o.castShadow = like.castShadow; o.receiveShadow = like.receiveShadow; o.renderOrder = like.renderOrder; o.layers.mask = like.layers.mask;
  if (like.customDepthMaterial) o.customDepthMaterial = like.customDepthMaterial;
  o.frustumCulled = false; o.raycast = () => {}; return o;
}
