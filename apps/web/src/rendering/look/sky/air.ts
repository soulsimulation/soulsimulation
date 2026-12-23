// The skies a world can have in place of the page's own (#9997): what the air shows overhead, at the horizon and around the
// sun, by the sun's height. Colours are as seen on the screen; between two rows they go over smoothly, in light.
//
// Mars, from published descriptions of what the rovers saw: fine dust hangs in the air at all times. It takes the blue out of
// daylight, so the sky is a yellowish brown, paler low down and toward the sun, browner overhead. The same grains send
// blue light on almost straight ahead, so close around a low sun the sky is blue, in the midst of a grey-brown one.
import * as THREE from 'three';

type Row = {
  /** Height of the sun, degrees. */
  sun: number;
  zenith: string; horizon: string;
  /** The wide glow around the sun: its light is added to the sky's, `glow` times. */
  around: string; glow: number;
  /** The colour right beside the sun, which the sky reaches there. */
  near: string;
  /** Colour of the sun's own light on things. Its strength stays the page's. */
  light: string;
};
export type SkyAir = {
  /** From the highest sun down. */
  rows: readonly Row[];
  /** Colour the air goes toward in a dust storm. */
  dust: string;
  /** How far the wide glow reaches, radians to 1/e, under a high and a low sun. */
  reach: readonly [number, number];
};
const row = (sun: number, zenith: string, horizon: string, around: string, glow: number, near: string, light: string): Row => ({ sun, zenith, horizon, around, glow, near, light });

export const SKIES = {
  /** As the rovers' cameras show it in natural colour. */
  mars: { dust: '#b48a5e', reach: [0.42, 0.34], rows: [
    row(40, '#9c8266', '#d2bea0', '#e6d2ae', 0.3, '#fff6e2', '#fff1dc'),
    row(16, '#85705b', '#c1a98a', '#cfc6b8', 0.34, '#fbf6ea', '#fdf0de'),
    row(6, '#594b42', '#977e69', '#5f98d0', 0.5, '#d6eaff', '#eef0f2'),
    row(-1, '#362f30', '#6b594f', '#3f86cf', 0.55, '#b2d6fb', '#e2e9f2'),
    row(-8, '#15151a', '#2d2828', '#27507e', 0.2, '#4a78a8', '#e2e9f2'),
    row(-16, '#0b0c10', '#17171b', '#000000', 0, '#17171b', '#e2e9f2'),
  ] },
  /** The same with less brown in it, and cooler and lighter overhead. */
  'mars-held': { dust: '#bb9a76', reach: [0.42, 0.36], rows: [
    row(40, '#a29b8f', '#d6c9b4', '#e8dec9', 0.28, '#fffaf0', '#fff3e2'),
    row(16, '#8d887f', '#cab9a2', '#d2d0c9', 0.36, '#fbf9f4', '#fef2e2'),
    row(6, '#5f5e5d', '#a09183', '#6aa3da', 0.52, '#daecff', '#f1f1f1'),
    row(-1, '#3a3a3f', '#756a62', '#468dd6', 0.56, '#b7dafd', '#e4eaf2'),
    row(-8, '#15161c', '#2f2c2b', '#2a5483', 0.2, '#4e7dae', '#e4eaf2'),
    row(-16, '#0a0c12', '#17181d', '#000000', 0, '#17181d', '#e4eaf2'),
  ] },
} satisfies Record<string, SkyAir>;
/** 'page': the page's own sky. */
export type SkyKind = 'page' | keyof typeof SKIES;
export const airOf = (kind: SkyKind | SkyAir): SkyAir | null => (typeof kind === 'object' ? kind : kind === 'page' ? null : SKIES[kind] ?? null);

export type AirNow = { zenith: THREE.Color; horizon: THREE.Color; around: THREE.Color; glow: number; near: THREE.Color; light: THREE.Color; reach: number };
export const airNow = (): AirNow => ({ zenith: new THREE.Color(), horizon: new THREE.Color(), around: new THREE.Color(), glow: 0, near: new THREE.Color(), light: new THREE.Color(), reach: 0 });
const COLOURS = ['zenith', 'horizon', 'around', 'near', 'light'] as const;
const ease = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const to = new THREE.Color();

/** The air under a sun this many degrees up, with this much of a dust storm in it (0 to 1). */
export function readAir(air: SkyAir, sun: number, storm: number, out: AirNow): AirNow {
  const { rows } = air; let i = 0;
  while (i < rows.length - 2 && sun < rows[i + 1].sun) i++;
  const a = rows[i], b = rows[i + 1], t = 1 - ease(b.sun, a.sun, sun);
  for (const c of COLOURS) out[c].set(a[c]).lerp(to.set(b[c]), t);
  out.glow = a.glow + (b.glow - a.glow) * t;
  out.reach = air.reach[1] + (air.reach[0] - air.reach[1]) * ease(2, 25, sun);
  if (storm > 0) {   // thick dust: one colour from the horizon up, the sun's glow drowned in it
    const lit = luma(out.horizon); to.set(air.dust); to.multiplyScalar(lit * 0.9 / luma(to));
    out.horizon.lerp(to, storm * 0.8); out.zenith.lerp(to, storm * 0.75); out.glow *= 1 - 0.5 * storm; out.reach *= 1 + 0.6 * storm;
  }
  return out;
}
export const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
/** `hue` at the brightness of `as`. */
export function asBrightAs(hue: THREE.Color, as: THREE.Color, out: THREE.Color): THREE.Color { const k = luma(as) / Math.max(1e-5, luma(hue)); return out.copy(hue).multiplyScalar(k); }
