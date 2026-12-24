// #9592: how strong the sun is against the fill. Multipliers on what daylight.ts computes.
import { registerLookFrame } from '../registry.ts';
export const light = {
  /** The sun. */
  sun: 1,
  /** The sky-and-ground fill (hemisphere light), by day; at night, with no sun to stand against, it stays the page's own. */
  hemi: 1,
  /** The soft observer fill. */
  fill: 1,
  /** The sun's light fades from this height in degrees down to the horizon, and every shadow it throws with it: once the disc
   *  is down, light comes from a wide strip of sky and throws nothing sharp. 0: as long as the page's daylight lasts, which
   *  outlives the sun by an hour, from a sun held just above the horizon. */
  sunsetFrom: 0,
};
/** How much of the sun's light is left at this height. Whatever draws or keeps shadows of the sun has only to follow the
 *  strength of the page's sun: at 0 there is nothing to shade. */
export const sunLeft = (height: number | null | undefined, from: number) => { if (!(from > 0) || height == null) return 1; const t = Math.max(0, Math.min(1, height / from)); return t * t * (3 - 2 * t); };
registerLookFrame({
  id: 'light', order: -100,
  start: ({ light: daylight }) => () => daylight.setLookScale(1, 1, 1),
  frame: ({ light: lights, daylight, record: { light: k } }) => lights.setLookScale(k.sun * sunLeft(lights.elevation, k.sunsetFrom), 1 + (k.hemi - 1) * (daylight ?? 1), k.fill),
});
