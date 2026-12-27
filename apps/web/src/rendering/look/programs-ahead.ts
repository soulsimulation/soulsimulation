// #11010: while the page builds the world behind its cover the graphics process has next to nothing to do; the moment the world stands it gets
// every program of the first picture at once, and the cover waits until they are made and each has been drawn with. So here each is asked for as
// soon as the first thing that needs it stands, and drawn with once, by that thing shrunk to a point, as soon as it is ready. Nobody sees it:
// the cover is up.
import * as THREE from 'three';
import { arrivalOver } from '../../arrival-marks.ts';
import { kindOf } from './first-picture.ts';

type Program = { isReady?(): boolean };
type Inner = { properties: { get(m: object): { currentProgram?: Program; __version?: number } } };
type One = { material: THREE.Material; object: THREE.Object3D; program?: Program };
/** So often it looks what has come to stand, and so long a turn may take the page, which has the world to build. */
const EVERY_MS = 50, TURN_MS = 20;
const POINT = new THREE.Matrix4().makeScale(0, 0, 0), nothing = () => {};

export class ProgramsAhead {
  /** For the record: how many were asked for and drawn with. */
  asked = 0; drawn = 0;
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene; private readonly camera: THREE.Camera;
  private readonly looked = new WeakSet<THREE.Object3D>(); private readonly met = new Set<string>(); private readonly had = new WeakSet<Program>();
  private lights: THREE.Object3D[] = []; private toAsk: One[] = []; private toDraw: One[] = [];
  private fence: WebGLSync | null = null; private timer: ReturnType<typeof setTimeout> | null = null; private over = false;
  private readonly open: () => boolean;
  /** `open`: whether somebody sees the page already. From then on nothing is drawn here, whoever forgot to stop it. */
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, open: () => boolean = arrivalOver) { this.renderer = renderer; this.scene = scene; this.camera = camera; this.open = open; }

  go() { if (this.open()) this.stop(); if (this.over || this.timer !== null) return; this.timer = setTimeout(() => { this.timer = null; if (this.open()) this.stop(); if (this.over) return; try { this.turn(); } catch (e) { console.warn('programs: none is asked for ahead any more:', e); this.stop(); } this.go(); }, EVERY_MS); }
  stop() { if (!this.over) try { performance.mark(`sim:ahead-stop-${this.asked}-${this.drawn}`); } catch { /* TRIAL */ } this.over = true; if (this.timer !== null) clearTimeout(this.timer); this.timer = null; if (this.fence) this.gl.deleteSync(this.fence); this.fence = null; this.toAsk = []; this.toDraw = []; }

  /** One turn: what came to stand is looked at, what it needs asked for, and at most one drawn with. */
  turn() {
    this.look(); const from = performance.now(), { inner } = this;
    while (this.toAsk.length && performance.now() - from < TURN_MS) {
      const one = this.toAsk.shift()!; this.alone([this.standIn(one)], () => this.renderer.compile(this.scene, this.camera));
      const program = inner.properties.get(one.material).currentProgram; if (!program || this.had.has(program)) continue;
      this.had.add(program); this.asked++; this.toDraw.push({ ...one, program });
    }
    if (this.busy()) return; this.toDraw = this.toDraw.filter((o) => this.stands(o.object)); const at = this.toDraw.findIndex((o) => o.program!.isReady?.() === true); if (at < 0) return;
    const [one] = this.toDraw.splice(at, 1), { shadowMap } = this.renderer, { autoUpdate, needsUpdate } = shadowMap; shadowMap.autoUpdate = shadowMap.needsUpdate = false;
    // the thing may have been given another program since: three holds the page for one that is not ready
    try { this.alone([this.standIn(one)], () => { this.renderer.compile(this.scene, this.camera); if (this.inner.properties.get(one.material).currentProgram?.isReady?.() === true) { this.renderer.render(this.scene, this.camera); this.drawn++; try { performance.mark(`sim:ahead-drew-${this.drawn}`); } catch { /* TRIAL */ } this.forget(one.material); } }); } finally { shadowMap.autoUpdate = autoUpdate; shadowMap.needsUpdate = needsUpdate; }
    this.fence = this.gl.fenceSync(this.gl.SYNC_GPU_COMMANDS_COMPLETE, 0); this.gl.flush();
  }

  /** three looks at a material's make in its first draw and then only when its version is another: one changed since this draw would keep the
   *  early program. Its note of the version goes, so the page's own first draw looks again. Not `needsUpdate`: merged things are told by the version. */
  private forget(m: THREE.Material) { this.inner.properties.get(m).__version = undefined; }
  private get inner() { return this.renderer as unknown as Inner; }
  private get gl() { return this.renderer.getContext() as WebGL2RenderingContext; }
  /** Still in the scene? One taken out may have let its shape go already. */
  private stands(o: THREE.Object3D): boolean { let top = o; while (top.parent) top = top.parent; return top === this.scene; }
  /** Is the graphics process still at the last one? */
  private busy(): boolean {
    if (!this.fence) return false; if (this.gl.getSyncParameter(this.fence, this.gl.SYNC_STATUS) === this.gl.UNSIGNALED) return true;
    this.gl.deleteSync(this.fence); this.fence = null; return false;
  }
  private look() {
    const lights: THREE.Object3D[] = [];
    this.scene.traverseVisible((o) => {
      if ((o as THREE.Light).isLight) { lights.push(o); return; }
      const { material: own, geometry } = o as THREE.Mesh; if (!own || this.looked.has(o) || !(o as THREE.Mesh).isMesh) return;
      // empty: the hook a thing hangs up while its model is on the way, or a pool that is still to be filled
      if (!geometry?.attributes?.position || geometry.drawRange.count === 0 || (o as THREE.InstancedMesh).isInstancedMesh && !(o as THREE.InstancedMesh).count) return; this.looked.add(o);
      if ((o as THREE.SkinnedMesh).isSkinnedMesh || (o as THREE.BatchedMesh).isBatchedMesh) return;
      for (const material of Array.isArray(own) ? own : [own]) {
        if (!material.visible || !material.colorWrite && !material.depthWrite && !material.stencilWrite || (material as THREE.MeshPhysicalMaterial).transmission > 0) continue;
        const key = `${material.uuid} ${material.version} ${kindOf(o)}`; if (!this.met.has(key)) { this.met.add(key); this.toAsk.push({ material, object: o }); }
      }
    });
    this.lights = lights;
  }
  /** The page's scene with its lights and with these alone: the same scene, so what three keeps for it holds for the page's own picture. */
  private alone(what: THREE.Object3D[], f: () => void) { const { scene } = this, own = scene.children; scene.children = [...this.lights, ...what]; try { f(); } finally { scene.children = own; } }
  /** The same shape and make, shrunk to a point, with no shadow. */
  private standIn({ material, object }: One): THREE.Object3D {
    const own = (value: unknown) => ({ value, writable: true });
    return Object.create(object, { children: own([]), parent: own(null), material: own(material), visible: own(true), frustumCulled: own(false), castShadow: own(false), count: own((object as THREE.InstancedMesh).isInstancedMesh ? 1 : undefined),
      matrixWorld: own(POINT), matrixAutoUpdate: own(false), matrixWorldAutoUpdate: own(false), matrixWorldNeedsUpdate: own(false), updateMatrixWorld: own(nothing), modelViewMatrix: own(new THREE.Matrix4()), normalMatrix: own(new THREE.Matrix3()), onBeforeRender: own(nothing), onAfterRender: own(nothing) }) as THREE.Object3D;
  }
}
