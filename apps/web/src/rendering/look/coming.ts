/** What will take the place of something seen a moment after the page's cover has gone (#11800): the Souls' composed bodies in place of
 *  their markers, and models that stand several times, also those a Soul still to come will hold. Such a thing may not be left out of
 *  a picture, and nobody asked for its program before that draw: the page stood for a second in it. So the pictures behind the cover
 *  draw one triangle without size with each such material, into the page's picture and into the sun's shadows. The driver makes
 *  those programs beside all the others, the cover waits for them as for the rest, and nobody sees anything of it. */
import * as THREE from 'three';
import { comesSoon } from '../newly-come.ts';
import { isShadowProxyMaterial } from '../../gen-mesh/shadow-proxy.ts';
import { kindOf } from './first-picture.ts';

/** A thing so far beside the picture, metres, still counts as in it. */
const MARGIN = 2;
/** So wide the page takes what has no size, metres: the shadows of small things are left out (WorldShadowDetail.ts). */
const WIDE = 100;
const ball = new THREE.Sphere(), view = new THREE.Frustum(), seen = new THREE.Matrix4();

export class Coming {
  readonly group = new THREE.Group();
  private queue: { mesh: THREE.Mesh; on: THREE.Object3D | null; at?: THREE.Matrix4 }[] = [];
  private readonly had = new WeakMap<THREE.Material, Set<string>>();
  constructor() { this.group.name = 'look: kinds still to come'; this.group.userData.toCome = true; }

  /** From now until `end` whoever knows of such a thing says so. */
  begin() { comesSoon.take = this.take; }
  private readonly take = (mesh: THREE.Mesh, on: THREE.Object3D | null = null, at?: THREE.Matrix4) => { this.queue.push({ mesh, on, at }); };
  /** Before each picture behind the cover: what was named since. Not what stands where that picture does not look; what is not shown
   *  yet (its file is on the way, or it is in the hand of a body still to come) has no place to go by. */
  show(scene: THREE.Scene, camera: THREE.Camera) {
    if (!this.queue.length) return;
    camera.updateMatrixWorld(); view.setFromProjectionMatrix(seen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), camera.coordinateSystem);
    this.group.position.copy(camera.position); // beside the camera nothing is too far away for its shadow
    this.queue = this.queue.filter(({ mesh, on, at }) => {
      if (isShadowProxyMaterial(mesh.material)) return false; if (on && shown(on, scene) && !inView(mesh, on, at)) return true; // the camera may still turn
      const kind = kindOf(mesh); for (const material of [mesh.material].flat()) {
        let kinds = this.had.get(material); if (!kinds) this.had.set(material, kinds = new Set());
        if (!kinds.has(kind) && !((material as THREE.MeshPhysicalMaterial).transmission > 0)) { kinds.add(kind); this.group.add(sizeless(mesh, material)); }
      }
      return false;
    });
    if (this.group.children.length && !this.group.parent) scene.add(this.group);
  }
  /** The first picture was whole, or there is none to wait for. */
  end() {
    if (comesSoon.take === this.take) comesSoon.take = null; this.queue = []; this.group.removeFromParent();
    for (const o of this.group.children as THREE.Mesh[]) { o.geometry.dispose(); (o as THREE.InstancedMesh).isInstancedMesh && (o as THREE.InstancedMesh).dispose(); (o as THREE.SkinnedMesh).skeleton?.dispose(); } this.group.clear();
  }
}

function shown(o: THREE.Object3D | null, scene: THREE.Scene): boolean { for (; o; o = o.parent) { if (o === scene) return true; if (!o.visible) return false; } return false; }
function inView({ geometry }: THREE.Mesh, on: THREE.Object3D, at?: THREE.Matrix4): boolean {
  on.updateWorldMatrix(true, false); if (!geometry.boundingSphere) geometry.computeBoundingSphere();
  ball.copy(geometry.boundingSphere!); if (at) ball.applyMatrix4(at); ball.applyMatrix4(on.matrixWorld); ball.radius += MARGIN; return view.intersectsSphere(ball);
}
/** Another thing with the same program: drawn the same way, with a shape that brings the same along, all of it in one point. */
export function sizeless(like: THREE.Mesh, material: THREE.Material): THREE.Mesh {
  const geometry = new THREE.BufferGeometry(), { isInstancedMesh, instanceColor } = like as THREE.InstancedMesh;
  for (const [name, { array, itemSize, normalized }] of Object.entries(like.geometry.attributes)) geometry.setAttribute(name, new THREE.BufferAttribute(new (array.constructor as Float32ArrayConstructor)(itemSize * 3), itemSize, normalized));
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), WIDE);
  let o: THREE.Mesh;
  if (isInstancedMesh) { const many = o = new THREE.InstancedMesh(geometry, material, 1); if (instanceColor) many.setColorAt(0, new THREE.Color()); }
  else if ((like as THREE.SkinnedMesh).isSkinnedMesh) { const bone = new THREE.Bone(), body = o = new THREE.SkinnedMesh(geometry, material); body.add(bone); body.bind(new THREE.Skeleton([bone])); }
  else o = new THREE.Mesh(geometry, material);
  o.name = like.name; Object.assign(o.userData, like.userData); o.castShadow = like.castShadow; o.receiveShadow = like.receiveShadow; o.renderOrder = like.renderOrder; o.layers.mask = like.layers.mask;
  if (like.customDepthMaterial) o.customDepthMaterial = like.customDepthMaterial;
  o.frustumCulled = false; o.raycast = () => {}; return o;
}
