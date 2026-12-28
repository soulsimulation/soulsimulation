// Ground palettes: what the terrain is made of, read by the entity layer's terrain colouring.
// `state.ground.palette` (patch 03) ∈ grass | desert | dust | sand | snow | rock | garden | playa | meadow | clay. The
// colour is a pure function of height above base, slope and a little positional noise, so every
// viewer paints the same ground. Owner: L3.
import * as THREE from 'three';
import { col, mottled, playaMottle } from './playa-mottle.ts';
import { areaAt, areasOf, coloursOf, madeOf, openOf, shareOf } from './own-ground.ts';
import { edenNoise, realismMacro } from './ground-field.ts';
import type { RGB } from './soup.ts';

import { GROUND_PALETTES } from '@souls/ground';
// #8148: the one list (content/ground/palettes.json), which the engine checks a creator's set by; each has a colour
// below (ground-palette.test.ts)
export { GROUND_PALETTES };
export type GroundPalette = string;
type P = { low: string; base: string; high: string; rock: string; snow?: number; snowC?: string; rockFrom: number; noise: number; shore: string };
const PAL: Record<GroundPalette, P> = {
  grass: { low: '#a89b6f', base: '#5f9a4c', high: '#7e8a6e', rock: '#8d8a84', snow: 140, snowC: '#f2f4f6', rockFrom: 0.7, noise: 0.05, shore: '#a89b6f' },
  garden: { low: '#8c8a5a', base: '#4f8f3e', high: '#5f8a4a', rock: '#7d8a70', snow: 160, snowC: '#eef2ee', rockFrom: 0.85, noise: 0.07, shore: '#8c8a5a' },
  desert: { low: '#c9a66b', base: '#d8b27a', high: '#c79565', rock: '#a8674a', rockFrom: 0.45, noise: 0.06, shore: '#bfa070' },
  dust: { low: '#b9a888', base: '#c8b896', high: '#b3a487', rock: '#9a8c78', rockFrom: 0.6, noise: 0.05, shore: '#a99a7c' },
  sand: { low: '#d8c59a', base: '#e2d1a4', high: '#d4c08e', rock: '#b8a27a', rockFrom: 0.55, noise: 0.04, shore: '#cdb88a' },
  snow: { low: '#dfe6ea', base: '#eef2f5', high: '#f6f8fa', rock: '#7f858c', snow: 0, snowC: '#f8fafc', rockFrom: 0.75, noise: 0.03, shore: '#c9d2d8' },
  rock: { low: '#8a857b', base: '#8f8a80', high: '#a19c92', rock: '#6f6b65', snow: 120, snowC: '#eef0f2', rockFrom: 0.5, noise: 0.08, shore: '#8a857b' },
  // MARSLAND-NEAR: the Salton Sea playa (pale crusted cream, tan drainage veins and dusty patches; mottling in playaMottle)
  // Eden: the old world's muted olive turf (#8a9b6e, sandy shore #b6ae89). The viewer adds the Eden realism ground shader
  // (lush/dry fields, blade texture, straw flecks; WorldEdenRealism 'ground') on top — see groundRealismFor.
  meadow: { low: '#b6ae89', base: '#7f9062', high: '#7e8a6e', rock: '#8d8a84', snow: 150, snowC: '#f2f4f6', rockFrom: 0.75, noise: 0.03, shore: '#b6ae89' },
  // the pale earth of a desert basin above its old shore, grey-beige with a breath of pink: mottled as the playa is, in its own tones
  clay: { low: '#8d8479', base: '#aaa298', high: '#9c9185', rock: '#8a7764', rockFrom: 0.5, noise: 0, shore: '#a29a90' },
  playa: { low: '#aaa8a2', base: '#b2b2b3', high: '#aaa392', rock: '#978d78', rockFrom: 0.5, noise: 0, shore: '#b4b4b1' },
};
/** A colour as ground can have it: a very pale one lies well under white, or the sun burns every form out of it, and leans
 *  to blue as snow under a sky does. */
function underWhite(hex: string): string {
  const c = new THREE.Color(hex), l = lum(c); if (l <= 0.4) return hex;
  const to = 0.4 + (l - 0.4) * 0.25, k = to / l, cool = ss(0.4, 0.8, l);
  return `#${c.setRGB(c.r * k * (1 - 0.05 * cool), c.g * k, c.b * k * (1 + 0.05 * cool)).getHexString()}`;
}
/** A palette's colours, or a ground's own over them (#11569, own-ground.ts): plain, neither mottled nor with the turf's
 *  shader, which paint in colours of their own; and no snow on a ground that was all snow. */
function ownOver(p: P, given: (string | undefined)[]): P {
  const [low, base, high, rock] = given.map((c) => c && underWhite(c));
  return { ...p, low: low ?? p.low, base: base ?? p.base, high: high ?? p.high, rock: rock ?? p.rock, shore: low ?? base ?? p.shore, noise: p.noise || 0.05, ...(p.snow === 0 ? { snow: undefined } : {}) };
}
const palOf = (palette: string | undefined): P => {
  const own = coloursOf(palette), p = PAL[(madeOf(palette) as GroundPalette) || 'grass'] ?? PAL.grass;
  return own ? ownOver(p, own) : p;
};
/** Palettes whose terrain also takes the Eden realism ground shader (presentation only). */
export const groundRealismFor = (palette: string | undefined) => openOf(palette) === 'meadow';
/** The level-ground colour of a palette (what a lawn's soft edge fades into). */
export const groundBaseFor = (palette: string | undefined) => palOf(palette).base;
/** The near colour of the generic horizon ring a world without a far-land thing gets (WorldEntityLayer.buildHorizon):
 *  grass keeps the ring's own green; any other palette its level ground, so a desert world has a desert horizon. */
export const horizonBaseFor = (palette: string | undefined) => (!palette || openOf(palette) === 'grass' || !(madeOf(palette)! in PAL) ? '#6f8f6a' : palOf(palette).base);
function n2(x: number, z: number) { const s = Math.sin(x * 12.9898 + z * 78.233) * 43758.5453; return s - Math.floor(s); }

/** The palette's colour before the playa mottling (height, slope, rock, snow); returns whether this height is mottled (where the palette is). */
function paint(p: P, c: THREE.Color, y: number, slope: number, base: number): boolean {
  const h = y - base;
  c.copy(h < -0.2 ? col(p.shore) : col(p.base));
  if (h < -0.2) c.lerp(col(p.low), Math.min(1, (-0.2 - h) / 1.5) * 0.6); // wet ground below the plain: shore → bed
  if (h > 40) c.lerp(col(p.high), Math.min(1, (h - 40) / 60));
  const rocky = Math.min(1, Math.max(0, (slope - p.rockFrom) / 0.9));
  c.lerp(col(p.rock), rocky);
  if (p.snow !== undefined && h > p.snow) c.lerp(col(p.snowC ?? '#f2f4f6'), Math.min(1, (h - p.snow) / 50));
  return h > -0.2;
}
const ss = (a: number, b: number, v: number) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
const lum = (c: { r: number; g: number; b: number }) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
/** Own colours lie in soft light and dark patches, so that one colour makes sand and not a painted sheet: patches of 3 to
 *  8 m in the wide ones of the open land (ground-field.ts), an eighth lighter and darker as one sees them (the page's tone
 *  curve takes a quarter of that away). The light ones are dusty (a dark earth's browner), the dark ones deeper in colour.
 *  A dark earth has them twice as strong: the
 *  tone curve leaves little of them there. A very pale ground, snow, has the wide ones alone, softer, and cool where it is dark. `turf`: the land's own shader lies
 *  over it, whose patches of green and straw are taken out beforehand. */
const DARK = 1;
function patched(c: THREE.Color, x: number, z: number, turf: boolean) {
  const l = lum(c), pale = ss(0.36, 0.5, l), dark = 1 - ss(0.02, 0.1, l), macro = realismMacro(x, z), wide = ss(0.28, 0.78, macro);
  const near = ss(0.25, 0.75, edenNoise(x * 0.16 + 7.3, z * 0.16 + 7.3) * 0.6 + edenNoise(x * 0.31 + 3.1, z * 0.31 + 3.1) * 0.4), t = pale * wide + (1 - pale) * (0.3 * wide + 0.7 * near), of = (t - 0.46) * (1 + DARK * dark);
  const cool = pale * (1 - t), dust = (1.9 - 1.12 * pale) * of, k = 1 - 0.3 * dust;
  let r = (1 + (0.72 - 0.36 * pale) * of) * (1 - 0.14 * cool), g = (1 + (0.68 - 0.38 * pale) * of) * (1 - 0.06 * cool), b = 1 + (0.62 - 0.44 * pale) * of;
  if (turf) {   // WorldEdenRealism.ts, its countryside: `tint` and, on the whole, what its blades and its grain leave
    const warm = edenNoise(x * 0.028 + 31, z * 0.028 + 31), all = (0.82 + 0.3 * macro) * 0.85;
    r /= (0.74 + 0.5 * wide) * (0.94 + 0.12 * warm) * all; g /= (0.97 + 0.11 * wide) * all; b /= (0.86 - 0.16 * wide) * (1.06 - 0.16 * warm) * all;
  }
  const lay = (v: number, tone: number) => Math.max(0.6 * v, v * k + tone * l * dust);
  c.setRGB(lay(c.r, 0.3 + 0.35 * dark) * r, lay(c.g, 0.42 - 0.04 * dark) * g, lay(c.b, 0.4 - 0.25 * dark) * b);
}
/** Snow laid on the ground, in the same patches: under white, cool where it is dark. */
export function laidSnow(hex: string): (x: number, z: number, grain: number) => RGB {
  const base = new THREE.Color(underWhite(hex)), c = new THREE.Color();
  return (x, z, grain) => { patched(c.copy(base), x, z, false); return [c.r * grain, c.g * grain, c.b * grain]; };
}
/** A colour given for level ground at (x, z) in a place with colours of its own; null where there is none. */
export function areaColourFor(palette: string | undefined): ((x: number, z: number) => string | null) | null {
  const areas = areasOf(palette);
  return areas.length ? (x, z) => { const c = areaAt(areas, x, z)?.colours[1]; return c ? underWhite(c) : null; } : null;
}
/** What lies on the ground, whatever it is, as the places with colours of their own paint it: `c` at (x, z) with theirs over
 *  it; null where the ground has none. `turf`: it is drawn with the land's own shader. */
export function areaPaintFor(palette: string | undefined, turf: boolean): ((c: RGB, x: number, z: number, grain: number) => RGB) | null {
  const areas = areasOf(palette).filter((a) => a.colours[1]).reverse(), base = areas.map((a) => new THREE.Color(underWhite(a.colours[1]!))), own = new THREE.Color();
  return areas.length ? (c, x, z, grain) => {
    areas.forEach((a, i) => {
      const k = shareOf(a, x, z); if (!k) return;
      patched(own.copy(base[i]), x, z, turf); own.multiplyScalar(grain);
      c = [c[0] + (own.r - c[0]) * k, c[1] + (own.g - c[1]) * k, c[2] + (own.b - c[2]) * k];
    });
    return c;
  } : null;
}
/** Terrain vertex colour for a palette (the grass palette reproduces today's colouring plus a little noise). `bare`: whoever
 *  draws it leaves the turf's shader out where a place has its own colours (own-ground-shader.ts). */
export function terrainColorFor(palette: string | undefined, bare = false): (c: THREE.Color, y: number, slope: number, base: number, x?: number, z?: number) => void {
  const open = palOf(palette), made = openOf(palette), dapple = mottled(made), mine = !!coloursOf(palette), turf = !bare && groundRealismFor(palette), own = new THREE.Color();
  const areas = areasOf(palette).map((a) => ({ a, p: ownOver(open, a.colours) })).reverse();   // the smallest last, over the others
  const grain = (p: P, c: THREE.Color, x: number, z: number) => { if (p.noise > 0) { const k = 1 + (n2(Math.floor(x / 4), Math.floor(z / 4)) - 0.5) * 2 * p.noise; c.r = Math.min(1, c.r * k); c.g = Math.min(1, c.g * k); c.b = Math.min(1, c.b * k); } };
  return (c, y, slope, base, x = 0, z = 0) => {
    if (paint(open, c, y, slope, base) && dapple) playaMottle(c, x, z, made);
    if (mine) patched(c, x, z, false);
    grain(open, c, x, z);
    for (const { a, p } of areas) {
      const k = shareOf(a, x, z); if (!k) continue;
      paint(p, own, y, slope, base); patched(own, x, z, turf); grain(p, own, x, z); c.lerp(own, k);
    }
  };
}
/** The tone of what grows at a place: in a ground with colours of its own it takes on a third of them. */
export function growthColorFor(palette: string | undefined): ReturnType<typeof terrainColorFor> {
  const own = terrainColorFor(palette); if (!palette?.includes('~')) return own;
  const plain = terrainColorFor(madeOf(palette)), worn = new THREE.Color();
  return (c, y, slope, base, x, z) => { plain(c, y, slope, base, x, z); own(worn, y, slope, base, x, z); c.lerp(worn, 1 / 3); };
}
/** Phone arrival (lane L3): for a mottled palette (no positional noise), the colour before the mottling and whether the
 *  vertex is mottled, so the mottling can run in a worker (playa-mottle.ts mottleColors); null for every other palette,
 *  and for one with places in colours of their own.
 *  `paint` then `playaMottle` where it returns true is exactly terrainColorFor. */
export function terrainColorDeferred(palette: string | undefined): ((c: THREE.Color, y: number, slope: number, base: number) => boolean) | null {
  const p = palOf(palette);
  if (!mottled(palette) || p.noise > 0) return null;
  return (c, y, slope, base) => paint(p, c, y, slope, base);
}
