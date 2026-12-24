// #9592: how strong the sun is against the fill. Multipliers on what daylight.ts computes.
import { arrivalGate } from '../../../gen-mesh/lazy-assets.ts';
import { BodyShadows, bodyShade, stepPastBodies } from '../body-shadows.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { stillSun } from '../still-sun.ts';
import { sunShadePatch, sunShadeUniforms } from '../sun-shade.ts';
export const light = {
  /** The sun. */
  sun: 1,
  /** The sky-and-ground fill (hemisphere light), by day; at night, with no sun to stand against, it stays the page's own. */
  hemi: 1,
  /** The soft observer fill. */
  fill: 1,
  /** Every still thing in `subjects.box` throws its shadow, however far from the camera (../still-sun.ts); false: the page's
   *  own shadows, in a square that follows the camera. Computers only. */
  wholeShadows: false,
  /** With it: how often a surface near by asks for the sun's shadow. 16 as the page, or 8. */
  reads: 16,
};
registerLookFrame(stillSun());
registerLookPatch(sunShadePatch);
registerLookFrame({
  id: 'light', order: -100,
  start: ({ light: daylight }) => () => daylight.setLookScale(1, 1, 1),
  frame: ({ light: lights, daylight, record: { light: k } }) => { sunShadeUniforms.uSunReads.value = k.reads; lights.setLookScale(k.sun, 1 + (k.hemi - 1) * (daylight ?? 1), k.fill); },
});

// #10211: who throws a shadow in it that the page draws without one (`subjects.bodies`).
const bodies = new WeakMap<object, BodyShadows>();
registerLookFrame({
  id: 'body-shadows', order: -30,
  start: ({ scene }) => { const all = new BodyShadows(scene); bodies.set(scene, all); return () => { bodies.delete(scene); all.dispose(); }; },
  frame: ({ scene, record, light }) => { const all = bodies.get(scene)!; all.update(record.subjects.bodies, arrivalGate.pending()); if (all.deep) stepPastBodies(all.deep, light.sun.shadow.camera); },
});
// #10272: and they stand in the shade of ribs, trees, walls and each other.
registerLookPatch(bodyShade);
