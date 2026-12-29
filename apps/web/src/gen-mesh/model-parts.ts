// #11169: the pieces of a brought model that move. A kind drawn by one uploaded file names them in its `looks.shape.shapes`, where a
// shape made of parts says the same: which piece it is (`piece`, its name in the file), what it does (`role`: a lever its driver
// pulls, a wheel) and the point it turns about (`pivot`, in the thing's own frame). Each stands in a group of its own on that point,
// as the kit builds such a part (kit.mesh.ts), so whatever turns those (rolling.ts, hanging.ts) turns these. A name the file does not
// have moves nothing, and the model is drawn whole.
import * as THREE from 'three';

export type ModelPart = { name: string; role: string; pivot: [number, number, number] };

/** The pieces of `root` that carry `name` in the file (the loader keeps a name it had to change in `userData`), topmost only. */
function piecesOf(root: THREE.Object3D, name: string): THREE.Object3D[] {
  const plain = THREE.PropertyBinding.sanitizeNodeName(name), out: THREE.Object3D[] = [];
  const look = (o: THREE.Object3D) => { for (const c of o.children) if ((c.userData.name ?? c.name) === name || c.name === plain) out.push(c); else look(c); };
  look(root);
  return out;
}

/** Takes the pieces so named out of a loaded file's scene, where they were in it, for as long as `work` merges the rest. */
export function keptApart(scene: THREE.Object3D, names: readonly string[], work: () => void): void {
  scene.updateMatrixWorld(true);
  const kept = [...new Set(names.flatMap((n) => piecesOf(scene, n)))];
  for (const o of kept) { scene.attach(o); o.removeFromParent(); }
  try { work(); } finally { for (const o of kept) scene.add(o); }
}

/** Hangs each of `parts` of the placed model `object` on its pivot in `thing`, the group the model stands in. */
export function setOnPivots(thing: THREE.Object3D, object: THREE.Object3D, parts: readonly ModelPart[]): void {
  thing.updateWorldMatrix(true, true);
  for (const { name, role, pivot } of parts) {
    const pieces = piecesOf(object, name); if (!pieces.length) continue;
    const group = new THREE.Group(); group.name = `role:${role}`; group.position.set(...pivot);
    group.userData = { role, pivoted: true, rest: group.quaternion.clone() };
    thing.add(group); group.updateWorldMatrix(false, false);
    for (const o of pieces) group.attach(o);
  }
}
