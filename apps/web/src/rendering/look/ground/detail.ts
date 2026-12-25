// #9942: what sand, soil and crust look like close up, drawn once by the graphics card into the layers of one texture that
// repeats without a seam. A layer holds the slope of its relief (x, y: mip levels then level it out evenly, so nothing
// shimmers far away), its height (z) and one more value (w). The last layer holds four slow changes that have nothing to do
// with one another, for patches of this and of that.
import * as THREE from 'three';
import { plainly, type Whole } from '../first-picture.ts';

/** Side of a layer's tile in metres. The shader reads each at more than one size, so no tile shows. */
export const TILE = { grains: 0.7, lumps: 3.1, crust: 2.9, ripples: 5, bedrock: 7.3, soft: 60 } as const;
export const LAYER = { grains: 0, lumps: 1, crust: 2, ripples: 3, bedrock: 4, soft: 5 } as const;
/** Slope that the ends of the 8-bit range stand for. */
export const SLOPE = 1.6;

/** Noise, strewn bodies and plates that all close into a tile. */
export const TILE_NOISE = /* glsl */`float hash( ivec2 p, int s ) { uint h = uint( p.x ) * 374761393u + uint( p.y ) * 668265263u + uint( s ) * 1442695041u; h = ( h ^ ( h >> 13u ) ) * 1274126177u; h ^= h >> 16u; h *= 2246822519u; h ^= h >> 13u; return float( h & 0xffffffu ) / 16777215.0; }
/** The cell on the other side of the tile. What % gives for a number below zero is left open, and one card gives another cell: a stone cut off at the edge. */
ivec2 wrap( ivec2 p, int n ) { return ( p + 8 * n ) % n; }
/** Smooth noise that repeats after n cells. */
float noise( vec2 uv, int n, int s ) {
  vec2 p = uv * float( n ); ivec2 i = ivec2( floor( p ) ); vec2 f = fract( p ), u = f * f * f * ( f * ( f * 6.0 - 15.0 ) + 10.0 );
  return mix( mix( hash( wrap( i, n ), s ), hash( wrap( i + ivec2( 1, 0 ), n ), s ), u.x ), mix( hash( wrap( i + ivec2( 0, 1 ), n ), s ), hash( wrap( i + ivec2( 1, 1 ), n ), s ), u.x ), u.y );
}
float fbm( vec2 uv, int n, int s, int octaves ) { float a = 0.5, v = 0.0, w = 0.0; for ( int i = 0; i < octaves; i ++ ) { v += a * noise( uv, n, s + i ); w += a; a *= 0.5; n *= 2; } return v / w; }
/** Round bodies strewn about, one a cell: the height of the highest here (in cells), and its number. */
vec2 bodies( vec2 uv, int n, int s, float least, float most, float share ) {
  vec2 p = uv * float( n ), best = vec2( 0.0, 0.5 ); ivec2 i = ivec2( floor( p ) );
  for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) {
    ivec2 c = i + ivec2( x, y ), w = wrap( c, n ); if ( hash( w, s + 5 ) > share ) continue;
    float r = mix( least, most, pow( hash( w, s + 2 ), 2.0 ) ), turn = hash( w, s + 3 ) * 6.2832, flat_ = mix( 0.62, 1.0, hash( w, s + 4 ) );
    vec2 d = p - vec2( c ) - 0.18 - 0.64 * vec2( hash( w, s ), hash( w, s + 1 ) ); d = mat2( cos( turn ), sin( turn ), - sin( turn ), cos( turn ) ) * d; d.y /= flat_;
    float q = 1.0 - dot( d, d ) / ( r * r ); if ( q <= 0.0 ) continue;
    float h = r * sqrt( q ) * 0.8; if ( h > best.x ) best = vec2( h, hash( w, s + 6 ) );
  }
  return best;
}
/** Distance to the border between two plates (in cells), and the plate's number. */
vec2 plates( vec2 uv, int n, int s ) {
  vec2 p = uv * float( n ), mine = vec2( 0.0 ); ivec2 i = ivec2( floor( p ) ), cell = i; float near = 9.0, edge = 9.0;
  for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { ivec2 c = i + ivec2( x, y ), w = wrap( c, n ); vec2 d = vec2( c ) + 0.1 + 0.8 * vec2( hash( w, s ), hash( w, s + 1 ) ) - p; float l = dot( d, d ); if ( l < near ) { near = l; mine = d; cell = c; } }
  for ( int y = -2; y <= 2; y ++ ) for ( int x = -2; x <= 2; x ++ ) { ivec2 c = cell + ivec2( x, y ), w = wrap( c, n ); vec2 d = vec2( c ) + 0.1 + 0.8 * vec2( hash( w, s ), hash( w, s + 1 ) ) - p; if ( dot( d - mine, d - mine ) > 1e-5 ) edge = min( edge, dot( 0.5 * ( d + mine ), normalize( d - mine ) ) ); }
  return vec2( edge, hash( wrap( cell, n ), s + 2 ) );
}
`;
export const VERTEX = 'out vec2 at; void main() { at = position.xy * 0.5 + 0.5; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
const FRAGMENT = /* glsl */`
precision highp float; precision highp int;
in vec2 at; out vec4 result; uniform int uLayer; uniform float uTexel;
${TILE_NOISE}/** Where a crest line ends and its neighbours close the gap: pairs of turning points, so that the tile still closes. */
float forks( vec2 uv ) {
  float v = 0.0;
  for ( int k = 0; k < 12; k ++ ) {
    vec2 c = vec2( hash( ivec2( k, 1 ), 71 ), hash( ivec2( k, 2 ), 71 ) );
    for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { vec2 d = uv - c - vec2( x, y ); float far = smoothstep( 0.5, 0.12, length( d ) ); vec2 o = vec2( 0.0, 0.05 + 0.11 * hash( ivec2( k, 3 ), 71 ) ); v += far * ( atan( d.x, d.y + o.y ) - atan( d.x, d.y - o.y ) ); }
  }
  return v;
}
/** Height in metres, and one more value from 0 to 1. */
vec2 relief( vec2 uv ) {
  if ( uLayer == ${LAYER.grains} ) { // coarse sand: grains of 2 to 7 mm lying in finer ones
    float cell = ${(TILE.grains).toFixed(3)} / 84.0; vec2 coarse = bodies( uv, 84, 11, 0.2, 0.55, 0.5 ), fine = bodies( uv, 190, 31, 0.3, 0.6, 0.95 );
    float bed = fbm( uv, 12, 51, 4 ) * 0.004, a = coarse.x * cell, b = fine.x * ${(TILE.grains).toFixed(3)} / 190.0;
    return vec2( bed + max( a, b ) , a > b ? 0.5 + 0.5 * coarse.y : 0.5 * fine.y );
  }
  if ( uLayer == ${LAYER.lumps} ) { // trodden and settled sand: soft lumps, hollows and grit of half a centimetre to two
    vec2 bent = uv + 0.03 * vec2( fbm( uv, 6, 3, 3 ), fbm( uv, 6, 9, 3 ) ), grit = bodies( uv + 0.0035 * vec2( noise( uv, 160, 65 ), noise( uv, 160, 66 ) ), 74, 61, 0.08, 0.40, 0.20 );
    float soft = fbm( bent, 7, 21, 5 ), knob = 1.0 - abs( 2.0 * fbm( bent, 13, 27, 4 ) - 1.0 );
    return vec2( soft * 0.075 + knob * knob * 0.02 + grit.x * ( 0.22 + 0.40 * grit.y ) * ${(TILE.lumps).toFixed(3)} / 74.0, grit.x > 0.0 ? 0.5 + 0.5 * grit.y : 0.25 );
  }
  if ( uLayer == ${LAYER.crust} ) { // a thin crust, broken: ragged flakes with one side raised and the other level with the sand, and clods between
    vec2 bent = uv + 0.035 * vec2( fbm( uv, 17, 3, 4 ) - 0.5, fbm( uv, 17, 13, 4 ) - 0.5 ), clod = bodies( bent, 40, 61, 0.10, 0.55, 0.40 );
    float flake = fbm( bent, 9, 81, 5 ), worn = 0.012 + 0.16 * pow( noise( uv, 14, 95 ), 2.0 ), lie = smoothstep( 0.54, 0.54 + worn, flake ), high = lie * ( 0.004 + 0.012 * noise( uv, 7, 91 ) + 0.004 * fbm( uv, 22, 99, 5 ) );
    float lump = clod.x * ${(TILE.crust).toFixed(3)} / 40.0 * ( 0.35 + 0.7 * noise( uv, 90, 97 ) );
    return vec2( max( high, lump ) + 0.007 * fbm( uv, 18, 31, 5 ), clamp( max( lie, 0.5 * smoothstep( 0.05, 0.25, clod.x ) ), 0.0, 1.0 ) );
  }
  if ( uLayer == ${LAYER.bedrock} ) { // flat slabs of layered stone, split along straight joints, worn and pitted
    vec2 bent = uv + 0.16 * vec2( fbm( uv, 4, 3, 6 ) - 0.5, fbm( uv, 4, 13, 6 ) - 0.5 ) + 0.02 * vec2( fbm( uv, 27, 23, 4 ) - 0.5, fbm( uv, 27, 33, 4 ) - 0.5 ); vec2 slab = plates( bent, 4, 181 ), part = plates( bent, 11, 191 );
    float worn = 0.05 + 0.16 * noise( uv, 9, 205 ), joint = smoothstep( 0.0, worn, slab.x ), split = mix( 1.0, smoothstep( 0.0, 0.05, part.x ), step( 0.55, fract( part.y * 5.0 ) ) * smoothstep( 0.45, 0.6, noise( uv, 13, 207 ) ) ), pits = smoothstep( 0.62, 0.80, noise( uv, 120, 195 ) ) * noise( uv, 21, 196 );
    // no two slabs are as high as each other: the sand that lies between them covers the lower ones, and nothing is a net
    float away = smoothstep( 0.0, 0.03 + 0.07 * noise( uv, 9, 206 ), slab.x - 0.03 ), high = 0.10 + 0.90 * fract( slab.y * 7.31 ), step_ = 2.2 * fbm( uv, 6, 197, 6 ) * 3.0, bed = ( floor( step_ ) + smoothstep( 0.0, 0.16, fract( step_ ) ) ) / 6.0;
    float body = away * ( 0.62 * high + 0.30 * bed * joint ) * mix( 0.86, 1.0, split );
    return vec2( 0.088 * body - 0.004 * pits + 0.010 * fbm( uv, 33, 199, 5 ), clamp( 0.35 * bed + 0.45 * fract( part.y * 7.0 ) + 0.2 * noise( uv, 60, 201 ), 0.0, 1.0 ) );
  }
  // wind ripples, about 13 cm from crest to crest, steep on the lee side. No crest is as high as the next: each swells, sinks
  // into the sand and comes up again further on, bends on its own, and joins its neighbour or ends
  float bend = 9.0 * ( fbm( uv, 3, 41, 3 ) - 0.5 ) + 2.2 * ( fbm( uv, 13, 44, 3 ) - 0.5 ), phase = uv.x * 38.0 * 6.2832 + bend + forks( uv );
  float t = fract( phase / 6.2832 ), crest = t < 0.68 ? smoothstep( 0.0, 0.68, t ) : 1.0 - smoothstep( 0.68, 1.0, t );
  float along = smoothstep( 0.30, 0.66, noise( uv, 17, 47 ) * 0.55 + noise( uv, 31, 48 ) * 0.45 ), strength = 0.10 + 0.90 * along * ( 0.45 + 0.55 * smoothstep( 0.3, 0.6, fbm( uv, 6, 49, 3 ) ) );
  return vec2( 0.0125 * strength * crest + 0.0022 * fbm( uv, 40, 145, 3 ), fbm( uv, 5, 143, 5 ) );
}
#ifdef AT_ONCE
void main() {
  if ( uLayer == ${LAYER.soft} ) { result = vec4( fbm( at, 20, 301, 3 ), fbm( at, 20, 311, 3 ), fbm( at, 20, 321, 3 ), fbm( at, 20, 331, 3 ) ); return; }
  float tile = uLayer == 0 ? ${TILE.grains.toFixed(3)} : uLayer == 1 ? ${TILE.lumps.toFixed(3)} : uLayer == 2 ? ${TILE.crust.toFixed(3)} : uLayer == 3 ? ${TILE.ripples.toFixed(3)} : ${TILE.bedrock.toFixed(3)}, e = uTexel;
  vec2 here = relief( at ); float x = relief( at + vec2( e, 0.0 ) ).x - relief( at - vec2( e, 0.0 ) ).x, y = relief( at + vec2( 0.0, e ) ).x - relief( at - vec2( 0.0, e ) ).x;
  vec2 slope = vec2( x, y ) / ( 2.0 * e * tile );
  float full = uLayer == 0 ? 0.0085 : uLayer == 1 ? 0.095 : uLayer == 2 ? 0.03 : uLayer == 3 ? 0.0125 : 0.10;
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.x / full, 0.0, 1.0 ), here.y );
}
#else
void main() { result = uLayer == ${LAYER.soft} ? vec4( fbm( at, 20, 301, 3 ), fbm( at, 20, 311, 3 ), fbm( at, 20, 321, 3 ), fbm( at, 20, 331, 3 ) ) : vec4( relief( at ), 0.0, 1.0 ); }
#endif`;
/** A layer from its heights: the slope is the difference of the points beside it. Worked out in one program for all layers (AT_ONCE) it takes every
 *  relief five times over, and a driver that has never seen that is at it for nine seconds, with the ground and all that grows on it behind it. */
const SLOPES = /* glsl */`
precision highp float; precision highp int;
out vec4 result; uniform int uLayer; uniform highp sampler2D uRelief;
vec2 relief( ivec2 p ) { return texelFetch( uRelief, p & ( textureSize( uRelief, 0 ) - 1 ), 0 ).xy; }
void main() {
  ivec2 p = ivec2( gl_FragCoord.xy );
  float tile = uLayer == 0 ? ${TILE.grains.toFixed(3)} : uLayer == 1 ? ${TILE.lumps.toFixed(3)} : uLayer == 2 ? ${TILE.crust.toFixed(3)} : uLayer == 3 ? ${TILE.ripples.toFixed(3)} : ${TILE.bedrock.toFixed(3)};
  float full = uLayer == 0 ? 0.0085 : uLayer == 1 ? 0.095 : uLayer == 2 ? 0.03 : uLayer == 3 ? 0.0125 : 0.10;
  vec2 here = relief( p ), slope = vec2( relief( p + ivec2( 1, 0 ) ).x - relief( p - ivec2( 1, 0 ) ).x, relief( p + ivec2( 0, 1 ) ).x - relief( p - ivec2( 0, 1 ) ).x ) * float( textureSize( uRelief, 0 ).x ) / ( 2.0 * tile );
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.x / full, 0.0, 1.0 ), here.y );
}`;

export class GroundDetail {
  readonly target: THREE.WebGLArrayRenderTarget; private readonly size: number;
  private drawn = false; private relief: THREE.ShaderMaterial | null = null; private slopes: THREE.ShaderMaterial | null = null; private heights: THREE.WebGLRenderTarget | null = null;
  constructor(size = 1024, anisotropy = 8) {
    this.size = size;
    this.target = new THREE.WebGLArrayRenderTarget(size, size, 6, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy });
  }
  get texture() { return this.target.texture; }
  /** Once; true when it is there. Its programs take the driver a while: `whole` asks for them, and this is called again (#10212). */
  draw(renderer: THREE.WebGLRenderer, whole: Whole = plainly): boolean {
    if (this.drawn) return true;
    if (!this.relief) this.begin(renderer.extensions.has('EXT_color_buffer_float'));
    const relief = this.relief!, { slopes, heights } = this, lay = (i: number, work: () => void) => { relief.uniforms.uLayer.value = i; if (slopes) slopes.uniforms.uLayer.value = i; work(); };
    if (!whole(() => drawFull(renderer, relief, (draw) => {
      if (!slopes || !heights) { for (let i = 0; i < 6; i++) lay(i, () => draw(this.target, i)); return; }
      drawFull(renderer, slopes, (over) => { for (let i = 0; i < LAYER.soft; i++) lay(i, () => { draw(heights); over(this.target, i); }); });
      lay(LAYER.soft, () => draw(this.target, LAYER.soft));
    }), true)) return false;
    this.end(); return this.drawn = true;
  }
  /** `exact`: heights can be kept as numbers of 32 bits; a slope is the difference of two that may be a hundredth of a millimetre apart. */
  private begin(exact: boolean) {
    const step = (fragmentShader: string, uniforms: Record<string, THREE.IUniform>, defines = {}) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VERTEX, fragmentShader, defines, uniforms: { uLayer: { value: 0 }, ...uniforms }, depthTest: false, depthWrite: false, toneMapped: false });
    if (!exact) { this.relief = step(FRAGMENT, { uTexel: { value: 1 / this.size } }, { AT_ONCE: '' }); return; }
    this.heights = new THREE.WebGLRenderTarget(this.size, this.size, { depthBuffer: false, type: THREE.FloatType, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
    this.relief = step(FRAGMENT, {}); this.slopes = step(SLOPES, { uRelief: { value: this.heights.texture } });
  }
  private end() { for (const x of [this.relief, this.slopes, this.heights]) x?.dispose(); this.relief = this.slopes = this.heights = null; }
  dispose() { this.target.dispose(); this.end(); }
}

/** Full-screen draws that leave the renderer as they found it. */
export function drawFull(renderer: THREE.WebGLRenderer, material: THREE.Material, work: (draw: (target: THREE.RenderTarget, layer?: number) => void) => void) {
  const geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, 3, 0, -1, -1, 0, 3, -1, 0], 3));
  const quad = new THREE.Mesh(geometry, material), scene = new THREE.Scene(), camera = new THREE.Camera(); quad.frustumCulled = false; scene.add(quad);
  aside(renderer, () => work((target, layer = 0) => { renderer.setRenderTarget(target as THREE.WebGLRenderTarget, layer); renderer.render(scene, camera); }));
  geometry.dispose();
}
/** Runs draws of our own between two frames of the page: its target, shadows, counters and clearing stay as they were. */
export function aside(renderer: THREE.WebGLRenderer, work: () => void) {
  const { autoClear, shadowMap: { autoUpdate, needsUpdate }, info: { autoReset } } = renderer, target = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel(), colour = renderer.getClearColor(new THREE.Color()), alpha = renderer.getClearAlpha();
  renderer.shadowMap.autoUpdate = false; renderer.shadowMap.needsUpdate = false; renderer.info.autoReset = false; renderer.autoClear = true;
  try { work(); } finally {
    renderer.setRenderTarget(target, face, level); renderer.setClearColor(colour, alpha); renderer.autoClear = autoClear; renderer.shadowMap.autoUpdate = autoUpdate; renderer.shadowMap.needsUpdate = needsUpdate; renderer.info.autoReset = autoReset;
  }
}
