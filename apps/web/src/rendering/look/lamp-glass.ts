// #10198: a small lamp by day is a ball of thick amber glass (groups/glow.ts, `amber`). Through it one sees its surroundings
// upside down, as through any solid ball of glass, in the glass's own colour: deeper towards the rim. It mirrors what is above
// it, and the sun goes through and gathers on the far side. What it shows of a hall is the picture that the other glass
// mirrors there (groups/reflections.ts), two lookups more on the ball's own pixels; without that picture, the sky's light.
import * as THREE from 'three';
import { insidePicture, MEET, mirrorPlace } from './groups/reflections.ts';
import type { LookShader } from './registry.ts';

export const amberUniforms = {
  /** The hall, and in `uAmberNow`: how much of the glass is seen now (it goes with the day), whether there is a picture. */
  uAmberHall: { value: null as THREE.Texture | null }, uAmberNow: { value: new THREE.Vector2(0, 0) },
  /** What white light has left after the thickness 1. */
  uAmberGlass: { value: new THREE.Color(0.9, 0.46, 0.09) }, ...mirrorPlace,
};
/** Each frame: `share` of the glass that is seen. */
export function amberNow(share: number, strength: number) {
  const hall = insidePicture(); amberUniforms.uAmberHall.value = hall; amberUniforms.uAmberNow.value.set(share, hall ? strength : 0);
}

const OF_LIGHT = 'const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight';
const PARS = /* glsl */`uniform samplerCube uAmberHall; uniform vec2 uAmberNow; uniform vec3 uAmberGlass;
vec3 amberSun = vec3( 0.0 );
// into the ball at n, seen along - v: the far side's normal, and the length of the way there in radii
vec4 amberFar( const in vec3 v, const in vec3 n ) { vec3 d = refract( - v, n, 1.0 / 1.5 ); float way = - 2.0 * dot( n, d ); return vec4( n + d * way, way ); }
vec3 amberAlong( const in vec3 d, const in float rough ) {
	vec3 ray = transformDirectionByInverseViewMatrix( d, viewMatrix );
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
		return uAmberNow.y > 0.0 ? textureLod( uAmberHall, envMapRotation * mirrorMeet( ray ), roughnessToMip( rough ) ).rgb * uAmberNow.y : textureLod( envMap, envMapRotation * ray, roughnessToMip( rough ) ).rgb * envMapIntensity;
	#else
		return vec3( 0.0 );
	#endif
}`;
const LIGHT = /* glsl */`
void RE_Direct_Amber( ${OF_LIGHT} ) {
	RE_Direct_Physical( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	if ( uAmberNow.x <= 0.0 ) return;
	vec3 l = directLight.direction; float from = max( dot( geometryNormal, l ), 0.0 ), through = max( - dot( geometryNormal, l ), 0.0 );
	float gathered = smoothstep( 0.90, 1.0, - dot( amberFar( geometryViewDir, geometryNormal ).xyz, l ) );
	float high = saturate( dot( geometryNormal, normalize( l + geometryViewDir ) ) ), narrow = high * high * ( 0.0009 - 1.0 ) + 1.0;
	// the sun gathered on the far side, seen through the ball; where it comes out; and its image on the skin
	amberSun += directLight.color * ( pow( uAmberGlass, vec3( 0.8 ) ) * ( 1.8 * gathered + 0.5 * through * through * through + 0.05 * from ) + 0.0000029 / ( narrow * narrow ) * from );
}
#undef RE_Direct
#define RE_Direct RE_Direct_Amber`;
const BODY = /* glsl */`if ( uAmberNow.x > 0.0 ) {
	vec3 amberV = normalize( vViewPosition ); float amberFacing = saturate( dot( normal, amberV ) ), amberEdge = 1.0 - amberFacing;
	vec4 amberBack = amberFar( amberV, normal ); vec3 amberIn = refract( - amberV, normal, 1.0 / 1.5 ), amberOut = refract( amberIn, - amberBack.xyz, 1.5 );
	float amberSkin = 0.12 + 0.88 * pow( amberEdge, 5.0 );
	vec3 amberSeen = amberAlong( normalize( amberOut ), 0.12 ) * pow( uAmberGlass, vec3( 0.75 * amberBack.w + 1.8 * pow( amberEdge, 2.6 ) ) );
	vec3 amberLook = amberSeen * ( 1.0 - amberSkin ) + amberAlong( reflect( - amberV, normal ), 0.06 ) * amberSkin + amberSun + 0.12 * reflectedLight.indirectDiffuse * uAmberGlass + totalEmissiveRadiance;
	outgoingLight = mix( outgoingLight, amberLook, uAmberNow.x );
}`;

/** Into a lit material's text, all or nothing. */
export function putAmber(shader: LookShader): boolean {
  const { fragmentShader } = shader, at = ['#include <lights_physical_pars_fragment>', '#include <opaque_fragment>'];
  if (!at.every((a) => fragmentShader.includes(a)) || !THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')) return false;
  const meet = fragmentShader.includes('vec3 mirrorMeet(') ? '' : MEET;
  shader.fragmentShader = fragmentShader.replace(at[0], () => `${at[0]}\n${meet}\n${PARS}\n${LIGHT}`).replace(at[1], () => `${BODY}\n${at[1]}`);
  return true;
}
