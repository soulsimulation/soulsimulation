// #9602: soft halos around the lamps the record names (`subjects.lamps`), in one instanced draw of the look's own
// (../lamp-halos.ts). Strength is the page's night strength and the colour the light volume's, as for the glow (night.ts)
// and the light on the ground (volume.ts). Published lamps have the page's own halos, look on or off. None on phones: two
// triangles for each.
import * as THREE from 'three';
import { sceneFinish } from '../../WorldLook.ts';
import { LookAgain } from '../behind-card.ts';
import { crowdShare, LampHalos, neighbours } from '../lamp-halos.ts';
import { registerLookFrame, type LookFrameContext } from '../registry.ts';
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
type Lamp = { object: THREE.Object3D; /** Of an instanced mesh: which one. */ slot: number; /** In the object's own space. */ middle: THREE.Vector3; radius: number };
const sphere = new THREE.Sphere(), matrix = new THREE.Matrix4(), point = new THREE.Vector3(), colour = new THREE.Color();

/** Every body the record names, as something to follow. A thing made of several matching meshes is one lamp. */
export function findBodies(scene: THREE.Scene, { subjects }: LookFrameContext['record']): Lamp[] {
  const things = new Map<THREE.Object3D, THREE.Sphere>(), out: Lamp[] = [];
  scene.traverse((o) => {
    const mesh = o as THREE.InstancedMesh;
    if (!mesh.isMesh || !lookMatches(subjects.lamps, Array.isArray(mesh.material) ? mesh.material[0] : mesh.material, mesh)) return;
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

let drawn: LampHalos | null = null, lamps: Lamp[] = []; const again = new LookAgain(LOOK_AGAIN_MS);
const hide = () => { if (drawn?.mesh) drawn.mesh.visible = false; };
const forget = () => { drawn?.dispose(); drawn = null; lamps = []; again.forget(); };
registerLookFrame({
  id: 'halos', order: 1, // after the volume has looked at the lamps
  start: () => forget,
  frame({ scene, record, tier, night, changed }) {
    const { halos: v, volume, subjects } = record;
    const strength = v.strength * (record.bloom.strength > 0 && sceneFinish.has(scene) ? record.bloom.halos : 1); // a lens that glows needs no drawn halo
    if (tier !== 'full' || !(strength > 0) || !subjects.lamps.length) { if (drawn) forget(); return; }
    if (!(night > 0)) { hide(); again.forget(); return; } // by day nothing is walked, copied or drawn
    drawn ??= new LampHalos(scene);
    if (changed) again.forget(); const look = again.due();
    if (look) { lamps = findBodies(scene, record); drawn.resize(lamps.length); }
    if (!drawn.mesh || !lamps.length) { hide(); return; }
    placeBodies(lamps, drawn.at, subjects.box);
    if (look) { const near = neighbours(drawn.at, lamps.length, v.crowdReach); for (let i = 0; i < lamps.length; i++) drawn.share[i] = crowdShare(near[i], v.crowd); }
    drawn.moved(); drawn.mesh.visible = true;
    drawn.uniforms.uShape.value.set(Math.max(v.reach, v.start + 0.01), v.start);
    colour.set(volume.color).convertLinearToSRGB(); // straight to the screen
    drawn.uniforms.uColour.value.copy(colour).multiplyScalar(strength * Math.min(1, night));
  },
});
