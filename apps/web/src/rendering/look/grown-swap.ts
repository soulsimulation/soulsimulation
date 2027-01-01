/** How grown plants take the place of the published ones in front of everybody (#10813). Behind the arrival card the published plants stand, and
 *  nothing of the grown ones is made there: that held the first picture up by 0.2 s. They are grown once it stands, and then change a few a frame, the nearest
 *  first. The grown plant comes out of the published one, which then draws together in the middle of the grown crown: in the same place, and no picture lacks one. */
import * as THREE from 'three';

/** Seconds one plant takes; so many begin in a second, and with one picture at most. */
const SECONDS = 1, A_SECOND = 240, A_PICTURE = 8;
/** How narrow and how low the grown one is inside the published one, and how small that one is in the middle of the grown crown: nobody sees either there. */
const THIN = 0.5, LOW = 0.9, SMALL = 0.3;
const ease = (x: number) => { const t = Math.min(1, Math.max(0, x)); return t * t * (3 - 2 * t); };
/** How wide and high each is when `come` of the change is over (0 to 1): the grown one is out before the published one draws back. */
export const grownAs = (come: number): readonly [number, number] => { const t = ease(come / 0.6); return [THIN + (1 - THIN) * t, LOW + (1 - LOW) * t]; };
export const leavingAs = (come: number): readonly [number, number] => { if (come >= 1) return [0, 0]; const t = ease((come - 0.5) / 0.5); const s = 1 - (1 - SMALL) * t; return [s, s]; };

const own = new THREE.Matrix4(), NONE = new THREE.Matrix4().makeScale(0, 0, 0);
/** `at` (in the world), made so wide and high about a point, which stays where it is. */
export function shapedAbout(at: THREE.Matrix4, { x, y, z }: THREE.Vector3, [wide, high]: readonly [number, number], out: THREE.Matrix4): THREE.Matrix4 {
  return out.multiplyMatrices(own.set(wide, 0, 0, x - x * wide, 0, high, 0, y - y * high, 0, 0, wide, z - z * wide, 0, 0, 0, 1), at);
}

/** What the page's picture shows of a published mesh while its plants change: the same shape and material, so no new program, with places of its own.
 *  The published mesh keeps its copies for rays and for the shadow map. */
export class Leaving {
  readonly mesh: THREE.InstancedMesh; private version = -1; private readonly stood = new THREE.Matrix4(); private readonly of: THREE.InstancedMesh;
  /** Whose is each copy? One that is nobody's stays as it is until all have changed. */
  private readonly whose: (string | undefined)[]; private readonly all = new Map<string, number[]>();
  constructor(of: THREE.InstancedMesh, whose: (string | undefined)[], group: THREE.Object3D) {
    this.of = of; this.whose = whose; whose.forEach((id, i) => { if (id === undefined) return; const had = this.all.get(id); if (had) had.push(i); else this.all.set(id, [i]); });
    const m = this.mesh = new THREE.InstancedMesh(of.geometry, of.material, of.instanceMatrix.count);
    m.name = 'published plants, leaving'; m.instanceColor = of.instanceColor; m.receiveShadow = of.receiveShadow; m.castShadow = false; m.renderOrder = of.renderOrder; m.layers.mask = of.layers.mask; m.frustumCulled = false; m.raycast = () => {}; m.onBeforeRender = () => {};   // in-view.ts leaves it: it is there for a moment
    Object.assign(m.userData, { keepDetail: true, cameraTransparent: true, ...(of.userData.edenWindMode !== undefined && { edenWindMode: of.userData.edenWindMode }) }); group.add(m);
  }
  /** Before a picture. `moving`: the plants that are changing now; `middle`: of the grown crown, where its published one goes. */
  follow(moving: Iterable<string>, middle: (id: string) => THREE.Vector3 | undefined, come: (id: string) => number) {
    const { of, mesh } = this; mesh.material = of.material; mesh.geometry = of.geometry; mesh.count = Math.min(of.count, this.whose.length);
    let seen = true; for (let o: THREE.Object3D | null = of; o && seen; o = o.parent) seen = o.visible; mesh.visible = seen;
    let changed = false; const put = (i: number, id: string | undefined) => { of.getMatrixAt(i, Leaving.at); const at = id === undefined ? undefined : middle(id), c = id === undefined ? 0 : come(id);
      const m = Leaving.at.premultiply(of.matrixWorld); if (at && c > 0) { const as = leavingAs(c); if (as[0]) shapedAbout(m, at, as, m); else m.copy(NONE); } mesh.setMatrixAt(i, m); changed = true; };
    of.updateWorldMatrix(true, false);
    if (this.version !== of.instanceMatrix.version || !this.stood.equals(of.matrixWorld)) { this.version = of.instanceMatrix.version; this.stood.copy(of.matrixWorld); for (let i = 0; i < mesh.count; i++) put(i, this.whose[i]); }
    else for (const id of moving) for (const i of this.all.get(id) ?? []) put(i, id);
    if (changed) mesh.instanceMatrix.needsUpdate = true;
  }
  private static readonly at = new THREE.Matrix4();
  // not its shape nor its material: they are the published mesh's
  dispose() { this.mesh.removeFromParent(); this.mesh.instanceColor = null; this.mesh.dispose(); }
}

/** One that changes: how far it is, and what to do with that. */
export type Changing = { come: number; move(come: number): void; /** It is gone meanwhile. */ gone(): boolean };
/** The order of the change: a few begin with each picture. */
export class Turns {
  private readonly line: Changing[]; private next = 0; private under: Changing[] = []; private last: number;
  constructor(line: Changing[], now: number) { this.line = line; this.last = now; }
  /** True while there is more to come. A page that stood still goes on where it was. */
  step(now: number): boolean {
    const dt = Math.min(0.05, Math.max(0, now - this.last) / 1000); this.last = now;
    for (let n = Math.max(0, A_PICTURE - Math.ceil(dt * A_SECOND)); n < A_PICTURE && this.next < this.line.length; this.next++) { const one = this.line[this.next]; if (!one.gone()) { this.under.push(one); n++; } }
    this.under = this.under.filter((one) => { if (one.gone()) return false; one.move(one.come = Math.min(1, Math.max(1e-3, one.come + dt / SECONDS))); return one.come < 1; });
    return this.next < this.line.length || this.under.length > 0;
  }
}
