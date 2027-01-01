// Thick coloured panes (#9597), for a shell whose panes carry their own colour (`color`) and three numbers a corner
// (`_pane`: thickness in metres, number of the pane, metres to the edge of what is in sight of it, below 0 inside the
// frame). A body without them keeps the film of ./glass-film.ts.
//
// Glass takes light away, it does not cover: what comes through is what is behind, times colour ^ (way through the glass /
// `thickness`), so a pane is deepest at a slant and everything behind it keeps its drawing. One blend cannot multiply by a
// colour and add another, so there are two draws, and each needs only the side of the slab that is turned to the eye:
//  - the colour: one face a slab, so it is counted once. (The far face would do as well, but beside the seal the frame
//    hides it.) No light is worked out. The picture is blended as the screen shows it, and there a product of light is a
//    product of shown values (both are powers, but for the ends of the tone curve), so the factor is the glass's colour to
//    the power of 1 / 2.2.
//  - what is mirrored, from the same faces, by the material itself, with every light and patch it has.
// The colour is drawn in two halves: panes the eye is within first of all see-through things, panes it is outside of last,
// so a bubble in the hall is tinted by the pane in front of it and not by the pane behind it. Lit lamps are left out, see below.
// What makes a pane glow against a dark sky is light too: its inner face mirrors the inside (#9596: the picture is there
// already), and its colour gives some of the light that falls on either side back on both (`body`).
// Which side of a pane is outside is told from the middle of the body it belongs to, see `paneBodies`, for a whole face at
// once (./pane-sides.ts).
// One thing is shared by all materials of panes in a world: `uPaneWhole`, the opacity their files give them. Two files with
// unlike opacities would need one each.
// Panes throw no shadow: the sun comes in between the ribs' shadows.
// On phones there is one draw, of the faces turned to the eye: the same colour, and the mirrored light in the glass's hue.
import * as THREE from 'three';
import type { Daylight } from '../../light/daylight.ts';
import { placedChanges } from '../../gen-mesh/placed-models.ts';
import { isPane, paneWears as wears } from './glass-film.ts';
import { lookMatches } from './groups/subjects.ts';
import { mirrorLevels } from './inside-mirror.ts';
import { insidePicture, MEET, mirrorPlace } from './groups/reflections.ts';
import type { LookRecord } from './record.ts';
import { insertShaderText } from './material-hooks.ts';
import { markPaneSides } from './pane-sides.ts';
import { registerLookFrame, registerLookPatch, type LookShader } from './registry.ts';
import { drawnList } from './drawn-list.ts';

export const paneGlass = {
  /** Metres of glass that have the pane's own colour, looking straight through. 0: panes are drawn as the film above. */
  thickness: 0,
  /** The line along the seal, where thick glass is seen through its edge: how many times deeper and greener, and how wide (metres). */
  edge: 0,
  edgeWidth: 0.04,
  /** Metres at the rim that a seal lies over, where the numbers count from the frame: the line and the lip begin after it. */
  covered: 0,
  /** Roughness of the surface, whatever the file says; polished glass is near 0. */
  roughness: 0.05,
  /** Degrees each pane leans its own way, so that neighbours do not mirror as one sheet. */
  tilt: 0,
  /** Degrees by which very long waves bend what is mirrored, as in glass that was bent hot. */
  waves: 0,
  /** The rounded edge beside the seal, which catches a low sun or a lamp in a thin line: how far it turns, and its width (metres). */
  lip: 0,
  lipWidth: 0.012,
  /** Dust outside, along lower rims: share it covers at the rim, how far up it goes (metres), and its colour. */
  dust: 0,
  dustWidth: 0.2,
  dustColour: '#b98d63',
  /** What its colour holds back is not all lost in the glass: this share of it comes out again, on both sides alike, in the
   *  glass's own colour. It is what glows in a pane against a dark sky, by the light of the sky and the sun outside and of
   *  what stands inside; in the dark there is none. The stronger the colour, the more of it; much of it is milk. */
  body: 0,
  /** Strength of what the inner faces mirror, and are lit by, of the inside (#9596: its picture); 1 is physical. 0, or no
   *  picture: they mirror the sky. */
  inside: 1,
  /** How much softer they mirror what is farther away, as thick, slightly uneven glass does: levels of that picture for what is
   *  as far from the pane as from the picture's middle. 0: as sharp as `roughness` leaves it. */
  insideSoft: 0,
  /** Cast glass is thin in the middle and gathers at the rim: its depth there, as shares of `thickness` (1: even), and how many
   *  metres in from the rim it is deep. */
  middle: 1,
  rimDepth: 1,
  rimWidth: 0.7,
  /** How much more of its colour a pane shows to an eye outside, as a share: half of it looking straight on, all of it at a flat
   *  angle. Seen from the light, thick glass is deep; from within, and for the sunlight that comes through, nothing changes. It
   *  goes with the day: at night lit windows shine out as they are. */
  outside: 0,
  /** How much of the panes' colour sunlight takes with it on its way in (./pane-sun.ts); 1 is physical. */
  sunlight: 0,
  /** The depth of the middle for that light, in the place of `middle`: under a high sun, whose patches lie on the ground, and
   *  under a low one, which lights stems and walls; and how wide its deep rim is, metres. Paler than the glass looks: coloured
   *  light takes the warmth out of red ground, and pale bodies show it best. */
  sunMiddle: 1,
  lowSunMiddle: 1,
  sunRimWidth: 0.7,
  /** The uneven glass gathers that light into a soft net of brighter light: by how much, as a share. */
  ripple: 0.4,
  /** Coloured light keeps at least this share of the luminance white light would have there; 0: what the glass leaves. */
  sunBright: 0,
  /** The same under a low sun. */
  lowSunBright: 0,
  /** How much of its hue it shows: 1 is the pane's own, 0 is white. */
  sunHue: 1,
  /** The same under a low sun. */
  lowSunHue: 1,
  /** The edges of those patches are softened by a pixel or two of the picture they come from, and show no teeth. */
  sunSoft: false,
  /** Share of it that a surface sends back as it came, without its own colour: 0 is a clean matt body. */
  sunPale: 0,
  /** The same under a low sun. */
  lowSunPale: 0,
  /** On the ground, under a low sun: all light but blue keeps so much red that lit ground is this many times redder than it is
   *  green. Green light on red sand is olive and looks like moss. 0: what the glass leaves. */
  lowSunRed: 0,
  /** The depth of the middle for that light on all but the ground, at the strength of a high sun: ceramic, stems and skin show
   *  all of its colour, where red ground takes most of it away. 0: as on the ground. */
  sunOnThings: 0,
};

/** As many bodies with panes as a world is drawn with; more than that, and the smallest go by the box they stand in. */
const BODIES = 6;
export const paneUniforms = {
  /** thickness, edge, edgeWidth, roughness */
  uPane: { value: new THREE.Vector4(1, 0, 1, 0) },
  /** tilt and waves as slopes, lip, lipWidth */
  uPaneBend: { value: new THREE.Vector4() },
  /** colour, amount */
  uPaneDust: { value: new THREE.Vector4() },
  /** dustWidth, body, shine, and how far the tone curve's foot pulls dark colours down */
  uPaneMore: { value: new THREE.Vector4(1, 0, 1, 0) },
  /** The boxes of the bodies that have panes, least corner and most corner in turn, the smallest body first. */
  uPaneBody: { value: Array.from({ length: BODIES * 2 }, (_, i) => new THREE.Vector3().setScalar(i % 2 ? -1e9 : 1e9)) },
  uPaneCovered: { value: 0 }, uPaneDepth: { value: new THREE.Vector3(1, 1, 1) }, uPaneOutside: { value: 0 },
};
/** The picture of the inside, its strength, its last level, where all of a half space is one colour, and `insideSoft`. */
const inside = { uPaneInside: { value: null as THREE.Texture | null }, uPaneRoom: { value: new THREE.Vector3() }, ...mirrorPlace };
export const PARS = /* glsl */`
uniform vec4 uPane, uPaneBend, uPaneDust, uPaneMore; uniform vec3 uPaneDepth; uniform float uPaneOutside;
`;
/** What both draws work out the same way. `p`: place in the world, `n`: the surface there, towards the eye. */
export const SHARED = /* glsl */`
// what is left of white light on its way through; px: metres of the pane in one pixel
vec3 paneThrough( vec3 colour, vec3 pane, float cosine, float px ) {
	float way = ( pane.x > 0.0 ? pane.x : uPane.x ) / uPane.x / sqrt( 1.0 - ( 1.0 - cosine * cosine ) / 2.31 ); // bent on entering, glass is 1.52
	way *= mix( uPaneDepth.y, uPaneDepth.x, smoothstep( 0.0, uPaneDepth.z, pane.z ) );
	float wide = max( uPane.z, px ), rim = uPane.y * exp( - max( pane.z, 0.0 ) / wide ) * uPane.z / wide;
	return pow( max( colour, vec3( 0.002 ) ), vec3( way ) ) * pow( vec3( 0.36, 0.68, 0.56 ), vec3( rim ) );
}
// and by an outer face, which has more of its colour
vec3 paneFrom( vec3 left, float side, float cosine ) { return side > 0.0 ? pow( left, vec3( 1.0 + uPaneOutside * ( 1.0 - 0.5 * cosine ) ) ) : left; }
// the same as a factor for what the screen shows
vec3 paneShows( vec3 left ) { return max( ( 1.0 + uPaneMore.w ) * pow( left, vec3( 0.4545 ) ) - uPaneMore.w, 0.0 ); }
// 1 where the corners' normals agree with the face; a sliver whose normals look past the eye would mirror as a white line
float paneSound( vec3 p, vec3 n ) { vec3 f = cross( dFdx( p ), dFdy( p ) ); return smoothstep( 0.6, 0.95, abs( dot( f, n ) ) / max( length( f ), 1e-12 ) ); }
// which way the pane goes on, away from its edge
vec3 paneInward( vec3 p, vec3 n, float edge ) {
	vec3 px = dFdx( p ), py = dFdy( p ), a = cross( py, n ), b = cross( n, px );
	vec3 to = ( a * dFdx( edge ) + b * dFdy( edge ) ) * sign( dot( px, a ) );
	return to / max( length( to ), 1e-12 );
}
// the share dust covers: along a lower rim, a little further up here than there
float paneDust( vec3 p, vec3 n, vec3 inward, float edge, float px ) {
	vec3 up = vec3( 0.0, 1.0, 0.0 ) - n * n.y; float steep = length( up );
	float low = smoothstep( 0.2, 0.9, dot( inward, up ) / max( steep, 1e-3 ) ) * smoothstep( 0.03, 0.3, steep );
	float wide = uPaneMore.x * ( 1.0 + 0.35 * sin( dot( p, vec3( 1.9, 0.4, 1.3 ) ) ) + 0.25 * sin( dot( p, vec3( -4.3, 1.1, 3.1 ) ) ) );
	return uPaneDust.w * low * exp( - max( edge, 0.0 ) / max( wide, px ) ) * min( 1.0, wide / px );
}
`;

export const CORNER = /* glsl */`
attribute vec3 _pane; uniform vec3 uPaneBody[ ${BODIES * 2} ]; uniform float uPaneCovered;
varying vec4 vPane; // _pane with the plain number, and above 0 on faces turned outwards
varying vec3 vPaneAt;
void paneCorner( vec3 at, vec3 n ) {
	// outside is what faces away from the middle of its body, taken near the foot: of the smallest body it stands in
	vec3 from = vec3( 0.0 );
	for ( int i = ${BODIES * 2 - 2}; i >= 0; i -= 2 ) {
		vec3 least = uPaneBody[ i ], most = uPaneBody[ i + 1 ];
		if ( all( greaterThan( at, least - 0.05 ) ) && all( lessThan( at, most + 0.05 ) ) ) from = at - mix( least, most, vec3( 0.5, 0.25, 0.5 ) );
	}
	vPaneAt = at; float number = floor( _pane.y + 0.5 ), side = _pane.y - number; // a quarter off the number: the whole face was asked (./pane-sides.ts)
	vPane = vec4( _pane.x, number, _pane.z - uPaneCovered, abs( side ) > 0.1 ? side : dot( n, from ) );
}`;
const VERTEX = 'paneCorner( ( modelMatrix * vec4( position, 1.0 ) ).xyz, mat3( modelMatrix ) * normal );';
/** The surface as glass is: not quite flat, and rounded beside the seal. After it `normal` is the bent one. */
const SURFACE = /* glsl */`
vec3 paneFlat = normal, paneN = transformNormalByInverseViewMatrix( normal, viewMatrix );
float panePx = max( length( vec2( dFdx( vPane.z ), dFdy( vPane.z ) ) ), 1e-5 ), paneFoot = length( fwidth( vPaneAt ) );
vec3 paneIn = paneInward( vPaneAt, paneN, vPane.z );
float paneDusty = paneDust( vPaneAt, paneN, paneIn, vPane.z, panePx );
{
	vec3 own = fract( sin( floor( vPane.y + 0.5 ) * vec3( 0.129898, 0.78233, 0.37719 ) + vec3( 1.7, 0.4, 2.9 ) ) * 4375.85453 ) - 0.5; // the pane's number, stirred
	const vec3 a = vec3( 2.9, 0.7, 1.6 ), b = vec3( -1.1, 1.6, 1.3 ), c = vec3( 0.5, -0.6, 1.3 ); // waves of about 1.9, 2.7 and 4.1 metres
	vec3 far = smoothstep( 1.6, 0.5, paneFoot * vec3( 3.4, 2.3, 1.5 ) ); // gone before they are finer than the pixels
	// a room's far side stands tens of metres away, not at the sky: the same wave would throw a rib about by more than its own width
	vec3 bend = own * 2.0 * uPaneBend.x + uPaneBend.y * ( vPane.w > 0.0 ? 1.0 : 0.16 ) * ( a / 3.4 * cos( dot( a, vPaneAt ) + own.x * 6.0 ) * far.x * 0.6
		+ b / 2.3 * cos( dot( b, vPaneAt ) + own.y * 6.0 ) * far.y + c / 1.5 * cos( dot( c, vPaneAt ) + own.z * 6.0 ) * far.z );
	float seen = min( 1.0, uPaneBend.w / panePx );
	bend -= paneIn * uPaneBend.z * ( 1.0 - smoothstep( 0.0, uPaneBend.w, vPane.z ) ) * seen * seen;
	normal = normalize( normal + ( viewMatrix * vec4( bend - paneN * dot( bend, paneN ), 0.0 ) ).xyz );
}`;
const ROUGH = 'roughnessFactor = uPane.w;';
/** The page's fill lights bodies from one side so that they can be read; it stands for no sun or moon and throws no shadow. A
 *  smooth pane showed it as one all the same, hard and white in the night. So what a pane mirrors of the lights without a
 *  shadow, which come after those with one, is taken out again. Where nothing throws a shadow the sun is one of them: all stay. */
const NO_FILL = /* glsl */`
	#if NUM_DIR_LIGHT_SHADOWS > 0 && NUM_DIR_LIGHTS > NUM_DIR_LIGHT_SHADOWS
	ReflectedLight paneFill = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) {
		#if UNROLLED_LOOP_INDEX >= NUM_DIR_LIGHT_SHADOWS
		getDirectionalLightInfo( directionalLights[ i ], directLight ); RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, paneFill );
		#endif
	}
	#pragma unroll_loop_end
	paneSpark = max( paneSpark - paneFill.directSpecular, vec3( 0.0 ) );
	#endif`;
/** Light from the pane towards the eye, before the tone curve; alpha is how bright that is, for what reads the picture later.
 *  What falls on the glass is spread in it, so no shadow has an edge there: the sun counts without its shadows. */
const LIGHT = (phone: boolean, volume: boolean) => /* glsl */`
	float paneCos = clamp( abs( dot( ${phone ? 'normal' : 'paneFlat'}, geometryViewDir ) ), 0.0, 1.0 ), paneShown = min( diffuseColor.a * uPaneWhole, 1.0 );
	vec3 paneLeft = paneThrough( diffuseColor.rgb, vPane.xyz, paneCos, ${phone ? 'max( fwidth( vPane.z ), 1e-5 )' : 'panePx'} );
	paneLeft = paneFrom( paneLeft, vPane.w, paneCos );
	vec3 paneOut = ( vPane.w > 0.0 ? 1.0 : - 1.0 ) * ${phone ? 'normalize( transformNormalByInverseViewMatrix( normal, viewMatrix ) )' : 'paneN'}; // out of the shell, in the world
	vec3 paneFall = vec3( 0.0 ), paneMirror = reflectedLight.indirectSpecular; // light on the outer face, as a white one would show it
	#if defined( USE_ENVMAP ) && defined( ENVMAP_TYPE_PMREM )
		paneFall += getIBLIrradiance( normalize( ( viewMatrix * vec4( paneOut, 0.0 ) ).xyz ) ) * RECIPROCAL_PI;
	#else
		paneFall += reflectedLight.indirectDiffuse / max( diffuseColor.rgb, vec3( 0.02 ) );
	#endif
	#if NUM_DIR_LIGHTS > 0
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) { paneFall += directionalLights[ i ].color * max( dot( directionalLights[ i ].direction, ( viewMatrix * vec4( paneOut, 0.0 ) ).xyz ), 0.0 ) * RECIPROCAL_PI; }
	#pragma unroll_loop_end
	#endif
	vec3 paneFallIn = vec3( 0.0 );${phone ? '' : `
	if ( uPaneRoom.x > 0.0 ) {
		paneFallIn += textureLod( uPaneInside, - paneOut, uPaneRoom.y ).rgb * uPaneRoom.x;
		if ( vPane.w <= 0.0 ) {
			vec3 ray = mirrorMeet( transformNormalByInverseViewMatrix( reflect( - geometryViewDir, normal ), viewMatrix ) );
			// no finer than the pixels: beside a rim neighbours look into quite other corners of the room
			float lod = max( uPaneRoom.y * roughnessFactor * ( 2.0 - roughnessFactor ), min( uPaneRoom.y, log2( max( length( fwidth( normalize( ray ) ) ), 1e-6 ) ) + uPaneRoom.y + 2.0 ) );
			float far = uMirrorMiddle.w > 0.5 ? distance( uMirrorAt + ray, vPaneAt ) / max( length( ray ), 1.0 ) : 0.0; // as the glaze has it (groups/ceramic.ts)
			lod = min( uPaneRoom.y, lod + uPaneRoom.z * log2( 1.0 + far ) );
			paneMirror = textureLod( uPaneInside, ray, lod ).rgb * uPaneRoom.x
				* ( 0.04 + 0.96 * pow( 1.0 - clamp( dot( normal, geometryViewDir ), 0.0, 1.0 ), 5.0 ) );
		}
	}`}${volume ? `
	if ( uVolumeLight.r + uVolumeLight.g + uVolumeLight.b > 0.0 ) { // the lamps themselves, read a little within
		vec3 at = ( vPaneAt - paneOut * uVolumePush * 2.0 - uVolumeMin ) / uVolumeSize;
		vec4 cell = textureLod( uVolume, clamp( at, 0.0, 1.0 ), 0.0 );
		paneFallIn += max( 0.0, 0.25 * cell.w - 0.5 * dot( cell.xyz, paneOut ) ) * uVolumeLight * RECIPROCAL_PI;
	}` : ''}
	vec3 paneSpark = reflectedLight.directSpecular;${NO_FILL}
	vec3 paneLight = ( paneSpark + paneMirror ) * uPaneMore.z
		* ( 1.0 + paneLeft * paneLeft ); // the far face mirrors as much, seen through the glass twice
	${phone ? '' : 'paneLight *= paneSound( vPaneAt, paneN );'}
	// some of it is turned about more than once on its way, and is the deeper for it
	paneLight += ( paneFall + paneFallIn ) * paneLeft * sqrt( paneLeft ) * uPaneMore.y
		* ( max( paneLeft.r, max( paneLeft.g, paneLeft.b ) ) - min( paneLeft.r, min( paneLeft.g, paneLeft.b ) ) ); // as much as there is colour in it: clear glass stays clear
	${phone ? '' : `paneLight = mix( paneLight, ( vPane.w > 0.0 ? paneFall : paneFall * paneLeft * 0.6 + paneFallIn * 0.4 ) * uPaneDust.rgb, paneDusty );`}
	float paneBright = max( paneLight.r, max( paneLight.g, paneLight.b ) );
	#ifdef TONE_MAPPING
		paneBright *= toneMappingExposure;
	#endif
	gl_FragColor = vec4( paneLight, min( paneBright, 1.0 ) ) * paneShown;`;
/* Light on a dark picture is as bright as it is; on a bright one the screen's steps are closer, so it adds less. Behind it
 * is left 1 minus what is shown, and what is shown is taken a little back where it is weak: within 0.05 of the true sum
 * from black to white. Air in front thins it and adds nothing, for what is behind has that air already. */
const BEFORE_FOG = 'vec4 paneSeen = gl_FragColor; paneSeen.rgb *= 0.75 + 0.25 * paneSeen.rgb;';
const AFTER_FOG = `gl_FragColor = paneSeen;
#ifdef USE_FOG
gl_FragColor *= 1.0 - fogFactor;
#endif`;
const AFTER_FOG_PHONE = `{
	float clear = 1.0;
	#ifdef USE_FOG
	clear -= fogFactor;
	#endif
	vec3 light = paneSeen.rgb * clear; float shine = min( max( light.r, max( light.g, light.b ) ), 1.0 );
	vec3 left = mix( mix( vec3( 1.0 ), paneShows( paneLeft ), paneShown * clear ) * ( 1.0 - light ), vec3( 1.0 ), shine * shine * shine );
	gl_FragColor = vec4( left, min( dot( light, vec3( 0.2126, 0.7152, 0.0722 ) ) / max( dot( left, vec3( 0.2126, 0.7152, 0.0722 ) ), 1e-3 ), 1.0 ) );
}`;

type Glass = THREE.MeshStandardMaterial;
/** 1 over the opacity a pane has when nothing fades it. */
const whole = { value: 1 };
function patchPane(shader: LookShader, phone: boolean): boolean {
  // the light volume (groups/volume.ts, an earlier patch) where the world has one
  const at = (stage: 'vertexShader' | 'fragmentShader', anchor: string, text: string, where?: 'before') => insertShaderText(shader, stage, anchor, text, where), F = 'fragmentShader';
  return at('vertexShader', '#include <common>', CORNER) && at('vertexShader', '#include <begin_vertex>', VERTEX)
    && shader.fragmentShader.includes('#include <lights_fragment_begin>')
    && at(F, '#include <common>', `${PARS}uniform float uPaneWhole;\nvarying vec4 vPane; varying vec3 vPaneAt;\n${SHARED}${phone ? '' : `uniform samplerCube uPaneInside; uniform vec3 uPaneRoom;\n${MEET.replaceAll('vEdenNightWorld', 'vPaneAt')}`}`)
    && at(F, '#include <roughnessmap_fragment>', ROUGH) && (phone || at(F, '#include <normal_fragment_maps>', SURFACE))
    && at(F, '#include <opaque_fragment>', LIGHT(phone, !phone && shader.fragmentShader.includes('uniform sampler3D uVolume;')))
    && at(F, '#include <fog_fragment>', BEFORE_FOG, 'before') && at(F, '#include <fog_fragment>', phone ? AFTER_FOG_PHONE : AFTER_FOG);
}
const BLEND = ['blending', 'blendEquation', 'blendSrc', 'blendDst', 'blendEquationAlpha', 'blendSrcAlpha', 'blendDstAlpha', 'premultipliedAlpha'] as const;
for (const phone of [false, true]) registerLookPatch({
  id: phone ? 'pane-phone' : 'pane', order: 200, uniforms: { ...paneUniforms, uPaneWhole: whole, ...(!phone && inside) },
  applies: (material, object, record, tier) => (tier === 'phone') === phone && isPane(material, object, record),
  patch: (shader) => patchPane(shader, phone),
  enter: (material, object) => {
    const had = Object.fromEntries(BLEND.map((k) => [k, material[k]]));
    whole.value = 1 / Math.max(material.opacity, 0.01);
    wears.add(material);
    // the phone's do both at once: what is behind times rgb, plus rgb times alpha, so mirrored light has the glass's hue
    Object.assign(material, { blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, premultipliedAlpha: false, blendEquationAlpha: null,
      blendSrc: phone ? THREE.SrcAlphaFactor : THREE.OneFactor, blendDst: phone ? THREE.SrcColorFactor : THREE.OneMinusSrcColorFactor,
      blendSrcAlpha: phone ? THREE.ZeroFactor : THREE.OneFactor, blendDstAlpha: phone ? THREE.OneFactor : THREE.OneMinusSrcAlphaFactor });
    if ((object as THREE.Mesh | null)?.isMesh) found.add(object as THREE.Mesh);
    return () => { wears.delete(material); Object.assign(material, had); };
  },
});

// ---- the colour: two meshes beside each mesh of panes, sharing its geometry
const COLOUR_VERTEX = /* glsl */`
attribute vec3 color; varying vec3 vColour, vFacing;
${CORNER}
#include <fog_pars_vertex>
void main() {
	vFacing = mat3( modelMatrix ) * normal; vColour = color; paneCorner( ( modelMatrix * vec4( position, 1.0 ) ).xyz, vFacing );
	vec4 mvPosition = modelViewMatrix * vec4( position, 1.0 ); gl_Position = projectionMatrix * mvPosition;
	#include <fog_vertex>
}`;
const COLOUR = /* glsl */`
uniform vec3 uColour; uniform float uShown, uFar, uPart;
varying vec3 vColour, vFacing, vPaneAt; varying vec4 vPane;
#include <fog_pars_fragment>
${PARS}${SHARED}
void main() {
	if ( vPane.w * uFar > 0.0 ) discard; // an inner face is seen where the eye is within
	vec3 eye = normalize( cameraPosition - vPaneAt ), n = normalize( vFacing ); float cosine = clamp( dot( eye, n ), 0.0, 1.0 ), px = max( fwidth( vPane.z ), 1e-5 );
	float mirrored = 0.04 + 0.96 * pow( 1.0 - cosine, 5.0 ) * paneSound( vPaneAt, n );
	vec3 left = paneFrom( paneThrough( vColour * uColour, vPane.xyz, cosine, px ), vPane.w, cosine ) * ( 1.0 - mirrored ) * ( 1.0 - mirrored );
	left *= 1.0 - paneDust( vPaneAt, n, paneInward( vPaneAt, n, vPane.z ), vPane.z, px );
	float shown = uShown;
	gl_FragColor = vec4( 1.0 );
	#include <fog_fragment>
	#ifdef USE_FOG
	shown *= 1.0 - fogFactor; // the air in front is in the picture already
	#endif
	gl_FragColor = vec4( pow( mix( vec3( 1.0 ), paneShows( left ), shown ), vec3( uPart ) ), 1.0 );
}`;
/** Before a mesh has been given its colour. */
const NONE = new THREE.ShaderMaterial({ name: 'pane colour, none yet', visible: false }); NONE.userData.shared = true;
type Tint = { far: THREE.Mesh; near: THREE.Mesh; late: THREE.Mesh; order: number; geometry: THREE.BufferGeometry };
const found = new Set<THREE.Mesh>(), /** those of them that were to be seen in the last frame */ shown = new Set<THREE.Mesh>(), tints = new Map<THREE.Mesh, Tint>();
type Which = 'far' | 'near' | 'near, before the lamps';
/** The colour's materials, one for all panes of one colour that nothing fades: a shell can come in dozens of things, and a
 *  material of its own for each has the card told all of its numbers again at every draw. */
const shared = new Map<string, THREE.ShaderMaterial>();
function colourMaterial(of: Glass, which: Which): THREE.ShaderMaterial {
  const far = which === 'far';
  // the weather's own numbers, by reference, as every fogged material has them (atmosphere/chunks.ts)
  const weather = Object.fromEntries(Object.entries(THREE.ShaderLib.physical.uniforms).filter(([k]) => k.startsWith('uEden')));
  return new THREE.ShaderMaterial({ name: 'pane colour', vertexShader: COLOUR_VERTEX, fragmentShader: COLOUR, side: THREE.FrontSide, transparent: true, depthWrite: false, toneMapped: false, fog: true,
    uniforms: { ...THREE.UniformsUtils.clone(THREE.UniformsLib.fog), ...weather, ...paneUniforms, uColour: { value: of.color.clone() }, uShown: { value: 1 }, uFar: { value: far ? 1 : -1 }, uPart: { value: 1 } },
    // alpha is left as it is: glass dims all of the light behind it alike
    blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor });
}
/** A pane went, or took another colour, in this frame. */
let recoloured = false;
const isShared = (m: THREE.Material) => m.userData.shared === true;
/** The one this mesh wears now: that of all panes of its colour, or, while something fades it, one of its own. */
function wearColour(mesh: THREE.Mesh, of: Glass, which: Which, part: number, seen: number) {
  const { r, g, b } = of.color, key = `${which} ${r} ${g} ${b}`, had = mesh.material as THREE.ShaderMaterial; let m = seen < 1 ? (isShared(had) ? undefined : had) : shared.get(key);
  if (!m) { m = colourMaterial(of, which); if (seen === 1) { m.userData.shared = true; shared.set(key, m); } }
  if (m !== had) { if (!isShared(had)) had.dispose(); mesh.material = m; recoloured = true; }
  const u = m.uniforms; u.uPart.value = part; u.uShown.value = seen; (u.uColour.value as THREE.Color).copy(of.color);
}
function colourMesh(of: THREE.Mesh, which: Which): THREE.Mesh {
  const mesh = new THREE.Mesh(of.geometry, NONE);
  mesh.name = `look: pane colour, ${which}`; mesh.matrixAutoUpdate = false; mesh.userData.cameraTransparent = true; mesh.raycast = () => {};
  return mesh;
}
function drop(mesh: THREE.Mesh) {
  const t = tints.get(mesh); if (!t) return;
  tints.delete(mesh); mesh.renderOrder = t.order;
  for (const m of [t.far, t.near, t.late]) { m.removeFromParent(); if (!isShared(m.material as THREE.Material)) (m.material as THREE.Material).dispose(); }
  recoloured = true;
}
/** Lets go of the colours that no pane wears any more: when a frame is done, for another level of the same pane may have come. */
function forget() {
  recoloured = false;
  const worn = new Set<unknown>([...tints.values()].flatMap((t) => [t.far.material, t.near.material, t.late.material]));
  for (const [key, m] of shared) if (!worn.has(m)) { m.dispose(); shared.delete(key); }
}
function top(o: THREE.Object3D): { root: THREE.Object3D; visible: boolean } { let visible = o.visible; while (o.parent) { o = o.parent; visible &&= o.visible; } return { root: o, visible }; }
/** The boxes of the bodies these meshes are the panes of, the smallest first. Meshes of one thing are one body. So are meshes
 *  that meet, unless they are known to be of two things: a shell can come in tiles, and in a set of them for each level of
 *  detail. (Two shells in one merged mesh are taken for one.) What `shell` names (patterns, as `volume.shell`) is one body, of
 *  however many things it is made. */
export function paneBodies(meshes: Iterable<THREE.Mesh>, shell: readonly string[] = []): THREE.Box3[] {
  const bodies: { box: THREE.Box3; things: Set<THREE.Object3D>; named: boolean }[] = [], size = new THREE.Vector3(), long = (b: THREE.Box3) => b.getSize(size).length();
  for (const mesh of meshes) {
    if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
    const body = { box: mesh.geometry.boundingBox!.clone().applyMatrix4(mesh.matrixWorld), things: new Set<THREE.Object3D>(), named: lookMatches(shell, mesh.material as THREE.Material, mesh) };
    for (let o: THREE.Object3D | null = mesh; o && !body.things.size; o = o.parent) if (o.userData.entity !== undefined) body.things.add(o);
    for (let i = 0; i < bodies.length; i++) {
      const b = bodies[i], same = (b.named && body.named) || (b.things.size && body.things.size ? [...b.things].some((t) => body.things.has(t)) : b.box.clone().expandByScalar(0.1 * Math.min(long(b.box), long(body.box))).intersectsBox(body.box));
      if (!same) continue;
      // the two are one, and that one may meet others
      body.box.union(b.box); for (const t of b.things) body.things.add(t); body.named ||= b.named; bodies.splice(i, 1); i = -1;
    }
    bodies.push(body);
  }
  return bodies.map((b) => b.box).sort((a, b) => long(a) - long(b));
}
/** The panes that threw a shadow before. While the look is on they throw none, on every tier: the page's shadow maps know
 *  no colour, and a pane that keeps out all of the sun is not glass. */
const shades = new Set<THREE.Mesh>();
/** How often the scene is walked for panes nobody has looked at yet, for their shadow falls into view before they do. When a
 *  model or another of its levels has just come it is walked at once: else the panes of one part of a shell laid the floor
 *  under it in shade until the next walk. */
const LOOK_AGAIN_MS = 500;
let lookedAt = -Infinity, lookedFor = -1;
/** Returns true when a shadow came or went. */
function noShadows(scene: THREE.Scene, record: LookRecord, again: boolean): boolean {
  const glass = record.glass.thickness > 0, now = performance.now(); let differs = false;
  for (const mesh of shades) {
    const { root } = top(mesh);
    if (root !== scene && (root as THREE.Scene).isScene) continue; // another view's
    if (glass && root === scene) { if (mesh.castShadow) { mesh.castShadow = false; differs = true; } continue; }
    mesh.castShadow = true; shades.delete(mesh); differs = true;
  }
  if (!glass || (!again && lookedFor === placedChanges() && now - lookedAt < LOOK_AGAIN_MS)) return differs;
  lookedAt = now; lookedFor = placedChanges();
  scene.traverse((o) => {
    const mesh = o as THREE.Mesh, { material } = mesh;
    if (!mesh.isMesh || !mesh.castShadow || !mesh.geometry.attributes._pane || Array.isArray(material) || !isPane(material, mesh, record)) return;
    mesh.castShadow = false; shades.add(mesh); differs = true;
  });
  return differs;
}
/** The page keeps the shadow of still things until one of them comes, goes or moves (SunShadowCache.ts). */
function shadowsAnew(light: Daylight | undefined) { const still = light?.baked; if (still) still.userData.stillChanged = ((still.userData.stillChanged as number | undefined) ?? 0) + 1; }
const NOWHERE = { min: new THREE.Vector3().setScalar(1e9), max: new THREE.Vector3().setScalar(-1e9) };
/** The panes of the scene as the last frame had them, and a number that goes up when one comes, goes or moves. */
export const panesNow = { meshes: [] as readonly THREE.Mesh[], version: 0 };
/** Panes whose faces are still being told apart (./pane-sides.ts), and the milliseconds a frame that may take. */
const asking: Generator<void, void, void>[] = [], ASK_MS = 2;
function askSides() { for (const until = performance.now() + ASK_MS; asking.length && performance.now() < until;) if (asking[0].next().done) { asking.shift(); panesNow.version++; } }
/** Where the panes stood when their bodies were last worked out. */
let stood = new Map<THREE.Mesh, { at: THREE.Matrix4; geometry: THREE.BufferGeometry }>(), asShell = '';
function placeBodies(meshes: readonly THREE.Mesh[], shell: readonly string[]) {
  const names = shell.join('\n');
  if (names === asShell && meshes.length === stood.size && meshes.every((m) => { const s = stood.get(m); return s && s.geometry === m.geometry && s.at.equals(m.matrixWorld); })) return;
  panesNow.version++; asShell = names;
  stood = new Map(meshes.map((m) => [m, { at: m.matrixWorld.clone(), geometry: m.geometry }]));
  const boxes = paneBodies(meshes, shell).slice(-BODIES), at = paneUniforms.uPaneBody.value;
  for (let i = 0; i < BODIES; i++) { at[2 * i].copy(boxes[i]?.min ?? NOWHERE.min); at[2 * i + 1].copy(boxes[i]?.max ?? NOWHERE.max); }
  asking.length = 0; // as the shader takes it: of the smallest body a mesh stands in, near the foot
  const own = new THREE.Box3();
  for (const mesh of meshes) {
    own.copy(mesh.geometry.boundingBox!).applyMatrix4(mesh.matrixWorld).expandByScalar(-0.05);
    const body = boxes.find((b) => b.containsBox(own)); if (!body) continue;
    asking.push(markPaneSides(mesh, new THREE.Vector3((body.min.x + body.max.x) / 2, body.min.y * 0.75 + body.max.y * 0.25, (body.min.z + body.max.z) / 2)));
  }
}
/** Once more before whoever keeps the shadow of still things (still-sun.ts, -95): some models change between two frames. */
registerLookFrame({ id: 'panes-shadows', order: -96, frame({ scene, light, record }) { if (lookedFor !== placedChanges() && noShadows(scene, record, false)) shadowsAnew(light); } });
registerLookFrame({
  id: 'panes', order: 60,
  start: ({ scene, light }) => () => {
    for (const m of [...tints.keys()]) if (top(m).root === scene || tints.get(m)!.far.parent === scene) drop(m);
    forget();
    // a mesh holds its whole world by its parents: none is kept, also of what was taken out of the scene before
    for (const m of found) { const { root } = top(m); if (root === scene || !(root as THREE.Scene).isScene) found.delete(m); }
    let differs = false;
    for (const m of shades) { const { root } = top(m); if (root === scene || !(root as THREE.Scene).isScene) { m.castShadow = true; shades.delete(m); differs = true; } }
    if (differs) shadowsAnew(light);
    stood.clear(); shown.clear(); asking.length = 0; panesNow.meshes = [];
  },
  frame({ renderer, scene, light, record, tier, changed, night }) {
    const { glass: v, tone, reflections: mirror } = record;
    if (noShadows(scene, record, changed)) shadowsAnew(light);
    if (changed) {
      const c = new THREE.Color(v.dustColour);
      paneUniforms.uPane.value.set(Math.max(v.thickness, 1e-3), v.edge, Math.max(v.edgeWidth, 1e-3), v.roughness);
      paneUniforms.uPaneBend.value.set(Math.tan(v.tilt * THREE.MathUtils.DEG2RAD), Math.tan(v.waves * THREE.MathUtils.DEG2RAD), v.lip, Math.max(v.lipWidth, 1e-4));
      paneUniforms.uPaneDust.value.set(c.r, c.g, c.b, v.dust); paneUniforms.uPaneMore.value.set(Math.max(v.dustWidth, 1e-3), v.body, v.shine, tone.curve === 'neutral' ? 0.1 : 0); paneUniforms.uPaneCovered.value = v.covered; paneUniforms.uPaneDepth.value.set(v.middle, v.rimDepth, Math.max(v.rimWidth, 1e-3));
    }
    paneUniforms.uPaneOutside.value = v.outside * (1 - THREE.MathUtils.smoothstep(night || 0, 0, 0.5));
    const picture = inside.uPaneInside.value = v.inside > 0 ? insidePicture() : null;
    inside.uPaneRoom.value.set(picture ? v.inside : 0, mirrorLevels(mirror.size) - 1, v.insideSoft);
    // a merged batch or a second copy wears the same material: what was drawn last names them all
    for (const { object, material } of drawnList(renderer, scene).transparent) if (material && wears.has(material) && (object as THREE.Mesh).isMesh) found.add(object as THREE.Mesh);
    // one that was drawn and now is not may have made room for another (a level of detail, a merge). No list names that one before its first draw, which would be without its colour
    let gone = false; for (const mesh of shown) { const { root, visible } = top(mesh); if (root !== scene || !visible) { gone = true; shown.delete(mesh); } }
    if (gone) scene.traverseVisible((o) => { const mesh = o as THREE.Mesh; if (mesh.isMesh && wears.has(mesh.material as Glass)) found.add(mesh); });
    const here: THREE.Mesh[] = [];
    for (const mesh of found) {
      const material = mesh.material as Glass, { root, visible } = top(mesh);
      if (!wears.has(material) || root !== scene) { if (!wears.has(material) || !(root as THREE.Scene).isScene) { found.delete(mesh); drop(mesh); } continue; }
      here.push(mesh); if (visible) shown.add(mesh);
      if (tier !== 'full') continue;
      let t = tints.get(mesh);
      if (t && t.geometry !== mesh.geometry) { drop(mesh); t = undefined; }
      if (!t) {
        tints.set(mesh, t = { far: colourMesh(mesh, 'far'), near: colourMesh(mesh, 'near'), late: colourMesh(mesh, 'near, before the lamps'), order: mesh.renderOrder, geometry: mesh.geometry });
        // before, and after, what else is see-through and keeps the usual order; then what the panes mirror
        t.far.renderOrder = t.order - 0.5; t.late.renderOrder = t.order - 0.25; t.near.renderOrder = t.order + 0.5; mesh.renderOrder = t.order + 0.6;
        scene.add(t.far, t.late, t.near);
      }
      // a lit lamp is many times brighter than white and stays white through any of these panes; what the screen shows of it
      // is only white, and would turn green. So after dark see-through things, and the lamps are such, come after the
      // colour. At dusk the colour is drawn in two parts, one before and one after them: what else is behind keeps all of it
      const before = THREE.MathUtils.smoothstep(night || 0, 0.3, 0.7);
      const seen = Math.min(1, material.opacity * whole.value);
      for (const [m, part, which] of [[t.far, 1, 'far'], [t.late, before, 'near, before the lamps'], [t.near, 1 - before, 'near']] as const) {
        if (!m.matrix.equals(mesh.matrixWorld)) { m.matrix.copy(mesh.matrixWorld); m.matrixWorldNeedsUpdate = true; }
        wearColour(m, material, which, part, seen);
        m.visible = visible && part > 0; m.layers.mask = mesh.layers.mask;
      }
    }
    if (recoloured) forget();
    placeBodies(here, record.volume.shell); askSides(); panesNow.meshes = here;
  },
});
