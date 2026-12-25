// #9592: how strong the sun is against the fill. Multipliers on what daylight.ts computes.
import * as THREE from 'three';
import type { SkyDome } from '../../../atmosphere/sky.ts';
import { arrivalGate } from '../../../gen-mesh/lazy-assets.ts';
import { BodyShadows, bodyShade, giveBack, stepPastBodies } from '../body-shadows.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { readWeather, weatherNow } from '../sky/weather-now.ts';
import { stillSun } from '../still-sun.ts';
import { sunShadePatch } from '../sun-shade.ts';
import { setWestGlow, wantWestGlow, westGlowPatch, westKnown } from '../west-glow.ts';
export const light = {
  /** The sun. */
  sun: 1,
  /** The sky-and-ground fill (hemisphere light), by day; at night, with no sun to stand against, it stays the page's own. */
  hemi: 1,
  /** The soft observer fill. */
  fill: 1,
  /** The sun's light fades evenly from this height in degrees down to the horizon, and every shadow it throws with it: dust takes
   *  it over its last hour, not in minutes, and once the disc is down light comes from a wide strip of sky and throws nothing sharp. 0: as long as the page's daylight lasts, which
   *  outlives the sun by an hour, from a sun held just above the horizon. */
  sunsetFrom: 0,
  /** The sky's share of that, 0 to 1: dust that takes the sun's light sends it down from all of the sky. At 1 open flat ground
   *  stays as bright as if none had been taken. */
  sunsetSky: 0,
  /** How much of that comes from the sky around the sunset instead of all of it alike, 0 to 1: dust sends light on mostly the way
   *  it went, so what faces the sunset keeps a soft glow, and what is turned away or behind a wall does not (../west-glow.ts).
   *  Needs `wholeShadows`; until their map is there it all comes from the whole sky. */
  sunsetWest: 0,
  /** Every still thing in `subjects.box` throws its shadow, however far from the camera (../still-sun.ts); false: the page's
   *  own shadows, in a square that follows the camera. Computers only. */
  wholeShadows: false,
  /** With them: a soft edge from nine reads placed by the map's texels (../sun-shade.ts); false: from the page's sixteen. */
  placedReads: true,
};
/** How much of the sun's light is left at this height. Whatever draws or keeps shadows of the sun has only to follow the
 *  strength of the page's sun: at 0 there is nothing to shade. */
export const sunLeft = (height: number | null | undefined, from: number) => { if (!(from > 0) || height == null) return 1; return Math.max(0, Math.min(1, height / from)); };
/** The page's own sun is this strong by full daylight and goes with it (daylight.ts). Its light can't tell once the look has taken all of it. */
export const PAGE_SUN = 2.6;
const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722, up = new THREE.Vector3();
const weather = weatherNow();
/** How much of its sun the page's weather lets through (WorldAtmosphere.ts): what clouds and dust have taken, the sky must not give back. */
function throughWeather(scene: THREE.Scene, day: number): number {
  const dome = (scene.userData.skyNow as (() => SkyDome['uniforms'] | null) | undefined)?.() ?? null; if (!dome) return 1;
  const { cloud, dust } = readWeather(dome, day, weather); return (1 - 0.72 * cloud) * (1 - 0.85 * dust / 2);   // `dust` is 1 at the page's own top, which is half
}
registerLookFrame(stillSun());
registerLookPatch(sunShadePatch);
registerLookPatch(westGlowPatch);
registerLookFrame({
  id: 'light', order: -100,
  start: ({ light: daylight }) => () => { daylight.setLookScale(1, 1, 1); setWestGlow(0); wantWestGlow(daylight.sun, false); },
  frame: ({ scene, light: lights, daylight, tier, record: { light: k, subjects } }) => {
    let glow = 0, owed = 0;
    const day = daylight ?? 1, left = sunLeft(lights.elevation, k.sunsetFrom); let hemi = 1 + (k.hemi - 1) * day;
    if (left < 1 && day > 0 && k.sunsetSky > 0) { // on open flat ground
      const { sun, hemi: sky } = lights, page = luma(sky.color) * sky.intensity / lights.lookSky, high = Math.max(0, up.copy(sun.position).sub(sun.target.position).normalize().y);
      const gone = k.sunsetSky * k.sun * (1 - left) * luma(sun.color) * PAGE_SUN * day * high * throughWeather(scene, day), share = tier === 'full' && k.wholeShadows && subjects.box ? k.sunsetWest : 0, west = westKnown(lights.baked) ? share : 0;
      if (page > 0) hemi += (1 - west) * gone / page;
      owed = share * gone; glow = west * gone / Math.max(1e-3, luma(sun.color));
    }
    setWestGlow(glow, lights); wantWestGlow(lights.sun, owed > 0);
    lights.setLookScale(k.sun * left, hemi, k.fill);
  },
});

// #10211: who throws a shadow in it that the page draws without one (`subjects.bodies`).
const bodies = new WeakMap<object, BodyShadows>();
registerLookFrame({
  id: 'body-shadows', order: -30,
  start: ({ scene, light }) => { const all = new BodyShadows(scene); bodies.set(scene, all); return () => { bodies.delete(scene); all.dispose(); giveBack(light.sun?.shadow, false); }; },
  frame: ({ scene, record, light }) => { const all = bodies.get(scene)!; all.update(record.subjects.bodies, arrivalGate.pending()); if (all.deep) stepPastBodies(all.deep, light.sun.shadow.camera); giveBack(light.sun?.shadow); },
});
// #10272: and they stand in the shade of ribs, trees, walls and each other.
registerLookPatch(bodyShade);
