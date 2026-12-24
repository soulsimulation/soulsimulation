/** Which placed file a mesh belongs to, whatever level of detail of it is drawn just now (./detail-levels.ts): a level comes
 *  with meshes and geometries of its own, and stands for the same thing. What asks "is this still the same scene?" asks
 *  for the file, or walking up to a wall makes a new one of it. */
import type * as THREE from 'three';
import { placedModels } from '../../gen-mesh/placed-models.ts';

/** The files placed now: from the group that holds a file, or the level drawn in its place, to that file's own scene. */
export const placedFiles = (): ReadonlyMap<THREE.Object3D, THREE.Object3D> => new Map(placedModels().map(({ object, model }) => [object, model]));
/** The group over this mesh that holds such a file; null: there is none. */
export function placedOver(files: ReadonlyMap<THREE.Object3D, THREE.Object3D>, o: THREE.Object3D): THREE.Object3D | null {
  for (let p: THREE.Object3D | null = o; p; p = p.parent) if (files.has(p)) return p;
  return null;
}
