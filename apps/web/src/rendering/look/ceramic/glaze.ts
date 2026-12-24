/** The shader of glazed ceramic (#9607): a clear coat with a normal and a highlight of its own over a matt clay body.
 *
 *  Worked out from the world position, the shape's own normal and its curvature, so it needs no texture coordinates and
 *  shows no triangles. The asset's colour says what hue is where; everything finer is made here. */
import { insertShaderText } from '../material-hooks.ts';
import { MEET } from '../groups/reflections.ts';
import type { LookShader } from '../registry.ts';
import { BROAD_M, FINE_M, FINE_SLOPE } from './maps.ts';

// roughness of a highlight whose normals spread by this much (radians, squared) within a pixel
const WIDE = '#define CERAMIC_WIDE( rough, spread ) pow( pow4( rough ) + min( 0.18, 0.5 * ( spread ) ), 0.25 )';
const DECLARE = /* glsl */`
uniform sampler2D uCeramicFine, uCeramicBroad;
/** coat, its roughness, relief, body roughness */
uniform vec4 uCeramicCoat;
/** pool, edge, crackle, speckle */
uniform vec4 uCeramicWear;
/** pits, dust, metres a pixel covers when the fine map is half gone, rust drawn down by water */
uniform vec4 uCeramicMore;
/** metres from the eye where the colour begins to return to the asset's own, and where it has; metres between casting joints (0: none) and their width */
uniform vec4 uCeramicFar;
/** how much of it is night, the brightest the moon's and a lamp's image in the glaze get, and how much wider the moon's is */
uniform vec4 uCeramicNight;
/** what the glaze mirrors, times the light the body gets from it: the sky, the ground, the picture of the inside (0: there is none); how much it mirrors at the rim */
uniform vec4 uCeramicMirror;
/** how much of the shape's large tones is laid on a shape that brings vertex colours, how strong the slow waves are, the least blur of what is mirrored (roughness), how much more the crackle counts where a pixel is wider than its lines */
uniform vec4 uCeramicOwn;
/** metres a vertex looks for what holds the panes; metres of thick glaze against it; how unevenly it lies */
uniform vec4 uCeramicReach;
/** how much the shine follows how thick the glaze lies */
uniform float uCeramicRuns;
uniform samplerCube uCeramicInside;
uniform vec3 uCeramicDeep, uCeramicClay, uCeramicStain, uCeramicIron, uCeramicDust;
varying vec4 vCeramicBend; varying vec4 vCeramicSeal; varying float vCeramicSpan; varying vec4 vCeramicAlong;
vec2 ceramicSkin; vec4 ceramicGlint; float ceramicMade = 0.0;
${WIDE}`;

/* A map is read on the (at most three) planes the surface faces; planes with little share are not read. Side planes keep
 * their second coordinate upright, so runs hang and rings lie level. */
const READS = (map: string, scale: string, take: (side: 'x' | 'y' | 'z') => string) => ([['x', 'zy', ' + 0.37'], ['y', 'xz', ' + 0.71'], ['z', 'xy', '']] as const).map(([side, plane, off]) => {
  return `	if ( share.${side} > 0.0 ) { t = textureGrad( ${map}, p.${plane} * ${scale}${off}, dx.${plane} * ${scale}, dy.${plane} * ${scale} ); ${take(side)} }`;
}).join('\n');
const SLOPES = { x: 'vec3( 0.0, t.y, t.x )', y: 'vec3( t.x, 0.0, t.y )', z: 'vec3( t.x, t.y, 0.0 )' };
const READ = (name: string, map: string, scale: string) => /* glsl */`
void ${name}( vec3 p, vec3 dx, vec3 dy, vec3 share, out vec3 slope, out vec2 more ) {
	slope = vec3( 0.0 ); more = vec2( 0.0 ); vec4 t;
${READS(map, scale, (side) => `slope += share.${side} * ${SLOPES[side]}; more += share.${side} * t.zw;`)}
}`;

/** World position, normal, metres a pixel covers, and the share of each plane. */
const PLACE = /* glsl */`
	vec3 cP = vEdenNightWorld, cDx = dFdx( cP ), cDy = dFdy( cP ), cN = transformNormalByInverseViewMatrix( nonPerturbedNormal, viewMatrix );
	float cPixel = sqrt( max( dot( cDx, cDx ), dot( cDy, cDy ) ) );
	vec3 cShare = max( pow( abs( cN ), vec3( 6.0 ) ) - 0.02, 0.0 ); cShare /= cShare.x + cShare.y + cShare.z;`;

const SURFACE = /* glsl */`{${PLACE}
	float cNV = saturate( dot( cN, normalize( cameraPosition - cP ) ) );
	// two nets of cracks laid over each other would read as broken glass: the near map changes from plane to plane over a short way
	vec3 cSharp = max( pow( cShare, vec3( 4.0 ) ) - 0.01, 0.0 ); cSharp /= cSharp.x + cSharp.y + cSharp.z;
	vec3 cBroad, cFine = vec3( 0.0 ); vec2 cSlow, cMarks = vec2( 0.0, 0.5 );
	ceramicBroad( cP, cDx, cDy, cShare, cBroad, cSlow );
	float cNear = 1.0 - smoothstep( 0.5, 2.5, cPixel / uCeramicMore.z );
	if ( cNear > 0.0 || cPixel < 8.0 * uCeramicMore.z ) { ceramicFine( cP, cDx, cDy, cSharp, cFine, cMarks ); cFine = ( cFine - 0.5 * ( 1.0 - cSharp ) ) * ${(2 * FINE_SLOPE).toFixed(3)}; }
	float cSpeck = saturate( cMarks.y * 2.0 - 1.0 ) * ( 1.0 - smoothstep( 1.5, 6.0, cPixel / uCeramicMore.z ) ), cPit = saturate( 1.0 - cMarks.y * 2.0 ) * cNear * uCeramicMore.x;
#if NUM_DIR_LIGHTS > 0
	// in the sun's mirror image the glaze is all light: no speck is seen through it, and a pinhole's steep wall is no hole in it
	{ vec3 cAway = reflect( - normalize( vViewPosition ), nonPerturbedNormal ); float cGlare = 0.0;
		for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) cGlare = max( cGlare, smoothstep( 0.74, 0.92, dot( cAway, directionalLights[ i ].direction ) ) );
		cSpeck *= 1.0 - cGlare; cPit *= 1.0 - cGlare; cFine *= mix( 1.0, min( 1.0, 0.03 / max( 1e-4, length( cFine ) ) ), cGlare ); }
#endif

	// a shape that brings colours of its own has its large tones in them: green in its hollows, rust on its rims. Then only what is fine comes on top
#ifdef USE_COLOR
	float cTones = uCeramicOwn.x;
#else
	float cTones = 1.0;
#endif
	// cSeen: soft blots with nothing sharp in or beside them read as a picture out of focus. So how unevenly the glaze is coloured fades where the marks between are too fine to see, and in the light of lamps, which comes from all sides here
	// how thick the glaze lies is the shape's doing: it leaves what stands out, gathers where limbs meet and against what holds the panes. The map only frays that
	float cOut = max( vCeramicBend.x, 0.0 ), cRun = cSlow.x - 0.5, cSeen = ( 1.0 - smoothstep( 1.0, 2.5, cPixel / uCeramicMore.z ) ) * ( 1.0 - saturate( uEdenNight.x ) ), cCrook = - 1.1 * vCeramicBend.y - 0.7 * vCeramicBend.x;
	// metres to what holds the panes: to the place its vertices found, and where they found different ones (between two panes) no less than half of what they say
	float cAway = 1e3; if ( vCeramicSeal.w > 1e-3 ) cAway = max( distance( cP, vCeramicSeal.xyz / vCeramicSeal.w ), 0.5 * vCeramicBend.w / vCeramicSeal.w );
	cAway *= 1.0 - 0.5 * cRun;
	float cCorner = uCeramicReach.w * ( 1.0 - smoothstep( 0.35 * uCeramicReach.y, 1.3 * uCeramicReach.y, cAway ) ), cHollow = saturate( cCrook + cCorner );
	float cLies = 0.36 + 0.16 * cRun * cSeen + 0.10 * ( cSlow.y - 0.5 ) - 0.5 * cOut, cThick = saturate( cLies + 1.5 * cHollow ), cClose = 1.0 - smoothstep( 0.6, 1.6, cPixel / uCeramicMore.z );
	// from a few metres, by day and under lamps, its colour changes gently from place to place; from farther off that would be clouds on a wall
	float cTint = saturate( cLies + cClose * ( 0.30 * cRun * ( 1.0 - 0.5 * cSeen ) + 0.25 * ( cSlow.y - 0.5 ) ) + 1.5 * saturate( cTones * max( cCrook, 0.0 ) + cCorner ) );
	float cStand = cTones * ( 1.1 * cOut + 0.25 * max( vCeramicBend.y, 0.0 ) ) * ( 1.0 - 0.7 * cRun ) + 0.08 * ( cSlow.y - 0.5 ) - 0.03 * cMarks.x;
	float cThin = smoothstep( 0.40, 0.95, cStand ) * uCeramicWear.y;

	// light goes down through the glaze and comes back up: longer where it is thick, and where it is looked at aslant
	float cPath = 0.5 + 0.5 / sqrt( 1.0 - ( 1.0 - cNV * cNV ) * 0.444 );
	vec3 cColour = diffuseColor.rgb * exp( log( uCeramicDeep ) * uCeramicWear.x * 1.4 * max( cTint * cPath - 0.32, 0.0 ) );
	// a poured glaze never lies even: over a hand's breadth or two it is a little thicker, deeper in colour, or a little thinner, as on an edge
	cColour *= exp( log( uCeramicDeep ) * uCeramicReach.z * cSeen * ( cRun - 0.4 * cOut ) );
	cColour *= 1.0 + 0.14 * smoothstep( 0.15, 0.5, cStand );                                            // thin and pale, then stained, then gone
	cColour = mix( cColour, cColour * uCeramicStain * 2.0, 0.45 * cThin );
	// crackle: glaze tears where it lies thick, in patches a metre or so wide and in hollows, into pieces of one to four centimetres. At a patch's border the fine tears end first
	// and the long ones run out a little farther, then nothing: long lines alone over a whole wall are a cracked wall, and an even net is wallpaper. Lines this thin are lost
	// from some two metres on; what they cover is still there, as a tone
	float cGather = smoothstep( 0.46, 0.68, cSlow.y + 0.25 * cRun + 0.5 * cHollow - 0.6 * cOut ), cNet = mix( 0.62, 0.0, smoothstep( 0.15, 0.55, cGather ) ), cHair = 1.0 - smoothstep( 0.3, 0.75, cPixel / uCeramicMore.z );
	float cLine = mix( 0.04 * uCeramicOwn.w, sqrt( saturate( ( cMarks.x - cNet ) / ( 1.0 - cNet ) ) ), cHair ) * smoothstep( 0.0, 0.4, cGather ) * uCeramicWear.z;
	cColour *= mix( vec3( 1.0 ), uCeramicStain * 1.1, 0.8 * cLine );
	cColour = mix( cColour, uCeramicIron, 0.85 * cSpeck * uCeramicWear.w );
	// rust: it begins on a rim, and water draws it down from there in threads that thin out; the broad map again, stretched
	float cRust = 0.0, cWash = vCeramicBend.z;
	if ( cWash > 0.02 ) {
		vec2 cSide = cShare.xz / max( 1e-3, cShare.x + cShare.z ), cThread = vec2( 0.62, 0.05 ), cDrawn = vec2( 0.0 );
		if ( cSide.x > 0.0 ) cDrawn += cSide.x * textureGrad( uCeramicBroad, cP.zy * cThread, cDx.zy * cThread, cDy.zy * cThread ).zw;
		if ( cSide.y > 0.0 ) cDrawn += cSide.y * textureGrad( uCeramicBroad, cP.xy * cThread, cDx.xy * cThread, cDy.xy * cThread ).zw;
		// level places have no side: there it is the blot itself
		cDrawn = mix( cSlow, cDrawn, saturate( 8.0 * ( cShare.x + cShare.z ) ) );
		float cWhere = smoothstep( 0.42, 0.90, cSlow.y + 0.3 * cRun );                                        // not every rim rusts
		cRust = cWash * cWhere * uCeramicMore.w * ( 0.30 * cTones + 0.9 * smoothstep( mix( 0.50, 0.30, cTones ), 0.95, cDrawn.x ) ) * ( 1.0 + 0.8 * cLine );
		cRust = 1.0 - exp( - 1.6 * cRust * cRust - 0.35 * cRust );
		cColour = mix( cColour, mix( cColour * uCeramicStain * 2.2, uCeramicClay * ( 0.8 + 0.5 * cSlow.x ), cRust * cRust ), 0.9 * cRust );
	}
	// a casting joint across the limb, where the shape says how far along it one is
	float cJoint = 0.0; vec3 cJointSlope = vec3( 0.0 );
	if ( uCeramicFar.z > 0.0 && vCeramicSpan > 0.0 && vCeramicAlong.w > 0.0 ) {
		float cAt = vCeramicSpan / uCeramicFar.z, cWhich = floor( cAt ), cOff = ( cAt - cWhich - 0.5 - 0.5 * ( fract( sin( cWhich * 12.9898 ) * 43758.5453 ) - 0.5 ) ) * uCeramicFar.z, cSoft = max( cPixel, 0.25 * uCeramicFar.w );
		cJoint = ( 1.0 - smoothstep( 0.5 * uCeramicFar.w, 0.5 * uCeramicFar.w + cSoft, abs( cOff ) ) ) * min( 1.0, uCeramicFar.w / cPixel ) * vCeramicAlong.w;
		cJointSlope = vCeramicAlong.xyz * sign( cOff ) * 0.5 * cJoint;
	}
	cColour *= 1.0 - 0.6 * cJoint;
	cColour *= 1.0 - 0.7 * cPit;
	// dust lies on what faces up, more in hollows and where the glaze is rough
	float cDust = smoothstep( 0.60, 1.15, cN.y + 0.15 * ( cSlow.y - 0.5 ) + 0.4 * cHollow - 0.5 * cOut ) * uCeramicMore.y;
	cDust = saturate( cDust * ( 0.75 + 0.5 * cSlow.x ) + cPit * cDust );
	cColour = mix( cColour, uCeramicDust, cDust );
	// from far away the colours are the asset's own
	diffuseColor.rgb = mix( cColour, diffuseColor.rgb, smoothstep( uCeramicFar.x, uCeramicFar.y, length( vViewPosition ) ) );

	// the glaze finds its own level: its skin follows the shape and waves of its own, not the asset's normal map
	vec3 cSlope = cBroad * uCeramicCoat.z * uCeramicOwn.y, cSmall = cFine * uCeramicCoat.z * cNear;
	vec3 cSkin = cSlope + cSmall + cJointSlope; cSkin -= dot( cSkin, cN ) * cN;
	// the moon is a weak light: only the slow waves bend its image, and gently, or they would tear it to shreds
	vec3 cCoat = mix( cSkin, 0.4 * ( cSlope - dot( cSlope, cN ) * cN ), uCeramicNight.x );
	clearcoatNormal = normalize( ( viewMatrix * vec4( normalize( cN - cCoat ), 0.0 ) ).xyz );
	// a lamp is small and near: on every pinhole's wall it would be a spark of its own, so its glints follow the slow waves only, and know no pinholes
	vec3 cCalm = cSlope + 0.2 * cSmall; cCalm -= dot( cCalm, cN ) * cN;
	cCalm = normalize( ( viewMatrix * vec4( normalize( cN - cCalm ), 0.0 ) ).xyz );
	// the slow waves are the glaze's own surface: the clay under it, which gives the colour its light and shade, hardly has them
	vec3 cBody = 0.25 * cSlope + mix( 0.7, 1.3, cRust ) * cSmall + 0.7 * cJointSlope; cBody -= dot( cBody, cN ) * cN;
	normal = normalize( normal - ( viewMatrix * vec4( cBody, 0.0 ) ).xyz );
	// what is too fine for a pixel, or turns fast from one to the next, widens the highlight instead of sparkling in it
	vec3 cTurnX = dFdx( clearcoatNormal ), cTurnY = dFdy( clearcoatNormal ), cCalmX = dFdx( cCalm ), cCalmY = dFdy( cCalm );
	float cFolded = 0.0008 * ( 1.0 - cNear ) * pow2( uCeramicCoat.z );
	// thick glaze ran smooth and shines, thin glaze is drier: colour and shine change together
	// a poured glaze runs: over a hand's breadth to an arm's length it lies thicker here and is gone to a dry skin there, and it pulls away from what stands out. Its colour hardly
	// tells, its shine does: a long even band of light over all of it would be a car's
	float cDry = uCeramicRuns * ( 1.0 - smoothstep( 0.34, 0.66, cSlow.x + 0.3 * ( cSlow.y - 0.5 ) + 0.5 * cHollow - 0.6 * cOut ) );
	float cRough = uCeramicCoat.y * mix( 1.55, 0.75, smoothstep( 0.1, 0.65, cThick ) ) * ( 1.0 + 0.7 * cDry ) + 0.35 * cDust + 0.05 * cLine;
	ceramicSkin = vec2( uCeramicCoat.x * ( 1.0 - 0.75 * cDry ) * ( 1.0 - 0.85 * cRust ) * ( 1.0 - 0.85 * cDust ) * ( 1.0 - 0.7 * cJoint ),
		CERAMIC_WIDE( cRough, cFolded + dot( cTurnX, cTurnX ) + dot( cTurnY, cTurnY ) + uCeramicNight.x * uCeramicNight.w ) );
	roughnessFactor = mix( mix( mix( uCeramicCoat.w, 0.9, 0.85 * cDry ), 0.86, cRust ), 0.95, cDust ); metalnessFactor = 0.0;
	ceramicGlint = vec4( cCalm, mix( CERAMIC_WIDE( cRough, cFolded + dot( cCalmX, cCalmX ) + dot( cCalmY, cCalmY ) ), roughnessFactor, max( cRust, cDust ) ) );
	ceramicMade = max( cNear, 1.0 - smoothstep( uCeramicFar.x, uCeramicFar.y, length( vViewPosition ) ) );
}`;

const perMetre = (of: number) => (1 / of).toFixed(6);
const MAPS = `${READ('ceramicFine', 'uCeramicFine', perMetre(FINE_M))}\n${READ('ceramicBroad', 'uCeramicBroad', perMetre(BROAD_M))}`;

/* A highlight as bright as the page's exposure at night makes it would be a white patch with an edge. The light is dimmed
 * instead until the middle of its image is as bright as wanted, so all of the image keeps its shape and fades outward. */
const MOON = /* glsl */`
#if NUM_DIR_LIGHTS > 0
if ( uCeramicNight.x > 0.0 ) {
	float cNVc = saturate( dot( geometryClearcoatNormal, geometryViewDir ) ), cAlpha = pow2( material.clearcoatRoughness );
	vec3 cPeak = vec3( 0.0 ); // of the brightest of the lights from afar
	for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) cPeak = max( cPeak, directionalLights[ i ].color );
	cPeak *= F_Schlick( material.clearcoatF0, material.clearcoatF90, cNVc ) * ( cNVc * V_GGX_SmithCorrelated( cAlpha, cNVc, cNVc ) * D_GGX( cAlpha, 1.0 ) );
	clearcoatSpecularDirect *= mix( 1.0, uCeramicNight.y / ( uCeramicNight.y + max( cPeak.r, max( cPeak.g, cPeak.b ) ) ), uCeramicNight.x );
}
#endif`;

/* What the glaze mirrors. The body's light from the ground is dimmed, as nothing knows how much of the ground a place sees;
 * a mirror looks at one spot of it, and that is as bright as it is drawn. A ray that goes into the space the shell stands
 * around meets what is in there: the picture the round glass mirrors (#9596); and so does one that comes down on its floor,
 * whichever way it goes. The glaze is uneven in ways no pixel shows, so nothing in it has a sharp edge, a horizon least. */
const BLUR = /* glsl */`
#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
float cKeptRough = material.clearcoatRoughness; material.clearcoatRoughness = pow( pow4( cKeptRough ) + pow4( uCeramicOwn.z ), 0.25 );
#endif`;
const MIRROR = /* glsl */`
#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
{
	vec3 cRay = transformDirectionByInverseViewMatrix( reflect( - geometryViewDir, geometryClearcoatNormal ), viewMatrix );
	// what the ground's own light is brighter than the dimmed one comes on top, looked up straight below, by as much of the soft picture as is ground: half of it at the horizon. The sky's share stays as it is, or the horizon would be a bright line
	vec3 cGround = textureLod( envMap, envMapRotation * vec3( 0.0, - 1.0, 0.0 ), roughnessToMip( 0.5 ) ).rgb * envMapIntensity;
	vec3 cSeen = clearcoatRadiance * uCeramicMirror.x + cGround * max( 0.0, uCeramicMirror.y - uCeramicMirror.x ) * smoothstep( - 0.25, 0.25, - cRay.y );
	if ( uCeramicMirror.z * uMirrorMiddle.w > 0.0 ) {
		vec3 cFrom = ( vEdenNightWorld - uMirrorMiddle.xyz ) / uMirrorSpan, cOutward = normalize( cFrom / uMirrorSpan + 1e-6 );
		float cIn = max( smoothstep( - 0.1, 0.35, - dot( cRay, cOutward ) ), 1.0 - smoothstep( 0.5, 0.85, length( cFrom ) ) );
		vec2 cLands = cFrom.xz + cRay.xz / uMirrorSpan.xz * ( max( vEdenNightWorld.y - uMirrorMiddle.y, 0.0 ) / max( - cRay.y, 0.02 ) );
		// the floor is seen from inside: what faces away from the middle has the ground before it, even where the space, as an ellipse, reaches past its wall
		float cFaces = 1.0 - smoothstep( 0.1, 0.5, dot( transformNormalByInverseViewMatrix( geometryClearcoatNormal, viewMatrix ), cOutward ) );
		cIn = max( cIn, cFaces * smoothstep( 0.02, 0.3, - cRay.y ) * ( 1.0 - smoothstep( 0.8, 1.1, length( cLands ) ) ) );
		if ( cIn > 0.0 ) {
			// a soft mirror blurs what is far away more than what is near, and the picture was taken from its middle: what lies as far from here as from there takes one step more, or the lamps' light on the floor stands in the glaze like a sign
			vec3 cMet = mirrorMeet( cRay ); float cFar = uMirrorMiddle.w > 0.5 ? distance( uMirrorAt + cMet, vEdenNightWorld ) / max( length( cMet ), 1.0 ) : 0.0;
			cSeen = mix( cSeen, textureLod( uCeramicInside, cMet, roughnessToMip( material.clearcoatRoughness ) + log2( 1.0 + cFar ) ).rgb * uCeramicMirror.z, cIn );
		}
	}
	clearcoatRadiance = cSeen; material.clearcoatRoughness = cKeptRough;
}
#endif`;

/** A shape that knows of no holder reads 1 as the fourth of `_beside`: more than any vertex says (TOUCH, beside.ts). Each
 *  vertex hands on the place it found, in the world, weighed by whether it found one. */
const BESIDE = /* glsl */`{
	float cHas = _beside.w > 0.0 && _beside.w < 0.995 ? 1.0 : 0.0; mat4 cTurn = modelMatrix;
#ifdef USE_INSTANCING
	cTurn = modelMatrix * instanceMatrix;
#endif
	vCeramicSeal = vec4( ( cTurn * vec4( position, 1.0 ) ).xyz + mat3( cTurn ) * _beside.xyz * ( uCeramicReach.x / min( length( cTurn[ 0 ].xyz ), min( length( cTurn[ 1 ].xyz ), length( cTurn[ 2 ].xyz ) ) ) ), 1.0 ) * cHas;
	vCeramicBend = vec4( _curvature.xyz, cHas * ( 1.0 - _beside.w ) * uCeramicReach.x ); vCeramicSpan = _span; vCeramicAlong = vec4( _along.xyz, dot( _along.xyz, _along.xyz ) > 0.25 ? _along.w : 0.0 );
}`;
export function patchGlaze(shader: LookShader, common: string): boolean {
  if (!common.includes('varying vec3 vEdenNightWorld;')) return false; // the page's world position (WorldNightLights.installNightLighting)
  return insertShaderText(shader, 'vertexShader', '#include <common>', 'attribute vec4 _curvature; attribute vec4 _beside; attribute float _span; attribute vec4 _along; uniform vec4 uCeramicReach;\nvarying vec4 vCeramicBend; varying vec4 vCeramicSeal; varying float vCeramicSpan; varying vec4 vCeramicAlong;')
    && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', BESIDE)
    && insertShaderText(shader, 'fragmentShader', '#define STANDARD', '#define USE_CLEARCOAT')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', `${DECLARE}\n${MAPS}\n${MEET}`)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', BLUR, 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', MIRROR)
    // the page's own surface noise (rendering/WorldLook.ts) is for rough things: its bump, under a lamp that grazes it, reads as creased cloth here. SURFACE sets the
    // body's roughness straight after it, and nothing reads it in between
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', 'roughnessFactor = 0.0;', 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <clearcoat_normal_fragment_maps>', SURFACE)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_physical_fragment>', COATED)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', `${MOON}\nmaterial.clearcoatF90 = uCeramicMirror.w;`, 'before');
}

/* A scan keeps all that is the artist's; only light that comes back off a clear skin is added. What the scan has matt stays matt. The
 * skin follows the scan's normals half way: glaze levels small things, and a scan's finest are camera noise. */
const COAT = /* glsl */`
vec3 cScanN = normalize( mix( nonPerturbedNormal, normal, 0.5 ) ); clearcoatNormal = cScanN;
vec3 cScanX = dFdx( cScanN ), cScanY = dFdy( cScanN );
vec2 ceramicSkin = vec2( uCeramicScan.x * ( 1.0 - smoothstep( uCeramicScan.z, uCeramicScan.w, roughnessFactor ) ), CERAMIC_WIDE( uCeramicScan.y, dot( cScanX, cScanX ) + dot( cScanY, cScanY ) + uCeramicNight.x * uCeramicNight.w ) );`;
const COATED = 'material.clearcoat = saturate( ceramicSkin.x ); material.clearcoatRoughness = clamp( ceramicSkin.y, 0.0525, 1.0 ); material.clearcoatF0 = vec3( 0.06 ); material.clearcoatF90 = 0.5;';
export function patchCoat(shader: LookShader, common: string): boolean {
  if (!common.includes('varying vec3 vEdenNightWorld;')) return false;
  return insertShaderText(shader, 'fragmentShader', '#define STANDARD', '#define USE_CLEARCOAT')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', `uniform vec4 uCeramicScan, uCeramicOwn, uCeramicMirror, uCeramicNight; uniform samplerCube uCeramicInside;\n${WIDE}\n${MEET}`)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', BLUR, 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', MIRROR)
    && insertShaderText(shader, 'fragmentShader', '#include <clearcoat_normal_fragment_maps>', COAT)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_physical_fragment>', COATED)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', `${MOON}\nmaterial.clearcoatF90 = uCeramicMirror.w;`, 'before');
}

/** The lamps' glints (#9601) read `normal` and `material.roughness`: between these two they fall on the glaze. */
export const glintsOnGlaze = (shader: LookShader) => insertShaderText(shader, 'fragmentShader', '#include <common>', '#define GLINT_PEAK uCeramicNight.z')
  && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', 'vec3 ceramicKeptN = normal; float ceramicKeptR = material.roughness; normal = ceramicGlint.xyz; material.roughness = ceramicGlint.w;', 'before');
export const glintsDone = (shader: LookShader) => insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', 'normal = ceramicKeptN; material.roughness = ceramicKeptR;', 'before');

/** What holds the panes: rubber, bars, fixings. Colour, roughness and metal are the record's; here they get wear, and dust
 *  on what faces up. */
const TRIM = /* glsl */`{${PLACE}
	vec3 cBroad; vec2 cSlow; ceramicBroad( cP * 3.0, cDx * 3.0, cDy * 3.0, cShare, cBroad, cSlow );
	float cWear = cSlow.x - 0.5, cDust = saturate( smoothstep( 0.35, 1.0, cN.y + 0.3 * ( cSlow.y - 0.5 ) ) * uCeramicTrim * ( 0.5 + cSlow.x ) );
	diffuseColor.rgb = mix( diffuseColor.rgb * ( 1.0 + 0.6 * cWear ), uCeramicDust, cDust );
	ceramicThin = smoothstep( 0.004, 0.02, cPixel ); diffuseColor.rgb *= 1.0 + uCeramicTrimFar.x * ceramicThin;
	roughnessFactor = mix( clamp( roughnessFactor + 0.35 * cWear, 0.05, 1.0 ), 0.95, cDust ); metalnessFactor *= 1.0 - cDust;
	cBroad *= 0.25; normal = normalize( normal - ( viewMatrix * vec4( cBroad - dot( cBroad, cN ) * cN, 0.0 ) ).xyz );
}`;
/* A bar a pixel or two wide that faces into a dim hall would be a black line drawn round each pane. From afar it takes the
 * light of the clay beside it, which bends away from there: at least so much of what comes down from the sky in the shade, as
 * if it leaned halfway up. It keeps its light and its dark side, and the sun's own light is not touched. */
const BESIDE_CLAY = /* glsl */`
#if defined( RE_IndirectDiffuse )
if ( uCeramicTrimFar.y * ceramicThin > 0.0 ) {
	vec3 cLean = normalize( normal + 1.01 * ( viewMatrix * vec4( 0.0, 1.0, 0.0, 0.0 ) ).xyz ), cFall = vec3( 0.0 );
	#if NUM_HEMI_LIGHTS > 0
	for ( int i = 0; i < NUM_HEMI_LIGHTS; i ++ ) cFall += getHemisphereLightIrradiance( hemisphereLights[ i ], cLean );
	irradiance = mix( irradiance, max( irradiance, cFall ), uCeramicTrimFar.y * ceramicThin );
	#endif
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
	iblIrradiance = mix( iblIrradiance, max( iblIrradiance, getIBLIrradiance( cLean ) ), uCeramicTrimFar.y * ceramicThin );
	#endif
}
#endif`;
export function patchTrim(shader: LookShader, common: string): boolean {
  return common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', `uniform sampler2D uCeramicBroad;\nuniform vec3 uCeramicDust; uniform float uCeramicTrim; uniform vec2 uCeramicTrimFar; float ceramicThin = 0.0;\n${READ('ceramicBroad', 'uCeramicBroad', perMetre(BROAD_M))}`)
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', TRIM)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', BESIDE_CLAY, 'before');
}
