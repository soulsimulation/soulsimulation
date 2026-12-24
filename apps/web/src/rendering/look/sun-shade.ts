/** How a lit surface asks for the sun's shadow while one map holds the whole space's (still-sun.ts, #10211). Then every
 *  surface in it has an answer, not only those in a square about the camera, and the answer must cost little. The page's
 *  own sixteen soft reads (../WorldLook.ts, stableShadowPCF) are taken near by, or eight over as wide a disk (`light.reads`,
 *  #10507: for weak cards; asked by a number, so both are one program). Farther off four are, always the same ones,
 *  with an edge about as soft: a read is four texels, weighed, and there a pixel is nearly as wide as a texel. Between
 *  the two one fades into the other, so that no line shows. What moves is not asked for where still things already take
 *  all the light. The page's own square, with what moves and what stands outside that space, ends a few metres from
 *  whoever looks: its shadows fade out towards its rim, so that none comes or goes in one step. */
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** Metres from the eye: only the sixteen up to the first, only the four from the second on. */
const NEAR = 12, FAR = 30;
/** The square's shadows fade over its last metres; `uSunRim`: how much of the square, side by side, that is. */
const RIM = 5;
export const sunShadeUniforms = { uSunRim: { value: 0 }, uSunReads: { value: 16 } };
/** Before each draw: the square as it stands now. */
export function tellSunRim(square: THREE.DirectionalLightShadow | undefined) { const c = square?.camera; sunShadeUniforms.uSunRim.value = c ? Math.min(0.5, RIM / (c.right - c.left)) : 0; }
const GLSL = /* glsl */`
#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )
#define LOOK_SUN_SHADE lookSunShade()
#define LOOK_SUN_STILL lookSunStill()
uniform float uSunRim, uSunReads;
/** One map at a place in it, by four reads at the corners of a turned square. */
float sunFour( sampler2DShadow map, vec2 size, float bias, vec2 to, vec3 at ) {
	at.z += bias;
	if ( any( lessThan( at.xy, vec2( 0.0 ) ) ) || any( greaterThan( at.xy, vec2( 1.0 ) ) ) || at.z > 1.0 ) return 1.0;
	vec2 a = to / size, b = vec2( - to.y, to.x ) / size;
	return 0.25 * ( texture( map, vec3( at.xy + a, at.z ) ) + texture( map, vec3( at.xy - a, at.z ) ) + texture( map, vec3( at.xy + b, at.z ) ) + texture( map, vec3( at.xy - b, at.z ) ) );
}
float sunFew( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) { return sunFour( map, size, bias, radius * vec2( 0.19, 0.38 ), at ); }
/** Eight: that square, and a wider one turned half way against it. */
float sunEight( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) { return 0.5 * ( sunFew( map, size, bias, radius, at ) + sunFour( map, size, bias, radius * vec2( 0.85, 0.28 ), at ) ); }
float sunRead( sampler2DShadow map, DirectionalLightShadow s, vec4 at, float far ) {
	float lit = 0.0;
	if ( far < 1.0 ) lit += ( 1.0 - far ) * ( uSunReads > 8.0 ? getShadow( map, s.shadowMapSize, 1.0, s.shadowBias, s.shadowRadius, at ) : sunEight( map, s.shadowMapSize, s.shadowBias, s.shadowRadius, at.xyz ) );
	if ( far > 0.0 ) lit += far * sunFew( map, s.shadowMapSize, s.shadowBias, s.shadowRadius, at.xyz );
	return mix( 1.0, lit, s.shadowIntensity );
}
float sunFar() { return smoothstep( ${NEAR.toFixed(1)}, ${FAR.toFixed(1)}, length( vViewPosition ) ); }
/** The sun's light left at this point, 0 to 1: by still things alone, and by everything. */
float lookSunStill() { return sunRead( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ], vDirectionalShadowCoord[ 1 ], sunFar() ); }
float lookSunShade() {
	float lit = lookSunStill();
	vec2 at = min( vDirectionalShadowCoord[ 0 ].xy, 1.0 - vDirectionalShadowCoord[ 0 ].xy ); float held = smoothstep( 0.0, max( uSunRim, 1e-4 ), min( at.x, at.y ) );
	return lit > 0.0 && held > 0.0 ? min( lit, mix( 1.0, sunRead( directionalShadowMap[ 0 ], directionalLightShadows[ 0 ], vDirectionalShadowCoord[ 0 ], sunFar() ), held ) ) : lit;
}
#endif`;

const LIT = new Set(['MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshLambertMaterial', 'MeshPhongMaterial', 'MeshToonMaterial']);
/** The page's lights chunk asks LOOK_SUN_SHADE where this text is (../WorldLook.ts, bakedSunShadowChunk). */
export const sunShadePatch: LookPatch = {
  id: 'sun-shade', order: 5,
  applies: (material, _object, { light, subjects }, tier) => tier === 'full' && light.wholeShadows && !!subjects.box && LIT.has(material.type),
  uniforms: sunShadeUniforms,
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', GLSL),
};
