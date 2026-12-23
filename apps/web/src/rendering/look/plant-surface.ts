// The surface of what is grown (#9941): veins, cells, pores, a waxy upper side and a matt under one, dust low down, and
// light through what is thin. It reads the vertex data of growth/sheet.ts; it samples no texture of its own.
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** Marks the materials this is for (`userData`). */
export const GROWN = 'grownSurface';
export const surfaceUniforms = {
  /** World direction to the sun. */
  uPlantSun: { value: new THREE.Vector3(0, 1, 0) },
  /** Light through thin parts, bump, bloom (wax), dust. */
  uPlant: { value: new THREE.Vector4(1, 1, 1, 1) },
  uPlantDust: { value: new THREE.Color('#b0653a') },
  /** Metres the dust reaches up. */
  uPlantDustHigh: { value: 0.5 },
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
float plantThin = 0.0;
vec3 plantGlow = vec3( 0.0 );`;

/* Colour, roughness and relief. x of the relief is in metres. */
const SURFACE = /* glsl */`float plantOpen = vColor.a, plantHigh = 0.0, plantVein = 0.0, plantRough = 0.0;
diffuseColor.a = opacity;
{
	float skin = floor( vLeaf.z * 3.0 + 0.5 ), upper = vLeaf.y;
	vec2 at = vGrain.xy;
	float cells = skin < 0.5 ? floor( vLeaf.w * 255.0 + 0.5 ) : 0.0;
	if ( cells > 0.0 ) at.y /= 16.0;
	float pixel = max( length( dFdx( at ) ), length( dFdy( at ) ) ), blot;
	if ( cells > 0.0 ) { plantRound = cells * 0.25; blot = plantNoise( vec2( at.x * 4.0 + vGrain.w * 37.0, at.y * 4.0 ) ); } else blot = plantNoise( at * 5.0 + vGrain.w * 37.0 );
	plantThin = vLeaf.x;
	if ( skin > 1.5 && skin < 2.5 ) {
		// a leaf: a middle rib, side veins that leave it forward, a fine net and swollen cells between them
		float side = abs( at.y ), lead = at.x - 0.85 * side - 0.35 * side * side + 0.03 * ( plantNoise( at * 5.0 ) - 0.5 ), gap = 0.115;
		float rib = smoothstep( 0.02, 0.006, side ), off = abs( fract( lead / gap + step( 0.0, at.y ) * 0.4 ) - 0.5 ) * gap * 0.76;
		float veins = smoothstep( 0.011, 0.002, off ) * smoothstep( 0.0, 0.03, side ) * plantShow( 0.022, pixel );
		plantVein = max( rib * plantShow( 0.04, pixel ), 0.8 * veins );
		float show = plantShow( 0.034, pixel ), bump = plantShow( 0.016, pixel );
		vec2 cell = show > 0.0 ? plantCells( at * 32.0 + 0.8 * plantNoise( at * 13.0 ) ) : vec2( 0.3, 0.6 );
		float swell = smoothstep( 0.0, 0.45, cell.y - cell.x ) * show, spots = smoothstep( 0.6, 0.85, plantNoise( at * 9.0 + vGrain.w * 91.0 ) );
		plantHigh = 0.0007 * swell * bump * ( 1.0 - plantVein ) + plantVein * mix( 0.004, - 0.003, upper ) * plantShow( 0.018, pixel ) + 0.005 * cos( lead / gap * 6.2831853 ) * smoothstep( 0.0, 0.08, side ) * plantShow( 0.08, pixel ) * 0.4;
		diffuseColor.rgb *= mix( 1.0, 0.95 + 0.06 * swell, show ) * mix( 0.8, 1.14, blot );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * vec3( 1.2, 1.0, 0.7 ), 0.4 * spots );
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
		diffuseColor.rgb = mix( diffuseColor.rgb, vec3( 0.2, 0.02, 0.035 ), 0.35 * freckle * vLeaf.x );
		float wax = uPlant.z * upper * smoothstep( 0.32, 0.75, plantNoise( at * 7.0 + 3.0 ) + 0.18 * ( fibre - 0.5 ) );
		diffuseColor.rgb = mix( diffuseColor.rgb, vec3( 0.62, 0.68, 0.72 ), 0.24 * wax );
		plantRough = mix( 0.62, 0.3, upper ) + 0.26 * wax;
	} else {
		// a stem: long furrows, pale pores, rings where leaves have been
		plantRound = cells * 2.0; float strand = plantNoise( vec2( at.x * 2.4 + vGrain.w * 9.0, at.y * 32.0 ) );
		plantRound = cells * 5.0; float strands = plantNoise( vec2( at.x * 5.0 + 11.0, at.y * 80.0 ) ), show = plantShow( 0.03, pixel ), fine = plantShow( 0.012, pixel );
		plantRound = cells * 0.5; float ring = smoothstep( 0.9, 1.0, sin( at.x * 13.0 + 9.0 * plantNoise( vec2( at.x * 1.1, 2.0 ) ) + 1.6 * plantNoise( at * vec2( 1.0, 8.0 ) ) ) ) * plantShow( 0.05, pixel ) * smoothstep( 0.4, 0.7, plantNoise( at * vec2( 1.7, 8.0 ) + vec2( 5.0, 0.0 ) ) );
		plantRound = cells * 3.0; vec2 pores = show > 0.0 ? plantCells( at * vec2( 26.0, 48.0 ) ) : vec2( 0.5 );
		plantRound = cells; float pore = smoothstep( 0.17, 0.07, pores.x ) * show * smoothstep( 0.5, 0.7, plantNoise( at * vec2( 5.0, 16.0 ) + vec2( 3.0, 0.0 ) ) );
		plantHigh = 0.007 * ( strand - 0.5 ) * show + 0.0024 * ( strands - 0.5 ) * fine + 0.003 * ring + 0.0008 * pore;
		diffuseColor.rgb *= mix( 1.0, mix( 0.7, 1.22, 0.6 * strand + 0.4 * strands ), show ) * mix( 0.84, 1.14, blot ) * ( 1.0 - 0.12 * ring );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * 1.35 + 0.03, 0.28 * pore );
		// bark that has come in patches, thicker low down, and flakes; above it a down that catches light at the edge
		if ( cells > 0.0 ) {
			plantRound = cells * 0.5; float bark = plantNoise( vec2( at.x * 1.6 + vGrain.w * 53.0, at.y * 8.0 ) );
			plantRound = cells * 2.0; bark += 0.5 * plantNoise( vec2( at.x * 9.0, at.y * 32.0 ) ); plantRound = cells;
			float flake = smoothstep( 0.78, 0.98, bark + 0.3 * exp( - max( vGrain.z, 0.0 ) * 0.55 ) );
			diffuseColor.rgb = mix( diffuseColor.rgb, dot( diffuseColor.rgb, vec3( 0.4 ) ) * vec3( 1.05, 0.8, 0.56 ) * mix( 0.6, 1.25, strands ), 0.75 * flake );
			plantHigh += 0.004 * flake;
		}
		float down = pow( 1.0 - saturate( abs( dot( normalize( vNormal ), normalize( vViewPosition ) ) ) ), 3.0 );
		diffuseColor.rgb = mix( diffuseColor.rgb, diffuseColor.rgb * 1.25 + vec3( 0.03, 0.032, 0.022 ), down );
		plantRough = 0.72 + 0.2 * ( strand - 0.5 );
	}
	// what light comes out as: the leaf's own colour, deeper, for it has gone all the way through
	plantGlow = uPlant.x * pow( max( diffuseColor.rgb, vec3( 0.0 ) ), vec3( 0.8 ) ) * vec3( 0.7, 0.92, 0.55 ) * ( 1.0 - 0.45 * plantVein );
	float lying = smoothstep( 0.2, 0.9, dot( normalize( vNormal ), normalize( vPlantUp ) ) ) * ( gl_FrontFacing ? 1.0 : 0.0 );
	float dust = uPlant.w * smoothstep( uPlantDustHigh, 0.0, vGrain.z ) * mix( 0.35, 0.9, lying ) * smoothstep( 0.25, 0.7, plantNoise( at * 16.0 ) * 0.6 + 0.4 * blot + 0.35 * smoothstep( uPlantDustHigh * 0.4, 0.0, vGrain.z ) );
	diffuseColor.rgb = mix( diffuseColor.rgb, uPlantDust, 0.75 * dust ); plantRough = mix( plantRough, 0.95, dust ); plantThin *= 1.0 - 0.7 * dust;
}`;
const RELIEF = /* glsl */`{
	vec3 plantX = dFdx( - vViewPosition ), plantY = dFdy( - vViewPosition ), plantA = cross( plantY, normal ), plantB = cross( normal, plantX );
	float plantDet = dot( plantX, plantA ) * faceDirection;
	vec3 plantGrad = sign( plantDet ) * ( dFdx( plantHigh ) * plantA + dFdy( plantHigh ) * plantB );
	normal = normalize( abs( plantDet ) * normal - uPlant.y * plantGrad );
}`;
/* Light that comes in on the other side: spread evenly by the flesh, and a little of it straight on towards the light. */
const THROUGH = /* glsl */`#ifdef RE_Direct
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
const VOLUME = /* glsl */`if ( uVolumeLight.r + uVolumeLight.g + uVolumeLight.b > 0.0 ) {
		vec3 plantN = transformNormalByInverseViewMatrix( plantBack, viewMatrix ), plantAt = ( vEdenNightWorld + plantN * uVolumePush - uVolumeMin ) / uVolumeSize;
		if ( all( equal( plantAt, clamp( plantAt, 0.0, 1.0 ) ) ) ) { vec4 cell = textureLod( uVolume, plantAt, 0.0 ); plantFrom += max( 0.0, 0.25 * cell.w + 0.5 * dot( cell.xyz, plantN ) ) * uVolumeLight; }
	}`;
const CLOSED = /* glsl */`reflectedLight.indirectDiffuse *= plantOpen; reflectedLight.indirectSpecular *= plantOpen * plantOpen;
reflectedLight.directDiffuse *= mix( 0.35, 1.0, plantOpen ); reflectedLight.directSpecular *= plantOpen;`;

/** After the light volume (150), whose light it lets through too. */
export const plantSurface: LookPatch = {
  id: 'plant-surface', order: 160, uniforms: surfaceUniforms,
  applies: (material) => material.userData[GROWN] === true,
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <common>', VERTEX)
    && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', SHADOW, 'before')
    && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', 'transformedNormal = plantNormal;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', FRAGMENT)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_physical_pars_fragment>', THROUGH)
    && insertShaderText(shader, 'fragmentShader', '#include <color_fragment>', SURFACE)
    && insertShaderText(shader, 'fragmentShader', '#include <roughnessmap_fragment>', 'roughnessFactor = clamp( plantRough, 0.08, 1.0 );')
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_begin>', RELIEF)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', AROUND.replace('VOLUME', shader.fragmentShader.includes('uniform sampler3D uVolume;') ? VOLUME : ''))
    && insertShaderText(shader, 'fragmentShader', '#include <aomap_fragment>', CLOSED),
};
