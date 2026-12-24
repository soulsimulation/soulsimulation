// #4932: the wheels of a thing that goes over the ground turn by the way it has gone, not by a clock: still while it
// stands, backwards when it is moved back, and its cranks with them, slower. Read from where the thing is drawn, frame to
// frame, so it follows whatever moves it (a rider, a hand, a course). No kind is named: a part rolls when its shape gives
// it the role `wheel`, an axle (its pivot) and a tread at the thing's foot; a big wheel or a mixer's drum has none, and a
// thing whose wheel has a turn of its own (`components.spin`: a mill) is not asked here.
import * as THREE from 'three';

/** How far a thing goes in one turn of its cranks, metres (a city bicycle's middle gear). */
export const CRANK_TURN_M = 5;
/** A longer step between two frames is a jump (the page was hidden, the thing came from elsewhere), not a way gone. */
const JUMP_M = 3;
/** A wheel's tread is at most this far from the thing's foot, metres. */
const TREAD_M = 0.06;

type Part = { o: THREE.Object3D; perM: number };
const parts = new WeakMap<THREE.Object3D, Part[]>();
const box = new THREE.Box3(), own = new THREE.Box3(), way = new THREE.Vector3(), toThing = new THREE.Matrix4(), local = new THREE.Matrix4();

/** The parts of a thing, as built, that turn as it goes, with their turn in radians for each metre of its own frame. */
function rollingParts(obj: THREE.Object3D): Part[] {
  const known = parts.get(obj); if (known) return known;
  const out: Part[] = [], cranks: THREE.Object3D[] = [];
  obj.updateWorldMatrix(true, true); toThing.copy(obj.matrixWorld).invert();
  obj.traverse((o) => {
    if (o.userData.pivoted !== true || (o.userData.role !== 'wheel' && o.userData.role !== 'crank')) return;
    if (o.userData.role === 'crank') { cranks.push(o); return; }
    box.makeEmpty();
    o.traverse((m) => { const g = (m as THREE.Mesh).geometry; if (!g) return; if (!g.boundingBox) g.computeBoundingBox(); box.union(own.copy(g.boundingBox!).applyMatrix4(local.multiplyMatrices(toThing, m.matrixWorld))); });
    const axle = local.multiplyMatrices(toThing, o.matrixWorld).elements[13];
    if (axle > TREAD_M && Math.abs(box.min.y) <= TREAD_M) out.push({ o, perM: 1 / axle });
  });
  if (out.length) for (const o of cranks) out.push({ o, perM: (Math.PI * 2) / CRANK_TURN_M });
  parts.set(obj, out);
  return out;
}

/** Where a thing was last drawn and how far it has gone along its own heading since, in metres of its own frame. */
export type Rolled = { x: number; z: number; gone: number };

/** Turn the wheels of `obj`, which is drawn where it now is, by the way it has gone since `was` (null: it is seen for the
 *  first time). Returns what to give next time, or null when nothing on it rolls. */
export function roll(obj: THREE.Object3D, was: Rolled | null): Rolled | null {
  const turning = rollingParts(obj); if (!turning.length) return null;
  const { x, z } = obj.position, next = was ?? { x, z, gone: 0 }, dx = x - next.x, dz = z - next.z;
  // only the way along its heading (its front is +z) turns a wheel: a thing set aside sideways does not roll
  if (Math.hypot(dx, dz) <= JUMP_M) { way.set(0, 0, 1).applyQuaternion(obj.quaternion); next.gone += (dx * way.x + dz * way.z) / (obj.scale.x || 1); }
  next.x = x; next.z = z;
  for (const p of turning) p.o.rotation.x = (next.gone * p.perM) % (Math.PI * 2);
  return next;
}
