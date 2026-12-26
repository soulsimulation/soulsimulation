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
