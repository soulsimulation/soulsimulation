// #4932: the wheels of a thing that goes over the ground turn by the way it has gone, not by a clock: still while it
// stands, backwards when it is moved back, and its cranks with them, slower. Read from where the thing is drawn, frame to
// frame, so it follows whatever moves it (a rider, a hand, a course). No kind is named: a part rolls when its shape gives
// it the role `wheel`, an axle (its pivot) and a tread at the thing's foot; a big wheel or a mixer's drum has none, and a
// thing whose wheel has a turn of its own (`components.spin`: a mill) is not asked here. With two axles that have a wheel on
// either side, the wheels of the front one stand the way it goes round its bend: by how far it turns for each metre it goes.
import * as THREE from 'three';
import { crankTurn, goneAt, type Rolled } from '../../../../mars/viewer/app/engine-view/way-gone.ts';
import { swungLevers } from '../../../../mars/viewer/app/engine-view/levers.ts';

export { CRANK_TURN_M, type Rolled } from '../../../../mars/viewer/app/engine-view/way-gone.ts';

/** A wheel's tread is at most this far from the thing's foot, metres. */
const TREAD_M = 0.06;

/** The front wheels turn at most this far (rad), and come to a new bend's angle over about this way, metres. */
const STEER_MOST = 0.7, STEER_M = 0.4;

/** `apart`: a front wheel's, how far its axle is ahead of the last one, metres. */
type Part = { o: THREE.Object3D; perM: number; apart?: number };
const parts = new WeakMap<THREE.Object3D, Part[]>();
const box = new THREE.Box3(), own = new THREE.Box3(), way = new THREE.Vector3(), toThing = new THREE.Matrix4(), local = new THREE.Matrix4();

/** #11169: whether a model of `obj` is still to come (mesh.mesh.ts `fills`): what it has is looked for again until it is in. */
const waits = (obj: THREE.Object3D) => { let w = false; obj.traverse((o) => { if (o.userData.fills) w = true; }); return w; };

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
  const beside = out.filter((p) => Math.abs(p.o.position.x) > 0.1), axles = beside.map((p) => p.o.position.z), last = Math.min(...axles), ahead = Math.max(...axles) - last;
  if (ahead > 0.1) for (const p of beside) if (p.o.position.z > last + ahead - 0.1) { p.apart = ahead; p.o.rotation.order = 'YXZ'; }
  if (out.length) for (const o of cranks) out.push({ o, perM: crankTurn(1) });
  if (out.length || !waits(obj)) parts.set(obj, out);
  return out;
}

const levers = new WeakMap<THREE.Object3D, THREE.Object3D[]>(), leverTurn = new THREE.Matrix4();
/** #11068: the levers of a thing (its parts with that role and a pivot of their own) are turned as whoever drives it swings them
 *  now (levers.ts), each about its pivot, and lie as they are built while nobody does. */
function swing(obj: THREE.Object3D): void {
  let own = levers.get(obj);
  if (!own) { own = []; obj.traverse((o) => { if (o.userData.role === 'lever' && o.userData.pivoted === true) own!.push(o); }); if (own.length || !waits(obj)) levers.set(obj, own); }
  if (!own.length) return;
  const s = swungLevers.get(String(obj.userData.entity));
  for (const o of own) {
    const i = s ? s.pivots.findIndex((p) => Math.hypot(o.position.x - p[0], o.position.y - p[1], o.position.z - p[2]) < 0.005) : -1;
    if (i < 0) { o.quaternion.identity(); continue; }
    const [a, b, c] = s!.turns[i];
    o.quaternion.setFromRotationMatrix(leverTurn.set(a[0], a[1], a[2], 0, b[0], b[1], b[2], 0, c[0], c[1], c[2], 0, 0, 0, 0, 1));
  }
}

/** Turn the wheels of `obj`, which is drawn where it now is, by the way it has gone since `was` (null: it is seen for the
 *  first time). Returns what to give next time, or null when nothing on it rolls. */
export function roll(obj: THREE.Object3D, was: Rolled | null): Rolled | null {
  swing(obj);
  const turning = rollingParts(obj); if (!turning.length) return null;
  const { x, z } = obj.position, next = was ?? { x, z, gone: 0 };
  way.set(0, 0, 1).applyQuaternion(obj.quaternion);   // its front is +z
  const gone = goneAt(next, x, z, way.x, way.z, obj.scale.x || 1), went = gone - next.gone, yaw = Math.atan2(way.x, way.z), front = turning.find((p) => p.apart);
  if (front && Math.abs(went) > 1e-4) {
    const by = Math.atan2(Math.sin(yaw - (next.yaw ?? yaw)), Math.cos(yaw - (next.yaw ?? yaw))), to = Math.max(-STEER_MOST, Math.min(STEER_MOST, Math.atan(front.apart! * by / went)));
    next.steer = (next.steer ?? 0) + (to - (next.steer ?? 0)) * (1 - Math.exp(-Math.abs(went) / STEER_M));
  }
  next.gone = gone; next.x = x; next.z = z; next.yaw = yaw;
  for (const p of turning) { p.o.rotation.x = (next.gone * p.perM) % (Math.PI * 2); if (p.apart) p.o.rotation.y = next.steer ?? 0; }
  return next;
}
