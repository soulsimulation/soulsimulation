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
/** On a slope less steep than this, radians, the head is held up at the neck as far as it reaches deeper than the back, HEAD_UP at most, as on a bed: to lie
 *  further down it, as on a steep one, would take a body off its place before its head is clear. */
const SHALLOW = 0.5, HEAD_UP = 0.95;
type Each = (each: (p: THREE.Vector3) => void) => void;
type LaidBody = { spine: Spine; legs: Leg[]; arms: Arm[]; ankle: THREE.Vector3[]; holder: THREE.Object3D; /** the drawn skin of each part, world m */ skin: { trunk: Each; head: Each; foot: (side: number) => Each; shin: (side: number) => Each } };
/** What was measured of a body as it was laid there last: kept once it lies still, so that a picture costs no second look at its skin. */
export type LaidIn = { key: string; still: boolean; lean: number; along: number; up: number; tip: number; front: number; ankles: [number, number][] };

const V = () => new THREE.Vector3(), at = (o: THREE.Object3D) => o.getWorldPosition(V());

/**
 * `b` lies flat on the floor of the place at height `floor`, its hips over the place's point `p`, its head towards `d` (level, a unit vector); by
 * share `k` it is laid into the place as `shape` has it. `was`: as it was laid last, to do the same again;
 * `start`: what to begin the measuring from, where they are not still yet.
 */
function lieWithin(b: LaidBody, shape: LieIn, p: readonly [number, number, number], d: THREE.Vector3, floor: number, k: number, was?: LaidIn, start?: LaidIn): Omit<LaidIn, 'key' | 'still'> {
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
    const least = thick * Math.tan(slope / 2), from = start ?? { lean: slope, along: least, up: 0, tip: 0 }, shallow = slope < SHALLOW; ({ lean, along: slid, up } = from);
    let bow = shallow && start ? from.tip - (slope - lean) : 0;
    for (let n = 0, most = start ? 3 : 14; n <= most; n++) {
      tip = slope - lean + bow; laid(1); nod(1); // the head lies along the slope, whatever the back does, but for how far it is held up
      let low = -Infinity, high = -Infinity, crown = -Infinity; b.skin.trunk((q) => { const by = under(q) - q.y; if (along(q) <= 0) low = Math.max(low, by); else high = Math.max(high, by); });
      let deep = -Infinity, lever = 0; const neck = head ? along(at(head)) : 0;
      b.skin.head((q) => { const by = under(q) - q.y; if (by > deep) { deep = by; lever = along(q) - neck; } crown = Math.max(crown, along(q)); });
      if (!shallow) high = Math.max(high, deep);
      if (!Number.isFinite(low + high + crown)) break;
      if (n === most) { up += Math.max(0, low, high, deep); break; } // the little that is left the whole body does
      const over = crown - (end - END), more = high - low; up += low;
      if (shallow) bow = Math.max(0, Math.min(HEAD_UP, bow + (deep - low) / Math.max(0.08, lever)));
      // who would still be in a steep slope leaning as far as it does lies further from it, by just so much: told by one figure with its sign, so that nobody
      // who only just lies clear of it slides to and fro
      const long = Math.max(0.3, crown + slid), deepest = more - (slope - lean) * long;
      slid = Math.max(least, slid + (shallow ? over : Math.max(over, deepest / Math.tan(slope))) * 0.8);
      lean = Math.max(0, Math.min(slope, lean + more / long));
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

/** A body as the page holds it (humans.ts `View`), `R` its lists of drawn points; `skin`: goes through one of them. */
type Body<R> = { cur: { p: readonly [number, number, number] }; spine?: Spine; legs: Leg[]; arms: Arm[]; ankle: THREE.Vector3[]; rig: { holder: THREE.Object3D }; surf: { foot: Map<number, R>; leg?: Map<number, R> }; layIn?: LieIn; laidIn?: LaidIn };
type Skin<R> = (refs: R | undefined) => Each;
/** Whoever lies in a place whose entry says its ends and its slope lies in it as those let them, by share `k`; `still` for a while, as they were laid there then. */
export function intoPlace<R>(v: Body<R>, { head, trunk }: { head: R; trunk: R }, skin: Skin<R>, yaw: number, floor: number, k: number, still: boolean): void {
  if (k <= 1e-4 || v.legs.length < 2) return;
  const p = v.cur.p, key = `${v.layIn}|${p}|${yaw}|${floor}`, was = v.laidIn?.key === key ? v.laidIn : undefined, settled = k >= 1 && still;
  const laid = lieWithin({ spine: v.spine!, legs: v.legs, arms: v.arms, ankle: v.ankle, holder: v.rig.holder, skin: { head: skin(head), trunk: skin(trunk), foot: (side) => skin(v.surf.foot.get(side)), shin: (side) => skin(v.surf.leg?.get(side)) } },
    v.layIn!, p, V().set(-Math.cos(yaw), 0, -Math.sin(yaw)), floor, k, settled && was?.still ? was : undefined, was);
  v.laidIn = { key, still: settled, ...laid };
}

/** Over an edge that is higher than the place itself: whoever comes turns their back to it before they sit down on it, lifts their legs over it, turns
 *  on it, and only then comes down into the place. How long each half takes, s. */
export const SIT = { lie: 0.8, rise: 0.5 }, SWING = { lie: 1.2, rise: 0.8 };
/** How far a body has come at one moment of its way between two poses, shares: `u` all of it but, where it says so, its knees, its hips and the way it is
 *  turned; `up`: how much higher it is than straight between the two, m. Over an edge also `away`: m off it; `lifts`: the legs held out over it; `draws`: drawn in. */
export type Course = { u: number; knee?: number; hip?: number; turn?: number; up?: number; away?: number; lifts?: number; draws?: number };
/** Share `q` of sitting down on an edge `high` m above the place, or (`swings`) of the swing over it. As they turn their back to it they are a little off it: knees and toes need the room. */
export function course(q: number, swings: boolean, high: number): Course {
  if (!swings) return { u: smooth((q - 0.35) / 0.65), turn: smooth(q / 0.55), away: 0.1 * Math.sin(Math.PI * Math.min(1, q / 0.75)) };
  const u = smooth((q - 0.2) / 0.44), down = smooth((q - 0.62) / 0.38);
  return { u, up: 0.05 * Math.sin(Math.PI * Math.min(1, q / 0.64)) + high * (u - down), lifts: smooth(q / 0.24) * (1 - down), draws: smooth((q - 0.4) / 0.22) };
}
/** Between standing and lying over the edge of `g` (humans.ts `LayGlide`), as far as `way` says: off the edge while they turn, their legs over it. */
export function overIt<R>(v: Body<R>, g: { by: readonly number[]; place: { p: readonly number[] }; stand: { p: readonly number[] }; lies: number; edge?: number; within?: LieIn }, way: Course, skin: Skin<R>): void {
  const h = v.rig.holder, p = g.place.p, dx = g.by[0] - p[0], dz = g.by[2] - p[2], off = Math.hypot(dx, dz);
  if (way.away && off > 1e-3) { h.position.x += dx * way.away / off; h.position.z += dz * way.away / off; }
  h.updateMatrixWorld(true); if (!way.lifts) return;
  // the way they face: off the edge, and the short way round to the way they will lie
  const from = Math.atan2(dz, dx), facing = from + Math.atan2(Math.sin(g.lies - from), Math.cos(g.lies - from)) * way.u;
  legsOver(v.legs, v.ankle, V().set(Math.cos(facing), 0, Math.sin(facing)), g.stand.p[1] + g.edge!, (side) => skin(v.surf.foot.get(side)), way.lifts, g.within && { from: p, ends: g.within[0], in: way.draws! }); h.updateMatrixWorld(true);
}
/** The legs of whoever turns on an edge at height `top`, by share `k` held out straight over it, `way` (level, a unit vector) the way they face. As
 *  they come round to the end at the feet, `ends` m on along `way` from the point `from`, the knees draw them in before it, by share `in`. */
function legsOver(legs: Leg[], ankle: THREE.Vector3[], way: THREE.Vector3, top: number, foot: (side: number) => Each, k: number, into?: { from: readonly number[]; ends: number; in: number }) {
  if (k <= 1e-4) return;
  legs.forEach((leg, i) => {
    const joint = at(leg.upper), knee = at(leg.lower), end = leg.lower.localToWorld(ankle[i].clone()), long = (joint.distanceTo(knee) + knee.distanceTo(end)) * 0.985, q = leg.foot.getWorldQuaternion(new THREE.Quaternion());
    let low = 0, out = 0; const was = at(leg.foot); foot(leg.side)((p) => { low = Math.max(low, was.y - p.y); out = Math.max(out, p.sub(was).dot(way)); });
    const y = Math.min(long * 0.5, top + OVER + low - joint.y); let far = Math.sqrt(long * long - y * y);
    if (into && into.in > 0) far += (Math.min(far, Math.max(0.1, into.ends - out - END - (joint.x - into.from[0]) * way.x - (joint.z - into.from[2]) * way.z)) - far) * into.in;
    // the knees come up from where they were
    const bent = knee.clone().sub(joint), line = end.clone().sub(joint).normalize(), pole = bent.addScaledVector(line, -bent.dot(line)).normalize().lerp(UP, k);
    legTo(leg, ankle[i], end.lerp(V().copy(joint).addScaledVector(way, far).setY(joint.y + y), k), pole, MAX_EXTENSION, q);
  });
}
/** How far over the edge the heels pass, m. */
const OVER = 0.03;
/** Who sits on an edge sits on it with their skin: how much higher than it a seat is that is made for them, m. */
const ON_RIM = 0.045;
/** How high a seat they sit on as they sit on an edge at height `edge`, and how much higher than that they are then, m: one higher than their knees is
 *  sat on with the feet off the ground. */
export function perchOn(edge: number, legs: Leg[], ankle: THREE.Vector3[]): [seat: number, hop: number] {
  const seat = Math.min(edge + ON_RIM, ...legs.map((leg, i) => at(leg.lower).distanceTo(leg.lower.localToWorld(ankle[i].clone())) * 1.05)); return [seat, edge + ON_RIM - seat];
}
