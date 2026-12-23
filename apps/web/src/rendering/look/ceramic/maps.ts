/** Two small tiling maps of glazed ceramic, drawn once on the graphics card when the look starts (#9607): no file, no
 *  download. All of it is invented; the artist's own photographed surfaces would replace it (#9613).
 *
 *  fine (8 bit, FINE_M metres a tile): xy the slope of pinholes and orange peel; z the crackle's
 *  lines; w iron specks above one half, pinholes below it.
 *  broad (half float, BROAD_M metres a tile): xy the slope of the slow waves the glaze set in; z how thick the glaze ran, in vertical runs; w a slow patch mask, which places the crackle and the dust.
 *  Both have mip levels, so what is too small for a pixel averages out instead of flickering. */
import * as THREE from 'three';

export const FINE_M = 2, BROAD_M = 8;
/** What the stored slopes are divided by, so they use the 8 bits. */
export const FINE_SLOPE = 0.8;

const NOISE = /* glsl */`
varying vec2 vAt; uniform float uPx;
vec2 hash2( vec2 p, float n, float s ) { p = mod( p, n ); vec3 q = fract( vec3( p.xyx + s * 17.13 ) * vec3( 0.1031, 0.1030, 0.0973 ) ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.xx + q.yz ) * q.zy ); }
vec2 way( vec2 p, float n, float s ) { return hash2( p, n, s ) * 2.0 - 1.0; }
// gradient noise that repeats after n cells, about -0.7 to 0.7
float noise( vec2 p, float n, float s ) { vec2 i = floor( p ), f = p - i, u = f * f * f * ( f * ( f * 6.0 - 15.0 ) + 10.0 );
	return mix( mix( dot( way( i, n, s ), f ), dot( way( i + vec2( 1, 0 ), n, s ), f - vec2( 1, 0 ) ), u.x ), mix( dot( way( i + vec2( 0, 1 ), n, s ), f - vec2( 0, 1 ) ), dot( way( i + 1.0, n, s ), f - 1.0 ), u.x ), u.y ); }
float fbm( vec2 at, float n, float s ) { float v = 0.0, a = 0.6; for ( int i = 0; i < 4; i ++ ) { v += a * noise( at * n, n, s ); n *= 2.0; a *= 0.5; s += 3.7; } return v; }
// a melt levels its small waves first: hardly anything finer than twice n, or its shine looks like foil
float melt( vec2 at, float n, float s ) { return 0.6 * noise( at * n, n, s ) + 0.09 * noise( at * n * 2.0, n * 2.0, s + 3.7 ); }
// x: distance to the border between cells (in cells), y: a number of the cell's own, z: distance to the cell's point
vec3 cells( vec2 p, float n, float s ) { vec2 i = floor( p ), f = p - i, mg, mr; float md = 9.0;
	for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { vec2 g = vec2( x, y ), r = g + hash2( i + g, n, s ) - f; float d = dot( r, r ); if ( d < md ) { md = d; mr = r; mg = g; } }
	float edge = 9.0; for ( int y = -2; y <= 2; y ++ ) for ( int x = -2; x <= 2; x ++ ) { vec2 g = mg + vec2( x, y ), r = g + hash2( i + g, n, s ) - f; if ( dot( mr - r, mr - r ) > 1e-5 ) edge = min( edge, dot( 0.5 * ( mr + r ), normalize( r - mr ) ) ); }
	return vec3( edge, hash2( i + mg, n, s + 5.0 ).x, sqrt( md ) ); }`;

/** Lengths in metres, heights in metres. */
const FINE = /* glsl */`
// hairlines: a wide net, and a narrower one inside some of its cells, so a small line ends on a large one
vec2 crackle( vec2 at ) { vec2 bent = at + 0.014 * vec2( fbm( at, 9.0, 1.0 ), fbm( at, 9.0, 2.0 ) ) + 0.0016 * vec2( noise( at * 90.0, 90.0, 3.0 ), noise( at * 90.0, 90.0, 4.0 ) );
	vec3 a = cells( bent * 46.0, 46.0, 6.0 ), b = cells( bent * 117.0, 117.0, 7.0 );
	float broken = smoothstep( -0.28, 0.12, fbm( at, 7.0, 8.0 ) ), wide = 0.0007 / TILE;
	float one = 1.0 - smoothstep( wide * 0.4, wide * 1.5 + 0.75 / uPx, a.x / 46.0 ), two = 1.0 - smoothstep( wide * 0.2, wide + 0.75 / uPx, b.x / 117.0 );
	return vec2( max( one * mix( 0.45, 1.0, broken ), two * 0.7 * broken * step( 0.45, a.y ) ), a.y ); }
// one round thing in some cells: its share of the radius, 1 outside
float dots( vec2 at, float n, float s, float share, float least, float most ) { vec2 p = at * n, i = floor( p ); float d = 1.0;
	for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { vec2 c = i + vec2( x, y ), h = hash2( c, n, s ), k = hash2( c, n, s + 9.0 );
		if ( k.x > share ) continue; float r = mix( least, most, k.y * k.y * k.y ) * n / TILE; vec2 o = p - c - h; o += 0.22 * r * vec2( noise( p * 5.0, n * 5.0, s ), noise( p * 5.0, n * 5.0, s + 2.0 ) ) * 3.0; d = min( d, length( o ) / r ); }
	return d; }
float pits( vec2 at ) { return min( dots( at, 34.0, 11.0, 0.22, 0.0016, 0.0062 ), dots( at, 90.0, 12.0, 0.10, 0.0010, 0.0022 ) ); }
float height( vec2 at ) { float p = pits( at );
	float h = 0.00012 * melt( at, 76.0, 21.0 ) + 0.00055 * melt( at, 17.0, 22.0 );                        // orange peel, and a slower swim
	h -= 0.0016 * ( 1.0 - smoothstep( 0.2, 1.0, p ) ) - 0.00022 * smoothstep( 1.0, 0.8, abs( p - 1.25 ) * 3.0 ) * step( p, 1.7 );        // a pinhole and its lip
	return h; }
void main() { float e = 0.7 / uPx, h = height( vAt ); vec2 slope = vec2( height( vAt + vec2( e, 0 ) ) - h, height( vAt + vec2( 0, e ) ) - h ) / ( e * TILE );
	float iron = max( ( 1.0 - smoothstep( 0.45, 1.25, dots( vAt, 26.0, 31.0, 0.42, 0.0022, 0.0105 ) ) ), 0.75 * ( 1.0 - smoothstep( 0.4, 1.2, dots( vAt, 74.0, 32.0, 0.30, 0.0011, 0.0036 ) ) ) );
	float pit = 1.0 - smoothstep( 0.55, 1.0, pits( vAt ) );
	gl_FragColor = vec4( slope / SLOPE * 0.5 + 0.5, crackle( vAt ).x, 0.5 + 0.5 * iron * ( 1.0 - pit ) - 0.5 * pit ); }`;

const BROAD = /* glsl */`
float height( vec2 at ) { vec2 bent = at + 0.02 * vec2( fbm( at, 4.0, 41.0 ), fbm( at, 4.0, 42.0 ) );
	return 0.024 * melt( at, 5.0, 43.0 ) + 0.0060 * melt( bent, 19.0, 44.0 ) + 0.0010 * melt( bent, 71.0, 45.0 ); }
void main() { float e = 1.0 / uPx, h = height( vAt ); vec2 slope = vec2( height( vAt + vec2( e, 0 ) ) - h, height( vAt + vec2( 0, e ) ) - h ) / ( e * TILE );
	vec2 bent = vAt + 0.012 * vec2( fbm( vAt, 6.0, 51.0 ), fbm( vAt, 6.0, 52.0 ) );
	float run = noise( bent * vec2( 17.0, 5.0 ), 85.0, 53.0 ) + 0.5 * noise( bent * vec2( 44.0, 11.0 ), 484.0, 54.0 ), blot = fbm( vAt, 11.0, 55.0 ) + 0.4 * fbm( vAt, 96.0, 56.0 );
	gl_FragColor = vec4( slope, clamp( 0.5 + 0.30 * run + 0.6 * blot, 0.0, 1.0 ), clamp( 0.5 + 1.15 * fbm( vAt, 5.0, 57.0 ), 0.0, 1.0 ) ); }`;

export type CeramicMaps = { fine: THREE.Texture; broad: THREE.Texture; dispose(): void };

export function drawCeramicMaps(renderer: THREE.WebGLRenderer, px: number): CeramicMaps {
  const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2)), scene = new THREE.Scene().add(quad), camera = new THREE.Camera();
  quad.frustumCulled = false;
  const draw = (name: string, size: number, tile: number, type: THREE.TextureDataType, text: string) => {
    const target = new THREE.WebGLRenderTarget(size, size, { type, depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy: Math.min(8, renderer.capabilities.getMaxAnisotropy()) });
    target.texture.name = name;
    const material = new THREE.ShaderMaterial({ depthTest: false, depthWrite: false, blending: THREE.NoBlending, toneMapped: false, uniforms: { uPx: { value: size } }, vertexShader: 'varying vec2 vAt;\nvoid main() { vAt = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }', fragmentShader: `#define TILE ${tile.toFixed(1)}\n#define SLOPE ${FINE_SLOPE}\n${NOISE}\n${text}` });
    quad.material = material; renderer.setRenderTarget(target); renderer.render(scene, camera); material.dispose();
    return target;
  };
  const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel(), { autoClear } = renderer, shadows = renderer.shadowMap.autoUpdate;
  renderer.autoClear = false; renderer.shadowMap.autoUpdate = false;
  try {
    const fine = draw('ceramic, near', px, FINE_M, THREE.UnsignedByteType, FINE), broad = draw('ceramic, broad', px >> 1, BROAD_M, THREE.HalfFloatType, BROAD);
    return { fine: fine.texture, broad: broad.texture, dispose() { fine.dispose(); broad.dispose(); } };
  } finally { renderer.setRenderTarget(was, face, level); renderer.autoClear = autoClear; renderer.shadowMap.autoUpdate = shadows; quad.geometry.dispose(); }
}
