/** The town's shadows (#11785) as every program knows them from the first picture on: one answer from two maps. The maps themselves are
 *  drawn after the first visit's card, by code that comes then (./town-sun.ts); until there is one, nothing is different. */
import * as THREE from 'three';
import { cardGone } from '../../start/arrival-marks.ts';
import { loadAlone } from '../../start/quietly.ts';
import { insertShaderText, lookWarn } from './material-hooks.ts';
import { lookProbe, type LookFrame, type LookFrameContext, type LookPatch } from './registry.ts';
import type { TownSun } from './town-sun.ts';

/** The page's square is asked up to this half size, metres: from there on a chair's or a lamp's shadow is a pixel or two wide, and
 *  the square's texels are no longer much finer than the town's map's. */
export const NEAR_MOST = 120;
/** One map gives way to the other in so many seconds. */
const FADE = 0.5;

export const townUniforms = {
  tTown: { value: null as THREE.Texture | null }, uTownAt: { value: new THREE.Matrix4() },
  /** Half a texel of it, across and down; how much nearer to the sun a point asks at least, and how far off its surface that must bring it, both in the map's depth. */
  uTownMap: { value: new THREE.Vector4(0, 0, 0, 0) },
  /** How much of it is there; how much of the page's fine square; that one's radius and the width of its fade, of the square's half size. */
  uTown: { value: new THREE.Vector4(0, 1, 1, 0.2) },
};
/** One answer from two maps. The fine one counts up to a circle round what the camera looks at, whose radius goes with the
 *  distance and not in the steps of the square it lies in; the coarse one from there on. What moves fades out towards the end
 *  of its square. The text is as short as it can be, and the point's place in the coarse map comes from the vertices: a driver
 *  works a tenth of a second on each program that has it, and all of that is in front of a first visit's picture. */
const WHEN = '#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )';
const PLACE = /* glsl */`${WHEN}
uniform mat4 uTownAt; uniform vec4 uTownMap; varying vec3 vTown;
#endif`;
// it asks from nearer to the sun, along the sun's own ray: off the surface along its normal, every shadow would end too soon
const PUT = /* glsl */`${WHEN}
	vTown = ( uTownAt * worldPosition ).xyz;
	vTown.z += uTownMap.z - uTownMap.w / max( abs( dot( shadowWorldNormal, normalize( vec3( uTownAt[ 0 ].z, uTownAt[ 1 ].z, uTownAt[ 2 ].z ) ) ) ), 0.3 );
#endif`;
/** `townRead` is the page's own sixteen reads (../WorldLook.ts) at the same places, in fewer words: the page's two maps are 2048 texels wide or more
 *  wherever this is, so its five reads for small ones are left out, and a turn by the golden angle from read to read takes the place of sixteen sines.
 *  A surface may ask for fewer (`SUN_READS`: a crown's leaves, plant-surface.ts). */
const GLSL = /* glsl */`${WHEN}
#define LOOK_SUN_SHADE townSunShade()
#ifndef SUN_READS
#define SUN_READS 16
#endif
uniform highp sampler2DShadow tTown; uniform vec4 uTownMap, uTown; varying vec3 vTown;
float townRead( sampler2DShadow map, DirectionalLightShadow s, vec4 at, vec2 d ) {
	float lit = 0.0, wide = s.shadowRadius / s.shadowMapSize.x; at.z += s.shadowBias;
	if ( max( abs( at.x - 0.5 ), abs( at.y - 0.5 ) ) > 0.5 || at.z > 1.0 ) return 1.0;
	for ( int k = 0; k < SUN_READS; k ++ ) { lit += texture( map, vec3( at.xy + d * sqrt( ( float( k ) + 0.5 ) / float( SUN_READS ) ) * wide, at.z ) ); d = vec2( - 0.73736888 * d.x - 0.67549029 * d.y, 0.67549029 * d.x - 0.73736888 * d.y ); }
	return mix( 1.0, lit / float( SUN_READS ), s.shadowIntensity );
}
float townSunShade() {
	float away = 2.0 * length( vDirectionalShadowCoord[ 0 ].xy - 0.5 ), fine = 1.0 - uTown.x * ( 1.0 - uTown.y * ( 1.0 - smoothstep( uTown.z - uTown.w, uTown.z, away ) ) );
	vec3 a = vec3( uTownMap.xy, 0.0 ), b = vec3( - a.x, a.yz );
	float far = 0.25 * ( texture( tTown, vTown + a ) + texture( tTown, vTown - a ) + texture( tTown, vTown + b ) + texture( tTown, vTown - b ) );
	far = max( far, step( 0.5, max( abs( vTown.x - 0.5 ), abs( vTown.y - 0.5 ) ) ) );
	float held = 1.0 - uTown.x * smoothstep( 0.85, 1.0, max( abs( vDirectionalShadowCoord[ 0 ].x - 0.5 ), abs( vDirectionalShadowCoord[ 0 ].y - 0.5 ) ) * 2.0 );
	float phi = interleavedGradientNoise( gl_FragCoord.xy ) * PI2; vec2 d = vec2( cos( phi ), sin( phi ) );
	float lit = mix( far, townRead( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ], vDirectionalShadowCoord[ 1 ], d ), fine );
	return min( lit, mix( 1.0, townRead( directionalShadowMap[ 0 ], directionalLightShadows[ 0 ], vDirectionalShadowCoord[ 0 ], d ), held ) );
}
#endif`;
const LIT = new Set(['MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshLambertMaterial', 'MeshPhongMaterial', 'MeshToonMaterial']);
export const townShadePatch: LookPatch = {
  id: 'town-shade', order: 5, uniforms: townUniforms,
  applies: (material, _object, { light, subjects }, tier) => tier === 'full' && light.townShadows > 0 && !(light.wholeShadows && subjects.box) && LIT.has(material.type),
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <shadowmap_pars_vertex>', PLACE) && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', PUT)
    && insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', GLSL),
};

export function townSun(load = () => loadAlone(() => import('./town-sun.ts'))): LookFrame {
  let town: TownSun | null = null, code: Awaited<ReturnType<typeof load>> | null = null, asked = false;
  const { uTown } = townUniforms, stop = () => { town?.dispose(); town = null; uTown.value.set(0, 1, 1, 0.2); townUniforms.tTown.value = null; };
  return {
    id: 'town-sun', order: -94,
    start() { const unask = lookProbe('__townSun', () => town && { ...town.stats, shares: uTown.value.toArray() }); return () => { unask(); stop(); }; },
    frame({ renderer, camera, target, light, daylight, tier, shot, dt, record: { light: k, subjects: { box } } }: LookFrameContext) {
      const { sun, baked } = light;
      if (!k.townShadows || (k.wholeShadows && box) || tier !== 'full' || !baked || renderer.capabilities.maxTextureSize < k.townShadows || (town && town.wide !== k.townShadows)) { if (town) stop(); return; }
      // until the world has a clock the page puts up a sun of its own; and the first visit's card goes first
      if (!town && (daylight === null || !cardGone())) return;
      if (!code) { if (!asked) { asked = true; void load().then((it) => { code = it; }, (e: unknown) => lookWarn('town-sun', e)); } return; }
      (town ??= new code.TownSun(renderer, baked, k.townShadows)).aim(sun, performance.now(), shot, camera);
      const { value } = uTown, step = shot ? 1 : dt / FADE, half = sun.shadow.camera.right, wants = half <= NEAR_MOST ? 1 : 0, go = (v: number, to: number) => v + Math.min(step, Math.max(-step, to - v));
      value.x = go(value.x, town.ready ? 1 : 0); value.y = go(value.y, wants);
      const radius = Math.min(half, Math.max(24, camera.position.distanceTo(target) * 0.9 + 12)); value.z = radius / half; value.w = 0.3 * value.z;
    },
  };
}
