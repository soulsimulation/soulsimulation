// Where a spot that gives something off (given-off.ts) sits on the part it moves with. A file of its own: the late part's
// stand-in measures it while the thing is as it was built, before the drawing itself is here.
import * as THREE from 'three';
import type { GivesOffRow } from '../../../../packages/form-rules/src/gives-off.ts';

const m = new THREE.Matrix4();
function partOf(built: THREE.Object3D | undefined, role: string): THREE.Object3D | undefined { let found: THREE.Object3D | undefined; built?.traverse((x) => { if (x !== built && x.userData.role === role) found ??= x; }); return found; }
/** A spot given on the whole thing, in the frame of the part it moves with. */
function restIn(built: THREE.Object3D, part: THREE.Object3D, at: THREE.Vector3): THREE.Vector3 { built.updateWorldMatrix(true, true); return at.applyMatrix4(built.matrixWorld).applyMatrix4(m.copy(part.matrixWorld).invert()); }
export type SpotOnPart = { role: THREE.Object3D; at: THREE.Vector3 } | null;
export function partFor(r: GivesOffRow, built: THREE.Object3D | undefined): SpotOnPart { const role = r.part === undefined ? undefined : partOf(built, r.part); return role ? { role, at: restIn(built!, role, new THREE.Vector3(...r.from).multiplyScalar(0.001)) } : null; }
