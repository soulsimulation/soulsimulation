// #9592: how strong the sun is against the fill. Multipliers on what daylight.ts computes.
import { registerLookFrame } from '../registry.ts';
export const light = {
  /** The sun. */
  sun: 1,
  /** The sky-and-ground fill (hemisphere light), by day; at night, with no sun to stand against, it stays the page's own. */
  hemi: 1,
  /** The soft observer fill. */
  fill: 1,
};
registerLookFrame({
  id: 'light', order: -100,
  start: ({ light: daylight }) => () => daylight.setLookScale(1, 1, 1),
  frame: ({ light: lights, daylight, record: { light: k } }) => lights.setLookScale(k.sun, 1 + (k.hemi - 1) * (daylight ?? 1), k.fill),
});
