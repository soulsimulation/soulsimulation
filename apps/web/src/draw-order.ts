// What the instancers know of drawing back to front (#9595) while nobody asks for it: this. The sorting itself, InstanceOrder.ts
// and rounder.ts, loads with the look (#9589), so page code imports only types from there.
import * as THREE from 'three';
import type { InstanceOrder, nestPools } from './InstanceOrder.ts';

/** What the look asks of the pools (look/groups/orbs.ts). Nothing is asked while `materials` is empty. */
export const drawOrder = {
  materials: new Set<THREE.Material>(),
  eye: new THREE.Vector3(),
  forward: new THREE.Vector3(0, 0, -1),
  /** Metres the eye goes, or TURN it turns, before the pools are sorted again. */
  step: 0.25,
  /** The nearest `count` instances of a pool in view and within `within` metres draw with each triangle cut into `detail`² . */
  round: { count: 0, within: 0, detail: 3 },
  /** Of those, at most `count` whose radius is more than `size` of their distance: so large in the picture that the cuts above show. */
  finest: { count: 0, size: 0.09, detail: 8 },
  /** One pool's order, and the pools as one run: set by InstanceOrder.ts, which comes with the look's code. A material is only
   *  ever added by that code, so they are there whenever `materials` is not empty. */
  make: null as ((capacity: number) => InstanceOrder) | null,
  nest: null as typeof nestPools | null,
};
