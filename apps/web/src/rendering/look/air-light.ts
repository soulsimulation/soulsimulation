/** Light that the air itself sends to the eye (#9944): sunbeams by day, a glow around lamps at night.
 *
 *  Both are read along the view: the sun through the page's own shadow maps, the lamps from the light volume (#9599), so a
 *  thousand of them cost what one does. A ray takes few steps; its neighbours in a block of 4 by 4 take theirs in between,
 *  and the blur after it puts the 16 together evenly: smooth, and without noise that could crawl.
 *
 *  A ray is followed only where there is something to read: from where it enters the shadow map's box (the volume's) to
 *  where it leaves it or meets a surface. The light fades out towards the sides of that box, so its edge draws no line. */
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { panesNow } from './pane-glass.ts';
import type { LookRecord } from './record.ts';
import { lookPatches } from './registry.ts';

/** What the shaders below read; filled once a frame by `readAirLight`. */
export const airLight = {
  tAirSunStill: { value: null as THREE.Texture | null }, tAirSunMoving: { value: null as THREE.Texture | null },
  uAirSunStill: { value: new THREE.Matrix4() }, uAirSunMoving: { value: new THREE.Matrix4() },
  /** Towards the sun. */
  uAirToSun: { value: new THREE.Vector3(0, 1, 0) },
  /** The sun's colour times its strength on a white surface; 0 at night, and then no map is read. */
  uAirSun: { value: new THREE.Color(0, 0, 0) },
  /** x: how fast it falls from towards the sun to aside (Henyey and Greenstein's g), y: what is left aside, z: metres up at
   *  which a third of the air's dust is left. */
  uAirShape: { value: new THREE.Vector3(0.6, 0.1, 60) },
  /** Light from the side, x: how much, y: how far there is any at the sun's height, 0 to 1, z: how clearly shade cuts into it,
   *  w: one over the most it sends. */
  uAirSide: { value: new THREE.Vector4(0, 0, 1, 0) },
  /** Where there is air that shows light: least and most corner, metres. */
  uAirMin: { value: new THREE.Vector3() }, uAirMax: { value: new THREE.Vector3() },
};
/** GLSL for a point of the air, in the world: how much sun gets there, and how it scatters towards the eye. */
export const AIR_LIGHT_GLSL = /* glsl */`
uniform highp sampler2DShadow tAirSunStill, tAirSunMoving;
uniform mat4 uAirSunStill, uAirSunMoving; uniform vec3 uAirToSun, uAirSun, uAirShape, uAirMin, uAirMax; uniform vec4 uAirSide;
// 1 in the middle of a box of 0..1, 0 at its sides
float airInside( vec3 at, vec3 soft ) { vec3 e = smoothstep( vec3( 0.0 ), soft, min( at, 1.0 - at ) ); return e.x * e.y * e.z; }
// how much sun gets to a point, 0 to 1; known: how well the shadow maps know it, falling to 0 at the sides of their box
float airSunAt( vec3 world, out float known ) {
	vec3 a = ( uAirSunMoving * vec4( world, 1.0 ) ).xyz, b = ( uAirSunStill * vec4( world, 1.0 ) ).xyz;
	vec2 side = min( world.xz - uAirMin.xz, uAirMax.xz - world.xz );
	known = airInside( a, vec3( 0.08, 0.08, 0.03 ) ) * smoothstep( 0.0, 12.0, min( min( side.x, side.y ), uAirMax.y - world.y ) );
	return known > 0.0 ? min( texture( tAirSunMoving, a ), texture( tAirSunStill, b ) ) : 0.0;
}
// 1 where something shades the spot that many metres next to this one (across the light). Both maps are read: which of them
// holds a thing is the page's own affair, and one of them can be empty
float airMetre( mat4 m ) { return length( vec3( m[ 0 ].x, m[ 1 ].x, m[ 2 ].x ) ); }
float airShadeBeside( vec3 world, vec2 aside ) {
	vec3 a = ( uAirSunMoving * vec4( world, 1.0 ) ).xyz, b = ( uAirSunStill * vec4( world, 1.0 ) ).xyz;
	a.xy += aside * airMetre( uAirSunMoving ); b.xy += aside * airMetre( uAirSunStill );
	return 1.0 - min( texture( tAirSunMoving, a ), texture( tAirSunStill, b ) );
}
// 1 looking towards the sun, 0 aside: there the air is a glow, here it shows only as beams between shade
float airIntoSun( vec3 dir ) { return smoothstep( 0.35, 0.9, dot( dir, uAirToSun ) ); }
// how far an eye that looks this way sees beams from the side: 0 up to 63 degrees from the sun, 1 from 75. Nearer to the sun they
// lie one behind the other, and all that is lit far away would add up to mist over the ground
float airFromSide( vec3 dir ) { return uAirSide.y * ( 1.0 - smoothstep( 0.25, 0.45, dot( dir, uAirToSun ) ) ); }
// how much of it comes to an eye that looks this way: all into the sun, little aside, none with the sun behind
float airTowardsSun( vec3 dir ) {
	float g = uAirShape.x, c = dot( dir, uAirToSun ), k = ( 1.0 - g ) * ( 1.0 - g ) / ( 1.0 + g * g - 2.0 * g * c );
	return mix( mix( uAirShape.y, uAirSide.x, airFromSide( dir ) ), 1.0, k * sqrt( k ) ) * smoothstep( - 0.75, 0.35, c );
}
`;
/** How much of the light from the side there is with the sun that high (the sine): 0 up to `from` degrees, 1 from half as high again. */
export const sideAt = (high: number, from: number) => { const d = THREE.MathUtils.radToDeg(Math.asin(Math.min(Math.max(high, 0), 1))); return from > 0 ? THREE.MathUtils.smoothstep(d, from, 1.5 * from) : 1; };
/** The two maps, their matrices and the sun, as this frame draws them. False: no sun or no shadow map. */
export function readAirLight(light: Daylight, k: LookRecord['air'], box: LookRecord['subjects']['box'] = null): boolean {
  const u = airLight, { sun, baked } = light, map = sun.shadow.map?.depthTexture ?? null, still = baked?.shadow.map?.depthTexture ?? null;
  u.uAirShape.value.set(k.forward, k.aside, k.height);
  if (box) { u.uAirMin.value.set(box[0], box[1], box[2]); u.uAirMax.value.set(box[3], box[4], box[5]); } else { u.uAirMin.value.setScalar(-1e5); u.uAirMax.value.setScalar(1e5); }
  u.uAirToSun.value.copy(sun.position).sub(sun.target.position).normalize();
  const side = k.sidePanes && !panesNow.meshes.length ? 0 : k.side;
  u.uAirSide.value.set(side, side > 0 ? sideAt(u.uAirToSun.value.y, k.sideFrom) : 0, k.sideShaft, k.sideMost > 0 ? 1 / k.sideMost : 0);
  u.uAirSun.value.copy(sun.color).multiplyScalar(sun.intensity / Math.PI);
  // the page keeps still things in a map of their own (SunShadowCache.ts); without it the one map holds everything
  u.tAirSunMoving.value = map; u.tAirSunStill.value = still ?? map;
  u.uAirSunMoving.value = sun.shadow.matrix; u.uAirSunStill.value = still ? baked!.shadow.matrix : sun.shadow.matrix;
  if (map && sun.intensity > 0.01) return true;
  u.uAirSun.value.setRGB(0, 0, 0);
  return false;
}
/** The light volume's own uniforms (groups/volume.ts), shared by reference. */
export const volumeUniforms = () => lookPatches().find((p) => p.id === 'volume')?.uniforms as undefined | {
  uVolume: { value: THREE.Data3DTexture | null }; uVolumeMin: { value: THREE.Vector3 }; uVolumeSize: { value: THREE.Vector3 }; uVolumeLight: { value: THREE.Color } };
export const VOLUME_GLSL = /* glsl */`
uniform highp sampler3D uVolume; uniform vec3 uVolumeMin, uVolumeSize, uVolumeLight; uniform float uAirClose;
// lamps' light at a point, close to them only: air lit less than uAirClose is dark, however many weak ones add up there
float airLampsAt( vec3 at ) { float w = textureLod( uVolume, at, 0.0 ).w; return w * smoothstep( uAirClose, 3.0 * uAirClose, w ); }
`;

/** Along each ray of a small map: r, how many metres of its air are lit by the sun; g, how many of those have shade beside
 *  them; b, the lamps' light in its air; a, how many metres there are at all. Kept apart, for the blur has to come first. */
export const MARCH_FRAG = /* glsl */`
${AIR_LIGHT_GLSL}
${VOLUME_GLSL}
uniform float uAirBeams, uAirGlow, uAirThrough, uAirShelter, uAirClear; uniform vec3 uAirSwell; uniform vec2 uAirNear; uniform float uAirStripes;
// how much dust the air holds at a point, 1 on the whole: slow swells about uAirSwell.y metres wide that drift, uAirSwell.z metres so far
float airDust( vec3 at ) {
	vec3 p = ( at + uAirSwell.z * vec3( 1.0, -0.2, 0.6 ) ) * ( 6.2832 / uAirSwell.y );
	float wide = dot( sin( p ), cos( p.zxy ) );
	return 1.0 + uAirSwell.x * clamp( 0.8 * wide + 0.15 * dot( sin( p * 2.3 + wide ), cos( p.yzx * 2.3 ) ), -1.0, 1.0 );
}
// a pane is never quite even: behind it the sun's light goes on in long stripes, brighter and darker, half a metre to two metres wide
float airStripes( vec3 at ) {
	vec3 flat3 = normalize( vec3( - uAirToSun.z, 0.0, uAirToSun.x ) + vec3( 1e-5, 0.0, 0.0 ) ); float over = dot( at, cross( flat3, uAirToSun ) ), along = dot( at, flat3 );
	float bend = 1.7 * sin( along * 0.31 ) + 0.9 * sin( along * 0.83 + over * 0.7 );
	return 1.0 + uAirStripes * ( 0.45 * sin( over * 6.3 + bend ) + 0.35 * sin( over * 11.7 - 1.6 * bend + 1.3 ) + 0.2 * sin( over * 2.9 + 2.1 * bend ) );
}
// where a ray is between 0 and 1 on all three axes
vec2 airSpan( vec3 from, vec3 along, float far ) {
	along = mix( along, vec3( 1e-6 ), vec3( lessThan( abs( along ), vec3( 1e-6 ) ) ) );
	vec3 a = - from / along, b = ( 1.0 - from ) / along, near3 = min( a, b ), far3 = max( a, b );
	return vec2( max( 0.0, max( near3.x, max( near3.y, near3.z ) ) ), min( far, min( far3.x, min( far3.y, far3.z ) ) ) );
}
void main() {
	float depth = lookDepth( vUv );
	vec3 view = lookView( vUv, depth ), eye = uLookToWorld[ 3 ].xyz, dir = normalize( mat3( uLookToWorld ) * view );
	float far = lookIsSky( depth ) ? 1e4 : length( view );
	// the 16 places of a 4 by 4 block, in an order that sets neighbours far apart
	ivec2 cell = ivec2( mod( gl_FragCoord.xy, 4.0 ) );
	float place = float( ( ( cell.x & 1 ) ^ ( cell.y & 1 ) ) * 8 + ( cell.y & 1 ) * 4 + ( ( cell.x >> 1 ) ^ ( cell.y >> 1 ) ) * 2 + ( cell.y >> 1 ) ), shift = ( place + 0.5 ) / 16.0;
	vec4 sum = vec4( 0.0 );
	if ( uAirBeams > 0.0 && uAirSun.r > 0.0 && airTowardsSun( dir ) > 0.0 ) {
		vec3 room = uAirMax - uAirMin; float into = airIntoSun( dir ), side = airFromSide( dir ), clear = mix( uAirClear, uAirNear.x, side ), through = mix( uAirThrough, uAirNear.y, side );
		vec2 span = airSpan( ( uAirSunMoving * vec4( eye, 1.0 ) ).xyz, mat3( uAirSunMoving ) * dir, far ), own = airSpan( ( eye - uAirMin ) / room, dir / room, far );
		span = vec2( max( span.x, own.x ), min( span.y, own.y ) );
		// steps as long as makes each count the same: short near the eye, long where little of the light comes through
		float all = 1.0 - exp( - max( span.y - span.x, 0.0 ) / through ), part = all * through / float( STEPS );
		if ( part > 0.0 ) for ( int i = 0; i < STEPS; i ++ ) {
			float way = - through * log( max( 1.0 - all * ( float( i ) + shift ) / float( STEPS ), 1e-4 ) ), known; vec3 at = eye + dir * ( span.x + way );
			float lit = airSunAt( at, known ), much = known * part * exp( - max( at.y, 0.0 ) / uAirShape.z ) * mix( smoothstep( 0.4 * clear, 1.6 * clear, span.x + way ), 1.0, into );
			if ( side > 0.0 ) much *= mix( 1.0, ( lit > 0.0 ? airDust( at ) * airStripes( at ) : 1.0 ) * smoothstep( 2.0, 4.5, at.y - uAirMin.y ), side );
			sum.ra += much * vec2( lit, 1.0 );
			// one look aside a step, each step in another direction and at another distance; the same for all 16 rays of a
			// block, or their steps would no longer lie evenly between one another and leave streaks
			float turn = float( i ) * 2.3999632, out01 = sqrt( fract( float( i ) * 0.618034 + 0.5 ) );
			if ( lit > 0.0 ) sum.g += much * lit * airShadeBeside( at, vec2( cos( turn ), sin( turn ) ) * out01 * uAirShelter );
		}
	}
	if ( uAirGlow > 0.0 && uVolumeLight.r > 0.0 ) {
		vec3 from = ( eye - uVolumeMin ) / uVolumeSize, along = dir / uVolumeSize;
		vec2 span = airSpan( from, along, far );
		float part = ( span.y - span.x ) / float( STEPS );
		if ( part > 0.0 ) for ( int i = 0; i < STEPS; i ++ ) sum.b += part * airLampsAt( from + along * ( span.x + ( float( i ) + shift ) * part ) );
	}
	gl_FragColor = sum;
}`;
/** Seven texels in a line with weights that fall off evenly, across and then down: every one of the 16 places counts for the
 *  same, and none sits to one side, so the pattern they were laid out in is gone also where the light changes. Only from
 *  texels about as far away: past an edge lies another length of air. */
const SOFT_GLSL = /* glsl */`
uniform sampler2D tAir; uniform vec2 uAirSize;
float airAway( vec2 uv ) { return min( - lookView( uv ).z, 600.0 ); }
vec4 airSoft( vec2 along ) {
	float away = airAway( vUv ), weight = 0.0; vec4 sum = vec4( 0.0 );
	for ( int i = - 3; i <= 3; i ++ ) {
		vec2 uv = clamp( vUv + along * float( i ) / uAirSize, 0.5 / uAirSize, 1.0 - 0.5 / uAirSize );
		float w = ( 4.0 - abs( float( i ) ) ) * ( 1.001 - smoothstep( 0.1, 0.35, abs( airAway( uv ) - away ) / away ) );
		sum += texture2D( tAir, uv ) * w; weight += w;
	}
	return sum / weight;
}`;
export const ACROSS_FRAG = /* glsl */`${SOFT_GLSL}
void main() { gl_FragColor = airSoft( vec2( 1.0, 0.0 ) ); }`;
/** Down, then the light itself. A ray with some shade in it counts for less than its share: a beam is seen by the shade
 *  beside it. */
export const BLUR_FRAG = /* glsl */`
${AIR_LIGHT_GLSL}${SOFT_GLSL}
uniform vec3 uVolumeLight, uAirTint, uAirSideTint; uniform float uAirBeams, uAirGlow, uAirOpen, uAirCrisp, uAirShaft, uAirBare;
void main() {
	vec4 sum = airSoft( vec2( 0.0, 1.0 ) );
	vec3 light = uAirTint * uVolumeLight * ( uAirGlow * sum.b );
	if ( sum.r > 1e-3 ) {
		vec3 dir = normalize( mat3( uLookToWorld ) * lookView( vUv ) );
		float beside = min( 1.0, 2.0 * sum.g / sum.r ), side = airFromSide( dir );
		float beam = uAirBeams * airTowardsSun( dir ) * sum.a * pow( min( 1.0, sum.r / sum.a ), mix( mix( uAirShaft, uAirSide.z, side ), uAirCrisp, airIntoSun( dir ) ) ) * mix( uAirOpen, 1.0, beside ) * mix( 1.0, uAirBare, smoothstep( 250.0, 900.0, length( lookView( vUv ) ) ) );
		// light from the side covers what stands closer by less: a plant in front of the far wall keeps its own colour
		beam *= mix( 1.0, mix( 0.5, 1.0, smoothstep( 12.0, 36.0, length( lookView( vUv ) ) ) ), side );
		light += mix( uAirTint, uAirSideTint, side ) * uAirSun * ( beam / ( 1.0 + uAirSide.w * side * beam ) );
	}
	gl_FragColor = vec4( light, 1.0 );
}`;
