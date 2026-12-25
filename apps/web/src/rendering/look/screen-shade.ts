/** Soft darkening where things meet (#9943), from what is on the screen: how much of the sky each point sees past the things
 *  around it. Four small passes; no texture of its own, no randomness, nothing kept from the frame before.
 *
 *  How: from each point walk outwards on the screen, both ways along a few lines, in steps that grow. Half a circle over
 *  the point is cut in 32 parts, each worth the same to a matt surface: a slice is narrow in the line of sight and wide
 *  across it, so what hangs far before a wall hides little of the wall's sky (`shadeShare`). Whatever stands in the way
 *  fills the parts it hides, the nearest first, and only as deep as it is thick, so light passes behind a stem. A part
 *  counts by how close the thing in it is: `contact` within a hand's width, `wide` within a few metres, both down to
 *  nothing at their reach. The lines turn over 4 by 4 texels, and the two smoothings are 4 by 4 wide, so the turning
 *  leaves no dots; they keep to one surface (`shadeOn`).
 *
 *  Light goes on bouncing in a corner and takes the surface's colour with it: colour by colour, what a surface sends back
 *  darkens less (Jimenez et al., "Practical Real-Time Strategies for Accurate Indirect Occlusion", 2016). The surface's
 *  colour is taken from the picture.
 *
 *  Lamps: the light volume (groups/volume.ts) lights every surface from many lamps and is stopped by nothing. It does say where
 *  most of the light comes from, so from each point a second, short walk goes that way (#10211): what stands there takes that
 *  side's share of the lamps' light, and things sit in a soft shade that leans away from the lamps (`lamps`).
 *
 *  Darkening worked out ahead of time (#9608) belongs in a pass of its own that also gives 'shade': of all such maps the
 *  least counts, so the two are never multiplied. A material that already scales its light from the sky would be. */
import * as THREE from 'three';
import { passMaterial, SCENE_GLSL } from './scene-passes.ts';
import { REST_GLSL } from './body-rest.ts';
import { lookMatches } from './groups/subjects.ts';
import { LampCast } from './lamp-cast.ts';
import type { LampLaw, VolumeLamp } from './light-volume.ts';
import type { LookPassContext } from './registry.ts';

export const screenShade = {
  /** How dark it gets: 1 as worked out from the screen, which sees only the near side of things; 2 the same twice over. 0: the page's own contact shading stays. */
  strength: 0,
  /** The share of light left in the darkest corner: some always finds its way in, and the screen cannot see where. */
  least: 0.2,
  /** Metres within which things count as touching, and how much a thing there hides: 1 is all it covers, more makes a firmer foot. */
  contactReach: 0.5, contact: 1.5,
  /** Metres for undersides, corners and canopies, and how much a thing there hides. */
  wideReach: 4, wide: 0.9,
  /** How deep behind its front a thing is taken to be, metres, when it is `wideReach` away; close by, a quarter of that. */
  thickness: 1,
  /** 'lean' looks along one line instead of two, with fewer steps. 'auto': lean once the page has had to draw fewer pixels
   *  than the window has. */
  quality: 'auto' as 'auto' | 'full' | 'lean',
  /** Texels of its maps to a CSS pixel, each way: a third costs less than half of what a half costs, and small creases blur. */
  fine: 0.5,
  /** Steps along each line, each way. */
  steps: 10,
  /** At night, how much of the light from the side where most lamps stand is taken by a thing in the way: 1 all of it, 0 none
   *  and no walk. Asks for the light volume. */
  lamps: 0,
  /** Metres to walk towards them, how wide a lamp is seen (a share of the way: the edge gets softer with it), and how low they
   *  can seem to stand (the rise of the walk for its length): lamps in the grass would throw shadows without an end. */
  lampReach: 2.2, lampWide: 0.35, lampRise: 0.25,
  /** How much more than its share a thing takes close to itself, up to half a metre off: 0 is the truth. */
  lampClose: 0,
  /** At night: how much of the lamps' light a floating body (`subjects.bodies`) keeps from the ground below it. 1: as much as a
   *  ball of its size hides; 0: none; more is a stand-in that can be seen (body-rest.ts). */
  underBodies: 0,
  /** At night: how much of its lamp's light a thing near a lamp takes from what lies behind it (lamp-cast.ts): 1 all of it,
   *  0 none. Asks for the light volume. */
  cast: 0,
  /** So many things at once, those that look largest. */
  castMost: 48,
};

/** The lamps' shade comes with the dark: none while the sun is up, all of it from 3 degrees below. The walk takes the light around
 *  for a night's; at dusk the sky still gives more, and the shade would be too dark. */
export const shadeByNight = (height: number | null | undefined) => Math.min(1, Math.max(0, -(height ?? 0) / 3));

// A texel of the small maps stands for one pixel of the scene. Its middle falls just between pixels, where rounding would
// choose now one, now the other: the hair added makes it the same one everywhere.
const PIXEL = /* glsl */`
uniform ivec2 uCells;
vec2 shadePixel( ivec2 cell ) { return ( floor( ( vec2( cell ) + 0.5 ) * uLookSize / vec2( uCells ) + 0.01 ) + 0.5 ) / uLookSize; }`;
// how far away each point is, and the drawn triangle's own side there: one pass, for a pass costs something by being one
const NEAR = /* glsl */`${PIXEL}
layout( location = 1 ) out highp vec4 shadeSide;
void main() {
	vec2 uv = shadePixel( ivec2( gl_FragCoord.xy ) ); float d = lookDepth( uv ); bool sky = lookIsSky( d ); vec3 at = lookView( uv, d );
	gl_FragColor = vec4( sky ? 1e6 : -at.z ); shadeSide = vec4( sky ? vec3( 0.0 ) : lookNormal( uv, at ), 1.0 );
}`;

// light on the ground at night that no lamp gives, in the volume's unit: where the lamps give less, their shade fades
const ELSEWHERE = '\nconst float ELSEWHERE = 0.35;';

const CELLS = /* glsl */`${PIXEL}
uniform highp sampler2D tAway;
uniform vec4 uReach; // contact: metres, amount; wide: metres, amount
// the point in a texel of the small maps, at the centre of the scene's pixel it was taken from
vec3 shadeAt( ivec2 cell, float away ) {
	vec2 uv = shadePixel( cell ) * 2.0 - 1.0;
	return vec3( ( uv.x + uLookProjection[ 2 ][ 0 ] ) / uLookProjection[ 0 ][ 0 ], ( uv.y + uLookProjection[ 2 ][ 1 ] ) / uLookProjection[ 1 ][ 1 ], -1.0 ) * away;
}
float shadeAway( ivec2 cell ) { return texelFetch( tAway, clamp( cell, ivec2( 0 ), uCells - 1 ), 0 ).x; }
// metres a texel is wide, a metre away
float shadeTexel() { return 2.0 / ( uLookProjection[ 1 ][ 1 ] * float( uCells.y ) ); }
// 1 close by, where a hand is many texels wide and the smoothing takes 8 by 8 of them; 0 farther off, where it takes 4 by 4
float shadeSpread( float away ) { return clamp( uReach.x / ( away * shadeTexel() * 24.0 ) - 1.0, 0.0, 1.0 ); }
// 1 while the point in a texel lies on the plane through \`at\`, 0 when it is off it by more than a few texels' width
float shadeOn( ivec2 cell, vec3 at, vec3 side ) {
	cell = clamp( cell, ivec2( 0 ), uCells - 1 );
	return max( 1e-4, 1.0 - abs( dot( side, shadeAt( cell, shadeAway( cell ) ) - at ) ) / ( 0.01 - at.z * shadeTexel() * 3.0 ) );
}`;

const WALK = /* glsl */`${CELLS}${REST_GLSL}${ELSEWHERE}
uniform sampler2D tSide, tCast;
uniform float uThick, uStrength, uCast; uniform int uLines, uSteps;
const float PI = 3.14159265;
// how much of the light on a matt surface comes from between the line of sight and an angle \`a\` to the surface's own side, in one
// slice that turns about the line of sight; the side leans from it by \`lean\` (Jimenez et al. 2016, as in GTAO)
vec2 shadeShare( vec2 a, float lean ) {
	vec2 t = clamp( a, -0.5 * PI, 0.5 * PI ) + lean;
	return 0.25 * ( step( 0.0, t ) * 2.0 - 1.0 ) * ( cos( lean ) - cos( 2.0 * t - lean ) ) + 0.5 * abs( t ) * sin( lean );
}
int shadeCount( uint v ) {
	v -= ( v >> 1u ) & 0x55555555u; v = ( v & 0x33333333u ) + ( ( v >> 2u ) & 0x33333333u );
	return int( ( ( ( v + ( v >> 4u ) ) & 0x0f0f0f0fu ) * 0x01010101u ) >> 24u );
}
uniform vec4 uLampWalk; uniform float uLampRise; uniform int uLampSteps; // how much, metres, width, how much more close by
// the last pass gives a part of every shade back (its floor, and the colour of the surface): so much more has to be asked for
const float GIVEN = 1.6;
uniform sampler3D uVolume; uniform vec3 uVolumeMin, uVolumeSize, uVolumePush, uVolumeLight;
// the share of all soft light left at a point when what stands towards the lamps takes theirs, and when what floats over it does
vec2 shadeLamps( vec3 at, vec3 side, float low, float k ) {
	mat3 turn = mat3( uLookToWorld ); vec3 up = normalize( turn * side ), here = lookWorld( at ), p = ( here + up * uVolumePush - uVolumeMin ) / uVolumeSize;
	if ( any( notEqual( p, clamp( p, 0.0, 1.0 ) ) ) ) return vec2( 1.0 );
	vec4 from = textureLod( uVolume, p, 0.0 ); float one = length( from.xyz );
	float lit = max( 0.0, 0.25 * from.w + 0.5 * dot( from.xyz, up ) ) * max( uVolumeLight.r, max( uVolumeLight.g, uVolumeLight.b ) );
	lit /= lit + ELSEWHERE; float over = uRestBodies > 0 ? max( 0.0, 1.0 - GIVEN * lit * ( 1.0 - restLeaves( here, up, from ) ) ) : 1.0;
	float much = uLampWalk.x * min( 1.0, one / max( from.w, 1e-6 ) ) * lit; // one: all from one side
	if ( much < 0.02 ) return vec2( 1.0, over );
	vec3 to = from.xyz / one; float rise = dot( to, up ); to = normalize( to + up * ( max( rise, uLampRise ) - rise ) );
	to = normalize( to + normalize( cross( to, up ) + 1e-4 ) * ( ( k + 0.5 ) / 16.0 - 0.5 ) * uLampWalk.z ) * turn;
	vec3 start = at + side * low; vec4 p0 = uLookProjection * vec4( start, 1.0 ), p1 = uLookProjection * vec4( to, 0.0 ); // on the screen too it is a straight line
	for ( int s = 0; s < uLampSteps; s ++ ) {
		// short steps first: a stone a hand high throws a shade no longer than itself
		float t = ( float( s ) + fract( k * 0.618034 + 0.31 ) ) / float( uLampSteps ), gone = 2.0 * low + uLampWalk.y * t * t * sqrt( t );
		vec4 q = p0 + p1 * gone; float deep = - start.z - to.z * gone; if ( deep < 0.05 ) break;
		vec2 uv = q.xy / q.w * 0.5 + 0.5; if ( any( notEqual( uv, clamp( uv, 0.0, 1.0 ) ) ) ) break;
		float before = deep - shadeAway( ivec2( uv * vec2( uCells ) ) );
		if ( before < 0.25 * low || before > 0.25 + 0.35 * gone ) continue;
		vec3 there = lookShown( uv ).rgb; if ( min( there.r, there.g ) > 0.85 ) continue; // a lamp is in nobody's way
		return vec2( 1.0 - min( 1.0, much * ( 1.0 + uLampWalk.w * ( 1.0 - smoothstep( 0.1, 0.5, gone ) ) ) ) * ( 1.0 - smoothstep( 0.4, 1.0, gone / uLampWalk.y ) ), over );
	}
	return vec2( 1.0, over );
}
void main() {
	ivec2 cell = ivec2( gl_FragCoord.xy ); float away = shadeAway( cell );
	gl_FragColor = vec4( 1.0 );
	if ( away > 1e5 ) return;
	vec3 at = shadeAt( cell, away ), eye = normalize( -at );
	// the triangles' own sides, evened out over a few centimetres
	vec3 own = texelFetch( tSide, cell, 0 ).xyz, side = own;
	int far = int( clamp( 0.05 / ( away * shadeTexel() ), 1.0, 6.0 ) );
	for ( int j = -1; j <= 1; j ++ ) for ( int i = -1; i <= 1; i ++ ) if ( i != 0 || j != 0 ) {
		ivec2 by = cell + ivec2( i, j ) * far; float d = shadeAway( by );
		side += texelFetch( tSide, clamp( by, ivec2( 0 ), uCells - 1 ), 0 ).xyz * max( 0.0, 1.0 - abs( d - away ) / ( 0.05 + 0.02 * away ) );
	}
	side = normalize( side + own * 1e-3 );
	float reach = min( uReach.z / ( away * shadeTexel() ), 0.5 * float( uCells.y ) );
	if ( reach < 1.5 ) return;
	ivec2 turn = cell & 3;
	int k = ( ( turn.x & 1 ) ^ ( turn.y & 1 ) ) * 8 + ( turn.y & 1 ) * 4 + ( ( turn.x >> 1 ) ^ ( turn.y >> 1 ) ) * 2 + ( turn.y >> 1 );
	float block = float( ( ( ( cell.x >> 2 ) ^ ( cell.y >> 2 ) ) & 1 ) * 2 + ( ( cell.y >> 2 ) & 1 ) ) * shadeSpread( away ); // and each block of them a little further
	float low = 0.01 + 1.5 * away * shadeTexel(); // what stands up less than this is the ground itself: paint, a track, a rounding
	float angle = ( float( k ) + ( block + 0.5 ) / 4.0 ) / 16.0, nudge = fract( float( k ) * 0.7548777 );
	float hidden = 0.0, all = 0.0;
	for ( int l = 0; l < uLines; l ++ ) {
		float phi = ( float( l ) + angle ) * PI / float( uLines );
		vec3 line = vec3( cos( phi ), sin( phi ), 0.0 ), across = line - dot( line, eye ) * eye, axis = normalize( cross( across, eye ) );
		vec3 facing = side - axis * dot( side, axis ); float size = length( facing ); if ( size < 1e-3 ) continue;
		float lean = sign( dot( across, facing ) ) * acos( clamp( dot( facing, eye ) / size, -1.0, 1.0 ) ), found = 0.0;
		float from = shadeShare( vec2( -0.5 * PI ), lean ).x, whole = cos( lean ) + lean * sin( lean ); uint filled = 0u;
		for ( int s = 0; s < uSteps; s ++ ) for ( int way = -1; way <= 1; way += 2 ) {
			// each line and each way starts elsewhere, so no two neighbours pass over the same gaps
			float t = ( float( s ) + fract( float( k * 4 + l * 2 + ( way + 1 ) / 2 ) * 0.618034 + block * 0.25 + 0.31 ) ) / float( uSteps ), stride = 1.0 + ( reach - 1.0 ) * t * t;
			ivec2 to = cell + ivec2( round( line.xy * stride ) ) * way;
			if ( to == cell || any( lessThan( to, ivec2( 0 ) ) ) || any( greaterThanEqual( to, uCells ) ) ) continue;
			if ( stride > 24.0 ) to = min( to / 4 * 4 + 2, uCells - 1 ); // far out one texel stands for 4 by 4, so points beside each other read the same ones
			float d = texelFetch( tAway, to, 0 ).x;
			if ( d > 1e5 ) continue;
			vec3 v = shadeAt( to, d ) - at; float gone = length( v );
			float contact = 1.0 - smoothstep( 0.2, 1.0, gone / uReach.x ), wide = max( 0.0, 1.0 - gone * gone / ( uReach.z * uReach.z ) );
			float counts = max( contact * uReach.y, wide * uReach.w ) * smoothstep( low, 2.0 * low, dot( v, side ) ); if ( counts <= 0.0 ) continue;
			vec3 back = v - eye * uThick * mix( 0.25, 1.0, min( gone / uReach.z, 1.0 ) );
			vec2 seen = acos( clamp( vec2( dot( v, eye ) / gone, dot( back, eye ) / length( back ) ), -1.0, 1.0 ) ) * float( way ) - lean;
			// so that each part is worth the same; what lies along the surface itself hides nothing
			seen = clamp( ( ( shadeShare( seen, lean ) - from ) / whole - 0.06 ) / 0.88, 0.0, 1.0 );
			int a = int( min( seen.x, seen.y ) * 32.0 + nudge ), b = int( max( seen.x, seen.y ) * 32.0 + nudge ), n = min( b, 32 ) - a;
			if ( n <= 0 ) continue;
			uint parts = ( n >= 32 ? 0xffffffffu : ( ( 1u << uint( n ) ) - 1u ) ) << uint( a );
			found += counts * float( shadeCount( parts & ~filled ) ); filled |= parts;
		}
		hidden += size * whole * found / 32.0; all += size * whole;
	}
	float left = clamp( 1.0 - hidden / max( all, 1e-3 ) * smoothstep( 1.5, 6.0, reach ), 0.0, 1.0 );
	// the last pass raises all of it to the strength; what the lamps lose is known and must come out as it is
	// where a thing stands on the ground the evened side is neither's, and would turn the ground away from its lamp: there the triangle's own counts
	if ( uLampWalk.x > 0.0 || uRestBodies > 0 ) { // under a floating body the stronger shade counts, not both
		vec2 lamps = pow( shadeLamps( at, dot( side, own ) > 0.95 ? side : own, low, float( k ) ), vec2( 1.0 / uStrength ) );
		left = min( left * lamps.x, lamps.y );
	}
	if ( uCast > 0.0 ) left *= pow( max( 0.0, 1.0 - GIVEN * uCast * dot( texelFetch( tCast, cell, 0 ), vec4( 1.0 ) ) ), 1.0 / uStrength );
	gl_FragColor = vec4( left );
}`;

/** 4 by 4 texels of one surface; the second time shifted the other way, and into colours. */
const EVEN = (last: boolean) => /* glsl */`${CELLS}
uniform sampler2D tSide, tShade; uniform float uStrength, uLeast;
void main() {
	ivec2 cell = ivec2( gl_FragCoord.xy ); float away = shadeAway( cell );
	gl_FragColor = vec4( 1.0 );
	if ( away > 1e5 ) return;
	vec3 at = shadeAt( cell, away ), side = texelFetch( tSide, cell, 0 ).xyz; float sum = 0.0, weight = 0.0;
	${last ? 'float apart = 1.0 + shadeSpread( away );' : ''}
	for ( int j = 0; j < 4; j ++ ) for ( int i = 0; i < 4; i ++ ) {
		ivec2 by = clamp( cell + ${last ? 'ivec2( round( ( vec2( i, j ) - 1.5 ) * apart + 0.49 ) )' : 'ivec2( i, j ) - 2'}, ivec2( 0 ), uCells - 1 ); float w = shadeOn( by, at, side );
		sum += texelFetch( tShade, by, 0 ).x * w; weight += w;
	}
	float left = sum / weight;
	${last ? /* glsl */`left = mix( uLeast, 1.0, pow( clamp( left, 0.0, 1.0 ), uStrength ) );
	vec3 own = lookScene( vUv ); own *= 0.3 / max( max( own.r, max( own.g, own.b ) ), 1e-4 );
	gl_FragColor.rgb = max( vec3( left ), ( ( left * ( 2.0404 * own - 0.3324 ) - 4.7951 * own + 0.6417 ) * left + 2.7552 * own + 0.6903 ) * left );` : 'gl_FragColor = vec4( left );'}
}`;

const EXACT: THREE.RenderTargetOptions = { type: THREE.FloatType, format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter };
const BYTES: THREE.RenderTargetOptions = { type: THREE.UnsignedByteType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter };
const ONE: THREE.RenderTargetOptions = { format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter };

/** The maps are as fine as `fine` says, in CSS pixels, whatever the screen's density, so a sharper screen does not cost more. */
export const shadeScale = (pixelRatio: number, fine: number) => fine / Math.max(1, pixelRatio);
export const shadeLean = (quality: typeof screenShade.quality, pixelRatio: number, shot: boolean) => quality === 'lean' || quality === 'auto' && !shot && pixelRatio < 0.99;

/** The materials, and one frame's work. */
export class ScreenShade {
  private readonly cells = { value: new THREE.Vector2() };
  readonly cast: LampCast;
  private readonly own = { tCast: { value: null as THREE.Texture | null }, uCast: { value: 0 }, tAway: { value: null as THREE.Texture | null }, tSide: { value: null as THREE.Texture | null }, tShade: { value: null as THREE.Texture | null },
    uCells: this.cells, uReach: { value: new THREE.Vector4() }, uThick: { value: 0 }, uStrength: { value: 1 }, uLeast: { value: 0 }, uLines: { value: 2 }, uSteps: { value: 10 },
    uLampWalk: { value: new THREE.Vector4() }, uLampRise: { value: 0 }, uLampSteps: { value: 5 } };
  private readonly near: THREE.ShaderMaterial;
  private readonly walk: THREE.ShaderMaterial; private readonly even: THREE.ShaderMaterial; private readonly last: THREE.ShaderMaterial;
  constructor({ renderer, uniforms }: LookPassContext) {
    if (!renderer.extensions.has('EXT_color_buffer_float')) throw Error('no exact distances on this device; the page\'s own contact shading stays');
    const make = (text: string) => passMaterial(text, { ...uniforms, ...this.own });
    this.near = make(NEAR); this.walk = make(WALK); this.even = make(EVEN(false)); this.last = make(EVEN(true)); this.cast = new LampCast(SCENE_GLSL + CELLS + ELSEWHERE, { ...uniforms, ...this.own });
  }
  /** `lit`: how far the lamps' shade is there, 0 to 1; `lamps`: those of the light volume. */
  draw(ctx: LookPassContext, lit = 0, lamps: { all: readonly VolumeLamp[]; law: LampLaw } | null = null): THREE.Texture {
    const { record: { occlusion: v, subjects }, renderer, map, fill, shot } = ctx, u = this.own, ratio = renderer.getPixelRatio(), scale = shadeScale(ratio, v.fine), lean = shadeLean(v.quality, ratio, shot);
    u.uReach.value.set(v.contactReach, v.contact, v.wideReach, v.wide); u.uThick.value = v.thickness; u.uStrength.value = v.strength; u.uLeast.value = v.least;
    u.uLines.value = lean ? 1 : 2; u.uSteps.value = lean ? Math.min(7, v.steps) : v.steps;
    u.uLampWalk.value.set(lit * v.lamps, v.lampReach, v.lampWide, v.lampClose); u.uLampRise.value = v.lampRise; u.uLampSteps.value = lean ? 4 : 5;
    const near = map('shade-near', scale, { ...EXACT, count: 2 }), [away, side] = near.textures; side.format = THREE.RGBAFormat; side.type = THREE.HalfFloatType;
    const a = map('shade-a', scale, ONE), b = map('shade-b', scale, ONE), last = map('shade', scale);
    this.cells.value.set(near.width, near.height);
    fill(this.near, near); u.tAway.value = away; u.tSide.value = side;
    u.uCast.value = 0;
    if (lit * v.cast > 0 && lamps?.all.length) {
      this.cast.bodies.look(ctx.scene, ctx.camera.position, (mesh) => lookMatches(subjects.lamps, Array.isArray(mesh.material) ? mesh.material[0] : mesh.material, mesh), performance.now(), shot);
      if (this.cast.plan(ctx, lamps.all, lamps.law, v.castMost)) { const to = map('shade-cast', scale, BYTES); this.cast.draw(renderer, to); u.tCast.value = to.texture; u.uCast.value = lit * v.cast; }
    }
    fill(this.walk, a); u.tShade.value = a.texture;
    fill(this.even, b); u.tShade.value = b.texture;
    fill(this.last, last);
    return last.texture;
  }
  dispose() { for (const m of [this.near, this.walk, this.even, this.last]) m.dispose(); this.cast.dispose(); }
}
