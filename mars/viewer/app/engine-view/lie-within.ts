/**
 * #11741: a body in a place to lie that has ends and a slope (a bathtub, a chaise): what the place's entry says of itself, and how whoever lies
 * there is laid into it. The back and the head rest on the slope, the hips slide towards the feet as far as a long body needs for its head to stay
 * inside, and the knees come up as far as the legs need for the soles to stay inside. A body the place is long enough for lies with its legs straight.
 */
import * as THREE from 'three';
import { UP, armTo, legTo, palmToward, place, setWorldQuat, smooth, turn, type Arm, type Leg, type Spine } from './rig.ts';
import type { LieIn } from './lie-in.ts';

/** How far the skin stays from the place, and the soles and the crown from its ends, m. */
const SKIN = 0.012, END = 0.02;
const MAX_EXTENSION = 0.995;
type Each = (each: (p: THREE.Vector3) => void) => void;
export type LaidBody = { spine: Spine; legs: Leg[]; arms: Arm[]; ankle: THREE.Vector3[]; holder: THREE.Object3D; /** the drawn skin of each part, world m */ skin: { trunk: Each; head: Each; foot: (side: number) => Each; shin: (side: number) => Each } };
/** What was measured of a body as it was laid there last: kept once it lies still, so that a picture costs no second look at its skin. */
export type LaidIn = { key: string; still: boolean; lean: number; along: number; up: number; tip: number; front: number; ankles: [number, number][] };

const V = () => new THREE.Vector3(), at = (o: THREE.Object3D) => o.getWorldPosition(V());

/**
 * `b` lies flat on the floor of the place at height `floor`, its hips over the place's point `p`, its head towards `d` (level, a unit vector); by
 * share `k` it is laid into the place as `shape` has it. `was`: as it was laid last, to do the same again;
 * `start`: what to begin the measuring from, where they are not still yet.
 */
export function lieWithin(b: LaidBody, shape: LieIn, p: readonly [number, number, number], d: THREE.Vector3, floor: number, k: number, was?: LaidIn, start?: LaidIn): Omit<LaidIn, 'key' | 'still'> {
  const [feet, end, slope] = shape, h = b.holder, axis = V().crossVectors(d, UP), along = (q: THREE.Vector3) => (q.x - p[0]) * d.x + (q.z - p[2]) * d.z;
  const under = (q: THREE.Vector3) => floor + SKIN + Math.max(0, along(q)) * Math.tan(slope);
  h.updateMatrixWorld(true);
  const joint = () => at(b.legs[0].upper).add(at(b.legs[1].upper)).multiplyScalar(0.5), hip = joint();
  const flat = b.legs.map((leg) => ({ ankle: at(leg.foot), q: leg.foot.getWorldQuaternion(new THREE.Quaternion()), upper: leg.upper.getWorldQuaternion(new THREE.Quaternion()), lower: leg.lower.getWorldQuaternion(new THREE.Quaternion()) }));
  let { lean, along: slid, up, tip, front } = was ?? { lean: slope, along: 0, up: 0, tip: 0, front: 0 };
  // the whole body leans back about its hips; the legs stay as they lay
  const was0 = { p: h.position.clone(), q: h.quaternion.clone() }, laid = (share: number) => {
    h.position.copy(was0.p); h.quaternion.copy(was0.q).premultiply(new THREE.Quaternion().setFromAxisAngle(axis, lean * share)); h.updateMatrixWorld(true);
    h.position.add(hip.clone().lerp(V().set(p[0], hip.y + up, p[2]).addScaledVector(d, -slid), share).sub(joint())); h.updateMatrixWorld(true);
  };
  const head = b.spine.head, thick = hip.y - floor, back = () => V().copy(d).multiplyScalar(Math.cos(lean)).addScaledVector(UP, Math.sin(lean));
  const rest = head?.quaternion.clone(), nod = (share: number) => { if (head && rest) { head.quaternion.copy(rest); if (tip * share > 1e-4) turn(head, axis, tip * share); h.updateMatrixWorld(true); } };
  if (!was) {
    // the hips rest on the floor, the shoulders and the head on the slope, the head along it; so far towards the feet that the head is inside its end
    const least = thick * Math.tan(slope / 2), from = start ?? { lean: slope, along: least, up: 0 }; ({ lean, along: slid, up } = from);
    for (let n = 0, most = start ? 3 : 14; n <= most; n++) {
      tip = slope - lean; laid(1); nod(1); // the head lies along the slope, whatever the back does
      let low = -Infinity, high = -Infinity, crown = -Infinity; b.skin.trunk((q) => { const by = under(q) - q.y; if (along(q) <= 0) low = Math.max(low, by); else high = Math.max(high, by); });
      b.skin.head((q) => { high = Math.max(high, under(q) - q.y); crown = Math.max(crown, along(q)); });
      if (!Number.isFinite(low + high + crown)) break;
      if (n === most) { up += Math.max(0, low, high); break; } // the little that is left the whole body does
      const over = crown - (end - END), more = high - low; up += low;
      // who leans as far as the slope does and still is in it lies a little further from it
      slid = Math.max(least, slid + (lean >= slope && more > 0 ? Math.max(over, more / Math.tan(Math.max(slope, 0.1))) : over) * 0.8);
      lean = Math.max(0, Math.min(slope, lean + more / Math.max(0.3, crown + slid)));
    }
  }
  laid(k); nod(k);
  b.legs.forEach((leg, i) => { setWorldQuat(leg.upper, flat[i].upper); setWorldQuat(leg.lower, flat[i].lower); });
  // the hands lie on the belly, the elbows by the sides: arms laid out beside the body would be in the walls
  const way = back(), out = V().crossVectors(way, axis).multiplyScalar(-1), from = joint();
  if (out.y < 0) out.negate();
  if (!was) b.skin.trunk((q) => { const by = q.clone().sub(from), up2 = by.dot(way) / (thick || 1); if (up2 > 0.4 && up2 < 2.2 && Math.abs(by.dot(axis)) < 0.1) front = Math.max(front, by.dot(out)); });
  for (const arm of b.arms) {
    const side = Math.sign(at(arm.upper).sub(from).dot(axis)) || 1, goal = from.clone().addScaledVector(way, thick * HAND_UP).addScaledVector(out, front + 0.03).addScaledVector(axis, side * thick * 0.55);
    armTo(arm, goal, k, MAX_EXTENSION, h, V().copy(out).negate().addScaledVector(axis, side * 0.6)); palmToward(arm, V().copy(out).negate(), k);
  }
  h.updateMatrixWorld(true);
  // the soles come no further than the end at the feet: what the leg is too long by goes into the knee
  const ankles = was?.ankles ?? b.legs.map((leg, i): [number, number] => {
    place(leg.foot, leg.lower.localToWorld(b.ankle[i].clone())); setWorldQuat(leg.foot, flat[i].q); h.updateMatrixWorld(true);
    const foot = at(leg.foot); let out = 0, low = Infinity; b.skin.foot(leg.side)((q) => { out = Math.max(out, along(foot) - along(q)); low = Math.min(low, q.y - foot.y); });
    return [Math.max(along(foot), out + END - feet), floor + SKIN - low];
  });
  b.legs.forEach((leg, i) => {
    const joint = at(leg.upper), foot = (share: number) => { // each foot before its own hip
      const goal = V().set(joint.x, ankles[i][1], joint.z).addScaledVector(d, ankles[i][0] - along(joint));
      legTo(leg, b.ankle[i], flat[i].ankle.clone().lerp(goal, share), UP, MAX_EXTENSION, flat[i].q); h.updateMatrixWorld(true);
    };
    if (!was) { foot(1); let by = 0; b.skin.shin(leg.side)((q) => { by = Math.max(by, under(q) - q.y); }); ankles[i][1] += by; }
    foot(k);
  });
  return { lean, along: slid, up, tip, front, ankles };
}
/** Where on the belly the hands lie: so many times the hips' height over the floor up from them. */
const HAND_UP = 1.2;

/** Over an edge that is higher than the place itself: whoever comes turns their back to it before they sit down on it, lifts their legs over it, turns
 *  on it, and only then comes down into the place. How long each half takes, s. */
export const RIM_SIT = { lie: 0.8, rise: 0.5 }, RIM_SWING = { lie: 1.2, rise: 0.8 };
/** How far each has come at share `q` of sitting down on it (`turns`, `sits`), and of the swing over it (`lifts`: the legs; `turns`; `down`). */
export const ontoRim = (q: number) => ({ turns: smooth(q / 0.55), sits: smooth((q - 0.35) / 0.65) });
export const overRim = (q: number) => ({ lifts: smooth(q / 0.24) * (1 - smooth((q - 0.62) / 0.38)), turns: smooth((q - 0.2) / 0.44), draws: smooth((q - 0.4) / 0.22), down: smooth((q - 0.62) / 0.38) });
/** The legs of whoever turns on an edge at height `top`, by share `k` held out straight over it, `way` (level, a unit vector) the way they face. As
 *  they come round to the end at the feet, `ends` m on along `way` from the point `from`, the knees draw them in before it, by share `in`. */
export function legsOver(legs: Leg[], ankle: THREE.Vector3[], way: THREE.Vector3, top: number, foot: (side: number) => Each, k: number, into?: { from: readonly number[]; ends: number; in: number }) {
  if (k <= 1e-4) return;
  legs.forEach((leg, i) => {
    const joint = at(leg.upper), knee = at(leg.lower), end = leg.lower.localToWorld(ankle[i].clone()), long = (joint.distanceTo(knee) + knee.distanceTo(end)) * 0.985, q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    let low = 0, out = 0; const was = at(leg.foot); foot(leg.side)((p) => { low = Math.max(low, was.y - p.y); out = Math.max(out, p.sub(was).dot(way)); });
    const y = Math.min(long * 0.5, top + OVER + low - joint.y); let far = Math.sqrt(long * long - y * y);
    if (into && into.in > 0) far += (Math.min(far, Math.max(0.1, into.ends - out - END - (joint.x - into.from[0]) * way.x - (joint.z - into.from[2]) * way.z)) - far) * into.in;
    legTo(leg, ankle[i], end.lerp(V().copy(joint).addScaledVector(way, far).setY(joint.y + y), k), UP, MAX_EXTENSION, q);
  });
}
/** How far over the edge the heels pass, m. */
const OVER = 0.03;
/** Who sits on an edge sits on it with their skin: how much higher than it a seat is that is made for them, m. */
export const ON_RIM = 0.045;
/** How far they step off it as they turn their back to it, m: knees and toes need the room. */
export const FROM_RIM = 0.1;
/** How high a seat is that a body sits on with its feet on the ground and its thighs level, m. */
export const kneeHigh = (legs: Leg[], ankle: THREE.Vector3[]) => Math.min(...legs.map((leg, i) => at(leg.lower).distanceTo(leg.lower.localToWorld(ankle[i].clone())) * 1.05));
