import * as THREE from 'three';
import { UP, armLen, armTo, clamp01, setWorldQuat, smooth, turn, type Arm, type Leg } from './rig.ts';

/** Stations along a thigh, hip to knee, and directions round it. */
const ALONG = 7, ROUND = 16;
/** How far off the skin the middle of a wrist, a knuckle and a fingertip is on a hand that lies on something, m; how many steps a hand is lifted at most, and how long one is. */
const WRIST = 0.04, KNUCKLE = 0.022, TIP = 0.01, STEPS = 20, STEP = 0.015;
/** #11419: from how far above the thigh a palm is laid down on it, all of the way and not at all, m; how far its skin is then off the cloth, m; and how a finger at rest is bent at its middle and its last joint, rad. */
const LAID = 0.09, OFF = 0.15, SKIN = 0.001, FOOT = 0.02, BENT = [0.35, 0.25];
type Refs = { mesh: THREE.SkinnedMesh; idx: readonly number[] }[];
/** A thigh as it is drawn, clothes and all, in its bone's own frame: the way to the knee, two ways across it, and how far the skin is from the bone, per station and direction. */
type Thigh = { axis: THREE.Vector3; long: number; across: [THREE.Vector3, THREE.Vector3]; far: Float32Array; most: number };
const thighs = new WeakMap<THREE.Object3D, Thigh>();
const _p = new THREE.Vector3(), _u = new THREE.Vector3(), _q = new THREE.Quaternion(), _s = new THREE.Vector3();

function thighOf(leg: Leg, refs: Refs): Thigh {
  const known = thighs.get(leg.upper); if (known) return known;
  leg.upper.updateWorldMatrix(true, true);
  // (as the body was modelled, so it is the same whenever it is first asked for)
  const bind = refs.map(({ mesh: { skeleton: { bones, boneInverses } } }) => [bones.indexOf(leg.upper as THREE.Bone), bones.indexOf(leg.lower as THREE.Bone)].map((i) => boneInverses[i])).find(([a, b]) => a && b);
  const axis = bind ? new THREE.Vector3().setFromMatrixPosition(bind[1].clone().invert()).applyMatrix4(bind[0]) : leg.upper.worldToLocal(leg.lower.getWorldPosition(new THREE.Vector3())), long = axis.length(); axis.normalize();
  const one = new THREE.Vector3(Math.abs(axis.x) < 0.7 ? 1 : 0, Math.abs(axis.x) < 0.7 ? 0 : 1, 0); one.addScaledVector(axis, -one.dot(axis)).normalize();
  const t: Thigh = { axis, long, across: [one, new THREE.Vector3().crossVectors(axis, one)], far: new Float32Array(ALONG * ROUND), most: 0 };
  const own = (b: THREE.Object3D | null) => { while (b && b !== leg.upper) { if (b === leg.lower) return false; b = b.parent; } return !!b; };
  for (const { mesh, idx } of refs) {
    const { position, skinIndex, skinWeight } = mesh.geometry.attributes, { bones, boneInverses } = mesh.skeleton, whole = bones.indexOf(leg.upper as THREE.Bone);
    for (const i of idx) {
      let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j;
      const b = skinIndex.getComponent(i, k); if (!own(bones[b])) continue;
      _p.fromBufferAttribute(position, i).applyMatrix4(mesh.bindMatrix).applyMatrix4(boneInverses[whole < 0 ? b : whole]); if (whole < 0) leg.upper.worldToLocal(bones[b].localToWorld(_p));
      const [n, w, d] = cell(t, _p), a = Math.round(n), r = Math.round(w) % ROUND, c = a * ROUND + r; if (a >= 0 && a < ALONG && d > t.far[c]) t.far[c] = d;
    }
  }
  // a direction with no corner of the skin in it has what its neighbours have
  for (let a = 0; a < ALONG; a++) for (let pass = 0; pass < ROUND / 2; pass++) { const row = t.far.slice(a * ROUND, (a + 1) * ROUND); row.forEach((d, r) => { if (!d) t.far[a * ROUND + r] = Math.max(row[(r + 1) % ROUND], row[(r + ROUND - 1) % ROUND]) * 0.97; }); }
  // and a station with none at all lies between the two next to it that have some
  const has = Array.from({ length: ALONG }, (_, a) => t.far[a * ROUND] > 0), some = has.flatMap((h, a) => h ? [a] : []);
  has.forEach((h, a) => { if (h || !some.length) return; const lo = some.filter((n) => n < a).at(-1) ?? some[0], hi = some.find((n) => n > a) ?? some.at(-1)!, k = hi > lo ? (a - lo) / (hi - lo) : 0;
    for (let r = 0; r < ROUND; r++) t.far[a * ROUND + r] = t.far[lo * ROUND + r] * (1 - k) + t.far[hi * ROUND + r] * k; });
  t.most = Math.max(...t.far); thighs.set(leg.upper, t); return t;
}
/** Where a point in the bone's frame is: its station and its direction, both with their fraction, and how far from the bone. */
function cell(t: Thigh, p: THREE.Vector3): [number, number, number] {
  const n = p.dot(t.axis), x = p.dot(t.across[0]), y = p.dot(t.across[1]);
  return [n / t.long * (ALONG - 1), (Math.atan2(y, x) / (2 * Math.PI) + 1) % 1 * ROUND, Math.hypot(x, y)];
}
/** How deep `p` (the bone's frame) is under the skin grown by `off`; the thigh ends within `end` stations past the hip and the knee. */
function deep(t: Thigh, p: THREE.Vector3, off: number, end = 0.5): number {
  const n = p.dot(t.axis) / t.long * (ALONG - 1); if (n < -end || n > ALONG - 1 + end) return -1;
  const u = p.dot(t.across[0]), v = p.dot(t.across[1]), d = Math.sqrt(u * u + v * v), w = (Math.atan2(v, u) / (2 * Math.PI) + 1) % 1 * ROUND;
  const a = Math.max(0, Math.min(ALONG - 1.001, n)), i = Math.floor(a), r = Math.floor(w) % ROUND, s = (r + 1) % ROUND, x = a - i, y = w - Math.floor(w), far = t.far, k = i * ROUND, l = k + ROUND;
  return ((far[k + r] * (1 - y) + far[k + s] * y) * (1 - x) + (far[l + r] * (1 - y) + far[l + s] * y) * x + off) * clamp01((n + end) / end) * clamp01((ALONG - 1 + end - n) / end) - d;
}
/** How far up `p` (the world) must go to be out of the thigh, m. */
function lift({ t, into, size }: Lap, p: THREE.Vector3, off: number): number {
  _p.copy(p).applyMatrix4(into); _u.set(0, 1, 0).transformDirection(into).multiplyScalar(1 / size);
  const at = new THREE.Vector3(), inside = (up: number) => deep(t, at.copy(_p).addScaledVector(_u, up), off / size) > 0;
  // (only where the way up is as near to the bone as the skin is anywhere)
  const along = _u.dot(t.axis), here = _p.dot(t.axis), a = _u.lengthSq() - along * along, b = _p.dot(_u) - here * along, c = _p.lengthSq() - here * here - (t.most + off / size) ** 2, root = b * b - a * c;
  if (a < 1e-9 || root < 0) return 0;
  const first = Math.max(0, Math.ceil((-b - Math.sqrt(root)) / a / STEP)), last = Math.min(STEPS, Math.floor((-b + Math.sqrt(root)) / a / STEP));
  let hi = 0; for (let n = last; n >= first; n--) if (inside(n * STEP)) { hi = (n + 1) * STEP; break; }
  if (!hi) return 0;
  let lo = hi - STEP; for (let k = 0; k < 6; k++) { const mid = (lo + hi) / 2; if (inside(mid)) lo = mid; else hi = mid; }
  return hi;
}

/** A thigh as it lies in this picture: the way out of its bone's frame and into it, and the bone's size. */
type Lap = { t: Thigh; from: THREE.Matrix4; into: THREE.Matrix4; size: number };
const _at = new THREE.Vector3(), _w = new THREE.Vector3();
/** How far `p` (the world) is over the skin of a thigh, m (one that goes straight on past the hip and the knee, so a palm there has the same way down as one before it; with `end`, as `deep` has it), and with `out` the way straight off it there (over a palm's width, so no fold of the cloth turns a hand). */
function over({ t, from, into, size }: Lap, p: THREE.Vector3, out?: THREE.Vector3, end = 1e6): number {
  const at = _at.copy(p).applyMatrix4(into), d = -deep(t, at, 0, end);
  if (out) {
    const h = 0.03 / size, way = (x: THREE.Vector3) => deep(t, _w.copy(at).addScaledVector(x, -h), 0, 1e6) - deep(t, _w.copy(at).addScaledVector(x, h), 0, 1e6);
    out.set(0, 0, 0).addScaledVector(t.axis, way(t.axis)).addScaledVector(t.across[0], way(t.across[0])).addScaledVector(t.across[1], way(t.across[1])).normalize().transformDirection(from);
  }
  return d * size;
}

/** The skin a hand lies on: the lowest points of the palm in the wrist's frame, one for each of PADS by PADS fields, and how thick each finger is under its joints 2 to 4, m. */
type Hand = { pads: THREE.Vector3[]; finger: number[] };
const PADS = 4;
const hands = new WeakMap<THREE.Object3D, Hand>();
function handOf(arm: Arm, refs: Refs | undefined): Hand | undefined {
  const known = hands.get(arm.hand); if (known) return known;
  // All as the body was modelled (its bind pose), so it is the same whatever the hand does as it is first asked for.
  const bind = new Map<THREE.Object3D, THREE.Matrix4>(); for (const { mesh } of refs ?? []) mesh.skeleton.bones.forEach((b, i) => { if (!bind.has(b)) bind.set(b, mesh.skeleton.boneInverses[i].clone().invert()); });
  if (![arm.hand, ...arm.fingers].every((o) => bind.has(o))) return undefined;
  const world = (o: THREE.Object3D) => new THREE.Vector3().setFromMatrixPosition(bind.get(o)!), size = Math.round(arm.hand.getWorldScale(_s).y / new THREE.Vector3().setFromMatrixScale(bind.get(arm.hand)!).y * 1e6) / 1e6, own = bind.get(arm.hand)!.clone().invert();
  const side = new THREE.Vector3().copy(arm.curlAxis!).transformDirection(bind.get(arm.hand)!), [wrist, first, last] = [arm.hand, arm.fingers[1], arm.fingers[13]].map(world), long = first.distanceTo(wrist), ahead = first.clone().add(last).multiplyScalar(0.5).sub(wrist).normalize();
  const down = new THREE.Vector3().crossVectors(first.clone().sub(wrist), last.clone().sub(wrist)).normalize(); if (down.dot(new THREE.Vector3().crossVectors(side, ahead)) < 0) down.negate();
  // each bone's origin and the way its skin is measured from there: a finger's straight off it, toward the palm
  const from = new Map<THREE.Object3D, [THREE.Vector3, THREE.Vector3, number]>([arm.hand, ...[0, 4, 8, 12].map((j) => arm.fingers[j])].map((o) => [o, [wrist, down, -1]]));
  arm.fingers.forEach((o, j) => { if (j % 4) { const a = world(j % 4 < 3 ? o : arm.fingers[j - 1]), b = world(j % 4 < 3 ? arm.fingers[j + 1] : o); from.set(o, [world(o), new THREE.Vector3().crossVectors(side, b.sub(a)).normalize(), j]); } });
  const h: Hand = { pads: [], finger: new Array(16).fill(0) }, low = new Map<number, number>(), at = new THREE.Vector3();
  for (const { mesh, idx } of refs ?? []) {
    const { position, skinIndex, skinWeight } = mesh.geometry.attributes, { bones } = mesh.skeleton;
    for (const i of idx) {
      let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j;
      const m = from.get(bones[skinIndex.getComponent(i, k)]); if (!m) continue;
      const d = _p.copy(at.fromBufferAttribute(position, i).applyMatrix4(mesh.bindMatrix)).sub(m[0]).dot(m[1]);
      if (m[2] >= 0) { h.finger[m[2]] = Math.max(h.finger[m[2]], d * size); continue; }
      const field = (x: number) => Math.max(0, Math.min(PADS - 1, Math.floor(x * PADS))), c = field(_p.copy(at).sub(wrist).dot(ahead) / long) * PADS + field(_p.copy(at).sub(wrist).dot(side) / long + 0.5);
      if (d > (low.get(c) ?? 0)) { low.set(c, d); h.pads[c] = at.clone().applyMatrix4(own); }
    }
  }
  h.pads = h.pads.filter(Boolean); h.finger = h.finger.map((d) => d || 0.01); hands.set(arm.hand, h); return h;
}

/** Where a joint is, as it was worked out last, and how it is turned: nothing over it is worked out again. */
const world = (o: THREE.Object3D) => new THREE.Vector3().setFromMatrixPosition(o.matrixWorld);
const turned = (o: THREE.Object3D) => { const q = new THREE.Quaternion(); o.matrixWorld.decompose(_p, q, _s); return q; };
const palmAt = (arm: Arm) => arm.palmLocal.clone().applyMatrix4(arm.hand.matrixWorld);
/** Turns a joint of the hand about `axis` (the world), the hand itself being turned as `hand`; where its joints are then is worked out by whoever asks. */
function turnIn(arm: Arm, hand: THREE.Quaternion, bone: THREE.Object3D, axis: THREE.Vector3, angle: number) {
  const on = new THREE.Quaternion(); for (let o = bone.parent; o && o !== arm.hand; o = o.parent) on.premultiply(o.quaternion);
  bone.quaternion.premultiply(_q.setFromAxisAngle(_u.copy(axis).applyQuaternion(on.premultiply(hand).invert()), angle));
}

/** #11419: a hand near the thigh lies down on it, by the share `w`: the palm turned to the skin and on it, each finger bent at rest and let down from its knuckle until it touches. */
function layDown(arm: Arm, skin: Refs | undefined, on: Lap[], w: number, body: THREE.Object3D) {
  if (!arm.curlAxis || arm.fingers.length < 16 || !on.length) return;
  const thick = handOf(arm, skin); if (!thick) return;
  const at = palmAt(arm), [lap, d] = on.map((o) => [o, over(o, at)] as const).reduce((a, b) => b[1] < a[1] ? b : a);
  const n = cell(lap.t, at.clone().applyMatrix4(lap.into))[0];
  const k = w * (1 - smooth((d - LAID) / (OFF - LAID))) * (1 - smooth(Math.max(-n, n - (ALONG - 1)))); if (k < 1e-3) return; // (a palm past the hip or the knee is on no thigh)
  // The wrist and the knuckles of the first and the last finger are three feet it stands on: set down one after the other, then up or down until the skin of the palm just lies on the thigh.
  const held = turned(arm.hand), back = held.clone().invert();
  const feet = [arm.hand, arm.fingers[1], arm.fingers[13]].map((o) => ({ p: world(o).sub(at).applyQuaternion(back), off: FOOT }));
  const laid = held.clone(), goal = at.clone(), off = new THREE.Vector3(), p = new THREE.Vector3(), q = new THREE.Quaternion(), m = new THREE.Matrix4();
  const stands = ([wrist, first, last]: THREE.Vector3[]) => { const ahead = first.clone().add(last).multiplyScalar(0.5).sub(wrist).normalize(), up = new THREE.Vector3().crossVectors(first.clone().sub(last), ahead).normalize(); return new THREE.Quaternion().setFromRotationMatrix(m.makeBasis(up, ahead, new THREE.Vector3().crossVectors(up, ahead))); };
  const own = stands(feet.map((f) => f.p)).invert();
  for (let turns = 0; turns < 4; turns++) {
    const now = feet.map((f) => f.p.clone().applyQuaternion(laid).add(goal)), down = now.map((x, i) => { const d = over(lap, x, off); return x.clone().addScaledVector(off, feet[i].off - d); });
    laid.multiplyQuaternions(stands(down), own); goal.set(0, 0, 0); down.forEach((x, i) => goal.add(x).sub(p.copy(feet[i].p).applyQuaternion(laid))); goal.multiplyScalar(1 / 3);
  }
  const size = new THREE.Vector3().setFromMatrixScale(arm.hand.matrixWorld);
  let deepest = -FOOT; for (const x of thick.pads) deepest = Math.max(deepest, 0.006 - over(lap, p.copy(x).sub(arm.palmLocal).multiply(size).applyQuaternion(laid).add(goal)));
  over(lap, goal, off); goal.addScaledVector(off, deepest);
  const hand = held.clone().slerp(laid, k); goal.lerpVectors(at, goal, k);
  const shoulder = world(arm.upper), pole = world(arm.lower).sub(shoulder.clone().add(at).multiplyScalar(0.5));
  // (the arm brings the palm there as the hand is held now, so the hand is turned first, and once more after it)
  fingersRide(arm.hand, () => { for (let turns = 0; turns < 2; turns++) { setWorldQuat(arm.hand, hand); armTo(arm, goal, 1, 0.99, body, pole); } setWorldQuat(arm.hand, hand); });
  arm.upper.updateMatrixWorld(true);
  const axis = new THREE.Vector3().copy(arm.curlAxis).applyQuaternion(hand);
  // One chain is let down from its first joint until it touches: its points as they are now are turned about that joint, and the bones moved once.
  const letDown = (root: THREE.Object3D, chain: THREE.Vector3[], thick: number[], axis: THREE.Vector3, lo: number, hi: number) => {
    const a = world(root), points = chain; points.push(points[1].clone().addScaledVector(points[1].clone().sub(points[0]), 0.7)); for (const x of points) x.sub(a);
    const clear = (angle: number) => { q.setFromAxisAngle(axis, angle); return points.every((x, n) => over(lap, p.copy(x).applyQuaternion(q).add(a), undefined, 0.75) > SKIN + thick[n]); };
    for (let n = 0; n < 8; n++) { const mid = (lo + hi) / 2; if (clear(mid)) lo = mid; else hi = mid; }
    turnIn(arm, hand, root, axis, lo * k);
  };
  for (let f = 0; f < 4; f++) {
    const [knuckle, middle, last] = [1, 2, 3].map((j) => arm.fingers[f * 4 + j]), r = [1, 2, 3].map((j) => thick.finger[f * 4 + j]);
    // (the bend of the middle joint takes the last one with it)
    const m = world(middle), end = world(last).sub(m).applyAxisAngle(axis, BENT[0] * k).add(m);
    turnIn(arm, hand, last, axis, BENT[1] * k); turnIn(arm, hand, middle, axis, BENT[0] * k);
    letDown(knuckle, [m, end], [Math.max(r[0], r[1]), Math.max(r[1], r[2]), r[2]], axis, -0.6, 0.9);
  }
  if (arm.thumb.length === 3) { const to = world(arm.thumb[2]).sub(world(arm.thumb[0])).cross(p.copy(off).negate()); if (to.lengthSq() > 1e-6) letDown(arm.thumb[0], [world(arm.thumb[1]), world(arm.thumb[2])], [0.012, 0.01, 0.008], to.normalize(), -0.5, 0.6); }
  arm.hand.updateMatrixWorld(true);
}
/** #11419: a hand's length, m, and how much of the picture's height it is where its fingers can be told apart, and where they no longer can (20 and 14 lines of 1080). */
const HAND = 0.19, TOLD = 0.0185, LOST = 0.013;
/** By how much the hands of a body at `at` are laid down for who looks (0 to 1): a hand too small to see its fingers, or `out` of the view, keeps the seat clip's. A close lens far off counts as near. */
export function handsShown(view: { eye: THREE.Vector3; frustum: THREE.Frustum }, at: THREE.Vector3, out: boolean): number {
  if (out) return 0;
  const [low, high] = [view.frustum.planes[2].normal, view.frustum.planes[3].normal], half = (Math.PI - Math.acos(Math.max(-1, Math.min(1, low.dot(high))))) / 2; // (the angle between the picture's lower and upper edge)
  return smooth((HAND / Math.max(1e-6, 2 * at.distanceTo(view.eye) * Math.tan(half)) - LOST) / (TOLD - LOST));
}
/** Moves the arm while its fingers only ride along: they are left where they were until it is there, not worked out at each step. (Where a finger
 *  is may be asked meanwhile: that goes up from it.) */
function fingersRide(hand: THREE.Object3D, move: () => void) {
  const { children } = hand; hand.children = [];
  try { move(); } finally { hand.children = children; }
}
/** Moves the arm that hangs on `upper` while nothing over its shoulder moves: the shoulder stands for the whole body meanwhile,
 *  so asking where a finger is does not work the body out again, joint by joint. The numbers are the same. */
function alone(upper: THREE.Object3D, move: () => void) {
  const on = upper.parent!, { parent, matrixAutoUpdate } = on; on.updateWorldMatrix(true, false); const own = on.matrix.clone();
  on.parent = null; on.matrixAutoUpdate = false; on.matrix.copy(on.matrixWorld);
  try { move(); } finally { on.parent = parent; on.matrixAutoUpdate = matrixAutoUpdate; on.matrix.copy(own); }
}
/** The thighs as they lie now. */
const lapsOf = (legs: readonly Leg[], skin: ReadonlyMap<number, Refs>): Lap[] => legs.flatMap((leg) => { const refs = skin.get(leg.side); if (!refs) return []; const t = thighOf(leg, refs); leg.upper.updateWorldMatrix(true, false); return [{ t, from: leg.upper.matrixWorld, into: leg.upper.matrixWorld.clone().invert(), size: leg.upper.getWorldScale(new THREE.Vector3()).y || 1 }]; });
/** #11395: a hand that rests on a lap lies on the thigh as this body has it, not in it: the seat's clip knows one thickness. Lifts each arm by what it
 *  is under the skin, by the share `w`, and keeps the way the hand and the elbow point. A hand that is clear already stays where it is. Every joint's
 *  place in the world is worked out already as this is called. */
export function handsOnLap(arms: readonly Arm[], legs: readonly Leg[], skin: ReadonlyMap<number, Refs> | undefined, w: number, body: THREE.Object3D, hand?: ReadonlyMap<number, Refs>, idle = (_: Arm) => 1) {
  if (!skin || w <= 0) return;
  const on = lapsOf(legs, skin);
  for (const arm of arms) alone(arm.upper, () => {
    // (four joints a finger: the first, the middle and the last finger, where they leave the hand and at their ends)
    const points = ([[arm.hand, WRIST], ...[1, 5, 13].map((n) => [arm.fingers[n], KNUCKLE]), ...[3, 7, 15].map((n) => [arm.fingers[n], TIP])] as [THREE.Object3D | undefined, number][]).flatMap(([o, off]) => o ? [[world(o), off] as const] : []);
    let up = 0; for (const lap of on) for (const [p, off] of points) up = Math.max(up, lift(lap, p, off));
    if (up * w >= 1e-4) {
      const held = turned(arm.hand), shoulder = world(arm.upper), at = palmAt(arm), elbow = world(arm.lower), goal = at.clone(); goal.y += up * w;
      fingersRide(arm.hand, () => { armTo(arm, goal, 1, 0.99, body, elbow.sub(shoulder.add(at).multiplyScalar(0.5))); setWorldQuat(arm.hand, held); });
      arm.upper.updateMatrixWorld(true);
    }
    layDown(arm, hand?.get(arm.side), on, w * idle(arm), body);
  });
}

/** Turns the palm to what it is laid on (`off`: straight off that), by the share `k`: half in the forearm, half at the wrist. A hanging hand has it at the
 *  leg's side; laid down as it was found, the hand lay on its back. A hand turns inward only, so the way round is always that one: the shorter one
 *  changed sides as a hand left the thigh to wave, and the hand jumped. It starts once the arm is on its way, and is done before the arm is there. */
function palmDown(arm: Arm, off: THREE.Vector3, share: number) {
  const k = smooth((share - 0.05) / 0.55); if (!arm.curlAxis || k <= 0) return;
  const along = world(arm.hand).sub(world(arm.lower)).normalize(), faces = new THREE.Vector3().crossVectors(arm.curlAxis, arm.palmLocal).applyQuaternion(turned(arm.hand)).projectOnPlane(along), to = off.clone().negate().projectOnPlane(along);
  if (faces.lengthSq() < 1e-8 || to.lengthSq() < 1e-4) return;
  let inward = Math.atan2(new THREE.Vector3().crossVectors(faces, to).dot(along), faces.dot(to)) * arm.side; if (inward < -1.4) inward += 2 * Math.PI; // (-80 to 280 degrees: no hand crosses that seam while the turn counts)
  const angle = inward * arm.side;
  turn(arm.lower, along, angle * k / 2); turn(arm.hand, along, angle * k / 2); arm.upper.updateMatrixWorld(true);
}

/** How far along its thigh a hand lies at most, of the way to the knee: on the one that stands up before it, on the one it kneels on; how thick a thigh is there, about, m at 1.75 m; and how far round it a hand goes on its way, m. */
const REST = { up: 0.8, down: 0.5 }, THICK = 0.085, ROUND_IT = 0.2;
/** Brings each arm over its own thigh, by the share `w` of each; and lays the hand down on it; `ahead`: the way it faces. (Never lifted off it as in a lap: a thigh that stands has no way up out of it.) */
export function kneelingHands(arms: readonly Arm[], legs: readonly Leg[], skin: ReadonlyMap<number, Refs> | undefined, hand: ReadonlyMap<number, Refs> | undefined, ahead: THREE.Vector3, tall: number, body: THREE.Object3D, w: (arm: Arm) => number): void {
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()), on = skin ? lapsOf(legs, skin) : [];
  for (const arm of arms) {
    const k = w(arm), leg = legs.find((l) => l.side === arm.side); if (!(k > 1e-3) || !leg) continue;
    const hip = at(leg.upper), knee = at(leg.lower), along = knee.clone().sub(hip).normalize(), shoulder = at(arm.upper), long = armLen(arm);
    // off the thigh: up where it lies, ahead where it stands
    const off = ahead.clone().addScaledVector(UP, 1.5).addScaledVector(along, -ahead.dot(along) - 1.5 * UP.dot(along)).normalize(), lies = 1 + Math.min(0, along.y), goal = new THREE.Vector3();
    // as far along it as the arm reaches
    const spot = (n: number) => goal.copy(hip).lerp(knee, n).addScaledVector(off, THICK * tall).distanceTo(shoulder) < 0.94 * long;
    let near = 0.2, far = REST.down + (REST.up - REST.down) * lies; if (!spot(far)) { for (let n = 0; n < 8; n++) { const mid = (near + far) / 2; if (spot(mid)) near = mid; else far = mid; } spot(near); }
    const out = new THREE.Vector3().crossVectors(UP, ahead).multiplyScalar(arm.side > 0 ? 1 : -1);
    goal.addScaledVector(off, ROUND_IT * (1 - k)); // (over the thigh, not through it)
    armTo(arm, goal, k, 0.97, body, out.multiplyScalar(0.7).addScaledVector(ahead, -1).addScaledVector(UP, -0.2));
    arm.upper.updateMatrixWorld(true); palmDown(arm, off, k); layDown(arm, hand?.get(arm.side), on, k, body);
  }
}
