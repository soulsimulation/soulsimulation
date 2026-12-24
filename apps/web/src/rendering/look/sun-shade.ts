/** How a lit surface asks for the sun's shadow while one map holds the whole space's (still-sun.ts, #10211). Then every
 *  surface in it has an answer, not only those in a square about the camera, and the answer must cost little. The page's
 *  own sixteen soft reads (../WorldLook.ts, stableShadowPCF) are taken near by. Farther off four are, always the same ones,
 *  with an edge about as soft: a read is four texels, weighed, and there a pixel is nearly as wide as a texel. Between
 *  the two one fades into the other, so that no line shows. What moves is not asked for where still things already take
 *  all the light. */
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** Metres from the eye: only the sixteen up to the first, only the four from the second on. */
const NEAR = 12, FAR = 30;
const GLSL = /* glsl */`
#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )
#define LOOK_SUN_SHADE lookSunShade()
#define LOOK_SUN_STILL lookSunStill()
/** One map at a place in it, by four reads at the corners of a turned square. */
float sunFour( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) {
	at.z += bias;
	if ( any( lessThan( at.xy, vec2( 0.0 ) ) ) || any( greaterThan( at.xy, vec2( 1.0 ) ) ) || at.z > 1.0 ) return 1.0;
	vec2 to = radius * vec2( 0.19, 0.38 ), a = to / size, b = vec2( - to.y, to.x ) / size;
	return 0.25 * ( texture( map, vec3( at.xy + a, at.z ) ) + texture( map, vec3( at.xy - a, at.z ) ) + texture( map, vec3( at.xy + b, at.z ) ) + texture( map, vec3( at.xy - b, at.z ) ) );
}
float sunRead( sampler2DShadow map, DirectionalLightShadow s, vec4 at, float far ) {
	float lit = 0.0;
	if ( far < 1.0 ) lit += ( 1.0 - far ) * getShadow( map, s.shadowMapSize, 1.0, s.shadowBias, s.shadowRadius, at );
	if ( far > 0.0 ) lit += far * sunFour( map, s.shadowMapSize, s.shadowBias, s.shadowRadius, at.xyz );
	return mix( 1.0, lit, s.shadowIntensity );
}
float sunFar() { return smoothstep( ${NEAR.toFixed(1)}, ${FAR.toFixed(1)}, length( vViewPosition ) ); }
/** The sun's light left at this point, 0 to 1: by still things alone, and by everything. */
float lookSunStill() { return sunRead( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ], vDirectionalShadowCoord[ 1 ], sunFar() ); }
float lookSunShade() {
	float lit = lookSunStill();
	return lit > 0.0 ? min( lit, sunRead( directionalShadowMap[ 0 ], directionalLightShadows[ 0 ], vDirectionalShadowCoord[ 0 ], sunFar() ) ) : lit;
}
#endif`;

const LIT = new Set(['MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshLambertMaterial', 'MeshPhongMaterial', 'MeshToonMaterial']);
/** The page's lights chunk asks LOOK_SUN_SHADE where this text is (../WorldLook.ts, bakedSunShadowChunk). */
export const sunShadePatch: LookPatch = {
  id: 'sun-shade', order: 5,
  applies: (material, _object, { light, subjects }, tier) => tier === 'full' && light.wholeShadows && !!subjects.box && LIT.has(material.type),
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', GLSL),
};
