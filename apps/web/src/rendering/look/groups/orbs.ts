// #9595: round glass bodies, clear in the middle and bright at the rim. The same film as panes with values of its own, and
// the pools they are drawn from (MotionInstancer.ts, EntityInstancer.ts) sorted back to front by ../../../InstanceOrder.ts.
import { drawOrder } from '../../../InstanceOrder.ts';
import { glassFilm, isFilm, registerGlassFilm } from '../glass-film.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';

export const orbs = {
  ...glassFilm,
  /** Instances draw back to front, sorted again when the camera has gone this many metres (or turned). 0: in the order they were made. */
  sortEvery: 0,
  /** Of each pool the nearest this many in view draw with a rounder shape, up to `roundWithin` metres away. 0: none. */
  roundNearest: 0,
  roundWithin: 60,
  /** Each triangle of that shape becomes this many squared. */
  roundDetail: 3,
  /** Of those, at most this many of each pool whose radius is more than `finestSize` of their distance draw with their
   *  triangles cut into `finestDetail` squared. At 0.09 a body is some 200 pixels wide, where both cuts look round. */
  finestNearest: 0,
  finestSize: 0.09,
  finestDetail: 8,
};
registerGlassFilm('orbs', 200, (record) => record.orbs);

registerLookPatch({
  id: 'orbs-order', order: 201,
  applies: (material, object, record) => record.orbs.sortEvery > 0 && isFilm('orbs', material, object, record),
  enter: (material) => { drawOrder.materials.add(material); return () => { drawOrder.materials.delete(material); }; },
});
registerLookFrame({
  id: 'orbs-order',
  frame({ camera, record: { orbs: v }, changed }) {
    if (changed) { drawOrder.step = v.sortEvery; Object.assign(drawOrder.round, { count: v.roundNearest, within: v.roundWithin, detail: v.roundDetail }); Object.assign(drawOrder.finest, { count: v.finestNearest, size: v.finestSize, detail: v.finestDetail }); }
    if (drawOrder.materials.size) { camera.getWorldPosition(drawOrder.eye); camera.getWorldDirection(drawOrder.forward); }
  },
});
