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
  /** #11978: the moon's colour, its width times the page's own, and how much of its face is lit (null: as the date has it), null for the page's own moon. */
  moon: { colour: THREE.Color; size: number; lit: number | null } | null;
  /** Times the page's own stars and Milky Way. */
  stars: number;
  /** Northern lights: their colour, what it fades into upward, and how strong (1: well seen on a clear night). */
  aurora: { low: THREE.Color; top: THREE.Color; strength: number } | null;
};
const COLOURS: Record<string, 'zenith' | 'horizon' | 'haze' | 'sun' | 'light'> = { 'mood:zenith': 'zenith', 'mood:horizon': 'horizon', 'mood:haze': 'haze', 'mood:sun': 'sun', 'mood:light': 'light' };
/** The page's own, for what is not said of a moon or of northern lights that are asked for. */
const MOON = new THREE.Color().setRGB(.96, .94, .88), LOW = 0x3dff9a, TOP = 0x7a4dff;
/** The mood the rows say, or null for none. A row the page does not know is left out: the world checks what is written. */
export function moodOf(rows: unknown): Mood | null {
  const m: Mood = { zenith: null, horizon: null, haze: null, sun: null, light: null, sunStrength: 1, lightStrength: 1, sight: null, moon: null, stars: 1, aurora: null };
  const moon = () => (m.moon ??= { colour: MOON.clone(), size: 1, lit: null }), aurora = () => (m.aurora ??= { low: new THREE.Color(LOW), top: new THREE.Color(TOP), strength: 1 });
  let any = false;
  for (const row of Array.isArray(rows) ? rows : []) {
    if (!Array.isArray(row) || typeof row[1] !== 'number' || !Number.isFinite(row[1])) continue;
    const [name, x] = row as [string, number], colour = COLOURS[name];
    const rgb = () => new THREE.Color(Math.max(0, Math.min(0xffffff, Math.round(x))));
    if (colour) m[colour] = rgb();
    else if (name === 'mood:sun-strength') m.sunStrength = x / 100;
    else if (name === 'mood:light-strength') m.lightStrength = x / 100;
    else if (name === 'mood:sight' && x > 0) m.sight = x;
    else if (name === 'mood:moon') moon().colour = rgb();
    else if (name === 'mood:moon-size' && x > 0) moon().size = x / 100;
    else if (name === 'mood:moon-lit') moon().lit = Math.max(0, Math.min(1, x / 100));
    else if (name === 'mood:stars') m.stars = Math.max(0, x / 100);
    else if (name === 'mood:aurora') aurora().low = rgb();
    else if (name === 'mood:aurora-top') aurora().top = rgb();
    else if (name === 'mood:aurora-strength') aurora().strength = Math.max(0, x / 100);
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
/** How bright a colour of the sky is drawn at `day` (0 night, 1 day), and how far it takes the place of the page's own: wholly from the
 * time the sun is a hand above the horizon, for most of it at night. */
const lit = (day: number) => .07 + .93 * day, taken = (day: number) => .6 + .4 * Math.min(1, day / .5);
const luma = (c: THREE.Color) => .2126 * c.r + .7152 * c.g + .0722 * c.b;
/** The colour given as it is drawn over `own`, the page's: dimmed with the day, but a dark one no further than to what the page's own sky
 * has there, or a deep violet would be black long before the sky is (#11978). */
const given = (c: THREE.Color, own: THREE.Color, day: number) => { const l = luma(c); return t.copy(c).multiplyScalar(Math.max(lit(day), Math.min(1, luma(own) / Math.max(l, 1e-5)))); };
/** Toward the darker, mixed as the eye sees it, by steps of brightness and not by amounts of light: a tenth of a pale sky is a tenth paler,
 * where the same tenth of its light alone made a deep violet grey (#11978). Toward the lighter by light, which there comes nearer. */
const seen = (a: number, b: number, k: number) => (b < a ? (Math.sqrt(a) * (1 - k) + Math.sqrt(b) * k) ** 2 : a + (b - a) * k);
const mix = (into: THREE.Color, to: THREE.Color, k: number) => { into.setRGB(seen(into.r, to.r, k), seen(into.g, to.g, k), seen(into.b, to.b, k)); };
/** The sky's and the air's colours, over what the weather made of them: clouds grey a sky of one's own as any other, and a
 * thick fog hides it, but the haze keeps its colour in both (a yellow fog is yellow). */
export function paintSky(m: Mood, zenith: THREE.Color, horizon: THREE.Color, air: THREE.Color, day: number, cloud: number, fog: number): void {
  const k = taken(day), sky = k * (1 - .5 * cloud);
  const haze = m.haze ?? m.horizon;
  if (haze) mix(air, given(haze, air, day), k * (m.haze ? 1 : .6 * (1 - .5 * cloud)));
  if (m.zenith) mix(zenith, given(m.zenith, zenith, day), sky);
  if (m.horizon) mix(horizon, given(m.horizon, horizon, day), sky);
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

const TURN = Math.PI * 2, smooth = (a: number, b: number, x: number) => { const k = Math.max(0, Math.min(1, (x - a) / (b - a))); return k * k * (3 - 2 * k); };
const side = new THREE.Vector3(), DEG = 180 / Math.PI;
/** A moon of a creator's own as the sky's program reads it. It is seen from when its upper rim is, however wide it is, and not from when
 * its middle is up. Where its phase is given, the light still falls from the sun's side, only from as far round as that phase wants. */
export function ownMoon(a: NonNullable<Mood['moon']>, usual: number, b: { moon: THREE.Vector3; sun: THREE.Vector3; illumination: number }, seen: number, u: { uMoonOwn: { value: THREE.Vector4 }; uMoonSun: { value: THREE.Vector4 }; uMoonUp: { value: number } }): void {
  const r = usual * a.size, up = Math.asin(Math.max(-1, Math.min(1, b.moon.y))) * DEG + Math.max(0, r - usual) * DEG;
  u.uMoonOwn.value.set(a.colour.r, a.colour.g, a.colour.b, r); u.uMoonUp.value = smooth(-1.5, 1.5, up) * seen;
  side.copy(b.sun).normalize();
  if (a.lit !== null) {
    const facing = 2 * a.lit - 1; side.addScaledVector(b.moon, -side.dot(b.moon));
    if (side.lengthSq() < 1e-6) side.set(b.moon.z, 0, -b.moon.x);
    side.normalize().multiplyScalar(Math.sqrt(1 - facing * facing)).addScaledVector(b.moon, -facing);
  }
  u.uMoonSun.value.set(side.x, side.y, side.z, a.lit ?? b.illumination);
}
/** Northern lights as the sky's program reads them (sky.ts): from dusk to dawn, by day only what is asked over 1 and faintly, thin
 * under cloud and fog. A curtain takes minutes to go its way; each turn starts again where it began, so nothing ever jumps. */
export function northernLights(a: NonNullable<Mood['aurora']>, u: { uAurora: { value: THREE.Vector4 }; uAuroraTop: { value: THREE.Color }; uAuroraAt: { value: THREE.Vector4 } }, day: number, cloud: number, fog: number, seconds: number): void {
  const night = 1 - smooth(.15, .6, day), strength = a.strength * night + Math.max(0, a.strength - 1) * .35 * (1 - night);
  // violet and red are darker to the eye than green: as much light of them would hardly be seen
  const seenAs = (c: THREE.Color) => Math.max(1, Math.min(2, Math.sqrt(.6 / Math.max(luma(c), 1e-3)))), k = seenAs(a.low);
  u.uAurora.value.set(a.low.r * k, a.low.g * k, a.low.b * k, strength * (1 - smooth(.5, .95, cloud)) * (1 - fog)); u.uAuroraTop.value.copy(a.top).multiplyScalar(seenAs(a.top));
  u.uAuroraAt.value.set((seconds * .021) % TURN, (seconds * .034) % TURN, (seconds * .027) % TURN, (seconds * .0016) % 2);
}
