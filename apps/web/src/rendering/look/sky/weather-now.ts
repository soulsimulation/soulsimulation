// The page's weather, read back from what it has just set for the drawn sky (WorldAtmosphere.applyWeather): a creator's
// clouds, rain and fog win over the look's sky, and the page gives the look no weather of its own.
import * as THREE from 'three';
import type { SkyDome } from '../../../atmosphere/sky.ts';

export type WeatherNow = {
  cloud: number; rain: number; fog: number;
  /** Dust in the air during a storm of it, 0 to 1. */
  dust: number;
  /** Degrees the sun stands over the horizon, below it too. */
  sun: number;
  /** Light of the stars: 0 by day and under cloud or fog, 1 on a clear night whatever the page's moon does. */
  stars: number;
};
export const weatherNow = (): WeatherNow => ({ cloud: 0, rain: 0, fog: 0, dust: 0, sun: 0, stars: 0 });
export const smooth = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
/** The sun's height to read the air's colours at. A world's daylight can outlast its sun by more than half an hour: then the sky
 *  is as light as the day still is, or it would go dark over a bright ground. It lets go of that over the last third of
 *  the daylight: over the last tenth, the sky went dark within ten minutes. */
export function heightFor(sun: number, day: number): number { return sun + Math.max(0, 14 * day - 4.5 - sun) * smooth(0, 0.34, day) * (1 - smooth(6, 10, sun)); }
/** How much of the stars shows before a sky this bright overhead: all at its own night, none at 1.75 times that. The page's
 *  stars go by the daylight alone, and stood before a sky that was still blue. */
export const starsBefore = (overhead: number, night: number): number => 1 - smooth(1.05, 1.75, overhead / Math.max(1e-6, night));
const unit = (x: number) => Math.max(0, Math.min(1, x));
/** The page hangs its weather on three's own shaders (atmosphere/chunks.ts). Read there: importing that file from here makes the
 *  bundler cut a 450 KB piece out of the page's common code. */
const shared = (name: 'uEdenSheen' | 'uEdenDust') => (THREE.ShaderLib.standard.uniforms as Record<string, { value: { x: number; w: number } } | undefined>)[name]?.value;

/** Before the look writes into those numbers. `day`: 0 night .. 1 day. */
export function readWeather({ uCloud, uSun, uBow, uMoon, uMoonLight }: SkyDome['uniforms'], day: number, out: WeatherNow): WeatherNow {
  out.rain = shared('uEdenSheen')?.w ?? 0; out.dust = unit((shared('uEdenDust')?.x ?? 0) * 2);   // the page's own top is half
  out.cloud = uCloud.value.x >= 1 ? 1 : unit((uCloud.value.x - 0.18 - 0.1 * out.rain) / 0.82);
  out.sun = Math.asin(Math.max(-1, Math.min(1, uSun.value.y))) * THREE.MathUtils.RAD2DEG;
  const up = smooth(-1.2, 0.8, out.sun), moon = Math.min(1, uMoon.value.w / (0.3 + 0.7 * (1 - day)));
  out.stars = uBow.value.y / (1 - 0.5 * uMoonLight.value.x * moon);
  const clear = (1 - smooth(0.05, 0.3, day)) * (1 - smooth(0.3, 0.75, out.cloud));
  // by day fog hides the sun's disc, at night the stars
  out.fog = unit(up > 0.3 ? (1 - uSun.value.w / up) / 0.9 : clear > 0.05 ? 1 - out.stars / clear : 0);
  return out;
}
