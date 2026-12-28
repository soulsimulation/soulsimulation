/** How a lit surface asks for the sun's shadow while one map holds the whole space's (still-sun.ts, #10211). Then every
 *  surface in it has an answer, not only those in a square about the camera, and the answer must cost little. A soft edge
 *  is the mean of many texels, and one read gives four of them, weighed by where it falls. So the reads are placed and
 *  weighed by the texels themselves: nine cover 6 x 6, with a weight that ends at nothing, and the edge is as even as with the
 *  page's own sixteen (../WorldLook.ts, stableShadowPCF), whose places know nothing of the texels, and without their grain.
 *  Farther off, where a pixel is nearly as wide as a texel, four over 4 x 4 are enough; between the two one fades into the
 *  other, so that no line shows. With `light.placedReads` off it is the page's sixteen near by and four at the corners of
 *  a turned square farther off.
 *  What moves lies in a map of its own, with texels small enough that four do at any distance: nine there would blur a body
 *  no wider than a hand into a spot.
 *  What moves is not asked for where still things already take all the light. The page's own square, with what moves and
 *  what stands outside that space, ends a few metres from whoever looks: its shadows fade out towards its rim, so that none
 *  comes or goes in one step.
 *  The place a surface asks for lies a little off it, along the normal its points were made with. A thin thing drawn from both
 *  sides, a wall of one skin or a leaf, then asks from behind itself wherever the sun is on its other side, and lies in its
 *  own shade: such a one asks from the side the sun is on. */
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** Metres from the eye: only the many reads up to the first, only the four from the second on. Nine are cheap enough to last
 *  until a texel is hardly wider than a pixel, and two ways at once are asked only in a narrow ring. */
const NINE = [24, 30] as const, SIXTEEN = [12, 30] as const;
/** The square's shadows fade over its last metres; `uSunRim`: how much of the square, side by side, that is. */
const RIM = 5;
export const sunShadeUniforms = { uSunRim: { value: 0 } };
/** Before each draw: the square as it stands now. */
export function tellSunRim(square: THREE.DirectionalLightShadow | undefined) { const c = square?.camera; sunShadeUniforms.uSunRim.value = c ? Math.min(0.5, RIM / (c.right - c.left)) : 0; }
/** One map at a place in it: is there an answer at all. */
const HELD = /* glsl */`at.z += bias;
	if ( any( lessThan( at.xy, vec2( 0.0 ) ) ) || any( greaterThan( at.xy, vec2( 1.0 ) ) ) || at.z > 1.0 ) return 1.0;`;
/** Four reads over 4 x 4 texels: for one more map of the sun (town-sun.ts) too. */
export const SUN_FOUR = /* glsl */`
/** Four reads over 4 x 4 texels. A read between two texels gives both, in shares; all weights are 1 - t * t, with t = 1 at the rim. */
float sunFour( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) {
	${HELD}
	vec2 p = at.xy * size - 0.5, i = floor( p ), f = p - i, w1 = 1.0 - 0.25 * f * f, w3 = 1.0 - 0.25 * ( 2.0 - f ) * ( 2.0 - f );
	vec2 a = 1.0 - 0.25 * ( 1.0 + f ) * ( 1.0 + f ) + w1, b = 1.0 - 0.25 * ( 1.0 - f ) * ( 1.0 - f ) + w3, u = ( i - 0.5 + w1 / a ) / size, v = ( i + 1.5 + w3 / b ) / size, sum = a + b;
	return ( a.y * ( a.x * texture( map, vec3( u, at.z ) ) + b.x * texture( map, vec3( v.x, u.y, at.z ) ) )
		+ b.y * ( a.x * texture( map, vec3( u.x, v.y, at.z ) ) + b.x * texture( map, vec3( v, at.z ) ) ) ) / ( sum.x * sum.y );
}`;
const PLACED = /* glsl */`${SUN_FOUR}
/** The weight of texels so far from the point; the edge is as wide as a disc of this radius makes it, up to 6 texels. */
vec2 sunWeight( vec2 off, float radius ) { float wide = clamp( radius + 0.4, 1.0, 3.0 ); return max( 1.0 - off * off / ( wide * wide ), 0.0 ); }
/** Nine reads over 6 x 6 texels. */
float sunMany( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) {
	${HELD}
	vec2 p = at.xy * size - 0.5, i = floor( p ), f = p - i, w1 = sunWeight( 1.0 + f, radius ), w3 = sunWeight( 1.0 - f, radius ), w5 = sunWeight( 3.0 - f, radius );
	vec2 a = sunWeight( 2.0 + f, radius ) + w1, b = sunWeight( f, radius ) + w3, c = sunWeight( 2.0 - f, radius ) + w5, sum = a + b + c;
	vec2 u = ( i - 1.5 + w1 / max( a, 1e-4 ) ) / size, v = ( i + 0.5 + w3 / b ) / size, w = ( i + 2.5 + w5 / max( c, 1e-4 ) ) / size;
	return ( a.y * ( a.x * texture( map, vec3( u, at.z ) ) + b.x * texture( map, vec3( v.x, u.y, at.z ) ) + c.x * texture( map, vec3( w.x, u.y, at.z ) ) )
		+ b.y * ( a.x * texture( map, vec3( u.x, v.y, at.z ) ) + b.x * texture( map, vec3( v, at.z ) ) + c.x * texture( map, vec3( w.x, v.y, at.z ) ) )
		+ c.y * ( a.x * texture( map, vec3( u.x, w.y, at.z ) ) + b.x * texture( map, vec3( v.x, w.y, at.z ) ) + c.x * texture( map, vec3( w, at.z ) ) ) ) / ( sum.x * sum.y );
}`;
const SCATTERED = /* glsl */`
/** Four reads at the corners of a turned square. */
float sunFour( sampler2DShadow map, vec2 size, float bias, float radius, vec3 at ) {
	${HELD}
	vec2 to = radius * vec2( 0.19, 0.38 ), a = to / size, b = vec2( - to.y, to.x ) / size;
	return 0.25 * ( texture( map, vec3( at.xy + a, at.z ) ) + texture( map, vec3( at.xy - a, at.z ) ) + texture( map, vec3( at.xy + b, at.z ) ) + texture( map, vec3( at.xy - b, at.z ) ) );
}
#define sunMany( map, size, bias, radius, at ) getShadow( map, size, 1.0, bias, radius, vec4( at, 1.0 ) )`;
const glsl = (placed: boolean) => /* glsl */`
#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )
#define LOOK_SUN_STILL lookSunStill()
uniform float uSunRim;${placed ? PLACED : SCATTERED}
float sunRead( sampler2DShadow map, DirectionalLightShadow s, vec4 at, float far ) {
	float lit = 0.0;
	if ( far < 1.0 ) lit += ( 1.0 - far ) * sunMany( map, s.shadowMapSize, s.shadowBias, s.shadowRadius, at.xyz );
	if ( far > 0.0 ) lit += far * sunFour( map, s.shadowMapSize, s.shadowBias, s.shadowRadius, at.xyz );
	return mix( 1.0, lit, s.shadowIntensity );
}
float sunFar() { return smoothstep( ${(placed ? NINE : SIXTEEN).map((m) => m.toFixed(1)).join(', ')}, length( vViewPosition ) ); }
/** The sun's light left at this point, 0 to 1: by still things alone, and by everything. */
float lookSunStill() { return sunRead( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ], vDirectionalShadowCoord[ 1 ], sunFar() ); }
float lookSunShade() {
	float lit = lookSunStill();
	vec2 at = min( vDirectionalShadowCoord[ 0 ].xy, 1.0 - vDirectionalShadowCoord[ 0 ].xy ); float held = smoothstep( 0.0, max( uSunRim, 1e-4 ), min( at.x, at.y ) );
	return lit > 0.0 && held > 0.0 ? min( lit, mix( 1.0, sunRead( directionalShadowMap[ 0 ], directionalLightShadows[ 0 ], vDirectionalShadowCoord[ 0 ], ${placed ? '1.0' : 'sunFar()'} ), held ) ) : lit;
}
/* What is drawn from both sides may be a wall of one skin. Its shade is asked on the side the sun is on (SUNNY_SIDE), so where one sees it from the other side it says
 * nothing about what one sees: that side has no sun, however a map of fine relief bends its normal. Where light comes through, the shade is the other side's, as it should be. */
#if defined( DOUBLE_SIDED ) && ! defined( LOOK_LIT_THROUGH )
float lookSunSeen( float side ) { return side > - 0.2 ? smoothstep( - 0.2, 0.0, side ) * lookSunShade() : 0.0; }
#define LOOK_SUN_SHADE lookSunSeen( dot( nonPerturbedNormal, directLight.direction ) )
#else
#define LOOK_SUN_SHADE lookSunShade()
#endif
#endif`;

/** After three has worked out the two places (shadowmap_vertex): a map's third row says which way is deeper, away from the sun. */
const SUNNY_SIDE = /* glsl */`#if defined( USE_SHADOWMAP ) && defined( DOUBLE_SIDED ) && NUM_DIR_LIGHT_SHADOWS == 2
	#define SUNNY_SIDE( i ) if ( dot( shadowWorldNormal, vec3( directionalShadowMatrix[ i ][ 0 ][ 2 ], directionalShadowMatrix[ i ][ 1 ][ 2 ], directionalShadowMatrix[ i ][ 2 ][ 2 ] ) ) > 0.0 ) vDirectionalShadowCoord[ i ] -= 2.0 * ( directionalShadowMatrix[ i ] * vec4( shadowWorldNormal * directionalLightShadows[ i ].shadowNormalBias, 0.0 ) );
	SUNNY_SIDE( 0 ) SUNNY_SIDE( 1 )
#endif`;

const LIT = new Set(['MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshLambertMaterial', 'MeshPhongMaterial', 'MeshToonMaterial']);
/** The page's lights chunk asks LOOK_SUN_SHADE where this text is (../WorldLook.ts, bakedSunShadowChunk). */
export const sunShadePatch: LookPatch = {
  id: 'sun-shade', order: 5,
  applies: (material, _object, { light, subjects }, tier) => tier === 'full' && light.wholeShadows && !!subjects.box && LIT.has(material.type),
  uniforms: sunShadeUniforms,
  variant: ({ light }) => light.placedReads ? 'placed' : 'scattered',
  patch: (shader, { record }) => insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', SUNNY_SIDE)
    && insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', glsl(record.light.placedReads)),
};
