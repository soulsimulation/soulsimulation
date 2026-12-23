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
  mars: { dust: '#b48a5e', reach: [0.42, 0.42], rows: [
    row(40, '#8c7359', '#cab493', '#e6d2ae', 0.3, '#fff6e2', '#fff1dc'),
    row(16, '#836e5a', '#c0a789', '#cfc6b8', 0.36, '#fbf6ea', '#fdf0de'),
    row(6, '#7a6e5e', '#b6a285', '#5a9bc8', 0.72, '#e2ebff', '#eef0f2'),
    row(-1, '#484239', '#867664', '#4a95ca', 0.7, '#bcd6f9', '#e2e9f2'),
    row(-8, '#292623', '#403b35', '#2a5a7a', 0.2, '#4a7fa4', '#e2e9f2'),
    row(-16, '#1e1b18', '#2c2824', '#000000', 0, '#2c2824', '#e2e9f2'),
  ] },
  /** The same with less brown in it, and cooler and lighter overhead. */
  'mars-held': { dust: '#bb9a76', reach: [0.42, 0.42], rows: [
    row(40, '#948e84', '#d0c4b0', '#e8dec9', 0.28, '#fffaf0', '#fff3e2'),
    row(16, '#8a857d', '#c8b8a2', '#d2d0c9', 0.36, '#fbf9f4', '#fef2e2'),
    row(6, '#7f7f7b', '#bcb1a1', '#66a5d4', 0.74, '#e4edff', '#f1f1f1'),
    row(-1, '#4e4f50', '#90877b', '#509dcf', 0.72, '#c0d9fb', '#e4eaf2'),
    row(-8, '#292725', '#413d38', '#2c5e80', 0.2, '#4e84aa', '#e4eaf2'),
    row(-16, '#1d1b19', '#2b2826', '#000000', 0, '#2b2826', '#e4eaf2'),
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
