// #11134: the parts of a thing that hang (the role `hang`, with a pivot of their own at the height they are hung at) turn with
// whoever is in them (mars/viewer/app/engine-view/hanging.ts), about a level line through the pivot, and hang as they are built while
// nobody is.
import type * as THREE from 'three';
import { hangers, type Hanger } from '../../../../mars/viewer/app/engine-view/hanging.ts';

/** The hanger lives as long as the picture it turns. */
const kept = new WeakMap<THREE.Object3D, Hanger>();

/** Takes in hand what hangs in `root`, the picture of thing `id`; nothing for a thing with no such part. */
export function hangRoles(root: THREE.Object3D, id: string): void {
  const parts: THREE.Object3D[] = [];
  root.traverse((o) => { if (o.userData.role === 'hang' && o.userData.pivoted === true) parts.push(o); });
  if (!parts.length) return;
  // what is on a part as it was built goes with it (WorldEntityLayer.drawnMoveAt)
  for (const o of parts) { o.userData.looksRest ??= { rot: [o.rotation.x, o.rotation.y, o.rotation.z], pos: o.position.toArray(), scale: o.scale.toArray(), visible: o.visible }; }
  // What hangs still costs nothing: it is frozen and merged with what stands still like any other thing (WorldEntityLayer
  // `freeze`). It is taken out of that while somebody is in it, shadow and all, and goes back afterwards.
  let goes = false, layer: { thaw?: boolean; noFreeze?: boolean } | undefined;
  const wake = (now: boolean) => {
    goes = now; for (const o of parts) if (now) o.userData.animates = true; else delete o.userData.animates;
    for (let o: THREE.Object3D | null = root; now && o; o = o.parent) { const d = o.userData.frozenDrawn as typeof layer; if (d) { layer = d; break; } }
    if (layer) { layer.noFreeze = false; layer.thaw = true; }
  };
  const hang: Hanger = (turns) => {
    if (goes !== turns.length > 0) wake(!goes);
    const k = root.scale.x || 1; // the thing may be larger or smaller than its kind (#11544): a turn's pivot is where it is, a part's where it was built
    for (const o of parts) {
      const rest = (o.userData.looksRest as { rot: number[]; pos: number[] }), t = turns.find((x) => Math.hypot(rest.pos[0] - x.pivot[0] / k, rest.pos[1] - x.pivot[1] / k, rest.pos[2] - x.pivot[2] / k) < 0.005);
      const x = rest.rot[0] + (t?.axis === 'x' ? t.angle : 0), z = rest.rot[2] + (t?.axis === 'z' ? t.angle : 0);
      if (o.rotation.x === x && o.rotation.z === z) continue;
      o.rotation.x = x; o.rotation.z = z; o.updateMatrix(); o.updateMatrixWorld(true);
    }
  };
  kept.set(root, hang);
  for (const [k, ref] of hangers) if (!ref.deref()) hangers.delete(k); // pictures that are gone
  hangers.set(id, new WeakRef(hang));
}
