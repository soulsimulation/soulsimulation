import { Vector3, type Matrix4, type Object3D } from 'three';
import { palm, type Arm } from './rig.ts';

/** What is asked of a body here: its arms, and what stands in its hands for a thing the page has no picture of. */
type Body = { rig: { holder: Object3D }; arms: Arm[]; prop?: { obj: Object3D; arm?: Arm; on?: Matrix4 } };

/** Where the bone that carries both arms is in the world, brought up to date (a copy). */
const chestOf = (v: Body): Matrix4 => { const chest = v.arms[0].upper.parent!; chest.updateWorldMatrix(true, false); return chest.matrixWorld.clone(); };

/** #12055: at the end of a pose: where what is in both hands is on that bone. */
export function posed(v: Body): void {
  if (v.prop) v.prop.on = v.prop.obj.visible && !v.prop.arm && v.arms.length ? chestOf(v).invert().multiply(v.rig.holder.matrixWorld).multiply(v.prop.obj.matrix) : undefined;
}

/** #8876: puts every thing in a hand at the hand again, where the hand is drawn now. The page moves the bodies after
 *  they are posed (idle life turns a body to its neighbour and shifts its weight; zombie arms, a sleeper's float) and
 *  puts them back after the draw; a held thing placed at the pose went the other way. Called after those, before the draw.
 *  Only bodies that hold something in view are moved; what stands in for a thing in one hand goes along too. #12055: and
 *  what is in both, with the chest: a book slipped 7 cm in them as somebody came near.
 *  `held`: what is drawn of the things each body holds, by its name; `drawHeld` draws them at its hands. */
export function followHands<B extends Body>(views: Iterable<B>, held: ReadonlyMap<string, { size: number }>, drawHeld: (v: B) => void): void {
  for (const v of views) {
    const h = v.rig.holder, { obj, arm, on } = v.prop ?? {}; if (!h.visible) continue;
    if (held.get(h.name)?.size) drawHeld(v);
    else if (obj?.visible && arm) { h.updateMatrixWorld(true); obj.matrix.setPosition(h.worldToLocal(palm(arm, new Vector3()))); obj.matrixWorldNeedsUpdate = true; }
    else if (obj?.visible && on) { const chest = chestOf(v); obj.matrix.copy(h.matrixWorld).invert().multiply(chest).multiply(on); obj.matrixWorldNeedsUpdate = true; }
  }
}
