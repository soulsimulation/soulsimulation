// #10808: dry dirt close up, for ground that has only a stretched picture or a plain colour. Two tiles are drawn once by the graphics
// card: a thin crust with hairline cracks, dents, grit and pebbles, and the grain of the soil. Each holds a slope (x, y), a tone (z)
// and a height (w). The shader reads the first at three unlike sizes, turned against each other, so that no tile shows, and each
// read fades out by the size of a point on the screen before it could be seen to repeat or shimmer.
import * as THREE from 'three';
import { plainly, type Whole } from '../first-picture.ts';
import { drawFull, SLOPE, TILE_NOISE, VERTEX } from './detail.ts';

/** Side of a tile in metres. */
const CRUST_M = 2.6, GRAIN_M = 0.55, SIZE = 1024;
const FRAGMENT = /* glsl */`
precision highp float; precision highp int;
in vec2 at; out vec4 result; uniform int uLayer; uniform float uTexel;
${TILE_NOISE}
/** Height in metres, tone, and a height for laying one soil over another (0 to 1). */
vec3 dirt( vec2 uv ) {
  if ( uLayer == 1 ) { // grains of 1 to 4 mm in finer ones
    vec2 coarse = bodies( uv, 96, 11, 0.15, 0.5, 0.32 ), fine = bodies( uv, 210, 31, 0.3, 0.6, 0.9 ); float cell = ${GRAIN_M} / 96.0, bed = fbm( uv, 9, 51, 5 ), a = coarse.x * cell, b = fine.x * ${GRAIN_M} / 210.0;
    return vec3( bed * 0.0022 + max( a, b ) * 0.8, 0.34 + 0.22 * bed + ( a > b ? 0.55 * ( coarse.y - 0.42 ) : 0.30 * ( fine.y - 0.4 ) ) + 0.10 * smoothstep( 0.0, 0.0012, max( a, b ) ), bed );
  }
  // a skin of dried mud in plates a hand and a finger wide, whole in one place and gone in the next
  vec2 bent = uv + 0.020 * vec2( fbm( uv, 11, 3, 4 ) - 0.5, fbm( uv, 11, 13, 4 ) - 0.5 ) + 0.006 * vec2( fbm( uv, 47, 23, 3 ) - 0.5, fbm( uv, 47, 33, 3 ) - 0.5 );
  vec2 wide = plates( bent, 15, 181 ), small = plates( bent, 41, 191 );
  float skin = smoothstep( 0.44, 0.56, fbm( uv, 5, 81, 5 ) ), loose = 1.0 - skin, there = smoothstep( 0.40, 0.62, noise( bent, 21, 95 ) ), fineThere = smoothstep( 0.52, 0.70, noise( uv, 9, 97 ) );
  float crack = ( 1.0 - smoothstep( 0.0, 0.035 + 0.05 * there, wide.x ) ) * skin * there, hair = ( 1.0 - smoothstep( 0.0, 0.085, small.x ) ) * skin * fineThere * 0.7, open = max( crack, hair );
  float curl = skin * there * exp( - wide.x * 9.0 ) * 0.0016, lie = skin * ( 0.0030 + 0.0022 * wide.y );
  float dents = fbm( uv, 7, 21, 4 ), rough = fbm( uv, 34, 41, 5 ), knob = 1.0 - abs( 2.0 * fbm( bent, 19, 27, 4 ) - 1.0 );
  vec2 grit = bodies( uv, 170, 61, 0.10, 0.46, 0.16 + 0.34 * loose ), stone = bodies( uv + 0.0025 * vec2( noise( uv, 160, 65 ), noise( uv, 160, 66 ) ), 31, 71, 0.05, 0.20, 0.20 );
  float g = grit.x * ${CRUST_M} / 170.0, s = stone.x * ${CRUST_M} / 31.0 * 0.85, body = max( g, s );
  float high = 0.016 * dents + 0.0035 * rough + ( 0.007 + 0.012 * loose ) * knob * knob * 0.6 + lie + curl - 0.0042 * open;
  float tone = 0.50 + 0.10 * ( rough - 0.5 ) + 0.10 * skin * ( wide.y - 0.35 ) - 0.09 * loose + 0.22 * ( dents - 0.5 ) - 0.42 * open;
  if ( body > 0.0 ) tone = mix( tone, s > g ? 0.20 + 0.55 * stone.y : 0.24 + 0.52 * grit.y, smoothstep( 0.0, 0.0012, body ) );
  return vec3( high + body, tone, 0.45 * fbm( uv, 4, 301, 6 ) + 0.35 * dents + 0.2 * rough + 0.12 * skin - 0.06 );
}
void main() {
  float e = uTexel, tile = uLayer == 1 ? ${GRAIN_M} : ${CRUST_M.toFixed(2)};
  vec3 here = dirt( at ); vec2 slope = vec2( dirt( at + vec2( e, 0.0 ) ).x - dirt( at - vec2( e, 0.0 ) ).x, dirt( at + vec2( 0.0, e ) ).x - dirt( at - vec2( 0.0, e ) ).x ) / ( 2.0 * e * tile );
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.y, 0.0, 1.0 ), clamp( here.z, 0.0, 1.0 ) );
}`;

export class DirtTiles {
  readonly target: THREE.WebGLArrayRenderTarget; private drawn = false; private readonly material: THREE.ShaderMaterial;
  constructor(anisotropy: number) {
    this.target = new THREE.WebGLArrayRenderTarget(SIZE, SIZE, 2, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy });
    this.material = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VERTEX, fragmentShader: FRAGMENT, uniforms: { uLayer: { value: 0 }, uTexel: { value: 1 / SIZE } }, depthTest: false, depthWrite: false, toneMapped: false });
  }
  /** Once; true when they are there (`whole`: ../first-picture.ts). */
  draw(renderer: THREE.WebGLRenderer, whole: Whole = plainly): boolean {
    const { material } = this;
    if (this.drawn || !whole(() => drawFull(renderer, material, (draw) => { for (let i = 0; i < 2; i++) { material.uniforms.uLayer.value = i; draw(this.target, i); } }), true)) return this.drawn;
    material.dispose(); return this.drawn = true;
  }
  dispose() { this.target.dispose(); this.material.dispose(); }
}

export const dirtUniforms = {
  uDirt: { value: null as THREE.Texture | null },
  /** How far it has come in, relief, how much of a picture's own blur goes, contrast. */
  uDirtHow: { value: new THREE.Vector4(0, 1, 0.8, 1) },
  /** Grains that flash. */
  uDirtSpark: { value: 0 },
  uDirtSun: { value: new THREE.Vector3(0, 1, 0) },
};
const read = (name: string, metres: number, layer: number, degrees: number, off: string) => { const a = degrees * Math.PI / 180; return `dirtAt( ${name}, ${(1 / metres).toFixed(6)}, ${layer.toFixed(1)}, vec2( ${Math.cos(a).toFixed(5)}, ${Math.sin(a).toFixed(5)} ), vec2( ${off} ) )`; };
export const DIRT_PARS = /* glsl */`
precision highp sampler2DArray;
uniform sampler2DArray uDirt; uniform vec4 uDirtHow; uniform vec3 uDirtSun; uniform float uDirtSpark;
vec2 dirtDx, dirtDy;
/** One tile at a scale (tiles a metre), turned; xy its slope, turned back. */
vec4 dirtAt( vec2 p, float scale, float layer, vec2 turn, vec2 off ) {
  mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x ); vec4 t = textureGrad( uDirt, vec3( m * p * scale + off, layer ), m * dirtDx * scale, m * dirtDy * scale );
  t.xy = ( ( t.xy - 0.50196 ) * ${(2 * SLOPE).toFixed(3)} ) * m; return t;
}
`;
/** After the page's own surface detail. At most four reads of the tiles, fewer with distance, and one more of the thing's own picture. */
export const DIRT_MAIN = /* glsl */`
float dirtFlash = 0.0;
if ( uDirtHow.x > 0.0 ) {
  vec3 dP = vEdenNightWorld; vec2 dp = dP.xz; dirtDx = dFdx( dp ); dirtDy = dFdy( dp );
  // a point's size, between its short and its long side: at a slant the tiles are read along the long one
  float dLong = max( length( dirtDx ), length( dirtDy ) ), dPoint = sqrt( dLong * max( min( length( dirtDx ), length( dirtDy ) ), 0.12 * dLong ) );
  vec3 dN = inverseTransformDirection( normal, viewMatrix ); if ( dN.y < 0.0 ) dN = - dN; float dFlat = smoothstep( 0.80, 0.95, dN.y ) * uDirtHow.x;
  float dNear = smoothstep( 0.030, 0.007, dPoint ), dMid = smoothstep( 0.11, 0.028, dPoint ), dFine = smoothstep( 0.0045, 0.0012, dPoint ), dWide = smoothstep( 0.80, 0.22, dPoint );
  const vec4 dNone = vec4( 0.0, 0.0, 0.47, 0.5 ); vec4 dA = dNone, dB = dNone, dC = dNone, dG = vec4( 0.0, 0.0, 0.42, 0.5 );
  if ( dWide > 0.0 ) dC = mix( dNone, ${read('dp', 67, 0, 71, '0.37, 0.11')}, dWide );
  if ( dMid > 0.0 ) dB = mix( dNone, ${read('dp', CRUST_M * 3.37, 0, 37, '0.61, 0.23')}, dMid );
  if ( dNear > 0.0 ) dA = mix( dNone, ${read('dp', CRUST_M, 0, -16, '0.0, 0.0')}, dNear );
  if ( dFine > 0.0 ) dG = mix( dG, ${read('dp', GRAIN_M, 1, 9, '0.0, 0.0')}, dFine );
  const vec3 dK = vec3( 0.2126, 0.7152, 0.0722 ); vec3 dOwn = diffuseColor.rgb; float dBlur = 0.0;
  #ifdef USE_MAP
    // the picture's slow tone, read a few points off so that no edge of it is smooth; what is quicker only says where one soil gives way to the other
    vec2 dSize = vec2( textureSize( map, 0 ) ); vec3 dSlow = textureLod( map, vMapUv + ( vec2( dB.w, dC.w ) - 0.5 ) * 5.0 / dSize, max( 4.0, log2( max( length( dFdx( vMapUv * dSize ) ), length( dFdy( vMapUv * dSize ) ) ) ) + 1.0 ) ).rgb;
    dBlur = clamp( dot( dOwn, dK ) / max( dot( dSlow, dK ), 0.02 ) - 1.0, -0.6, 0.6 ); float dKeep = 1.0 - uDirtHow.z * max( dMid, 0.35 );
    dOwn = mix( dSlow, dOwn, mix( 1.0, dKeep, dFlat ) );
  #endif
  // two soils: a pale crust, and darker loose dirt where it has worn through, with a ragged border drawn by the tiles' own height
  float dLie = dBlur * 1.7 + ( dC.w - 0.5 ) * 2.2 + ( dB.w - 0.5 ) * 1.5 + ( dA.w - 0.5 ) * 0.9, dPale = smoothstep( -0.42, 0.34, dLie );
  float dTone = 1.0 + uDirtHow.w * ( ( dPale - 0.55 ) * 0.26 + ( dA.z - 0.47 ) * 1.15 + ( dB.z - 0.47 ) * 0.62 + ( dC.z - 0.47 ) * 0.20 + ( dG.z - 0.42 ) * 0.85 );
  vec3 dColour = dOwn * max( dTone, 0.25 ) * mix( vec3( 1.035, 0.995, 0.93 ), vec3( 0.995, 1.0, 1.02 ), dPale );
  vec2 dS = ( dA.xy * mix( 1.15, 0.80, dPale ) + dB.xy * 0.62 + dG.xy * 0.60 ) * uDirtHow.y;
  vec3 dBent = normalize( dN - ( vec3( dS.x, 0.0, dS.y ) - dN * dot( vec3( dS.x, 0.0, dS.y ), dN ) ) );
  normal = normalize( mix( normal, normalize( ( viewMatrix * vec4( dBent, 0.0 ) ).xyz ), dFlat ) );
  diffuseColor.rgb = mix( diffuseColor.rgb, dColour, dFlat ); roughnessFactor = mix( roughnessFactor, mix( 0.97, 0.86, dPale ), dFlat );
  if ( uDirtSpark * dFine > 0.0 ) { // a grain here and there is a little mirror
    vec2 dCell = floor( dp * 240.0 ); vec3 r = fract( sin( vec3( dot( dCell, vec2( 127.1, 311.7 ) ), dot( dCell, vec2( 269.5, 183.3 ) ), dot( dCell, vec2( 419.2, 371.9 ) ) ) ) * 43758.5453 );
    dirtFlash = uDirtSpark * dFine * dFlat * step( 0.965, r.z ) * smoothstep( 0.965, 0.995, dot( normalize( vec3( r.x - 0.5, 0.6, r.y - 0.5 ) ), normalize( uDirtSun + normalize( cameraPosition - dP ) ) ) );
  }
}`;
export const DIRT_LIT = 'reflectedLight.directSpecular += dirtFlash * reflectedLight.directDiffuse / max( vec3( 0.02 ), diffuseColor.rgb ) * 1.6;';

/** Marks of wheels, laid over the ground as ribbons (gen-mesh/desert.mesh.ts, attribute `track`): they darken what lies under them, whatever
 *  it is, as crust pressed down does. Their edge follows the dirt's own height, their walls take the sun's side, the tread is seen near by. */
export const TRACK_VERTEX = 'attribute vec3 track; varying vec3 vTrack;', TRACK_PARS = `${DIRT_PARS}varying vec3 vTrack;`;
export const TRACK_MAIN = /* glsl */`{
  vec2 tp = vEdenNightWorld.xz; dirtDx = dFdx( tp ); dirtDy = dFdy( tp ); float tPoint = max( length( dirtDx ), length( dirtDy ) );
  float tNear = smoothstep( 0.06, 0.015, tPoint ), tHigh = 0.5, tBroken = 0.5;
  if ( uDirtHow.x > 0.0 ) { tHigh = mix( 0.5, ${read('tp', CRUST_M, 0, -16, '0.0, 0.0')}.w, tNear ); tBroken = ${read('tp', 23, 0, 53, '0.2, 0.7')}.w; }
  float across = vTrack.x, off = abs( across ) + ( tHigh - 0.5 ) * 1.1, deep = smoothstep( 1.0, 0.45, off ) * vTrack.z * smoothstep( 0.30, 0.62, tBroken + 0.25 * ( tHigh - 0.5 ) );
  float wall = smoothstep( 0.25, 0.7, off ) * smoothstep( 1.05, 0.8, off ) * sign( across ) * vTrack.z;
  float cx = dFdx( across ), cy = dFdy( across ), det = dirtDx.x * dirtDy.y - dirtDx.y * dirtDy.x; vec2 out_ = vec2( cx * dirtDy.y - cy * dirtDx.y, cy * dirtDx.x - cx * dirtDy.x ) * sign( det ); out_ /= max( length( out_ ), 1e-6 );
  float lug = smoothstep( 0.35, 0.5, abs( fract( ( vTrack.y + abs( across ) * 0.05 ) / 0.085 ) - 0.5 ) * 2.0 ) * smoothstep( 0.012, 0.004, tPoint );
  float left = 1.0 - 0.24 * deep - 0.10 * lug * deep - 0.16 * wall * dot( out_, normalize( uDirtSun.xz + 1e-4 ) ) * smoothstep( 0.0, 0.25, uDirtSun.y ) * tNear;
  gl_FragColor = vec4( mix( vec3( 1.0 ), vec3( 1.0, 0.985, 0.96 ) * left, uDirtHow.x ), 1.0 );
}`;
