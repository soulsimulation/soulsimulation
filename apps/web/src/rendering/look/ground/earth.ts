// #9942: things made of the land's own earth: a mound over a buried home, a bank, a heap. Such a thing says so by its colour alone,
// which whoever made it took from the land. Where a matt, plain surface has that colour it wears the ground of the look; the rest of
// the same thing (its pipe, its slab) stays as it is.
import * as THREE from 'three';
import { luma } from '../sky/air.ts';

/** How far a colour may lie from the land's: its hue (each colour over its own brightness, the length of the difference), whole
 *  up to the first number and not at all from the second; and its brightness, in doublings. Tight: a mound has the land's colour
 *  to 0.02, light and dark sand differ by 0.06; oak lies at 0.10, a plank at 0.11, leather at 0.2, clay and brick past 0.6. */
export const HUE = [0.07, 0.1] as const, LIGHT = [0.7, 1.2] as const;
const step = (from: number, to: number, v: number) => THREE.MathUtils.smoothstep(v, from, to);
/** Is this colour the land's? 0 to 1; the shader (`EARTH_IS`) works out the same. */
export function likeLand(c: THREE.Color, land: THREE.Color): number {
  const a = Math.max(luma(c), 0.002), b = Math.max(luma(land), 0.002);
  return (1 - step(...HUE, Math.hypot(c.r / a - land.r / b, c.g / a - land.g / b, c.b / a - land.b / b))) * (1 - step(...LIGHT, Math.abs(Math.log2(a / b))));
}
const n = (v: number) => v.toFixed(3), K = 'vec3( 0.2126, 0.7152, 0.0722 )';
/** A world lays grounds of several colours over one another: so many of them count. */
export const LANDS = 6;
/** `groundEarth`: how much of the ground this point wears. */
export const EARTH_IS = /* glsl */`
float groundEarth = 0.0;
for ( int i = 0; i < ${LANDS}; i ++ ) {
  float a = max( dot( groundOwn, ${K} ), 0.002 ), b = max( dot( uGroundEarth[ i ], ${K} ), 0.002 );
  groundEarth = max( groundEarth, ( 1.0 - smoothstep( ${n(HUE[0])}, ${n(HUE[1])}, length( groundOwn / a - uGroundEarth[ i ] / b ) ) ) * ( 1.0 - smoothstep( ${n(LIGHT[0])}, ${n(LIGHT[1])}, abs( log2( a / b ) ) ) ) );
}
`;

const SAMPLES = 400, one = new THREE.Color();
/** Some of a shape's corners, each with the colour it is drawn in. */
function corners(mesh: THREE.Mesh, each: (c: THREE.Color) => void): number {
  const m = mesh.material as THREE.MeshStandardMaterial, colours = m.vertexColors ? mesh.geometry.attributes.color : undefined;
  if (!colours) { each(one.copy(m.color)); return 1; }
  const by = Math.max(1, Math.floor(colours.count / SAMPLES)); let count = 0;
  for (let i = 0; i < colours.count; i += by, count++) each(one.setRGB(colours.getX(i), colours.getY(i), colours.getZ(i)).multiply(m.color));
  return count;
}
/** The colour a stretch of land has by itself, in the mean. */
export function landColour(mesh: THREE.Mesh, into: THREE.Color): THREE.Color {
  let r = 0, g = 0, b = 0; const count = corners(mesh, (c) => { r += c.r; g += c.g; b += c.b; }); return into.setRGB(r / count, g / count, b / count);
}
/** Matt, solid and plain: neither a picture nor metal nor anything that shines by itself. */
const plain = (m: THREE.MeshStandardMaterial) => m.isMeshStandardMaterial === true && !m.transparent && m.roughness >= 0.9 && m.metalness < 0.1 && !m.map && !m.normalMap && !m.name.startsWith('look ');
/** The colours of these stretches of land, each once; what is left of `into` repeats the first. */
export function landColours(meshes: readonly THREE.Mesh[], into: readonly THREE.Color[]): THREE.Color[] {
  const found: THREE.Color[] = [];
  for (const mesh of meshes) { if (found.length === into.length) break; const c = landColour(mesh, new THREE.Color()); if (!found.some((f) => likeLand(c, f) > 0.95)) found.push(c); }
  into.forEach((c, i) => c.copy(found[i] ?? found[0] ?? c)); return found;
}
const known = new WeakMap<THREE.BufferGeometry, Map<string, boolean>>();
/** Is a good part of this thing of the land's earth? Asked once for each shape, colour and land (its colours to 8 steps: not again for a hair's difference). */
export function ofEarth(mesh: THREE.Mesh, lands: readonly THREE.Color[]): boolean {
  const m = mesh.material as THREE.MeshStandardMaterial; if (Array.isArray(m) || !plain(m)) return false;
  let had = known.get(mesh.geometry); if (!had) known.set(mesh.geometry, had = new Map());
  const key = `${m.vertexColors}${m.color.getHex()}/${lands.map((l) => l.getHex() & 0xf8f8f8)}`; let is = had.get(key);
  if (is === undefined) { let like = 0; const count = corners(mesh, (c) => { if (lands.some((land) => likeLand(c, land) > 0.5)) like++; }); had.set(key, is = like >= count * 0.25); }
  return is;
}
