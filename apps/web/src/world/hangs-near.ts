// What hangs from a ceiling gives way to the camera as a roof does: where the page's own camera (Follow, Broadcast) stands in a room right
// beside a lamp, a fan or a mobile, that thing would fill the picture, so it is not drawn while the camera is so near. It goes by where the
// camera stands alone, never by who is behind the thing: nothing comes and goes as people walk about. By shape and place, whatever its kind.
import type * as THREE from 'three';

export const HANGS = {
  /** Its top is at most this far under the ceiling, its lowest point at least this high over the floor, and it is clear of the walls (m). */
  under: .45, over: 1.4, wall: .05,
  /** It gives way nearer than this many times half its largest measure (a lamp 60 cm wide then takes a fifth of a wide lens's width), and is back beyond `back` times that. */
  near: 2.5, back: 1.25,
  /** Nothing whose own place is farther off than this on either axis of the ground is asked (m). */
  reach: 4,
};
/** The room a point is in, by its building (building.mesh.ts): the heights of its floor and ceiling in the world (m), and how far a point is from its walls. */
export type RoomHere = { id: string; low: number; high: number; wall(p: THREE.Vector3): number };

/** Whether what fills `box` (the world's axes) hangs from the ceiling of `room`. `at`: a vector to work with. */
export function hangs(box: THREE.Box3, room: RoomHere, at: THREE.Vector3): boolean {
  if (box.isEmpty() || box.max.y < room.high - HANGS.under || box.max.y > room.high + HANGS.under || box.min.y < room.low + HANGS.over) return false;
  return room.wall(box.getCenter(at)) > Math.min(box.max.x - box.min.x, box.max.z - box.min.z) / 2 + HANGS.wall;
}
/** Whether it is so near to `eye` that it gives way; `gone`: it has already. */
export function fills(box: THREE.Box3, eye: THREE.Vector3, gone: boolean): boolean {
  const most = Math.max(box.max.x - box.min.x, box.max.y - box.min.y, box.max.z - box.min.z);
  return box.distanceToPoint(eye) < HANGS.near * most / 2 * (gone ? HANGS.back : 1);
}
