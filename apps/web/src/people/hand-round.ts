// #11076: a hand on a round thing: a steering wheel's rim, an oar, a handlebar. The world's entry says where the thing is, how
// thick, and which way it runs there (round-thing.ts); the hand is laid across it, the palm's skin on it (`layRound`), and the
// fingers close until they touch it (`closeRound`). No kind is named, and a hand at a place with nothing round there is not
// touched. The hand's place is the world's; how it is turned about the thing is the page's, a listed stand-in
// (docs/architecture/people.md#stand-ins).

import * as THREE from 'three';
import { armTo, setWorldQuat, turn, type Arm } from './rig.ts';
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
  const inHand = (o: THREE.Object3D) => arm.hand.worldToLocal(o.getWorldPosition(V())), ahead = arm.palmLocal.clone().normalize();
  const thumb = inHand(arm.fingers[1]).sub(inHand(arm.fingers[13])); thumb.addScaledVector(ahead, -thumb.dot(ahead)).normalize();
  return { ahead, thumb, out: V().crossVectors(ahead, thumb).multiplyScalar(arm.side) };
}

/** Lay the hand of `arm` across the round thing `on` (world m): the palm's skin on it, the thumb up or to the body's middle, the
 *  forearm straight on into the hand as far as the wrist goes. `inward`: from this arm to the middle of the body.
 *  Returns where the middle of the palm goes. */
export function layRound(arm: Arm, on: Round, maxExt: number, body: THREE.Object3D, inward: THREE.Vector3, pole?: THREE.Vector3): THREE.Vector3 | null {
  const own = axesOf(arm); if (!own) return null;
  const bar = V().set(...on.along).normalize(), at = V().set(...on.at); if (bar.dot(V().copy(UP).add(inward)) < 0) bar.negate();
  const local = new THREE.Matrix4().makeBasis(own.ahead, own.out, own.thumb).transpose(), right = arm.side < 0;
  const q = new THREE.Quaternion(), out = V(), goal = V();
  // the forearm moves as the hand is turned about the thing: a few rounds bring the two together
  for (let i = 0; i < 4; i++) {
    const fore = arm.hand.getWorldPosition(V()).sub(arm.lower.getWorldPosition(V())).normalize(), side = fore.dot(bar), ahead = fore.clone().addScaledVector(bar, -side);
    if (ahead.lengthSq() < 1e-4) return null;
    ahead.normalize(); if (right) out.crossVectors(bar, ahead); else out.crossVectors(ahead, bar);
    const over = Math.sign(side) * Math.max(0, Math.asin(Math.min(1, Math.abs(side))) - ASIDE), c = Math.cos(over), s = Math.sin(over);
    const a = ahead.clone().multiplyScalar(c).addScaledVector(bar, s), t = bar.clone().multiplyScalar(c).addScaledVector(ahead, -s);
    q.setFromRotationMatrix(new THREE.Matrix4().makeBasis(a, out, t).multiply(local));
    setWorldQuat(arm.hand, q); armTo(arm, goal.copy(at).addScaledVector(out, -(on.r + PALM)).addScaledVector(a, -AHEAD), 1, maxExt, body, pole); setWorldQuat(arm.hand, q);
  }
  return goal;
}

/** How far each finger of a hand, and its thumb, close until they touch a bar of radius `r` that lies in it, `slant` of `SLANT`
 *  aslant (from the thumb's side toward the fingers): worked out once for each arm, thickness and slant, for the hand lies about
 *  the thing the same way wherever that is. The fingers are as they were measured (`arm.rest`) while this is asked. */
const closed = new Map<string, number[]>(), hands = new WeakMap<Arm, string>(), SLANT = Math.PI / 12;
function closeOf(arm: Arm, own: Axes, r: number, slant: number): number[] {
  // (by the hand's build, not by the arm: a body drawn off screen for a blend has arms of its own, new ones every picture)
  let hand = hands.get(arm); if (hand === undefined) hands.set(arm, hand = [arm.side, ...arm.palmLocal, ...arm.rest.flatMap(({ o, q }) => [...o.position, ...q])].map((x) => (+x).toFixed(4)).join());
  const scale = arm.hand.getWorldScale(V()).x || 1, key = `${hand}|${scale.toFixed(3)}|${r}|${slant}`, had = closed.get(key); if (had) return had;
  const c = Math.cos(slant * SLANT), s = Math.sin(slant * SLANT);
  const across = own.ahead.clone().multiplyScalar(c).addScaledVector(own.thumb, -s), mid = arm.palmLocal.clone().addScaledVector(own.ahead, AHEAD / scale).addScaledVector(own.out, (r + PALM) / scale);
  // how far the bones of a chain are from the bar's middle line, seen along the bar, m
  const near = (chain: THREE.Object3D[]) => {
    let d = Infinity; const p = chain.map((o) => { const u = arm.hand.worldToLocal(o.getWorldPosition(V())).sub(mid).multiplyScalar(scale); return [u.dot(across), u.dot(own.out)]; });
    for (let i = 1; i < p.length; i++) { const [x, y] = p[i - 1], dx = p[i][0] - x, dy = p[i][1] - y, k = Math.max(0, Math.min(1, -(x * dx + y * dy) / (dx * dx + dy * dy || 1))); d = Math.min(d, Math.hypot(x + k * dx, y + k * dy)); }
    return d;
  };
  const now = arm.rest.map(({ o }) => o.quaternion.clone()); arm.rest.forEach(({ o, q }) => { if (o !== arm.hand) o.quaternion.copy(q); }); arm.hand.updateMatrixWorld(true);
  const out = chainsOf(arm).map((chain, f) => { let k = 0; for (; k < 1.6; k += 0.04) { bend(arm, own, chain, f === 4, 0.04); if (near(chain.slice(f === 4 ? 0 : 1)) < r + FINGER) break; } return k; });
  arm.rest.forEach(({ o }, i) => o.quaternion.copy(now[i])); arm.hand.updateMatrixWorld(true);
  closed.set(key, out); return out;
}
const chainsOf = (arm: Arm) => [...[0, 1, 2, 3].map((f) => arm.fingers.slice(f * 4, f * 4 + 4)), arm.thumb];
/** Turn a chain's joints toward the palm: the fingers about the line of their knuckles, the thumb about the line of the hand. */
function bend(arm: Arm, own: Axes, chain: THREE.Object3D[], thumb: boolean, k: number) {
  const axis = (thumb ? own.ahead.clone().multiplyScalar(arm.side) : V().crossVectors(own.ahead, own.out)).applyQuaternion(arm.hand.getWorldQuaternion(new THREE.Quaternion()));
  chain.forEach((o, j) => turn(o, axis, (thumb ? THUMB : CURL)[j] * k));
}
/** The fingers of a hand laid on the round thing `on` close about it, by `w`. */
export function closeRound(arm: Arm, on: Round, w: number) {
  const own = w > 0 ? axesOf(arm) : null; if (!own) return;
  const bar = V().set(...on.along).applyQuaternion(arm.hand.getWorldQuaternion(new THREE.Quaternion()).invert()); if (bar.dot(own.thumb) < 0) bar.negate();
  const slant = Math.max(-4, Math.min(4, Math.atan2(bar.dot(own.ahead), bar.dot(own.thumb)) / SLANT)), low = Math.floor(slant), a = closeOf(arm, own, on.r, low), b = closeOf(arm, own, on.r, low + 1);
  for (const { o, q } of arm.rest) if (o !== arm.hand) o.quaternion.slerp(q, w);
  arm.hand.updateMatrixWorld(true);
  chainsOf(arm).forEach((chain, f) => bend(arm, own, chain, f === 4, (a[f] + (b[f] - a[f]) * (slant - low)) * w));
}
