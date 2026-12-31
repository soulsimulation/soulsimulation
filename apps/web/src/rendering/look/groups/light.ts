// #9592: how strong the sun is against the fill. Multipliers on what daylight.ts computes, and the sun's share of the light (#10238).
import type * as THREE from 'three';
import type { Daylight } from '../../../light/daylight.ts';
import { arrivalGate } from '../../../gen-mesh/lazy-assets.ts';
import { BodyShadows, bodyShade, giveBack, stepPastBodies } from '../body-shadows.ts';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { stillSun } from '../still-sun.ts';
import { sunShadePatch } from '../sun-shade.ts';
import { townShadePatch, townSun } from '../town-shade.ts';
import { lookMatches } from './subjects.ts';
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
  /** Every still thing where the world is built throws its shadow, however far from the camera: from a coarse map of them all
   *  (../town-shade.ts), into which the page's own fine square near by fades. For a town, wider than `wholeShadows` can show. Computers only.
   *  The number is that map's width in texels, 0: no such map. */
  townShadows: 0,
  /** With `wholeShadows`: a soft edge from nine reads placed by the map's texels (../sun-shade.ts); false: from the page's sixteen. */
  placedReads: true,
  /** The sun's share of the light on open flat ground on a clear day with the sun overhead, 0 to 1; 0: as the page divides it.
   *  At every hour that ground stays as bright as the page makes it, sun and sky together: only the shares change, at a low
   *  sun by as much as at a high one. A real clear day is at 0.8, the page at about `PAGE_SHARE`. */
  sunShare: 0,
  /** What the sky keeps of its light in that, at least: a front in the shade has nothing else, and goes dull below it. That is noon's need: it fades out as the sun goes down
   *  (`skyKeeps`), when a warm sun on a front asks for a dark shade beside it. */
  skyLeast: 0.8,
  /** How much of the land's small waves the light passes over, 0 to 1: the land is drawn from points metres apart, and a low clear
   *  sun draws each of them on a plain that is flat to the eye. Slopes from about 20 degrees keep all their shade. */
  calmLand: 0,
};
/** The sun's share on the page's own flat ground with the sun overhead. */
export const PAGE_SHARE = 0.58;
/** What to multiply sun and sky light with, when they put this much on flat ground now, for the sun to stand clear of the sky as
 *  `share` asks, and the sum to stay as it is; the sky keeps `least` of its light. */
export function divideLight(sun: number, sky: number, share: number, least = 0): { sun: number; sky: number } {
  if (!(share > 0) || !(sun + sky > 0)) return { sun: 1, sky: 1 };
  const s = Math.min(share, 0.98), clearer = s / (1 - s) / (PAGE_SHARE / (1 - PAGE_SHARE)), all = (sun + sky) / (clearer * sun + sky);
  if (all < least && sun > 0) return { sun: 1 + sky * (1 - least) / sun, sky: least };
  return { sun: clearer * all, sky: all };
}
/** How much of `skyLeast` counts with the sun this high (its direction's y): all of it from 35 degrees up, none under 15. */
export const skyKeeps = (up: number) => { const t = Math.min(1, Math.max(0, (up - 0.259) / (0.574 - 0.259))); return t * t * (3 - 2 * t); };
/** The night exposure up to which a world's night sky is helped, below. */
const NIGHT_LEVEL = 1.5;
/** How much more light the night sky gives (hemisphere light, its map and the soft fill; never the sun, lamps or fires) where a world is
 *  drawn through Neutral at a low night exposure: that curve takes most from what is darkest, and unlit ground goes darker than the page
 *  has it. The same rule for every world; 1 by day, with the page's own curve, and from an exposure of `NIGHT_LEVEL` up. */
export const nightLift = (tone: { curve: string; nightExposure: number }, day: number) =>
  tone.curve === 'neutral' ? 1 + (Math.max(1, NIGHT_LEVEL / Math.max(tone.nightExposure, 1)) - 1) * (1 - Math.min(1, Math.max(0, day))) : 1;
export const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;

/** The multipliers now set, so that the page's own light can be read back out of what they left; and the light of the sky on flat
 *  ground after the division, for the environment that carries it (./environment.ts). */
export const divided = { sun: 1, hemi: 1, skyShare: 1, sky: 0 };
const close = (a: number, b: number) => Math.abs(a - b) <= 0.002 * Math.max(a, b);
registerLookFrame(stillSun());
registerLookPatch(sunShadePatch);
registerLookFrame(townSun());
registerLookPatch(townShadePatch);
registerLookFrame({
  id: 'light', order: -100,
  start: ({ light: daylight }) => () => { daylight.setLookScale(1, 1, 1); divided.sun = divided.hemi = 1; },
  frame: ({ light: lights, daylight, record: { light: k, environment, tone } }) => {
    const day = daylight ?? 1, lift = nightLift(tone, day); let sun = k.sun, hemi = 1 + (k.hemi - 1) * day;
    const shared = k.sunShare > 0 || (environment.on && environment.hold), page = shared ? flat(lights, divided) : null;
    if (page) {
      const by = divideLight(page.sun * sun, page.sky * hemi, k.sunShare, k.skyLeast * skyKeeps(page.up)); sun *= by.sun; hemi *= by.sky * lift;
      // a sun that moves on changes the shares by a hair each frame: the page's light is worked out anew when it shows
      if (close(sun, divided.sun) && close(hemi, divided.hemi)) { sun = divided.sun; hemi = divided.hemi; }
    }
    if (!page) hemi *= lift;
    divided.sun = sun; divided.hemi = hemi; divided.sky = page ? page.sky * hemi : 0;
    lights.setLookScale(sun, hemi, k.fill * Math.round(lift * 500) / 500); calm.uCalmLand.value = k.calmLand;
  },
});
const calm = { uCalmLand: { value: 0 } }, LAND = ['entity-terrain *'];
registerLookPatch({
  id: 'calm-land', order: 90, uniforms: calm,   // before what lies on the land has its own relief
  applies: (m, object, { light: k }) => k.calmLand > 0 && (m as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(LAND, m, object),
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform float uCalmLand;')
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', `{
	vec3 landUp = normalize( ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz );
	normal = normalize( mix( normal, landUp, uCalmLand * smoothstep( 0.94, 0.985, dot( normal, landUp ) ) ) );
}`),
});
/** What the page's own sun and sky put on open flat ground, before `by`. */
export function flat(lights: Pick<Daylight, 'sun' | 'hemi'>, by: { sun: number; hemi: number; skyShare: number }): { sun: number; sky: number; up: number } {
  const { sun, hemi } = lights, at = sun.position.clone().sub(sun.target.position).normalize();
  return { up: at.y, sun: by.sun > 0 ? luma(sun.color) * sun.intensity * Math.max(0, at.y) / by.sun : 0, sky: by.hemi * by.skyShare > 0 ? luma(hemi.color) * hemi.intensity / (by.hemi * by.skyShare) : 0 };
}

// #10211: who throws a shadow in it that the page draws without one (`subjects.bodies`).
const bodies = new WeakMap<object, BodyShadows>();
registerLookFrame({
  id: 'body-shadows', order: -30,
  start: ({ scene, light }) => { const all = new BodyShadows(scene); bodies.set(scene, all); return () => { bodies.delete(scene); all.dispose(); giveBack(light.sun?.shadow, false); }; },
  frame: ({ scene, record, light }) => { const all = bodies.get(scene)!; all.update(record.subjects.bodies, arrivalGate.pending()); if (all.deep) stepPastBodies(all.deep, light.sun.shadow.camera); giveBack(light.sun?.shadow); },
});
// #10272: and they stand in the shade of ribs, trees, walls and each other.
registerLookPatch(bodyShade);
