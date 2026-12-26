// #11157: a graphics driver ends its work on a program in the first draw with it, on a computer 10 to 290 ms each, however long ago the program was
// linked. The first cut to another place met 13 such programs in one frame, and the page stood for 1.2 s. So whatever is linked and has not
// been drawn with is drawn once ahead: in the page's own picture, into the same target with the same lights, as a thing shrunk to a point, of
// which no pixel is seen. One at a time, and only while the picture stands still.
import * as THREE from 'three';
import { kindOf } from './look/first-picture.ts';

type Program = { isReady?(): boolean; type?: string };
type Inner = { properties: { get(m: object): { currentProgram?: Program } }; renderLists: { get(scene: THREE.Object3D, depth: number): Record<'opaque' | 'transmissive' | 'transparent', readonly { material: THREE.Material }[]> } };
/** So long the camera has stood before one is drawn: nobody is moving it, and the last cut is over. */
export const STILL_MS = 1000;
/** Between two of them, so that they do not add up; and the scene is looked through again this long after the last time. */
export const REST_MS = 250, LOOK_MS = 3000;
/** So long a frame may look for the next one. */
const TURN_MS = 2;
/** What is hidden comes after what is shown: much of it is there in another form, merged with its neighbours. */
const HIDDEN_M = 1e6;
const POINT = new THREE.Matrix4().makeScale(0, 0, 0), nothing = () => {};
type One = { material: THREE.Material; object: THREE.Object3D; away: number };

export class FirstDraws {
  /** For the record: how many were drawn ahead. */
  drawn = 0;
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene; private readonly inner: Inner;
  /** Programs drawn with, and what was looked at with them. */
  private readonly had = new WeakSet<Program>(); private readonly done = new Set<string>();
  private readonly was = new THREE.Vector3(NaN); private readonly turned = new THREE.Quaternion(); private since = 0;
  private rest: One[] = []; private looked = -Infinity; private last = -Infinity; private fence: WebGLSync | null = null;
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene) { this.renderer = renderer; this.scene = scene; this.inner = renderer as unknown as Inner; }

  /** Just before the page's picture is drawn. `free`: nothing covers the page and nothing else is under way. What it returns is called after the draw. */
  before(camera: THREE.Camera, now: number, free = true): () => void {
    if (!camera.position.equals(this.was) || !camera.quaternion.equals(this.turned)) { this.was.copy(camera.position); this.turned.copy(camera.quaternion); this.since = now; }
    if (!free || now - this.since < STILL_MS || now - this.last < REST_MS || this.busy()) return nothing;
    const next = this.next(camera, now); if (!next) return nothing;
    const { scene } = this, stand = this.standIn(next); scene.children.push(stand); this.last = now; this.drawn++;
    return () => { const at = scene.children.lastIndexOf(stand); if (at >= 0) scene.children.splice(at, 1); this.mark(); };
  }
  dispose() { if (this.fence) this.gl.deleteSync(this.fence); this.fence = null; this.rest = []; this.looked = Infinity; }

  private get gl() { return this.renderer.getContext() as WebGL2RenderingContext; }
  /** Is the graphics process still at the last one? */
  private busy(): boolean {
    if (!this.fence) return false; if (this.gl.getSyncParameter(this.fence, this.gl.SYNC_STATUS) === this.gl.UNSIGNALED) return true;
    this.gl.deleteSync(this.fence); this.fence = null; return false;
  }
  private mark() { this.fence = this.gl.fenceSync(this.gl.SYNC_GPU_COMMANDS_COMPLETE, 0); this.gl.flush(); }

  /** The nearest one that is ready and was never drawn with. */
  private next(camera: THREE.Camera, now: number): One | null {
    if (!this.rest.length) { if (now - this.looked < LOOK_MS) return null; this.looked = now; this.look(camera); }
    const { renderer, scene, inner, had } = this, from = performance.now();
    while (this.rest.length && performance.now() - from < TURN_MS) {
      const one = this.rest.shift()!, { material, object } = one; if (!inner.properties.get(material).currentProgram) continue; // nobody has asked for it yet: not from here
      // three keeps one program a material at hand, for the thing that asked last: asked for this one, it is this one's
      try { renderer.compile(this.standIn(one), camera, scene); } catch { continue; }
      const program = inner.properties.get(material).currentProgram; if (!program || program.isReady?.() !== true) continue;
      this.done.add(keyOf(material, object)); if (had.has(program)) continue; had.add(program); return one;
    }
    return null;
  }
  private look(camera: THREE.Camera) {
    // what the last picture showed was drawn with
    const list = this.inner.renderLists.get(this.scene, 0); for (const items of [list.opaque, list.transmissive, list.transparent]) for (const { material } of items) { const p = this.inner.properties.get(material).currentProgram; if (p) this.had.add(p); }
    const eye = camera.position, at = new THREE.Vector3(), all = new Map<string, One>();
    const walk = (object: THREE.Object3D, seen: boolean) => {
      seen &&= object.visible; for (const c of object.children) walk(c, seen); const { material: own, geometry } = object as THREE.Mesh; if (!(object as THREE.Mesh).isMesh || (object as THREE.BatchedMesh).isBatchedMesh || !own || !geometry?.attributes?.position || geometry.drawRange.count === 0) return;
      const away = at.setFromMatrixPosition(object.matrixWorld).distanceTo(eye) + (seen ? 0 : HIDDEN_M);
      for (const material of Array.isArray(own) ? own : [own]) { if (!long(material)) continue; const key = keyOf(material, object), one = all.get(key); if (!this.done.has(key) && (!one || away < one.away)) all.set(key, { material, object, away }); }
    };
    walk(this.scene, true);
    this.rest = [...all.values()].sort((a, b) => a.away - b.away);
  }
  /** The same shape and make, shrunk to a point, alone, with no shadow, and never left out. */
  private standIn({ material, object }: One): THREE.Object3D {
    const own = (value: unknown) => ({ value, writable: true });
    return Object.create(object, { children: own([]), parent: own(null), material: own(material), visible: own(true), frustumCulled: own(false), castShadow: own(false), layers: own(this.scene.layers), count: own((object as THREE.InstancedMesh).isInstancedMesh ? 1 : undefined),
      matrixWorld: own(POINT), matrixAutoUpdate: own(false), matrixWorldAutoUpdate: own(false), matrixWorldNeedsUpdate: own(false), updateMatrixWorld: own(nothing), modelViewMatrix: own(new THREE.Matrix4()), normalMatrix: own(new THREE.Matrix3()), onBeforeRender: own(nothing), onAfterRender: own(nothing) }) as THREE.Object3D;
  }
}
const keyOf = (m: THREE.Material, o: THREE.Object3D) => `${m.uuid} ${m.version} ${kindOf(o)}`;
/** three's own long programs. Those written by hand are short, and can put their thing where they like; what is seen through with a picture of the scene behind it would have the scene drawn twice. */
const long = (m: THREE.Material) => m?.visible && !(m as THREE.ShaderMaterial).isShaderMaterial && !((m as THREE.MeshPhysicalMaterial).transmission > 0);
