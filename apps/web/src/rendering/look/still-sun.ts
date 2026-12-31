/** The sun's shadow of everything that stands still, whole (#10211).
 *
 *  The page keeps it in a square that follows the camera (../SunShadowCache.ts): beyond its edge nothing is shaded, and the
 *  edge runs over the floor with whoever walks. A world whose look names its space (`subjects.box`) gets one map of all of
 *  it instead, fitted to the box as the sun sees it. Whatever lies outside that map cannot be shaded by anything inside, so
 *  it has no edge to see; and it knows nothing of the camera, so nothing comes, goes or changes while one moves. What stands
 *  outside the box keeps its shadow in the page's square (still-sides.ts).
 *
 *  It is drawn anew when the sun has turned a little (SUN_STEP), or a still thing has come, gone or moved: a portion of its
 *  triangles a frame, into a spare map, which takes the other's place once it is complete. A change in between begins the
 *  round again. Until the first one is complete the page keeps its own. What moves keeps its shadow in the sun's own map.
 *
 *  Here is what every page knows of it: the question shaders ask, and when the map is wanted. The map itself is ./still-maps.ts. */
import * as THREE from 'three';
import { loadAlone } from '../../start/quietly.ts';
import { stillMap } from '../SunShadowCache.ts';
import { lookWarn } from './material-hooks.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';
import { tellSunRim } from './sun-shade.ts';
import type { StillSun } from './still-maps.ts';

/** "Is this point in the sun?", for shaders of the look's own (shafts, light from the ground): 1 in the sun, 0 in shade, one
 *  read of the still things' shadow. With `light.wholeShadows` it holds in the whole of `subjects.box`, in the air too, and
 *  outside it, where nothing in the box shades, it is 1; without, it knows only the page's square round the camera. Spread
 *  `sunAtUniforms` into the uniforms and put SUN_AT_GLSL after the precision lines. */
export const sunAtUniforms = { tSunStill: { value: null as THREE.Texture | null }, uSunStill: { value: new THREE.Matrix4() } };
export const SUN_AT_GLSL = /* glsl */`
uniform highp sampler2DShadow tSunStill; uniform mat4 uSunStill;
float lookSunAt( vec3 world ) {
	vec3 at = ( uSunStill * vec4( world, 1.0 ) ).xyz;
	return all( greaterThan( at, vec3( 0.0 ) ) ) && all( lessThan( at, vec3( 1.0 ) ) ) ? texture( tSunStill, at ) : 1.0;
}`;
export function tellSunAt({ sun, baked }: { sun: THREE.DirectionalLight; baked: THREE.DirectionalLight | null }) {
  const kept = stillMap(baked), shadow = kept?.map ? kept : sun?.shadow; if (!shadow) return;
  sunAtUniforms.tSunStill.value = shadow.map?.depthTexture ?? null; sunAtUniforms.uSunStill.value.copy(shadow.matrix);
}

/** The map's width in texels. */
export const STILL_WIDE = 3840;
export function stillSun(load = () => loadAlone(() => import('./still-maps.ts'))): LookFrame {
  let still: StillSun | null = null, code: Awaited<ReturnType<typeof load>> | null = null, asked = false;
  const stop = () => { still?.dispose(); still = null; };
  return {
    id: 'still-sun', order: -95, // after the sun's own strength, before whoever reads its maps
    start() { const unask = lookProbe('__stillSun', () => still?.stats); return () => { unask(); stop(); sunAtUniforms.tSunStill.value = null; }; },
    frame({ renderer, camera, light, daylight, tier, shot, record: { light: { wholeShadows }, subjects: { box } } }: LookFrameContext) {
      tellSunAt(light); tellSunRim(light.sun.shadow);
      if (!wholeShadows || !box || tier !== 'full' || !light.baked || renderer.capabilities.maxTextureSize < STILL_WIDE) { if (still) stop(); return; }
      if (!asked) { asked = true; void load().then((it) => { code = it; }, (e: unknown) => lookWarn('still-sun', e)); }
      // until the world has a clock the page puts up a sun of its own (../../light/daylight.ts): a map for that one would hold half a world, and at night nothing would be added to it. A world without a clock keeps the page's own map
      if (!code || (daylight === null && !still?.ready)) return;
      (still ??= new code.StillSun(renderer, light.baked)).aim(box, light.sun, performance.now(), shot, camera);
    },
  };
}
