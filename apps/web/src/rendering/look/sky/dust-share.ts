// #9997: how much of the light on level ground comes from a dusty sky and how much straight from the sun. The dust is one
// number for the world; the longer the sun's way through it, the more of its light arrives from the whole sky instead. The sum
// on level ground stays what it was, and the drawn sky is as bright as the light it gives.
import * as THREE from 'three';
import { readSky, skyColours, type SkyNow, type SkyTuning } from '../environment/sky-colours.ts';
import { luma } from './air.ts';
import { smooth } from './weather-now.ts';

/** How much sunlight the dust turns into light from the sky, per depth: the rest of what it scatters goes on downwards with the sun. */
const SPREAD = 0.78, NOON = Math.sin(66.6 * Math.PI / 180);
/** Under so many degrees the page and its dusk have the light to themselves; from so many on the dust has its full say. */
const NONE = 3, ALL = 8;
/** From so much of a larger share on, the drawn sky is as bright as its light. */
const ENOUGH = 0.08;
/** What a level face gets from each part of the sky (`skyShares`, `duskShare`), weighed by how steeply it arrives. */
export const LEVEL = { zenith: 0.784, horizon: 0.216, dusk: 0.0194 };

/** The depth of the dust under a sun of this height in degrees: `noon` high up, `low` of it towards the evening, which keeps its
 *  long shadows. A choice for the picture: real dust is as deep at every hour. */
export const depthAt = (height: number, noon: number, low: number) => noon * (low + (1 - low) * Math.min(1, Math.max(0, Math.sin(height * Math.PI / 180) / NOON)));
/** The sky's share of the light on level ground. */
export const shareAt = (height: number, depth: number) => height <= 0 ? 1 : 1 - Math.exp(-SPREAD * depth / Math.sin(height * Math.PI / 180));

/** Factors on the sun, on the drawn sky, and on what that sky gives beyond being drawn brighter. */
export type Balance = { sun: number; drawn: number; gives: number };
/** `sun`, `sky`, `rest`: light on level ground from the sun, from the drawn sky and from what is left of the page's plain sky light. `strength`: times what
 *  is drawn, the light the sky gives now. `amount`: how much of this, 0 to 1. */
export function balance(now: { sun: number; sky: number; rest: number; strength: number }, share: number, amount: number, out: Balance): Balance {
  const all = now.sun + now.sky + now.rest, more = all > 0 ? share - (now.sky + now.rest) / all : 0; out.sun = out.drawn = out.gives = 1;
  if (amount <= 0 || now.sun <= 0 || now.sky <= 0 || more <= 0) return out;   // never less sky than there is
  out.sun = 1 - more * all / now.sun * amount;
  out.drawn = 1 + (share * all / (now.sky / now.strength) - 1) * amount * smooth(0, ENOUGH, more);   // no step where the sky has its share already
  out.gives = (all - now.sun * out.sun - now.rest) / (now.sky * out.drawn);
  return out;
}

/** What `environment` multiplies the sky's light by. */
export const skyGives = { value: 1 };
const colours = skyColours(), result: Balance = { sun: 1, drawn: 1, gives: 1 }, down = new THREE.Vector3();
/** The factors for this frame, from the lights and the sky as they stand. */
export function dustShare(now: SkyNow, k: SkyTuning & { strength: number }, hemi: THREE.HemisphereLight, height: number, clear: number, noon: number, low: number): Balance {
  readSky(now, k, colours);
  const { sun } = now, level = luma(sun.color) * sun.intensity * Math.max(0, down.copy(sun.position).sub(sun.target.position).normalize().y);
  const sky = Math.PI * k.strength * (LEVEL.zenith * luma(colours.zenith) + LEVEL.horizon * luma(colours.horizon) + LEVEL.dusk * luma(colours.dusk));
  return balance({ sun: level, sky, rest: luma(hemi.color) * hemi.intensity, strength: k.strength }, shareAt(height, depthAt(height, noon, low)), smooth(NONE, ALL, height) * clear, result);
}
