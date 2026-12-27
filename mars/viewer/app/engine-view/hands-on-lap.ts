import * as THREE from 'three';
import { armTo, clamp01, palm, setWorldQuat, type Arm, type Leg } from './rig.ts';

/** Stations along a thigh, hip to knee, and directions round it. */
const ALONG = 7, ROUND = 16;
/** How far off the skin the middle of a wrist, a knuckle and a fingertip is on a hand that lies on something, m; how many steps a hand is lifted at most, and how long one is. */
const WRIST = 0.04, KNUCKLE = 0.022, TIP = 0.01, STEPS = 20, STEP = 0.015;
/** While neither end of a hand has moved this far against the thighs, m, it is lifted as far as before. */
const STILL = 0.0008;
type Refs = { mesh: THREE.SkinnedMesh; idx: readonly number[] }[];
/** A thigh as it is drawn, clothes and all, in its bone's own frame: the way to the knee, two ways across it, and how far the skin is from the bone, per station and direction. */
type Thigh = { axis: THREE.Vector3; long: number; across: [THREE.Vector3, THREE.Vector3]; far: Float32Array };
const thighs = new WeakMap<THREE.Object3D, Thigh>();
/** How far a hand was lifted last, and where its ends were against each thigh then. */
const lifted = new WeakMap<THREE.Object3D, { where: THREE.Vector3[]; up: number }>();
const _p = new THREE.Vector3(), _u = new THREE.Vector3(), _m = new THREE.Matrix4(), _q = new THREE.Quaternion(), _s = new THREE.Vector3();

function thighOf(leg: Leg, refs: Refs): Thigh {
  const known = thighs.get(leg.upper); if (known) return known;
  leg.upper.updateWorldMatrix(true, true);
  const axis = leg.upper.worldToLocal(leg.lower.getWorldPosition(new THREE.Vector3())), long = axis.length(); axis.normalize();
  const one = new THREE.Vector3(Math.abs(axis.x) < 0.7 ? 1 : 0, Math.abs(axis.x) < 0.7 ? 0 : 1, 0); one.addScaledVector(axis, -one.dot(axis)).normalize();
  const t: Thigh = { axis, long, across: [one, new THREE.Vector3().crossVectors(axis, one)], far: new Float32Array(ALONG * ROUND) };
  const own = (b: THREE.Object3D | null) => { while (b && b !== leg.upper) { if (b === leg.lower) return false; b = b.parent; } return !!b; };
  for (const { mesh, idx } of refs) {
    const { position, skinIndex, skinWeight } = mesh.geometry.attributes, { bones, boneInverses } = mesh.skeleton;
    for (const i of idx) {
      let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j;
      const b = skinIndex.getComponent(i, k); if (!own(bones[b])) continue;
      _p.fromBufferAttribute(position, i).applyMatrix4(mesh.bindMatrix).applyMatrix4(boneInverses[b]); if (bones[b] !== leg.upper) leg.upper.worldToLocal(bones[b].localToWorld(_p));
      const [n, w, d] = cell(t, _p), a = Math.round(n), r = Math.round(w) % ROUND, c = a * ROUND + r; if (a >= 0 && a < ALONG && d > t.far[c]) t.far[c] = d;
    }
  }
  // a direction with no corner of the skin in it has what its neighbours have
  for (let a = 0; a < ALONG; a++) for (let pass = 0; pass < ROUND / 2; pass++) { const row = t.far.slice(a * ROUND, (a + 1) * ROUND); row.forEach((d, r) => { if (!d) t.far[a * ROUND + r] = Math.max(row[(r + 1) % ROUND], row[(r + ROUND - 1) % ROUND]) * 0.97; }); }
  // and a station with none at all lies between the two next to it that have some
  const has = Array.from({ length: ALONG }, (_, a) => t.far[a * ROUND] > 0), some = has.flatMap((h, a) => h ? [a] : []);
  has.forEach((h, a) => { if (h || !some.length) return; const lo = some.filter((n) => n < a).at(-1) ?? some[0], hi = some.find((n) => n > a) ?? some.at(-1)!, k = hi > lo ? (a - lo) / (hi - lo) : 0;
    for (let r = 0; r < ROUND; r++) t.far[a * ROUND + r] = t.far[lo * ROUND + r] * (1 - k) + t.far[hi * ROUND + r] * k; });
  thighs.set(leg.upper, t); return t;
}
/** Where a point in the bone's frame is: its station and its direction, both with their fraction, and how far from the bone. */
function cell(t: Thigh, p: THREE.Vector3): [number, number, number] {
  const n = p.dot(t.axis), x = p.dot(t.across[0]), y = p.dot(t.across[1]);
  return [n / t.long * (ALONG - 1), (Math.atan2(y, x) / (2 * Math.PI) + 1) % 1 * ROUND, Math.hypot(x, y)];
}
/** How deep `p` (the bone's frame) is under the skin grown by `off`; none past the hip and the knee. */
function deep(t: Thigh, p: THREE.Vector3, off: number): number {
  const [n, w, d] = cell(t, p); if (n < -0.5 || n > ALONG - 0.5) return -1;
  const a = Math.max(0, Math.min(ALONG - 1.001, n)), i = Math.floor(a), r = Math.floor(w) % ROUND, s = (r + 1) % ROUND, x = a - i, y = w - Math.floor(w), at = (k: number, l: number) => t.far[k * ROUND + l];
  return ((at(i, r) * (1 - y) + at(i, s) * y) * (1 - x) + (at(i + 1, r) * (1 - y) + at(i + 1, s) * y) * x + off) * clamp01((n + 0.5) * 2) * clamp01((ALONG - 0.5 - n) * 2) - d;
}
/** How far up `p` (the world) must go to be out of the thigh, m. */
function lift(t: Thigh, leg: Leg, p: THREE.Vector3, off: number): number {
  _m.copy(leg.upper.matrixWorld).invert(); const size = leg.upper.getWorldScale(_s).y || 1;
  _p.copy(p).applyMatrix4(_m); _u.set(0, 1, 0).transformDirection(_m).multiplyScalar(1 / size);
  const at = new THREE.Vector3(), inside = (up: number) => deep(t, at.copy(_p).addScaledVector(_u, up), off / size) > 0;
  let hi = 0; for (let n = STEPS; n >= 0; n--) if (inside(n * STEP)) { hi = (n + 1) * STEP; break; }
  if (!hi) return 0;
  let lo = hi - STEP; for (let k = 0; k < 6; k++) { const mid = (lo + hi) / 2; if (inside(mid)) lo = mid; else hi = mid; }
  return hi;
}

/** #11395: a hand that rests on a lap lies on the thigh as this body has it, not in it: the seat's clip knows one thickness. Lifts each arm by what it
 *  is under the skin, by the share `w`, and keeps the way the hand and the elbow point. A hand that is clear already stays where it is. */
export function handsOnLap(arms: readonly Arm[], legs: readonly Leg[], skin: ReadonlyMap<number, Refs> | undefined, w: number, body: THREE.Object3D) {
  if (!skin || w <= 0) return;
  for (const arm of arms) {
    // (four joints a finger: the first, the middle and the last finger, where they leave the hand and at their ends)
    const points = ([[arm.hand, WRIST], ...[1, 5, 13].map((n) => [arm.fingers[n], KNUCKLE]), ...[3, 7, 15].map((n) => [arm.fingers[n], TIP])] as [THREE.Object3D | undefined, number][]).filter((x): x is [THREE.Object3D, number] => !!x[0]);
    const ends = [arm.hand, arm.fingers[7] ?? arm.hand], where = legs.flatMap((leg) => { leg.upper.updateWorldMatrix(true, false); _m.copy(leg.upper.matrixWorld).invert(); return ends.map((o) => o.getWorldPosition(new THREE.Vector3()).applyMatrix4(_m)); });
    const was = lifted.get(arm.hand); let up = was?.up ?? 0;
    if (!was || was.where.length !== where.length || was.where.some((p, i) => p.distanceTo(where[i]) > STILL)) { up = 0;
      for (const leg of legs) { const refs = skin.get(leg.side); if (!refs) continue; const t = thighOf(leg, refs);
        for (const [o, off] of points) up = Math.max(up, lift(t, leg, o.getWorldPosition(new THREE.Vector3()), off)); }
      lifted.set(arm.hand, { where, up }); }
    if (up * w < 1e-4) continue;
    const held = arm.hand.getWorldQuaternion(_q).clone(), shoulder = arm.upper.getWorldPosition(new THREE.Vector3()), at = palm(arm, new THREE.Vector3()), elbow = arm.lower.getWorldPosition(new THREE.Vector3()), goal = at.clone(); goal.y += up * w;
    armTo(arm, goal, 1, 0.99, body, elbow.sub(shoulder.add(at).multiplyScalar(0.5)));
    setWorldQuat(arm.hand, held); arm.upper.updateMatrixWorld(true);
  }
}
