// #6812: a body in a thing's slot is drawn in that thing's drawn frame. The world places the body at the slot of the thing
// where the world has the thing; the page then draws the thing moved by its own animation (a moored boat's bob, roll,
// pitch, surge and swing, gen-mesh/motion.ts). The move from where the thing rests to where it is drawn is the same move
// for whoever is in its slots, so the body goes with it and the thing never rocks through its rider. One rule for every
// thing, read from the take's `seatIn` (the thing whose slot holds the body): no kind is named, and the body gets no
// movement of its own (it is the world's place, moved as the thing's drawing moves).
import * as THREE from 'three';
import { lowestOf } from '../../../../mars/viewer/app/engine-view/lowest-point.ts';
import { ankleLocal, legTo, legsOf, type Leg } from '../../../../mars/viewer/app/engine-view/rig.ts';

/** The move that takes a thing from `rest` (its world-placed transform) to `drawn` (after its animation): drawn · rest⁻¹. */
export function drawnMove(rest: THREE.Matrix4, drawn: THREE.Matrix4, out = new THREE.Matrix4()): THREE.Matrix4 {
  return out.copy(rest).invert().premultiply(drawn);
}

const I = new THREE.Matrix4().elements;
/** Whether `m` moves nothing (each entry within 1e-4 of the identity's: 0.1 mm, 0.1 mrad): a thing drawn where it rests. */
export function still(m: THREE.Matrix4): boolean {
  return m.elements.every((x, i) => Math.abs(x - I[i]) < 1e-4);
}

const world = new THREE.Matrix4(), parentInv = new THREE.Matrix4(), scale = new THREE.Vector3();

/** The move of a body that goes with its thing's drawing. `floor`: the height, world m, of the ground its feet stay on (`bodyMove`). */
export type BodyMove = THREE.Matrix4 & { floor?: number };

/** Draw `holder` (a body's drawn root, posed at its world place) moved by `move`, in world coordinates. */
export function carry(holder: THREE.Object3D, move: BodyMove): void {
  const feet = move.floor === undefined ? null : feetOf(holder);
  holder.updateWorldMatrix(true, !!feet);
  const flat = feet?.map((f) => f.leg.foot.getWorldQuaternion(new THREE.Quaternion()));
  world.copy(holder.matrixWorld).premultiply(move);
  if (holder.parent) world.premultiply(parentInv.copy(holder.parent.matrixWorld).invert());
  world.decompose(holder.position, holder.quaternion, scale);
  holder.updateMatrixWorld(true);
  feet?.forEach((f, i) => keepUp(holder, f, move.floor!, flat![i]));
}

/** A leg with the skin of its foot: the points that hang most on the foot's bone. */
type Foot = { leg: Leg; skin: [THREE.SkinnedMesh, number[]][] };
const known = new WeakMap<THREE.Object3D, Foot[]>();
/** The feet of a drawn body, looked for once. None for a body that has no such legs. (`bodyDraw`: the one draw of a body whose
 *  parts are measured, body-merge.ts.) */
function feetOf(holder: THREE.Object3D): Foot[] {
  let feet = known.get(holder);
  if (!feet) known.set(holder, feet = legsOf({ model: holder } as unknown as Parameters<typeof legsOf>[0]).map((leg) => {
    const skin: Foot['skin'] = [];
    holder.traverse((o) => {
      const m = o as THREE.SkinnedMesh, bone = m.isSkinnedMesh && !m.userData.bodyDraw ? m.skeleton.bones.indexOf(leg.foot as THREE.Bone) : -1, { skinIndex, skinWeight } = m.geometry?.attributes ?? {};
      if (bone < 0 || !skinIndex || !skinWeight) return;
      const points: number[] = [];
      for (let i = 0; i < skinIndex.count; i++) { let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j; if (skinIndex.getComponent(i, k) === bone) points.push(i); }
      if (points.length) skin.push([m, points]);
    });
    return { leg, skin };
  }).filter((f) => f.skin.length));
  return feet;
}

/** How far a foot has to come up until it is wholly held by the ground: flat as it was, the shin swung out, m. */
const HELD_AT = .12;
/** A foot that `carry` has put under the ground stands on it instead, `flat` as it was before: the shin swings out ahead about
 *  the knee, which stays where it is with the thigh and the hands on it, as with anybody on a low seat. A foot over the ground
 *  is left alone, so nothing jumps. */
function keepUp(holder: THREE.Object3D, { leg, skin }: Foot, floor: number, flat: THREE.Quaternion): void {
  const under = () => floor + .003 - Math.min(...skin.map(([m, points]) => lowestOf(m, points))), up = under();
  if (!(up > 0)) return;
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
  const held = ease(up / HELD_AT), hip = at(leg.upper), knee = at(leg.lower), ankle = at(leg.foot), goal = ankle.clone(), end = ankleLocal(leg);
  const ahead = new THREE.Vector3(1, 0, 0).transformDirection(holder.matrixWorld).setY(0).normalize(), shin = ankle.clone().sub(knee), out = shin.dot(ahead);
  const long = shin.lengthSq(), aside = shin.lengthSq() - shin.y ** 2 - out ** 2, pole = knee.clone().sub(hip.add(ankle).multiplyScalar(.5)).addScaledVector(ahead, .01);
  const turned = leg.foot.getWorldQuaternion(new THREE.Quaternion()).slerp(flat, held);
  // (turned flat again its lowest point is another one: a second look puts that on the ground)
  for (let more = up, n = 0; n < 2 && Math.abs(more) > 1e-3; n++, more = under()) {
    goal.y += more;
    const swung = Math.sqrt(Math.max(0, long - (knee.y - goal.y) ** 2 - aside)), by = (swung - out) * held;
    goal.x = ankle.x + ahead.x * by; goal.z = ankle.z + ahead.z * by;
    legTo(leg, end, goal, pole, .999, turned);
  }
}

/** A point (a body's sampled ground point, metres) moved by `move`, in place. */
export function carryPoint(p: number[], move: THREE.Matrix4): void {
  const v = new THREE.Vector3(p[0], p[1], p[2]).applyMatrix4(move);
  p[0] = v.x; p[1] = v.y; p[2] = v.z;
}

const ease = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
/** How long a body goes on into its thing's motion, or out of it, when its sitting down or getting up is broken off, µs. */
const BROKEN_OFF = 300_000;
type SeatMoveState = { kind?: string; start: number; contact: number; cut?: number; in?: string; at?: readonly number[]; up?: number };
/** #11149: the thing a body is in at world time `us`, its seat's point there as built (world m), and how far the body goes along
 *  with that thing's own motion, 0 to 1: all the way while it is in its place; from the start of sitting down to its contact it
 *  comes into it, from the start of getting up to its contact it comes out of it, so neither end is a jump. One broken off runs
 *  out from where it is: back into the seat it is still in, or off. Read from the take's state alone: a replay and a page opened
 *  late have the same. Null, and nothing made, for a body in no thing. */
export function rideOf(state: Readonly<Record<string, unknown>> | undefined, p: readonly number[], us: number): { thing: string; at: [number, number, number]; goes: number } | null {
  const inside = state?.seatIn, m = state?.seatMove as SeatMoveState | null | undefined, seated = typeof inside === 'string';
  if (!seated && !m?.in) return null;
  // (whoever moves over to another place of what they sit in is seated all the while, #7265: no way in)
  if (m?.in && m.at && us >= m.start && !(seated && m.kind !== 'rise')) {
    const share = (t: number) => { const k = ease((t - m.start) / Math.max(1, m.contact - m.start)); return m.kind === 'rise' ? 1 - k : k; };
    let goes: number | undefined;
    if (m.cut !== undefined && m.cut < m.contact) { if (us < m.cut + BROKEN_OFF) { const from = share(m.cut); goes = from + ((seated ? 1 : 0) - from) * ease((us - m.cut) / BROKEN_OFF); } }
    // (the sample that hands the body over may come a tick after the contact, takes.ts)
    else if (us < m.contact + 100_000) goes = share(us);
    if (goes !== undefined) {
      if (goes <= 0) return null;
      // a body still in the seat is where the seat now is, wherever its thing has gone since
      return { thing: m.in, at: seated && m.kind === 'rise' ? [p[0], p[1] + (m.up ?? 0), p[2]] : [m.at[0], m.at[1], m.at[2]], goes };
    }
  }
  return seated ? { thing: inside, at: [p[0], p[1] + (typeof state!.seatHeight === 'number' ? state!.seatHeight : 0), p[2]], goes: 1 } : null;
}

/** The move of a body in a thing (`rideOf`), from the thing's `drawn` move at its seat (`drawnMoveAt`). Where that is the move of
 *  one part of a thing (it is not `whole`, `drawnMoveOf`: a see-saw's plank), the thing's own foot stays on the ground and so do
 *  the body's feet: they do not go under it, at height `ground`, however low the part goes. Not where the seat itself is under it. */
export function bodyMove(drawn: THREE.Matrix4, ride: { at: readonly number[]; goes: number }, whole: THREE.Matrix4 | null, ground: number | undefined): BodyMove {
  const m: BodyMove = partMove(drawn, ride.at, ride.goes).clone();
  if (drawn !== whole && ground !== undefined && seat.set(ride.at[0], ride.at[1], ride.at[2]).applyMatrix4(m).y > ground) m.floor = ground;
  return m;
}

const part = new THREE.Matrix4(), unturned = new THREE.Quaternion(), turn = new THREE.Quaternion(), shift = new THREE.Vector3(), whole = new THREE.Vector3(), seat = new THREE.Vector3(), moved = new THREE.Vector3();
/** `move`, `goes` (0 to 1) of the way, for a body whose seat is at `at`: that point goes so far along, and the body turns as far.
 *  `move` is left as it is: it may be the thing's own, for everybody in it. What is given back is good until the next call. */
export function partMove(move: THREE.Matrix4, at: readonly number[], goes: number): THREE.Matrix4 {
  move.decompose(shift, turn, whole);
  // (a part that is squashed, a sofa's cushion, takes its seat along and not the size: the body goes by its seat then too)
  if (goes >= 1 && Math.abs(whole.x - 1) + Math.abs(whole.y - 1) + Math.abs(whole.z - 1) < 1e-3) return move;
  seat.set(at[0], at[1], at[2]); moved.copy(seat).applyMatrix4(move).lerp(seat, 1 - goes);
  turn.slerp(unturned, 1 - goes);
  return part.compose(shift.copy(seat).applyQuaternion(turn).negate().add(moved), turn, whole.set(1, 1, 1));
}
