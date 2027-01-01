// #11076: a hand on a round thing: a steering wheel's rim, an oar, a handlebar. The world's entry says where the thing is, how
// thick, and which way it runs there (round-thing.ts); the hand is laid across it, the palm's skin on it (`layRound`), and the
// fingers close until they touch it (`closeRound`). No kind is named, and a hand at a place with nothing round there is not
// touched. The hand's place is the world's; how it is turned about the thing is the page's, a listed stand-in
// (docs/architecture/people.md#stand-ins).

import * as THREE from 'three';
import { foldArm, type Arm } from './rig.ts';
import type { Round } from '../things/round-thing.ts';

/** Half a hand's thickness at the palm, and a finger's, m; how far toward the fingers from the palm's middle a bar lies, m. */
const PALM = 0.02, FINGER = 0.009, AHEAD = 0.02;
/** How far a wrist goes to the side, rad: past it the thing lies aslant across the palm. */
const ASIDE = Math.PI / 6;
/** How each joint of a finger, and of the thumb, turns as the hand closes (rad at 1). */
const CURL = [0.1, 1, 1.15, 0.7], THUMB = [0.15, 0.35, 0.45];
const V = () => new THREE.Vector3(), UP = V().set(0, 1, 0);

/** The hand's own axes in the wrist's frame: toward the fingers, out of the palm, and toward the thumb (the side of the first
 *  finger's knuckle, seen from the last): by a hand's build, which holds whatever pose the fingers were measured in. */
type Axes = { ahead: THREE.Vector3; out: THREE.Vector3; thumb: THREE.Vector3 };
export function axesOf(arm: Arm): Axes | null {
  if (arm.fingers.length !== 16 || arm.thumb.length !== 3) return null;
  const ahead = arm.palmLocal.clone().normalize(), knuckle = (f: number) => V().copy(arm.fingers[f + 1].position).applyQuaternion(arm.fingers[f].quaternion).add(arm.fingers[f].position);
  const thumb = knuckle(0).sub(knuckle(12)); thumb.addScaledVector(ahead, -thumb.dot(ahead)).normalize();
  return { ahead, thumb, out: V().crossVectors(ahead, thumb).multiplyScalar(arm.side) };
}

/** Lay the hand of `arm` across the round thing `on` (world m): the palm's skin on it, the thumb up or to the body's middle, the
 *  forearm straight on into the hand as far as the wrist goes. `inward`: from this arm to the middle of the body.
 *  Returns where the middle of the palm goes. */
export function layRound(arm: Arm, on: Round, maxExt: number, body: THREE.Object3D, inward: THREE.Vector3, pole?: THREE.Vector3): THREE.Vector3 | null {
  const own = axesOf(arm); if (!own) return null;
  const bar = V().set(...on.along).normalize(), at = V().set(...on.at); if (bar.dot(V().copy(UP).add(inward)) < 0) bar.negate();
  const local = new THREE.Matrix4().makeBasis(own.ahead, own.out, own.thumb).transpose(), turned = new THREE.Matrix4(), right = arm.side < 0;
  const q = new THREE.Quaternion(), out = V(), goal = V(), ahead = V(), a = V(), t = V(); let laid = false;
  // the forearm moves as the hand is turned about the thing: a few rounds bring the two together
  foldArm(arm, maxExt, body, pole, 4, (fore) => {
    const side = fore.dot(bar); laid = ahead.copy(fore).addScaledVector(bar, -side).lengthSq() >= 1e-4; if (!laid) return null;
    ahead.normalize(); if (right) out.crossVectors(bar, ahead); else out.crossVectors(ahead, bar);
    const over = Math.sign(side) * Math.max(0, Math.asin(Math.min(1, Math.abs(side))) - ASIDE), c = Math.cos(over), s = Math.sin(over);
    a.copy(ahead).multiplyScalar(c).addScaledVector(bar, s); t.copy(bar).multiplyScalar(c).addScaledVector(ahead, -s);
    q.setFromRotationMatrix(turned.makeBasis(a, out, t).multiply(local));
    goal.copy(at).addScaledVector(out, -(on.r + PALM)).addScaledVector(a, -AHEAD);
    return { q, goal };
  });
  return laid ? goal : null;
}

/** How far each finger of a hand, and its thumb, close until they touch a bar of radius `r` that lies in it, `slant` of `SLANT`
 *  aslant (from the thumb's side toward the fingers): worked out once for each arm, thickness and slant, for the hand lies about
 *  the thing the same way wherever that is. The fingers are as they were measured (`arm.rest`) while this is asked. */
const closed = new Map<string, number[]>(), builds = new Map<string, number>(), hands = new WeakMap<Arm, number>(), SLANT = Math.PI / 12;
function closeOf(arm: Arm, own: Axes, r: number, slant: number): number[] {
  // (by the hand's build, not by the arm: a body drawn off screen for a blend has arms of its own, new ones every picture)
  let hand = hands.get(arm);
  if (hand === undefined) { const build = [arm.side, ...arm.palmLocal, ...arm.rest.flatMap(({ o, q }) => [...o.position, ...q])].map((x) => (+x).toFixed(4)).join(); hands.set(arm, hand = builds.get(build) ?? builds.size); builds.set(build, hand); }
  const scale = V().setFromMatrixColumn(arm.hand.matrixWorld, 0).length() || 1, key = `${hand}|${scale.toFixed(3)}|${r}|${slant}`, had = closed.get(key); if (had) return had;
  const c = Math.cos(slant * SLANT), s = Math.sin(slant * SLANT);
  const across = own.ahead.clone().multiplyScalar(c).addScaledVector(own.thumb, -s), mid = arm.palmLocal.clone().addScaledVector(own.ahead, AHEAD / scale).addScaledVector(own.out, (r + PALM) / scale);
  // how far the bones of a chain are from the bar's middle line, seen along the bar, m
  const near = (chain: THREE.Object3D[], from: number) => {
    let d = Infinity; const o = V(), q = new THREE.Quaternion(), p = chain.map((j) => { o.add(V().copy(j.position).applyQuaternion(q)); q.multiply(j.quaternion); const u = V().copy(o).sub(mid).multiplyScalar(scale); return [u.dot(across), u.dot(own.out)]; }).slice(from);
    for (let i = 1; i < p.length; i++) { const [x, y] = p[i - 1], dx = p[i][0] - x, dy = p[i][1] - y, k = Math.max(0, Math.min(1, -(x * dx + y * dy) / (dx * dx + dy * dy || 1))); d = Math.min(d, Math.hypot(x + k * dx, y + k * dy)); }
    return d;
  };
  const now = arm.rest.map(({ o }) => o.quaternion.clone()); arm.rest.forEach(({ o, q }) => { if (o !== arm.hand) o.quaternion.copy(q); });
  const out = chainsOf(arm).map((chain, f) => { let k = 0; for (; k < 1.6; k += 0.04) { bend(arm, own, chain, f === 4, 0.04); if (near(chain, f === 4 ? 0 : 1) < r + FINGER) break; } return k; });
  arm.rest.forEach(({ o }, i) => o.quaternion.copy(now[i]));
  closed.set(key, out); return out;
}
const chainsOf = (arm: Arm) => [...[0, 1, 2, 3].map((f) => arm.fingers.slice(f * 4, f * 4 + 4)), arm.thumb];
/** Turn a chain's joints toward the palm: the fingers about the line of their knuckles, the thumb about the line of the hand. In
 *  the hand's own frame: nothing in the world is asked, and the joints' matrices are left to the caller. */
function bend(arm: Arm, own: Axes, chain: THREE.Object3D[], thumb: boolean, k: number) {
  const axis = thumb ? _axis.copy(own.ahead).multiplyScalar(arm.side) : _axis.crossVectors(own.ahead, own.out); _up.identity();
  chain.forEach((o, j) => { _own.setFromAxisAngle(axis, (thumb ? THUMB : CURL)[j] * k).multiply(_up).multiply(o.quaternion); o.quaternion.copy(_up.invert().multiply(_own)); _up.copy(_own); });
}
const _turn = new THREE.Matrix4(), _axis = V(), _up = new THREE.Quaternion(), _own = new THREE.Quaternion();
/** The fingers of a hand laid on the round thing `on` close about it, by `w`. */
export function closeRound(arm: Arm, on: Round, w: number) {
  const own = w > 0 ? axesOf(arm) : null; if (!own) return arm.hand.updateMatrixWorld(true); // (layRound leaves the fingers' matrices to this)
  const bar = V().set(...on.along).applyQuaternion(_own.setFromRotationMatrix(_turn.extractRotation(arm.hand.matrixWorld)).invert()); if (bar.dot(own.thumb) < 0) bar.negate();
  const slant = Math.max(-4, Math.min(4, Math.atan2(bar.dot(own.ahead), bar.dot(own.thumb)) / SLANT)), low = Math.floor(slant), a = closeOf(arm, own, on.r, low), b = closeOf(arm, own, on.r, low + 1);
  for (const { o, q } of arm.rest) if (o !== arm.hand) o.quaternion.copy(_own.copy(o.quaternion).slerp(q, w)); // (each write to a joint costs: one)
  chainsOf(arm).forEach((chain, f) => bend(arm, own, chain, f === 4, (a[f] + (b[f] - a[f]) * (slant - low)) * w));
  arm.hand.updateMatrixWorld(true);
}
