// The surface of what is grown (#9941): veins, cells, pores, a waxy upper side and a matt under one, dust low down, and
// light through what is thin. It reads the vertex data of growth/sheet.ts; it samples no texture of its own.
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** Marks the materials this is for (`userData`). */
export const GROWN = 'grownSurface';
/** And those of them without pattern or relief: only colour, light through and the dark inside. A crown is thousands of leaves
 *  one behind the other, so a tree that stands in woods wears this near and far, and nothing changes as one comes near. */
export const GROWN_PLAIN = 'grownPlain';
export const surfaceUniforms = {
  /** World direction to the sun. */
  uPlantSun: { value: new THREE.Vector3(0, 1, 0) },
  /** Light through thin parts, bump, bloom (wax), dust. */
  uPlant: { value: new THREE.Vector4(1, 1, 1, 1) },
  uPlantDust: { value: new THREE.Color('#b0653a') },
  /** Metres the dust reaches up. */
  uPlantDustHigh: { value: 0.5 },
  /** How little a crown goes by the kept shadow maps yet, 1 to 0: while they still hold the plants it took the place of (grown-plants.ts). */
  uPlantNew: { value: 0 },
};

const VERTEX = /* glsl */`attribute vec4 grain;
attribute vec4 leaf;
varying vec4 vGrain;
varying vec4 vLeaf;
varying vec3 vPlantUp;
uniform vec3 uPlantSun;`;
/* The far side of a thin leaf is lit through it: its shadow is looked up on the sunny side, or the leaf would lie in its own. */
const SHADOW = /* glsl */`vGrain = grain; vLeaf = leaf;
vec3 plantNormal = transformedNormal;
vPlantUp = ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz;
{
	vec3 plantSun = ( viewMatrix * vec4( uPlantSun, 0.0 ) ).xyz;
	float plantAway = dot( transformedNormal, plantSun );
	transformedNormal = mix( transformedNormal, 2.2 * plantSun, leaf.x * smoothstep( 0.25, 0.0, plantAway ) );
}`;

const FRAGMENT = /* glsl */`varying vec4 vGrain;
varying vec4 vLeaf;
varying vec3 vPlantUp;
uniform vec4 uPlant;
uniform vec3 uPlantDust;
uniform float uPlantDustHigh;
/* cells round a tube before the pattern meets itself; 0: it need not */
float plantRound = 0.0;
float plantHash( vec2 p ) { if ( plantRound > 0.0 ) p.y = mod( p.y, plantRound ); vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
float plantNoise( vec2 p ) { vec2 i = floor( p ), f = fract( p ), u = f * f * ( 3.0 - 2.0 * f ); return mix( mix( plantHash( i ), plantHash( i + vec2( 1, 0 ) ), u.x ), mix( plantHash( i + vec2( 0, 1 ) ), plantHash( i + vec2( 1, 1 ) ), u.x ), u.y ); }
/* distance to the nearest and the next cell's middle */
vec2 plantCells( vec2 p ) {
	vec2 i = floor( p ), f = fract( p ), d = vec2( 8.0 );
	for ( int y = - 1; y <= 1; y ++ ) for ( int x = - 1; x <= 1; x ++ ) {
		vec2 c = vec2( x, y ), h = i + c; c += vec2( plantHash( h ), plantHash( h + 57.0 ) ) - f; float e = dot( c, c );
		if ( e < d.x ) d = vec2( e, d.x ); else if ( e < d.y ) d.y = e;
	}
	return sqrt( d );
}
/* how much of a feature this wide (metres) a pixel this wide can show */
float plantShow( float size, float pixel ) { return smoothstep( 0.34 * size, 0.1 * size, pixel ); }
/* one mark a cell, somewhere in it, in a share of the cells, no two of one size: how near its middle this is (1), and its size in y */
float plantMark( vec2 p, vec2 size, float share ) {
	vec2 i = floor( p ), f = fract( p ); float a = plantHash( i + 3.0 ), b = plantHash( i + 71.0 ), c = plantHash( i + 29.0 );
	vec2 d = ( f - mix( vec2( 0.3 ), vec2( 0.7 ), vec2( a, b ) ) ) / ( size * mix( 0.5, 1.15, fract( a * 7.0 + b * 3.0 ) ) );
	return step( c, share ) * saturate( 1.0 - dot( d, d ) );
}
float plantThin = 0.0;
vec3 plantGlow = vec3( 0.0 );`;

/* Colour, roughness and relief. x of the relief is in metres. */
const SURFACE = /* glsl */`float plantOpen = vColor.a, plantHigh = 0.0, plantVein = 0.0, plantRough = 0.0;
diffuseColor.a = opacity;
{
	float skin = floor( vLeaf.z * 3.0 + 0.5 ), upper = vLeaf.y;
	vec2 at = vGrain.xy * 0.001;
	float high = vGrain.z * 0.001, own = vGrain.w * 0.001;
	float cells = skin < 0.5 ? floor( vLeaf.w * 255.0 + 0.5 ) : 0.0;
	float pixel = max( length( dFdx( at ) ), length( dFdy( at ) ) ), blot;
	if ( cells > 0.0 ) { plantRound = cells * 0.25; blot = plantNoise( vec2( at.x * 4.0 + own * 37.0, at.y * 4.0 ) ); } else blot = plantNoise( at * 5.0 + own * 37.0 );
	plantThin = vLeaf.x;
	if ( skin > 1.5 && skin < 2.5 ) {
		// a leaf: a middle rib, side veins that leave it forward, a fine net and swollen cells between them
		float side = abs( at.y ), lead = at.x - 0.85 * side - 0.35 * side * side + 0.03 * ( plantNoise( at * 5.0 ) - 0.5 ), gap = 0.115;
		float rib = smoothstep( 0.02, 0.006, side ), off = abs( fract( lead / gap + step( 0.0, at.y ) * 0.4 ) - 0.5 ) * gap * 0.76;
		float veins = smoothstep( 0.011, 0.002, off ) * smoothstep( 0.0, 0.03, side ) * plantShow( 0.022, pixel );
		plantVein = max( rib * plantShow( 0.04, pixel ), 0.8 * veins );
		float show = plantShow( 0.034, pixel ), bump = plantShow( 0.016, pixel );
		vec2 cell = show > 0.0 ? plantCells( at * 32.0 + 0.8 * plantNoise( at * 13.0 ) ) : vec2( 0.3, 0.6 );
		float swell = smoothstep( 0.0, 0.45, cell.y - cell.x ) * show, spots = smoothstep( 0.6, 0.85, plantNoise( at * 9.0 + own * 91.0 ) );
		plantHigh = 0.0007 * swell * bump * ( 1.0 - plantVein ) + plantVein * mix( 0.004, - 0.003, upper ) * plantShow( 0.018, pixel ) + 0.005 * cos( lead / gap * 6.2831853 ) * smoothstep( 0.0, 0.08, side ) * plantShow( 0.08, pixel ) * 0.4;
		diffuseColor.rgb *= mix( 1.0, 0.95 + 0.06 * swell, show ) * mix( 0.8, 1.14, blot );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * vec3( 1.1, 1.0, 0.8 ), 0.35 * spots );
		float wax = uPlant.z * upper * smoothstep( 0.35, 0.8, plantNoise( at * 4.0 + 3.0 ) );
		diffuseColor.rgb = mix( diffuseColor.rgb, vec3( 0.6, 0.7, 0.7 ), 0.2 * wax );
		diffuseColor.rgb = mix( diffuseColor.rgb, mix( diffuseColor.rgb * vec3( 0.7, 0.76, 0.6 ), diffuseColor.rgb * vec3( 1.45, 1.4, 1.05 ), upper ), 0.36 * plantVein );
		plantRough = mix( 0.66, 0.34, upper ) + 0.16 * ( blot - 0.5 ) + 0.24 * wax;
	} else if ( skin > 0.5 ) {
		// a petal or a scale: fibres along it, fine pores, freckles towards the edge, a powder of wax above
		float fibre = plantNoise( vec2( at.x * 6.0, at.y * 130.0 ) ), showFibre = plantShow( 0.012, pixel );
		vec2 pore = plantShow( 0.008, pixel ) > 0.0 ? plantCells( at * 190.0 ) : vec2( 0.4, 0.7 );
		float freckle = smoothstep( 0.62, 0.8, plantNoise( at * 70.0 + 9.0 ) ) * plantShow( 0.016, pixel );
		plantHigh = 0.0016 * ( fibre - 0.5 ) * showFibre + 0.00016 * smoothstep( 0.0, 0.4, pore.y - pore.x ) * plantShow( 0.008, pixel ) + 0.006 * ( plantNoise( at * 16.0 ) - 0.5 );
		diffuseColor.rgb *= mix( 0.9, 1.1, fibre * showFibre + 0.5 * ( 1.0 - showFibre ) ) * mix( 0.86, 1.12, blot );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * vec3( 0.75, 0.4, 0.45 ), 0.3 * freckle * vLeaf.x );
		float wax = uPlant.z * upper * smoothstep( 0.32, 0.75, plantNoise( at * 7.0 + 3.0 ) + 0.18 * ( fibre - 0.5 ) );
		diffuseColor.rgb = mix( diffuseColor.rgb, vec3( 0.62, 0.68, 0.72 ), 0.1 * wax );
		plantRough = mix( 0.62, 0.3, upper ) + 0.26 * wax;
	} else {
		// a stem: a matt, waxy skin, mottled in patches as wide as they are long; faint fibres; scars where leaves have
		// been and corky pores, one here and one there; grey-green lichen and thin bark towards the ground
		float show = plantShow( 0.05, pixel ), fine = plantShow( 0.014, pixel ), scar = 0.0, pore = 0.0, lichen = 0.0, fibre, mottle;
		plantRound = cells * 2.0; fibre = plantNoise( vec2( at.x * 5.0 + own * 9.0, at.y * 32.0 ) );
		plantRound = cells * 0.75; mottle = plantNoise( vec2( at.x * 11.0 + own * 5.0, at.y * 12.0 ) );
		plantRound = cells * 2.0; mottle = 0.62 * mottle + 0.38 * plantNoise( vec2( at.x * 30.0, at.y * 32.0 ) );
		if ( cells > 0.0 ) {
			plantRound = cells * 0.25; scar = plantMark( vec2( at.x * 2.3 + own * 31.0, at.y * 4.0 ), vec2( 0.022, 0.11 ), 0.4 ) * plantShow( 0.03, pixel );
			plantRound = cells * 0.75; pore = smoothstep( 0.0, 0.6, plantMark( vec2( at.x * 13.0 + 7.0 * plantNoise( vec2( at.x * 0.7, 4.0 ) ), at.y * 12.0 ), vec2( 0.05, 0.14 ), 0.16 ) ) * fine;
			plantRound = cells * 0.5; float patchy = plantNoise( vec2( at.x * 6.0 + own * 53.0, at.y * 8.0 ) );
			plantRound = cells * 2.0; patchy = 0.6 * patchy + 0.4 * plantNoise( vec2( at.x * 26.0, at.y * 32.0 ) );
			lichen = smoothstep( 0.54, 0.84, patchy + 0.16 * exp( - max( high, 0.0 ) * 0.7 ) - 0.06 );
		}
		plantRound = cells;
		float lip = smoothstep( 0.0, 0.3, scar ) - smoothstep( 0.3, 0.75, scar );
		plantHigh = 0.0016 * ( fibre - 0.5 ) * fine + 0.004 * ( mottle - 0.5 ) * show + 0.0013 * lip - 0.0008 * smoothstep( 0.3, 0.8, scar ) + 0.0008 * pore + 0.0012 * lichen * ( mottle - 0.2 ) * show;
		diffuseColor.rgb *= mix( 0.9, 1.08, mix( 0.5, mottle, show ) ) * mix( 0.96, 1.04, mix( 0.5, fibre, fine ) ) * mix( 0.9, 1.08, blot );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * vec3( 0.66, 0.56, 0.45 ), 0.5 * smoothstep( 0.3, 0.9, scar ) + 0.28 * pore );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * 1.12, 0.35 * lip );
		diffuseColor.rgb = mix( diffuseColor.rgb, mix( diffuseColor.rgb, vec3( 0.46, 0.5, 0.36 ), 0.6 ) * mix( 0.85, 1.1, mottle ), 0.4 * lichen );
		plantRough = 0.84 + 0.1 * ( mottle - 0.5 ) + 0.08 * lichen;
	}
	// what light comes out as: the leaf's own colour, deeper, for it has gone all the way through
	plantGlow = uPlant.x * pow( max( diffuseColor.rgb, vec3( 0.0 ) ), vec3( 0.8 ) ) * vec3( 0.84, 0.95, 0.78 ) * ( 1.0 - 0.45 * plantVein );
	float lying = smoothstep( 0.2, 0.9, dot( normalize( vNormal ), normalize( vPlantUp ) ) ) * ( gl_FrontFacing ? 1.0 : 0.0 );
	float dust = uPlant.w * smoothstep( uPlantDustHigh, 0.0, high ) * mix( 0.35, 0.9, lying ) * smoothstep( 0.25, 0.7, plantNoise( at * 16.0 ) * 0.6 + 0.4 * blot + 0.35 * smoothstep( uPlantDustHigh * 0.4, 0.0, high ) );
	diffuseColor.rgb = mix( diffuseColor.rgb, uPlantDust, 0.75 * dust ); plantRough = mix( plantRough, 0.95, dust ); plantThin *= 1.0 - 0.7 * dust;
}`;
/* All that is asked of a plain leaf. */
const FRAGMENT_PLAIN = /* glsl */`#define SUN_READS 4 /* town-shade.ts */
varying vec4 vLeaf;
uniform vec4 uPlant;
uniform float uPlantNew;
float plantThin = 0.0;
vec3 plantGlow = vec3( 0.0 );`;
/* What SURFACE comes to where a pixel is wider than any of its marks. */
const SURFACE_PLAIN = /* glsl */`float plantOpen = vColor.a, plantRough;
diffuseColor.a = opacity;
{
	float leafy = step( 0.5, vLeaf.z * 3.0 );
	diffuseColor.rgb *= mix( 0.98, 0.97, leafy ); plantRough = mix( 0.84, mix( 0.66, 0.34, vLeaf.y ), leafy ); plantThin = vLeaf.x;
	plantGlow = uPlant.x * pow( max( diffuseColor.rgb, vec3( 0.0 ) ), vec3( 0.8 ) ) * vec3( 0.84, 0.95, 0.78 );
}`;
/* Until the kept maps hold the new crowns, these have one even shade, the mean of a crown's leaves: from the maps they would get the shade of the published crown they stand in,
 * and grow lighter in one picture when that leaves the map. After the page's last word on the sun's shade (shadowmap_pars_fragment). */
const NEW_PLAIN = /* glsl */`#ifdef LOOK_SUN_SHADE
float plantSunShade() { return mix( LOOK_SUN_SHADE, 0.45, uPlantNew ); }
#undef LOOK_SUN_SHADE
#define LOOK_SUN_SHADE plantSunShade()
#endif`;
const RELIEF = /* glsl */`{
	vec3 plantX = dFdx( - vViewPosition ), plantY = dFdy( - vViewPosition ), plantA = cross( plantY, normal ), plantB = cross( normal, plantX );
	float plantDet = dot( plantX, plantA ) * faceDirection;
	vec3 plantGrad = sign( plantDet ) * ( dFdx( plantHigh ) * plantA + dFdy( plantHigh ) * plantB );
	normal = normalize( abs( plantDet ) * normal - uPlant.y * plantGrad );
	// a stem less than three pixels wide has no lit side and no dark one to show: each would blink as the eye moves
	float plantTube = vLeaf.z < 0.16 ? floor( vLeaf.w * 255.0 + 0.5 ) : 0.0;
	if ( plantTube > 0.0 ) {
		float plantStep = vGrain.y * 0.016 / plantTube, plantWide = 0.5 / max( length( vec2( dFdx( plantStep ), dFdy( plantStep ) ) ), 1e-4 );
		normal = normalize( mix( normal, normalize( vViewPosition ), 0.85 * smoothstep( 3.5, 1.2, plantWide ) ) );
	}
}`;
/* Light that comes in on the other side: spread evenly by the flesh, and a little of it straight on towards the light. */
const THROUGH = /* glsl */`#define LOOK_LIT_THROUGH /* sun-shade.ts */
#ifdef RE_Direct
void RE_Direct_Plant( const in IncidentLight directLight, const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight ) {
	RE_Direct_Physical( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
	float behind = saturate( - dot( geometryNormal, directLight.direction ) ), towards = pow( saturate( - dot( geometryViewDir, directLight.direction ) ), 5.0 );
	reflectedLight.directDiffuse += RECIPROCAL_PI * plantThin * plantGlow * directLight.color * ( behind + 0.6 * towards * step( 0.0001, behind ) );
}
#undef RE_Direct
#define RE_Direct RE_Direct_Plant
#endif`;
const AROUND = /* glsl */`#if defined( RE_IndirectDiffuse )
if ( plantThin > 0.02 ) {
	vec3 plantBack = - geometryNormal, plantFrom = vec3( 0.0 );
	#if NUM_HEMI_LIGHTS > 0
		plantFrom += getHemisphereLightIrradiance( hemisphereLights[ 0 ], plantBack );
	#endif
	#if defined( USE_ENVMAP ) && defined( STANDARD ) && defined( ENVMAP_TYPE_PMREM )
		plantFrom += getIBLIrradiance( plantBack );
	#endif
	VOLUME
	reflectedLight.indirectDiffuse += RECIPROCAL_PI * plantThin * plantGlow * plantFrom * 0.5;
}
#endif`;
/* The same for a plain leaf, worked out cheaply, for of a crown's leaves most are painted and then covered by others: no gleam, the sky and the
 * surroundings asked once and not once more for the far side, and a few reads of the sun's shadow in place of many (town-shade.ts): between
 * thousands of small leaves nobody sees how soft a shadow's edge is. 0.95: what a leaf's skin does not throw back at once. */
const LIGHT_PLAIN = /* glsl */`#define LOOK_LIT_THROUGH /* sun-shade.ts */
#define LEAF_ARGS const in vec3 geometryPosition, const in vec3 geometryNormal, const in vec3 geometryViewDir, const in vec3 geometryClearcoatNormal, const in PhysicalMaterial material, inout ReflectedLight reflectedLight
#ifdef RE_Direct
void RE_Direct_Leaf( const in IncidentLight directLight, LEAF_ARGS ) {
	float side = dot( geometryNormal, directLight.direction ), behind = saturate( - side ), towards = pow( saturate( - dot( geometryViewDir, directLight.direction ) ), 5.0 );
	reflectedLight.directDiffuse += directLight.color * ( 0.95 * saturate( side ) * BRDF_Lambert( material.diffuseContribution ) + RECIPROCAL_PI * plantThin * plantGlow * ( behind + 0.6 * towards * step( 0.0001, behind ) ) );
}
#undef RE_Direct
#define RE_Direct RE_Direct_Leaf
#endif
#ifdef RE_IndirectDiffuse
void RE_IndirectDiffuse_Leaf( const in vec3 irradiance, LEAF_ARGS ) { reflectedLight.indirectDiffuse += 0.95 * irradiance * BRDF_Lambert( material.diffuseContribution ); }
#undef RE_IndirectDiffuse
#define RE_IndirectDiffuse RE_IndirectDiffuse_Leaf
#endif
#ifdef RE_IndirectSpecular
void RE_IndirectSpecular_Leaf( const in vec3 radiance, const in vec3 irradiance, const in vec3 clearcoatRadiance, LEAF_ARGS ) {
	reflectedLight.indirectDiffuse += 0.95 * irradiance * BRDF_Lambert( material.diffuseContribution ); reflectedLight.indirectSpecular += 0.05 * RECIPROCAL_PI * irradiance;
}
#undef RE_IndirectSpecular
#define RE_IndirectSpecular RE_IndirectSpecular_Leaf
#endif`;
const AROUND_PLAIN = /* glsl */`#if defined( RE_IndirectDiffuse )
reflectedLight.indirectDiffuse += RECIPROCAL_PI * plantThin * plantGlow * ( irradiance + iblIrradiance ) * 0.4;
#endif`;
const VOLUME = /* glsl */`if ( uVolumeLight.r + uVolumeLight.g + uVolumeLight.b > 0.0 ) {
		vec3 plantN = transformNormalByInverseViewMatrix( plantBack, viewMatrix ), plantAt = ( vEdenNightWorld + plantN * uVolumePush - uVolumeMin ) / uVolumeSize;
		if ( all( equal( plantAt, clamp( plantAt, 0.0, 1.0 ) ) ) ) { vec4 cell = textureLod( uVolume, plantAt, 0.0 ); plantFrom += max( 0.0, 0.25 * cell.w + 0.5 * dot( cell.xyz, plantN ) ) * uVolumeLight; }
	}`;
const CLOSED = /* glsl */`reflectedLight.indirectDiffuse *= plantOpen; reflectedLight.indirectSpecular *= plantOpen * plantOpen;
reflectedLight.directDiffuse *= mix( 0.35, 1.0, plantOpen ); reflectedLight.directSpecular *= plantOpen;`;

/** After the light volume (150), whose light it lets through too. */
const surface = (plain: boolean): LookPatch => ({
  id: plain ? 'plant-surface-plain' : 'plant-surface', order: 160, uniforms: surfaceUniforms,
  applies: (material) => material.userData[GROWN] === true && (material.userData[GROWN_PLAIN] === true) === plain,
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <common>', VERTEX)
    && insertShaderText(shader, 'vertexShader', '#include <color_vertex>', 'vColor.rgb *= vColor.rgb;')   // kept as square roots (sheet.ts)
    && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', SHADOW, 'before')
    && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', 'transformedNormal = plantNormal;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', plain ? FRAGMENT_PLAIN : FRAGMENT)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_physical_pars_fragment>', plain ? LIGHT_PLAIN : THROUGH)
    && (!plain || insertShaderText(shader, 'fragmentShader', '#include <bumpmap_pars_fragment>', NEW_PLAIN, 'before'))
    && insertShaderText(shader, 'fragmentShader', '#include <color_fragment>', plain ? SURFACE_PLAIN : SURFACE)
    && insertShaderText(shader, 'fragmentShader', '#include <roughnessmap_fragment>', 'roughnessFactor = clamp( plantRough, 0.08, 1.0 );')
    && (plain || insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_begin>', RELIEF))
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', plain ? AROUND_PLAIN : AROUND.replace('VOLUME', shader.fragmentShader.includes('uniform sampler3D uVolume;') ? VOLUME : ''))
    && insertShaderText(shader, 'fragmentShader', '#include <aomap_fragment>', CLOSED),
});
export const plantSurface = surface(false), plantSurfacePlain = surface(true);
