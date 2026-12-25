// Small scattered things (pebbles, dry tufts): each is drawn only as far as it is more than about 2 points of the picture high,
// growing in from nothing at its foot, and none is made for a phone.
import * as THREE from 'three';
import { browserQuality } from '../quality-tier.ts';
import { variantOf } from './material-variants.ts';
import { vertexMaterial } from './soup.ts';

/** Are small things made for this page? Not on a phone; a page without a screen (tests, workers) counts as a computer. */
export function smallThings(): boolean { try { return browserQuality().tier !== 'phone'; } catch { return true; } }
/** A leaf takes the light it is given from both sides: the page would turn the light round on its back, and half the leaves would be black. */
const bothSides = (fragment: string) => fragment.replace('#include <normal_fragment_begin>', THREE.ShaderChunk.normal_fragment_begin.replace(/float faceDirection = [^;]*;/, 'float faceDirection = 1.0;'));
/** The shared vertex-colour material for single leaves. */
export const leafMaterial = (): THREE.MeshStandardMaterial => variantOf(vertexMaterial(), 'single leaves', (m) => {
  m.name = 'single leaves'; m.onBeforeCompile = (shader) => { shader.fragmentShader = bothSides(shader.fragmentShader); }; m.customProgramCacheKey = () => 'single-leaves';
});
/** How far away (m) a thing of size 1 whose shape is `tall` high is still seen: 2 points of a picture of 1080 lines. */
export const smallReach = (tall: number) => Math.round(650 * tall);
/** The shared vertex-colour material for things whose shape is `tall` high at size 1. */
export function smallMaterial(tall: number): THREE.MeshStandardMaterial {
  const reach = smallReach(tall);
  return variantOf(vertexMaterial(), `small ${reach}`, (m) => {
    m.name = 'small scattered things';
    m.onBeforeCompile = (shader) => { shader.fragmentShader = bothSides(shader.fragmentShader); shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>
#ifdef USE_INSTANCING
{ float reach = ${reach}.0 * length(instanceMatrix[1].xyz); transformed *= 1.0 - smoothstep(0.7 * reach, reach, distance(cameraPosition, (modelMatrix * vec4(instanceMatrix[3].xyz, 1.0)).xyz)); }
#endif`); };
    m.customProgramCacheKey = () => `small-scatter/2:${reach}`;
  });
}
