// #6812: a body in a thing's slot is drawn in that thing's drawn frame. The world places the body at the slot of the thing
// where the world has the thing; the page then draws the thing moved by its own animation (a moored boat's bob, roll,
// pitch, surge and swing, gen-mesh/motion.ts). The move from where the thing rests to where it is drawn is the same move
// for whoever is in its slots, so the body goes with it and the thing never rocks through its rider. One rule for every
// thing, read from the take's `seatIn` (the thing whose slot holds the body): no kind is named, and the body gets no
// movement of its own (it is the world's place, moved as the thing's drawing moves).
import * as THREE from 'three';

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

/** Draw `holder` (a body's drawn root, posed at its world place) moved by `move`, in world coordinates. */
export function carry(holder: THREE.Object3D, move: THREE.Matrix4): void {
  holder.updateWorldMatrix(true, false);
  world.copy(holder.matrixWorld).premultiply(move);
  if (holder.parent) world.premultiply(parentInv.copy(holder.parent.matrixWorld).invert());
  world.decompose(holder.position, holder.quaternion, scale);
  holder.updateMatrixWorld(true);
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

const part = new THREE.Matrix4(), unturned = new THREE.Quaternion(), turn = new THREE.Quaternion(), shift = new THREE.Vector3(), whole = new THREE.Vector3(), seat = new THREE.Vector3(), moved = new THREE.Vector3();
/** `move`, `goes` (0 to 1) of the way, for a body whose seat is at `at`: that point goes so far along, and the body turns as far.
 *  `move` is left as it is: it may be the thing's own, for everybody in it. What is given back is good until the next call. */
export function partMove(move: THREE.Matrix4, at: readonly number[], goes: number): THREE.Matrix4 {
  if (goes >= 1) return move;
  seat.set(at[0], at[1], at[2]); moved.copy(seat).applyMatrix4(move).lerp(seat, 1 - goes);
  move.decompose(shift, turn, whole); turn.slerp(unturned, 1 - goes);
  return part.compose(shift.copy(seat).applyQuaternion(turn).negate().add(moved), turn, whole.set(1, 1, 1));
}
