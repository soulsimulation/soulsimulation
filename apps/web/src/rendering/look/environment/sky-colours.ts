import * as THREE from 'three';
import type { SkyDome } from '../../../atmosphere/sky.ts';

/** Scene-linear light arriving from each part of the surroundings. */
export type SkyColours = { zenith: THREE.Color; horizon: THREE.Color; ground: THREE.Color; dusk: THREE.Color; toSun: THREE.Vector2 };
export const skyColours = (): SkyColours => ({ zenith: new THREE.Color(), horizon: new THREE.Color(), ground: new THREE.Color(), dusk: new THREE.Color(), toSun: new THREE.Vector2(1, 0) });
export type SkyTuning = { sky: number; skyHue: number; ground: string; bounce: number; nightSky: number; nightLeast: number; nightColour: string };
export type SkyNow = {
  /** The drawn sky's own numbers (WorldAtmosphere), or null where none is drawn. */
  dome: SkyDome['uniforms'] | null;
  /** The page's plain background colour, for a page without a drawn sky. */
  background: THREE.Color;
  sun: THREE.DirectionalLight;
  /** 0 night .. 1 day. */
  daylight: number;
};

const smooth = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const cloud = new THREE.Color(), moonlit = new THREE.Color(), white = new THREE.Color(1, 1, 1), albedo = new THREE.Color(), toSun = new THREE.Vector3();
const lum = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
const hue = (c: THREE.Color, keep: number) => { const l = lum(c); return c.setRGB(l + (c.r - l) * keep, l + (c.g - l) * keep, l + (c.b - l) * keep); };

/** What the page's sky and sun send into the scene now. The sky keeps the drawn colours (clouds and fog in it by their
 *  mean share); the ground is its own colour lit by that sun and that sky. */
export function readSky(now: SkyNow, k: SkyTuning, out: SkyColours): SkyColours {
  const { dome } = now;
  if (dome) {
    out.zenith.copy(dome.uZenith.value); out.horizon.copy(dome.uHorizon.value);
    const cover = smooth(0.2, 0.75, dome.uCloud.value.x), veil = dome.uBow.value.w, d = dome.uDusk.value;
    cloud.copy(dome.uCloudLit.value).lerp(dome.uCloudShade.value, 0.5);
    out.zenith.lerp(cloud, cover).lerp(out.horizon, veil * 0.65); out.horizon.lerp(cloud, cover * 0.5);
    out.dusk.setRGB(d.x, d.y, d.z).multiplyScalar(d.w * (1 - veil));
  } else { out.zenith.copy(now.background); out.horizon.copy(now.background); out.dusk.setRGB(0, 0, 0); }
  // the drawn sky at dusk is still many times as bright as at night: a factor for the night would make dusk lighter than noon. The least
  // light only shows once the drawn sky has gone below it, and its colour comes with it
  const drawn = Math.max(1e-4, (lum(out.zenith) + lum(out.horizon)) / 2), least = Math.hypot(drawn, k.nightLeast * (1 - smooth(0, 0.5, now.daylight))) / drawn;
  const level = k.sky * (k.nightSky + (1 - k.nightSky) * now.daylight);
  hue(out.zenith, k.skyHue).multiplyScalar(level * least); hue(out.horizon, k.skyHue).multiplyScalar(level * least); out.dusk.multiplyScalar(level);
  moonlit.set(k.nightColour).lerp(white, 1 / (least * least)); out.zenith.multiply(moonlit); out.horizon.multiply(moonlit);
  toSun.copy(now.sun.position).sub(now.sun.target.position).normalize();
  const flat = Math.hypot(toSun.x, toSun.z);
  if (flat > 1e-3) out.toSun.set(toSun.x / flat, toSun.z / flat);
  // a flat ground under that sun and half-and-half of overhead and horizon, over pi as three counts light
  const sun = now.sun.intensity * Math.max(0, toSun.y) / Math.PI, s = now.sun.color;
  albedo.set(k.ground);
  out.ground.copy(out.zenith).add(out.horizon).multiplyScalar(0.5);
  out.ground.setRGB(out.ground.r + s.r * sun, out.ground.g + s.g * sun, out.ground.b + s.b * sun).multiply(albedo).multiplyScalar(k.bounce);
  return out;
}

/** Brightness of this sky for flat ground: each colour by what its part of the sky (`skyShares`, `duskShare`) gives a surface that
 *  faces straight up. */
export function skyOnGround({ zenith, horizon, dusk }: SkyColours): number {
  return lum(zenith) * UP.zenith + lum(horizon) * (1 - UP.zenith) + lum(dusk) * UP.dusk;
}
export const UP = { zenith: 0.784, dusk: 0.0193 };
