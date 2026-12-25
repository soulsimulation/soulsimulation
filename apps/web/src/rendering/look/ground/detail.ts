// #9942: what sand, soil and crust look like close up, drawn once by the graphics card into the layers of one texture that
// repeats without a seam. A layer holds the slope of its relief (x, y: mip levels then level it out evenly, so nothing
// shimmers far away), its height (z) and one more value (w). The last layer holds four slow changes that have nothing to do
// with one another, for patches of this and of that.
import * as THREE from 'three';

/** Side of a layer's tile in metres. The shader reads each at more than one size, so no tile shows. */
export const TILE = { grains: 0.7, lumps: 3.1, crust: 2.9, ripples: 5, bedrock: 7.3, soft: 60 } as const;
export const LAYER = { grains: 0, lumps: 1, crust: 2, ripples: 3, bedrock: 4, soft: 5 } as const;
/** Slope that the ends of the 8-bit range stand for. */
export const SLOPE = 1.6;

const VERTEX = 'out vec2 at; void main() { at = position.xy * 0.5 + 0.5; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
const FRAGMENT = /* glsl */`
precision highp float; precision highp int;
in vec2 at; out vec4 result; uniform int uLayer; uniform float uTexel;
float hash( ivec2 p, int s ) { uint h = uint( p.x ) * 374761393u + uint( p.y ) * 668265263u + uint( s ) * 1442695041u; h = ( h ^ ( h >> 13u ) ) * 1274126177u; h ^= h >> 16u; h *= 2246822519u; h ^= h >> 13u; return float( h & 0xffffffu ) / 16777215.0; }
/** The remainder of a number below 0 is left open by the language, and a tile would not close on some cards: none is asked for. */
ivec2 wrap( ivec2 p, int n ) { return ( p + 64 * n ) % n; }
/** Smooth noise that repeats after n cells. */
float noise( vec2 uv, int n, int s ) {
  vec2 p = uv * float( n ); ivec2 i = ivec2( floor( p ) ); vec2 f = fract( p ), u = f * f * f * ( f * ( f * 6.0 - 15.0 ) + 10.0 );
  return mix( mix( hash( wrap( i, n ), s ), hash( wrap( i + ivec2( 1, 0 ), n ), s ), u.x ), mix( hash( wrap( i + ivec2( 0, 1 ), n ), s ), hash( wrap( i + ivec2( 1, 1 ), n ), s ), u.x ), u.y );
}
/** The same with another number of cells each way. */
float noise2( vec2 uv, ivec2 n, int s ) {
  vec2 p = uv * vec2( n ); ivec2 i = ivec2( floor( p ) ); vec2 f = fract( p ), u = f * f * f * ( f * ( f * 6.0 - 15.0 ) + 10.0 ); ivec2 a = ( i % n + n ) % n, b = ( a + 1 ) % n;
  return mix( mix( hash( a, s ), hash( ivec2( b.x, a.y ), s ), u.x ), mix( hash( ivec2( a.x, b.y ), s ), hash( b, s ), u.x ), u.y );
}
float fbm( vec2 uv, int n, int s, int octaves ) { float a = 0.5, v = 0.0, w = 0.0; for ( int i = 0; i < octaves; i ++ ) { v += a * noise( uv, n, s + i ); w += a; a *= 0.5; n *= 2; } return v / w; }
/** Broken stone, half sunk: few large, most small, in drifts with bare sand between. Height of the highest here (in cells), how
 *  far inside its outline this is (in cells, below zero outside), and its number. An outline is that of five straight breaks,
 *  each side as steep as it likes, the top flat and tilted. */
vec3 chips( vec2 uv, int n, int s, float least, float most, float share, int drift ) {
  vec2 p = uv * float( n ); vec3 best = vec3( 0.0, -1.0, 0.5 ); ivec2 i = ivec2( floor( p ) );
  for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) {
    ivec2 c = i + ivec2( x, y ), w = wrap( c, n ); vec2 there = ( vec2( w ) + 0.5 ) / float( n );
    if ( hash( w, s + 5 ) >= share * smoothstep( 0.34, 0.66, 0.6 * noise( there, drift, s + 9 ) + 0.4 * noise( there, drift * 3, s + 10 ) ) ) continue;
    float r = mix( least, most, pow( hash( w, s + 2 ), 5.0 ) ), turn = hash( w, s + 3 ) * 6.2832, inside = 9.0, top = 9.0;
    vec2 d = p - vec2( c ) - 0.5 - 0.8 * ( vec2( hash( w, s ), hash( w, s + 1 ) ) - 0.5 ) * ( 1.0 - 0.7 * r ); if ( dot( d, d ) > 2.2 * r * r ) continue;
    for ( int k = 0; k < 5; k ++ ) {
      float a = turn + ( float( k ) + 0.8 * ( hash( w, s + 20 + k ) - 0.5 ) ) * 1.25664, e = r * mix( 0.5, 1.0, hash( w, s + 30 + k ) ) - dot( d, vec2( cos( a ), sin( a ) ) );
      inside = min( inside, e ); top = min( top, e * mix( 0.5, 2.2, hash( w, s + 40 + k ) ) );
    }
    if ( inside <= 0.0 ) continue;
    top = min( top, r * mix( 0.18, 0.55, hash( w, s + 4 ) ) + 0.35 * dot( d, vec2( cos( turn ), sin( turn ) ) ) );
    if ( inside > best.y ) best.yz = vec2( inside, hash( w, s + 6 ) ); best.x = max( best.x, top );
  }
  return best;
}
/** Distance to the border between two plates (in cells), and the plate's number. plateAt: from here to its middle. */
vec2 plateAt;
vec2 plates( vec2 uv, int n, int s ) {
  vec2 p = uv * float( n ), mine = vec2( 0.0 ); ivec2 i = ivec2( floor( p ) ), cell = i; float near = 9.0, edge = 9.0;
  for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { ivec2 c = i + ivec2( x, y ), w = wrap( c, n ); vec2 d = vec2( c ) + 0.1 + 0.8 * vec2( hash( w, s ), hash( w, s + 1 ) ) - p; float l = dot( d, d ); if ( l < near ) { near = l; mine = d; cell = c; } }
  for ( int y = -2; y <= 2; y ++ ) for ( int x = -2; x <= 2; x ++ ) { ivec2 c = cell + ivec2( x, y ), w = wrap( c, n ); vec2 d = vec2( c ) + 0.1 + 0.8 * vec2( hash( w, s ), hash( w, s + 1 ) ) - p; if ( dot( d - mine, d - mine ) > 1e-5 ) edge = min( edge, dot( 0.5 * ( d + mine ), normalize( d - mine ) ) ); }
  plateAt = mine; return vec2( edge, hash( wrap( cell, n ), s + 2 ) );
}
/** Where a crest line ends and its neighbours close the gap: pairs of turning points, so that the tile still closes. */
float forks( vec2 uv ) {
  float v = 0.0;
  for ( int k = 0; k < 18; k ++ ) {
    vec2 c = vec2( hash( ivec2( k, 1 ), 71 ), hash( ivec2( k, 2 ), 71 ) );
    for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { vec2 d = uv - c - vec2( x, y ); float far = smoothstep( 0.5, 0.12, length( d ) ); vec2 o = vec2( 0.0, 0.045 + 0.10 * hash( ivec2( k, 3 ), 71 ) ); v += far * ( atan( d.x, d.y + o.y ) - atan( d.x, d.y - o.y ) ); }
  }
  return v;
}
/** Height in metres, and one more value from 0 to 1. */
vec2 relief( vec2 uv ) {
  if ( uLayer == ${LAYER.grains} ) { // sand, and in it chips of one to nine millimetres
    float tile = ${(TILE.grains).toFixed(3)}; vec2 bent = uv + 0.0022 * ( vec2( noise( uv, 230, 65 ), noise( uv, 230, 66 ) ) - 0.5 );
    vec3 coarse = chips( bent, 60, 11, 0.07, 0.80, 1.1, 5 ) * vec3( tile / 60.0, tile / 60.0, 1.0 ), fine = chips( bent, 140, 31, 0.16, 0.66, 1.3, 8 ) * vec3( tile / 140.0, tile / 140.0, 1.0 );
    float bed = fbm( uv, 12, 51, 4 ) * 0.0034 + 0.0017 * fbm( uv, 200, 57, 2 ) * ( 0.35 + 1.3 * noise( uv, 17, 59 ) );
    return vec2( bed + max( coarse.x, fine.x ) - 0.0004, max( coarse.y, fine.y ) > 0.0 ? 0.5 + 0.5 * ( coarse.y > fine.y ? coarse.z : fine.z ) : 0.5 * hash( ivec2( floor( fract( uv ) * 512.0 ) ), 71 ) );
  }
  if ( uLayer == ${LAYER.lumps} ) { // trodden and settled sand: soft lumps, hollows, and broken grit of one centimetre to two: what is larger needs a lit side and a shadow, and is real (stones.ts)
    vec2 bent = uv + 0.03 * vec2( fbm( uv, 6, 3, 3 ), fbm( uv, 6, 9, 3 ) ); vec3 grit = chips( uv + 0.003 * ( vec2( noise( uv, 150, 65 ), noise( uv, 150, 66 ) ) - 0.5 ), 52, 61, 0.09, 0.17, 0.62, 6 );
    float soft = fbm( bent, 7, 21, 5 ), knob = 1.0 - abs( 2.0 * fbm( bent, 13, 27, 4 ) - 1.0 ), cell = ${(TILE.lumps).toFixed(3)} / 52.0;
    return vec2( soft * 0.075 + knob * knob * 0.02 + grit.x * cell * ( 0.7 + 0.6 * noise( uv, 200, 97 ) ), clamp( 0.5 + grit.y * cell * 50.0, 0.25, 1.0 ) );
  }
  if ( uLayer == ${LAYER.crust} ) { // a thin crust, broken: ragged flakes with one side raised and the other level with the sand, and clods between
    vec2 bent = uv + 0.035 * vec2( fbm( uv, 17, 3, 4 ) - 0.5, fbm( uv, 17, 13, 4 ) - 0.5 ); vec3 clod = chips( mix( uv, bent, 0.3 ), 44, 61, 0.10, 0.28, 0.75, 5 );
    float flake = fbm( bent, 9, 81, 5 ), worn = 0.012 + 0.16 * pow( noise( uv, 14, 95 ), 2.0 ), lie = smoothstep( 0.54, 0.54 + worn, flake ), high = lie * ( 0.004 + 0.012 * noise( uv, 7, 91 ) + 0.004 * fbm( uv, 22, 99, 5 ) );
    float lump = clod.x * ${(TILE.crust).toFixed(3)} / 44.0 * ( 0.35 + 0.7 * noise( uv, 90, 97 ) );
    return vec2( max( high, lump ) + 0.007 * fbm( uv, 18, 31, 5 ), clamp( max( lie, 0.5 * smoothstep( 0.0, 0.08, clod.y ) ), 0.0, 1.0 ) );
  }
  if ( uLayer == ${LAYER.crust + 100} ) { // mud that dried and shrank: plates of a forearm; some of them split into hands, some of those into fingers. A split ends at its plate's own border
    vec2 bent = uv + 0.024 * vec2( fbm( uv, 9, 3, 4 ) - 0.5, fbm( uv, 9, 13, 4 ) - 0.5 ) + 0.005 * vec2( fbm( uv, 48, 23, 3 ) - 0.5, fbm( uv, 48, 33, 3 ) - 0.5 );
    vec2 slab = plates( bent, 9, 281 ), part = plates( bent, 21, 291 ), bit = plates( bent, 40, 311 );
    float cut = step( 0.42, fract( slab.y * 7.31 ) ), again = cut * step( 0.66, fract( slab.y * 23.7 ) * 0.6 + fract( part.y * 5.3 ) * 0.4 );
    // most cracks are a hair, a few gape
    float gape = 0.002 + 0.034 * pow( noise( uv, 7, 295 ), 4.0 ), fine = 0.002 + 0.020 * pow( noise( uv, 11, 297 ), 3.0 );
    float whole = mix( 0.40 * ( 1.0 - smoothstep( 0.003, 0.012, gape ) ), 1.0, smoothstep( gape, gape + 0.011, slab.x ) );
    whole *= mix( 1.0, mix( 0.35, 1.0, smoothstep( fine, fine + 0.024, part.x ) ), cut ) * mix( 1.0, mix( 0.50, 1.0, smoothstep( 0.004, 0.045, bit.x ) ), again );
    float curl = exp( - max( slab.x - gape, 0.0 ) * 14.0 ) * 0.0018 * smoothstep( 0.004, 0.020, gape ) + cut * exp( - max( part.x - fine, 0.0 ) * 12.0 ) * 0.0007;
    return vec2( whole * ( 0.0068 + 0.0014 * slab.y + curl ) + 0.0016 * fbm( uv, 40, 303, 4 ), clamp( 0.55 * slab.y + 0.25 * part.y + 0.2 * fbm( uv, 15, 305, 4 ), 0.0, 1.0 ) );
  }
  if ( uLayer == ${LAYER.bedrock} ) { // flat slabs of layered stone, split along straight joints, worn and pitted
    vec2 bent = uv + 0.16 * vec2( fbm( uv, 4, 3, 6 ) - 0.5, fbm( uv, 4, 13, 6 ) - 0.5 ) + 0.02 * vec2( fbm( uv, 27, 23, 4 ) - 0.5, fbm( uv, 27, 33, 4 ) - 0.5 ); vec2 slab = plates( bent, 4, 181 ), middle = plateAt, part = plates( bent, 11, 191 );
    float worn = 0.05 + 0.16 * noise( uv, 9, 205 ), joint = smoothstep( 0.0, worn, slab.x ), pits = smoothstep( 0.62, 0.80, noise( uv, 120, 195 ) ) * noise( uv, 21, 196 );
    // a crack is one line, here wider and there narrower, and runs out
    float some = step( 0.55, fract( part.y * 5.0 ) ) * smoothstep( 0.42, 0.62, noise( uv, 13, 207 ) ), wide = some * ( 0.014 + 0.030 * noise( uv, 47, 209 ) ), crack = some * ( 1.0 - smoothstep( 0.4 * wide, wide + 1e-4, part.x ) );
    // no two slabs are as high as each other: the sand that lies between them covers the lower ones, and nothing is a net
    float away = smoothstep( 0.0, 0.03 + 0.07 * noise( uv, 9, 206 ), slab.x - 0.03 ), high = 0.10 + 0.90 * fract( slab.y * 7.31 ), step_ = 2.2 * fbm( uv, 6, 197, 6 ) * 3.0, way = 6.2832 * fract( slab.y * 29.7 ), bed = ( floor( step_ ) + smoothstep( 0.0, 0.16, fract( step_ ) ) ) / 6.0;
    // about one in three lies aslant, and goes down into the sand on one side
    high *= 1.0 - 0.85 * step( 0.62, fract( slab.y * 13.7 ) ) * smoothstep( -0.40, 0.35, dot( middle, vec2( cos( way ), sin( way ) ) ) + 0.25 * ( fbm( uv, 9, 211, 5 ) - 0.5 ) );
    float body = away * ( 0.62 * high + 0.30 * bed * joint ) * ( 1.0 - 0.10 * crack );
    return vec2( 0.088 * body - 0.004 * pits + 0.010 * fbm( uv, 33, 199, 5 ), ( 0.25 + 0.75 * clamp( 0.35 * bed + 0.45 * fract( part.y * 7.0 ) + 0.2 * noise( uv, 60, 201 ), 0.0, 1.0 ) ) * ( 1.0 - crack ) ); // its tone, from a quarter up; below that it is a crack
  }
  // wind ripples, some 14 cm from crest to crest, steep on the lee side. The crests are long and wander, stand closer here and wider
  // there, and end or join a neighbour; each has a height of its own, which changes slowly along it. What changes the height is read at
  // bent places: the squares of plain noise would cut the crests into short bars
  float bend = 24.0 * ( fbm( uv, 3, 41, 2 ) - 0.5 ) + 3.4 * ( ( noise2( uv, ivec2( 9, 14 ), 44 ) * 4.0 + noise2( uv, ivec2( 18, 28 ), 45 ) * 2.0 + noise2( uv, ivec2( 36, 56 ), 46 ) ) / 7.0 - 0.5 );
  float t = fract( uv.x * 36.0 + ( bend + forks( uv ) ) / 6.2832 ), crest = t < 0.66 ? pow( smoothstep( 0.0, 0.66, t ), 1.2 ) : 1.0 - smoothstep( 0.66, 1.0, t );
  vec2 by = uv + vec2( 0.05, 0.09 ) * ( vec2( noise( uv, 7, 81 ), noise( uv, 7, 82 ) ) - 0.5 ) + vec2( 0.025, 0.03 ) * ( vec2( noise( uv, 17, 83 ), noise( uv, 17, 84 ) ) - 0.5 );
  float own = 0.6 * noise2( by, ivec2( 43, 9 ), 47 ) + 0.4 * noise2( by, ivec2( 43, 19 ), 48 ), strength = ( 0.42 + 0.58 * smoothstep( 0.25, 0.72, own ) ) * ( 0.40 + 0.60 * smoothstep( 0.34, 0.60, fbm( by, 7, 49, 3 ) ) );
  return vec2( 0.0125 * strength * crest + 0.0022 * fbm( uv, 40, 145, 3 ), fbm( uv, 5, 143, 5 ) );
}
void main() {
  if ( uLayer == ${LAYER.soft} ) { result = vec4( fbm( at, 20, 301, 3 ), fbm( at, 20, 311, 3 ), fbm( at, 20, 321, 3 ), fbm( at, 20, 331, 3 ) ); return; }
  float tile = uLayer == 0 ? ${TILE.grains.toFixed(3)} : uLayer == 1 ? ${TILE.lumps.toFixed(3)} : uLayer == 2 || uLayer == ${LAYER.crust + 100} ? ${TILE.crust.toFixed(3)} : uLayer == 3 ? ${TILE.ripples.toFixed(3)} : ${TILE.bedrock.toFixed(3)}, e = uTexel;
  vec2 here = relief( at ); float x = relief( at + vec2( e, 0.0 ) ).x - relief( at - vec2( e, 0.0 ) ).x, y = relief( at + vec2( 0.0, e ) ).x - relief( at - vec2( 0.0, e ) ).x;
  vec2 slope = vec2( x, y ) / ( 2.0 * e * tile );
  float full = uLayer == 0 ? 0.0085 : uLayer == 1 ? 0.095 : uLayer == 2 ? 0.03 : uLayer == ${LAYER.crust + 100} ? 0.0125 : uLayer == 3 ? 0.0125 : 0.10;
  result = vec4( clamp( slope / ${SLOPE.toFixed(2)}, -1.0, 1.0 ) * 0.5 + 0.5, clamp( here.x / full, 0.0, 1.0 ), here.y );
}`;

export class GroundDetail {
  readonly target: THREE.WebGLArrayRenderTarget;
  private drawn = false;
  /** The crust is a dried lake's, split into plates. */
  readonly mud: boolean;
  constructor(size = 1024, anisotropy = 8, mud = false) {
    this.mud = mud;
    this.target = new THREE.WebGLArrayRenderTarget(size, size, 6, { depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy });
  }
  get texture() { return this.target.texture; }
  draw(renderer: THREE.WebGLRenderer) {
    if (this.drawn) return; this.drawn = true;
    const material = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VERTEX, fragmentShader: FRAGMENT, uniforms: { uLayer: { value: 0 }, uTexel: { value: 1 / this.target.width } }, depthTest: false, depthWrite: false, toneMapped: false });
    drawFull(renderer, material, (draw) => { for (let i = 0; i < 6; i++) { material.uniforms.uLayer.value = this.mud && i === LAYER.crust ? i + 100 : i; draw(this.target, i); } });
    material.dispose();
  }
  dispose() { this.target.dispose(); }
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
