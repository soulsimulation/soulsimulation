import * as THREE from 'three';
import { TintedColor } from './lighting.ts';
/** A world's own mood (#11569): the colours and strengths its creator gave the sky, the light and the haze as numbers
 * (`replica::mood`, field 176 on the world's node: rows `[name, number]`). What is not named stays the page's own. The
 * clock runs on: by night the colours sink with the light, so that night stays night, in the world's own tone.
 * GodWorldLiving (world-env.ts) publishes the rows as `userData.edenSkyMood`, beside the sky's palette. */
export type Mood = {
  zenith: THREE.Color | null; horizon: THREE.Color | null; haze: THREE.Color | null;
  sun: THREE.Color | null; light: THREE.Color | null;
  /** Times the page's own strength. */
  sunStrength: number; lightStrength: number;
  /** Metres one sees in clear air, or null for the page's own. */
  sight: number | null;
};
const COLOURS: Record<string, 'zenith' | 'horizon' | 'haze' | 'sun' | 'light'> = { 'mood:zenith': 'zenith', 'mood:horizon': 'horizon', 'mood:haze': 'haze', 'mood:sun': 'sun', 'mood:light': 'light' };
/** The mood the rows say, or null for none. A row the page does not know is left out: the world checks what is written. */
export function moodOf(rows: unknown): Mood | null {
  const m: Mood = { zenith: null, horizon: null, haze: null, sun: null, light: null, sunStrength: 1, lightStrength: 1, sight: null };
  let any = false;
  for (const row of Array.isArray(rows) ? rows : []) {
    if (!Array.isArray(row) || typeof row[1] !== 'number' || !Number.isFinite(row[1])) continue;
    const [name, x] = row as [string, number], colour = COLOURS[name];
    if (colour) m[colour] = new THREE.Color(Math.max(0, Math.min(0xffffff, Math.round(x))));
    else if (name === 'mood:sun-strength') m.sunStrength = x / 100;
    else if (name === 'mood:light-strength') m.lightStrength = x / 100;
    else if (name === 'mood:sight' && x > 0) m.sight = x;
    else continue;
    any = true;
  }
  return any ? m : null;
}

/** Whether the sky or the haze has a colour of the world's own: then no look draws a sky of its own over it
 * (rendering/look/groups/sky.ts reads it as `scene.userData.skyMine`). Light asked for alone leaves a look its
 * sky, and the look leaves that light as it was asked (`scene.userData.lightMine`). */
export const hasSky = (m: Mood | null): boolean => !!m && !!(m.zenith || m.horizon || m.haze);

const t = new THREE.Color();
/** How bright a colour of the sky is drawn at `day` (0 night, 1 day), and how far it takes the place of the page's own. */
const lit = (day: number) => .07 + .93 * day, taken = (day: number) => .5 + .5 * day;
/** The sky's and the air's colours, over what the weather made of them: clouds grey a sky of one's own as any other, and a
 * thick fog hides it, but the haze keeps its colour in both (a yellow fog is yellow). */
export function paintSky(m: Mood, zenith: THREE.Color, horizon: THREE.Color, air: THREE.Color, day: number, cloud: number, fog: number): void {
  const k = taken(day), sky = k * (1 - .5 * cloud);
  const haze = m.haze ?? m.horizon;
  if (haze) air.lerp(t.copy(haze).multiplyScalar(lit(day)), k * (m.haze ? 1 : .6 * (1 - .5 * cloud)));
  if (m.zenith) zenith.lerp(t.copy(m.zenith).multiplyScalar(lit(day)), sky);
  if (m.horizon) horizon.lerp(t.copy(m.horizon).multiplyScalar(lit(day)), sky);
  if (!m.haze) return;
  // A haze one cannot see far in stands before the sky as well: else hills in yellow dust stand against a blue sky. A colour given for that part of the sky stays.
  const dust = m.sight ? Math.max(0, 1 - (m.sight / 800) ** 2) : 0, over = (given: THREE.Color | null) => Math.max(fog, given ? 0 : dust);
  horizon.lerp(air, .9 * over(m.horizon)); zenith.lerp(air, .6 * over(m.zenith));
}

/** Clear air is this thick when one sees `sight` metres: a twentieth of a thing's own colour is left at that distance. */
const thickness = (sight: number) => Math.sqrt(-Math.log(.05)) / sight;
/** The air's haze for an eye at height `y`; `own` the page's clear air, already thinned with height, `weather` what fog and
 * rain add to it. With a sight of the world's own the thicker of that and the weather counts, not both. What is thicker than
 * the page's own lies low, as a weather's fog does, so that a look from above still shows the ground. */
export function hazeOf(m: Mood | null, own: number, weather: number, y: number): number {
  if (!m?.sight) return own + weather;
  const thick = thickness(m.sight), low = 1 / (1 + Math.max(0, y - 6) / 10);
  return Math.max(thick <= own ? thick : own + (thick - own) * low, weather);
}

/** The light on things goes this far towards the colour given, by day; the sky goes all the way. */
const LEAN = .65;
/** A light's colour is at least this bright (its strongest part), so that faces stay readable under a dark one. */
const LEAST = .5;
const light = (c: THREE.Color): THREE.Color => { const most = Math.max(c.r, c.g, c.b); t.copy(c); return most >= LEAST ? t : most > 1e-3 ? t.multiplyScalar(LEAST / most) : t.setScalar(LEAST); };

/** The colours of the sun's light and of the sky's light on things, over whoever writes them (Daylight, the light's look). */
export class MoodLight {
  private readonly tints: [TintedColor, 'sun' | 'light'][];
  private on = false;
  constructor(sun: () => THREE.Color | null, light: () => THREE.Color | null) { this.tints = [[new TintedColor(sun), 'sun'], [new TintedColor(light), 'light']]; }
  /** By night these lights are the moon's and the night sky's: they take only a breath of the colour. */
  apply(m: Mood | null, day: number): void {
    if (!m?.sun && !m?.light) return this.restore();
    this.on = true;
    for (const [tint, part] of this.tints) {
      const c = m[part], base = tint.sample();
      if (!base) continue;
      if (c) { const to = light(c); tint.write(to.lerp(base, 1 - LEAN * (.2 + .8 * day))); } else tint.restore();
    }
  }
  restore(): void { if (!this.on) return; this.on = false; for (const [tint] of this.tints) tint.restore(); }
}
