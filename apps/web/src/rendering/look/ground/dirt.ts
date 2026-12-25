// #10808: dry dirt close up, for ground that has only a stretched picture or a plain colour. Three tiles are drawn once by the graphics
// card: settled soil with dents, grit and pebbles, its grain, and the plates of a dried puddle. Each holds a slope (x, y), a tone (z)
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
  vec2 bent = uv + 0.020 * vec2( fbm( uv, 11, 3, 4 ) - 0.5, fbm( uv, 11, 13, 4 ) - 0.5 ) + 0.006 * vec2( fbm( uv, 47, 23, 3 ) - 0.5, fbm( uv, 47, 33, 3 ) - 0.5 );
  if ( uLayer == 2 ) { // a dried puddle: one net of plates 10 to 40 cm wide, some split once more; a hairline of 2 to 6 mm between them, their rims lifted and a touch paler
    vec2 wide = plates( bent, 12, 181 ), small = plates( bent, 25, 191 ); float cell = ${CRUST_M} / 12.0, away = min( wide.x * cell, small.x * ${CRUST_M} / 25.0 + 0.05 * step( fract( wide.y * 7.3 ), 0.55 ) ), thick = 0.0016 + 0.0024 * noise( uv, 17, 98 );
    float open = 1.0 - smoothstep( 0.4 * thick, 1.5 * thick, away ), rim = exp( - away / 0.014 ) * ( 1.0 - open ), rough = fbm( uv, 60, 41, 5 );
    return vec3( 0.0022 * wide.y + 0.0022 * rim + 0.0016 * rough - 0.0030 * open, 0.50 + 0.12 * ( rough - 0.5 ) + 0.07 * ( wide.y - 0.5 ) + 0.07 * rim - 0.30 * open, 0.5 );
  }
  // settled soil: soft dents, small unevenness, grit and a few pebbles, a thin skin in one place and loose in the next
  float skin = smoothstep( 0.44, 0.56, fbm( uv, 5, 81, 5 ) ), loose = 1.0 - skin, dents = fbm( uv, 7, 21, 4 ), rough = fbm( uv, 34, 41, 5 ), knob = 1.0 - abs( 2.0 * fbm( bent, 19, 27, 4 ) - 1.0 );
  vec2 grit = bodies( uv, 170, 61, 0.10, 0.46, 0.16 + 0.34 * loose ), stone = bodies( uv + 0.0025 * vec2( noise( uv, 160, 65 ), noise( uv, 160, 66 ) ), 31, 71, 0.05, 0.20, 0.20 );
  float g = grit.x * ${CRUST_M} / 170.0, s = stone.x * ${CRUST_M} / 31.0 * 0.85, body = max( g, s );
  float high = 0.013 * dents + 0.0035 * rough + ( 0.004 + 0.008 * loose ) * knob * knob + 0.004 * skin;
  float tone = 0.52 + 0.34 * ( rough - 0.5 ) + 0.16 * ( fbm( uv, 90, 43, 3 ) - 0.5 ) - 0.07 * loose + 0.20 * ( dents - 0.5 );
  if ( body > 0.0 ) tone = mix( tone, s > g ? 0.30 + 0.48 * stone.y : 0.34 + 0.40 * grit.y, smoothstep( 0.0, 0.0012, body ) );
  return vec3( high + 0.6 * body, tone, 0.5 + 0.95 * ( rough - 0.5 ) + 0.25 * ( fbm( uv, 90, 43, 3 ) - 0.5 ) ); // nothing slow in this height: it would stand in rows
}
#ifdef AT_ONCE
void main() {
  float e = uTexel, tile = uLayer == 1 ? ${GRAIN_M} : ${CRUST_M.toFixed(2)};
  vec3 here = dirt( at ); vec2 slope = vec2( dirt( at + vec2( e, 0.0 ) ).x - dirt( at - vec2( e, 0.0 ) ).x, dirt( at + vec2( 0.0, e ) ).x - dirt( at - vec2( 0.0, e ) ).x ) / ( 2.0 * e * tile );
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.y, 0.0, 1.0 ), clamp( here.z, 0.0, 1.0 ) );
}
#else
void main() { result = vec4( dirt( at ), 1.0 ); }
#endif
`;
/** The slope, from the heights of the points beside it. Worked out in one program with them (AT_ONCE) it takes the soil five times over, and a driver
 *  that has not seen that before is at it for seconds, with everything the first picture needs behind it. */
const SLOPES = /* glsl */`
precision highp float; precision highp int;
out vec4 result; uniform int uLayer; uniform highp sampler2D uSoil;
vec3 soil( ivec2 p ) { return texelFetch( uSoil, p & ${SIZE - 1}, 0 ).xyz; }
void main() {
  ivec2 p = ivec2( gl_FragCoord.xy ); float tile = uLayer == 1 ? ${GRAIN_M} : ${CRUST_M.toFixed(2)};
  vec3 here = soil( p ); vec2 slope = vec2( soil( p + ivec2( 1, 0 ) ).x - soil( p - ivec2( 1, 0 ) ).x, soil( p + ivec2( 0, 1 ) ).x - soil( p - ivec2( 0, 1 ) ).x ) * ${(SIZE / 2).toFixed(1)} / tile;
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.y, 0.0, 1.0 ), clamp( here.z, 0.0, 1.0 ) );
}`;

export class DirtTiles {
  readonly target: THREE.WebGLArrayRenderTarget; private drawn = false; private soil: THREE.ShaderMaterial | null = null; private slopes: THREE.ShaderMaterial | null = null; private heights: THREE.WebGLRenderTarget | null = null;
  constructor(anisotropy: number) {
    this.target = new THREE.WebGLArrayRenderTarget(SIZE, SIZE, 3, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy });
  }
  /** Once; true when they are there (`whole`: ../first-picture.ts). */
  draw(renderer: THREE.WebGLRenderer, whole: Whole = plainly): boolean {
    if (this.drawn) return true;
    if (!this.soil) this.begin(renderer.extensions.has('EXT_color_buffer_float'));
    const soil = this.soil!, { slopes, heights } = this, layers = (step: (i: number) => void) => { for (let i = 0; i < 3; i++) { soil.uniforms.uLayer.value = i; if (slopes) slopes.uniforms.uLayer.value = i; step(i); } };
    const every = whole(() => drawFull(renderer, soil, (lay) => { if (slopes && heights) drawFull(renderer, slopes, (draw) => layers((i) => { lay(heights); draw(this.target, i); })); else layers((i) => lay(this.target, i)); }), true);
    if (!every) return false; this.end(); return this.drawn = true;
  }
  /** `exact`: heights can be kept as numbers of 32 bits; a slope is the difference of two that are a tenth of a millimetre apart. */
  private begin(exact: boolean) {
    const step = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>, defines = {}) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VERTEX, fragmentShader, defines, uniforms: { uLayer: { value: 0 }, ...uniforms }, depthTest: false, depthWrite: false, toneMapped: false });
    if (!exact) { this.soil = step(FRAGMENT, { uTexel: { value: 1 / SIZE } }, { AT_ONCE: '' }); return; }
    this.heights = new THREE.WebGLRenderTarget(SIZE, SIZE, { depthBuffer: false, type: THREE.FloatType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
    this.soil = step(FRAGMENT, {}); this.slopes = step(SLOPES, { uSoil: { value: this.heights.texture } });
  }
  private end() { for (const x of [this.soil, this.slopes, this.heights]) x?.dispose(); this.soil = this.slopes = this.heights = null; }
  dispose() { this.target.dispose(); this.end(); }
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
/** A plain noise of the place (-0.5 to 0.5), gone before it is a point. Slow changes are worked out so and never read: a tile's own stand in rows on ground without a picture. */
const slow = (at: string, point: string, metres: number, degrees: number) => { const a = degrees * Math.PI / 180, c = (Math.cos(a) / metres).toFixed(6), s = (Math.sin(a) / metres).toFixed(6), t = (-Math.sin(a) / metres).toFixed(6); return `dirtNoise( vec2( dot( ${at}, vec2( ${c}, ${t} ) ), dot( ${at}, vec2( ${s}, ${c} ) ) ) + ${(211 + metres).toFixed(1)} ) * smoothstep( ${(0.7 * metres).toFixed(3)}, ${(0.25 * metres).toFixed(3)}, ${point} )`; };
export const DIRT_PARS = /* glsl */`
float dirtHash( vec2 p ) { vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
float dirtNoise( vec2 p ) {
  vec2 i = floor( p ), f = p - i; f = f * f * ( 3.0 - 2.0 * f );
  return mix( mix( dirtHash( i ), dirtHash( i + vec2( 1.0, 0.0 ) ), f.x ), mix( dirtHash( i + vec2( 0.0, 1.0 ) ), dirtHash( i + 1.0 ), f.x ), f.y ) - 0.5;
}
precision highp sampler2DArray;
uniform sampler2DArray uDirt; uniform vec4 uDirtHow; uniform vec3 uDirtSun; uniform float uDirtSpark;
vec2 dirtDx, dirtDy;
/** One tile at a scale (tiles a metre), turned; xy its slope, turned back. */
vec4 dirtAt( vec2 p, float scale, float layer, vec2 turn, vec2 off ) {
  mat2 m = mat2( turn.x, - turn.y, turn.y, turn.x ); vec4 t = textureGrad( uDirt, vec3( m * p * scale + off, layer ), m * dirtDx * scale, m * dirtDy * scale );
  t.xy = ( ( t.xy - 0.50196 ) * ${(2 * SLOPE).toFixed(3)} ) * m; return t;
}
`;
/** After the page's own surface detail. At most five reads of the tiles, the fifth only in a dried puddle, fewer with distance, and one more of the thing's own picture. */
export const DIRT_MAIN = /* glsl */`
float dirtFlash = 0.0;
if ( uDirtHow.x > 0.0 ) {
  vec3 dP = vEdenNightWorld; vec2 dp = dP.xz; dirtDx = dFdx( dp ); dirtDy = dFdy( dp );
  // a point's size, between its short and its long side: at a slant the tiles are read along the long one
  float dLong = max( length( dirtDx ), length( dirtDy ) ), dPoint = sqrt( dLong * max( min( length( dirtDx ), length( dirtDy ) ), 0.12 * dLong ) );
  vec3 dN = inverseTransformDirection( normal, viewMatrix ); if ( dN.y < 0.0 ) dN = - dN; float dFlat = smoothstep( 0.80, 0.95, dN.y ) * uDirtHow.x;
  float dNear = smoothstep( 0.030, 0.007, dPoint ), dMid = smoothstep( 0.11, 0.028, dPoint ), dFine = smoothstep( 0.0045, 0.0012, dPoint ), dWide = smoothstep( 0.80, 0.22, dPoint );
  const vec4 dNone = vec4( 0.0, 0.0, 0.47, 0.5 ); vec4 dA = dNone, dB = dNone, dC = dNone, dD = dNone; vec4 dG = vec4( 0.0, 0.0, 0.503, 0.5 );
  if ( dWide > 0.0 ) dC = mix( dNone, ${read('dp', 67, 0, 71, '0.37, 0.11')}, dWide );
  if ( dMid > 0.0 ) dB = mix( dNone, ${read('dp', CRUST_M * 3.37, 0, 37, '0.61, 0.23')}, dMid );
  if ( dNear > 0.0 ) dA = mix( dNone, ${read('dp', CRUST_M, 0, -16, '0.0, 0.0')}, dNear );
  if ( dFine > 0.0 ) dG = mix( dG, ${read('dp', GRAIN_M, 1, 9, '0.0, 0.0')}, dFine );
  const vec3 dK = vec3( 0.2126, 0.7152, 0.0722 ); vec3 dOwn = diffuseColor.rgb; float dBlur = 0.0;
  #ifdef USE_MAP
    // the picture's slow tone, read a few points off so that no edge of it is smooth; what is quicker only says where one soil gives way to the other
    vec2 dSize = vec2( textureSize( map, 0 ) ); vec3 dSlow = textureLod( map, vMapUv + ( vec2( dB.w, dC.w ) - 0.5 ) * 5.0 / dSize, max( 4.0, log2( max( length( dFdx( vMapUv * dSize ) ), length( dFdy( vMapUv * dSize ) ) ) ) + 1.0 ) ).rgb * diffuse;
    dBlur = clamp( dot( dOwn, dK ) / max( dot( dSlow, dK ), 0.02 ) - 1.0, -0.6, 0.6 ); float dKeep = 1.0 - uDirtHow.z * max( dMid, 0.10 );
    dOwn = mix( dSlow, dOwn, mix( 1.0, dKeep, dFlat ) );
  #endif
  // puddles have dried here and there; hardly one where a picture says how the ground is trodden and driven
  #ifdef USE_MAP
    const float dDry = 0.37;
  #else
    const float dDry = 0.25;
  #endif
  float d1 = ${slow('dp','dLong',1.1,23)}, d4 = ${slow('dp','dLong',3.7,-31)}, d13 = ${slow('dp','dLong',13,57)}, d47 = ${slow('dp','dLong',47,-8)};
  float dMud = smoothstep( dDry, dDry + 0.06, 0.6 * d13 + 0.4 * d47 + 0.35 * d4 + 0.12 * d1 + 0.10 * ( dB.w - 0.5 ) ) * smoothstep( 0.020, 0.005, dPoint );
  if ( dMud > 0.0 ) dD = ${read('dp', CRUST_M, 2, 52, '0.0, 0.0')};
  // two soils: a pale crust, and darker loose dirt where it has worn through, with a ragged border drawn by the tiles' own height
  float dLie = dBlur * 3.0 + ( dC.w - 0.5 ) * 1.1 + ( dB.w - 0.5 ) * 0.9 + ( dA.w - 0.5 ) * 2.6 + 0.7 * d1 + 0.7 * d4 + 0.6 * d13 + 0.5 * d47, dPale = smoothstep( -0.65, 0.60, dLie );
  float dTone = 1.0 + uDirtHow.w * ( ( dPale - 0.55 ) * 0.155 + ( dA.z - 0.47 ) * 0.95 * ( 1.0 - 0.6 * dMud ) + ( dB.z - 0.47 ) * 0.55 + ( dC.z - 0.47 ) * 0.20 + ( dG.z - 0.503 ) * 0.65 );
  dTone += uDirtHow.w * dMud * ( dD.z - 0.47 );
  vec3 dColour = dOwn * max( dTone, 0.25 ) * mix( vec3( 1.03, 0.99, 0.95 ), vec3( 1.0, 1.0, 1.0 ), dPale );
  vec2 dS = ( dA.xy * mix( 1.0, 0.7, dPale ) * ( 1.0 - 0.7 * dMud ) + dD.xy * dMud * 0.9 + dB.xy * 0.45 + dG.xy * 0.60 ) * uDirtHow.y;
  vec3 dBent = normalize( dN - ( vec3( dS.x, 0.0, dS.y ) - dN * dot( vec3( dS.x, 0.0, dS.y ), dN ) ) );
  normal = normalize( mix( normal, normalize( ( viewMatrix * vec4( dBent, 0.0 ) ).xyz ), dFlat ) );
  diffuseColor.rgb = mix( diffuseColor.rgb, dColour, dFlat ); roughnessFactor = mix( roughnessFactor, mix( 0.97, 0.86, dPale ), dFlat );
  float dGlint = uDirtSpark * smoothstep( 0.0030, 0.0012, dLong );
  if ( dGlint > 0.0 ) { // a grain here and there is a little mirror
    vec2 dCell = floor( dp * 240.0 ); vec3 r = fract( sin( vec3( dot( dCell, vec2( 127.1, 311.7 ) ), dot( dCell, vec2( 269.5, 183.3 ) ), dot( dCell, vec2( 419.2, 371.9 ) ) ) ) * 43758.5453 );
    dirtFlash = dGlint * smoothstep( 0.55, 0.25, uDirtSun.y ) * dFlat * step( 0.985, r.z ) * smoothstep( 0.965, 0.995, dot( normalize( vec3( r.x - 0.5, 0.6, r.y - 0.5 ) ), normalize( uDirtSun + normalize( cameraPosition - dP ) ) ) );
  }
}`;
export const DIRT_LIT = 'reflectedLight.directSpecular += dirtFlash * reflectedLight.directDiffuse / max( vec3( 0.02 ), diffuseColor.rgb ) * 1.6;';

/** Marks of wheels, laid over the ground as ribbons (gen-mesh/desert.mesh.ts, attribute `track`): pressed crust, a little paler than
 *  what lies under it, more so by a low sun, darker at the rim. Their edge follows the dirt's own height, their walls take the sun's side, the tread is seen near by. */
export const TRACK_VERTEX = 'attribute vec3 track; varying vec3 vTrack;', TRACK_PARS = `${DIRT_PARS}varying vec3 vTrack;`;
export const TRACK_MAIN = /* glsl */`{
  vec2 tp = vEdenNightWorld.xz; dirtDx = dFdx( tp ); dirtDy = dFdy( tp ); float tPoint = max( length( dirtDx ), length( dirtDy ) );
  float tNear = smoothstep( 0.06, 0.015, tPoint ), tHigh = 0.5, tBroken = 0.47 + 0.45 * ${slow('tp','tPoint',1.9,41)} + 0.55 * ${slow('tp','tPoint',6.3,-17)};
  if ( uDirtHow.x > 0.0 ) { tHigh = mix( 0.5, ${read('tp', CRUST_M, 0, -16, '0.0, 0.0')}.w, tNear ); }
  float across = vTrack.x, off = abs( across ) + ( tHigh - 0.5 ) * 1.1, deep = smoothstep( 0.92, 0.38, off ) * smoothstep( 0.0, 0.25, vTrack.z ) * ( 0.35 + 0.65 * vTrack.z ) * mix( 0.3, 1.0, smoothstep( 0.24, 0.52, tBroken + 0.25 * ( tHigh - 0.5 ) ) );
  float rim = smoothstep( 0.62, 0.80, off ) * smoothstep( 1.0, 0.86, abs( across ) ) * vTrack.z * smoothstep( 0.24, 0.52, tBroken ), wall = smoothstep( 0.25, 0.55, off ) * smoothstep( 0.85, 0.65, off ) * sign( across ) * vTrack.z;
  float cx = dFdx( across ), cy = dFdy( across ), det = dirtDx.x * dirtDy.y - dirtDx.y * dirtDy.x; vec2 out_ = vec2( cx * dirtDy.y - cy * dirtDx.y, cy * dirtDx.x - cx * dirtDy.x ) * sign( det ); out_ /= max( length( out_ ), 1e-6 );
  float lug = smoothstep( 0.35, 0.5, abs( fract( ( vTrack.y + abs( across ) * 0.05 ) / 0.085 ) - 0.5 ) * 2.0 ) * smoothstep( 0.022, 0.007, tPoint );
  float left = 1.0 + mix( 0.36, 0.20, smoothstep( 0.2, 0.7, uDirtSun.y ) ) * deep - 0.12 * lug * deep - 0.10 * rim - 0.22 * wall * dot( out_, normalize( uDirtSun.xz + 1e-4 ) ) * smoothstep( 0.0, 0.25, uDirtSun.y ) * tNear;
  float seen = 1.0; // what lies under it is behind the air already
  #ifdef USE_FOG
  seen -= fogFactor;
  #endif
  gl_FragColor = vec4( mix( vec3( 1.0 ), vec3( 1.0, 0.99, 0.975 ) * left, uDirtHow.x * seen * mix( 0.8, 1.0, smoothstep( 0.14, 0.05, tPoint ) ) ) * 0.5, 1.0 );
}`;
