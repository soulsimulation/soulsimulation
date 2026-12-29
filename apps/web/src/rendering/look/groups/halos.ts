// #9602: soft halos around the lamps the record names (`subjects.lamps`), in one instanced draw of the look's own
// (../lamp-halos.ts). Strength is the page's night strength and the colour the light volume's, as for the glow (night.ts)
// and the light on the ground (volume.ts). Published lamps have the page's own halos, look on or off. None on phones: two
// triangles for each.
import * as THREE from 'three';
import { sceneFinish } from '../../WorldLook.ts';
import { crowdShare, LampHalos, neighbours } from '../lamp-halos.ts';
import { lookPatches, registerLookFrame, type LookFrameContext } from '../registry.ts';
import { lookMatches } from './subjects.ts';

export const halos = {
  /** Brightness on screen where a halo starts, at full night, 0 to 1, in `volume.color`; 0: no halos. */
  strength: 0,
  /** How far it reaches, in radii from the body's middle: 1 is the edge of the glass. */
  reach: 2.5,
  /** Where it starts, in the same measure. At 1 the clear glass between a bright core and the halo looks like a dark ring;
   *  inside, where the core fades, the two are one light. */
  start: 0.3,
  /** Lamps crowd together: with this many close by, each halo is half as strong. 0: all the same. */
  crowd: 0,
  /** Metres within which another lamp counts as close. */
  crowdReach: 4,
};

/** How often the scene is walked for lamps that came or went, at night only. */
const LOOK_AGAIN_MS = 2000;
type Which = (material: THREE.Material, object: THREE.Object3D) => boolean;
type Lamp = { object: THREE.Object3D; /** Of an instanced mesh: which one. */ slot: number; /** In the object's own space. */ middle: THREE.Vector3; radius: number };
const sphere = new THREE.Sphere(), matrix = new THREE.Matrix4(), point = new THREE.Vector3();

/** Every body the record names, as something to follow. A thing made of several matching meshes is one lamp. */
export function findBodies(scene: THREE.Scene, { subjects }: LookFrameContext['record'], which: Which = () => true): Lamp[] {
  const things = new Map<THREE.Object3D, THREE.Sphere>(), out: Lamp[] = [];
  scene.traverse((o) => {
    const mesh = o as THREE.InstancedMesh;
    if (!mesh.isMesh) return;
    const material = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material; if (!lookMatches(subjects.lamps, material, mesh) || !which(material, mesh)) return;
    if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
    const own = mesh.geometry.boundingSphere!;
    if (mesh.isInstancedMesh) { for (let slot = 0; slot < mesh.count; slot++) out.push({ object: mesh, slot, middle: own.center, radius: own.radius }); return; }
    let thing: THREE.Object3D = mesh; for (let p: THREE.Object3D | null = mesh; p; p = p.parent) if (p.userData.entity !== undefined) { thing = p; break; }
    sphere.copy(own).applyMatrix4(mesh.matrixWorld);
    const known = things.get(thing); if (known) known.union(sphere); else things.set(thing, sphere.clone());
  });
  for (const [object, { center, radius }] of things) out.push({ object, slot: -1, middle: center.applyMatrix4(matrix.copy(object.matrixWorld).invert()), radius: radius / object.matrixWorld.getMaxScaleOnAxis() });
  return out;
}
/** Where the lamps are now, into x, y, z, radius; radius 0 for one that is hidden or gone. */
export function placeBodies(lamps: readonly Lamp[], at: Float32Array, box: LookFrameContext['record']['subjects']['box']) {
  let last: THREE.Object3D | null = null, shown = false;
  for (let i = 0; i < lamps.length; i++) {
    const { object, slot, middle, radius } = lamps[i];
    if (object !== last) { last = object; shown = true; let o = object; for (;;) { shown &&= o.visible; if (!o.parent) break; o = o.parent; } shown &&= (o as THREE.Scene).isScene === true; }
    if (slot < 0) matrix.copy(object.matrixWorld);
    else if (slot < (object as THREE.InstancedMesh).count) { (object as THREE.InstancedMesh).getMatrixAt(slot, matrix); matrix.premultiply(object.matrixWorld); } else matrix.makeScale(0, 0, 0);
    const { x, y, z } = point.copy(middle).applyMatrix4(matrix), inside = !box || (x >= box[0] && x <= box[3] && y >= box[1] && y <= box[4] && z >= box[2] && z <= box[5]);
    at[i * 4] = x; at[i * 4 + 1] = y; at[i * 4 + 2] = z; at[i * 4 + 3] = shown && inside ? radius * matrix.getMaxScaleOnAxis() : 0;
  }
}

/** Halos around one sort of the lamps the record names, followed and drawn. */
export class BodyHalos {
  private drawn: LampHalos | null = null;
  private lamps: Lamp[] = [];
  private lookedAt = -Infinity;
  hide() { if (this.drawn?.mesh) this.drawn.mesh.visible = false; this.lookedAt = -Infinity; } // while hidden nothing is walked, copied or drawn
  forget() { this.drawn?.dispose(); this.drawn = null; this.lamps = []; this.lookedAt = -Infinity; }
  /** `strength`: on screen where a halo starts, 0 to 1; `reach`, `start`, `crowd`, `crowdReach`: see `halos`. */
  draw({ scene, record, changed }: LookFrameContext, which: Which, { strength, reach, start, crowd, crowdReach }: typeof halos) {
    const drawn = this.drawn ??= new LampHalos(scene), now = performance.now(), look = changed || now - this.lookedAt >= LOOK_AGAIN_MS;
    if (look) { this.lookedAt = now; this.lamps = findBodies(scene, record, which); drawn.resize(this.lamps.length); }
    const { lamps } = this; if (!drawn.mesh) return;
    drawn.mesh.visible = lamps.length > 0; if (!lamps.length) return;
    placeBodies(lamps, drawn.at, record.subjects.box);
    if (look) { const near = neighbours(drawn.at, lamps.length, crowdReach); for (let i = 0; i < lamps.length; i++) drawn.share[i] = crowdShare(near[i], crowd); }
    drawn.moved();
    drawn.uniforms.uShape.value.set(Math.max(reach, start + 0.01), start);
    drawn.uniforms.uColour.value.set(record.volume.color).convertLinearToSRGB().multiplyScalar(strength); // straight to the screen
  }
}
const all = new BodyHalos();
registerLookFrame({
  id: 'halos', order: 1, // after the volume has looked at the lamps
  start: () => () => all.forget(),
  frame(now) {
    const { scene, record, tier, night } = now, { halos: v, subjects, bloom, glow } = record;
    const strength = v.strength * (bloom.strength > 0 && sceneFinish.has(scene) ? bloom.halos : 1); // a lens that glows needs no drawn halo
    if (tier !== 'full' || !(strength > 0) || !subjects.lamps.length) { all.forget(); return; }
    if (!(night > 0)) { all.hide(); return; }
    // small bodies of light have their own (glow.ts)
    const own = glow.on && glow.air > 0 ? lookPatches().find((p) => p.id === 'glow') : undefined;
    all.draw(now, (m, o) => !own?.applies(m, o, record, tier), { ...v, strength: strength * Math.min(1, night) });
  },
});
