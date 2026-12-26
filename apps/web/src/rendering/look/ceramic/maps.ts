/** Two small tiling maps of glazed ceramic, drawn once on the graphics card when the look starts (#9607): no file, no
 *  download. All of it is invented; the artist's own photographed surfaces would replace it (#9613).
 *
 *  fine (8 bit, FINE_M metres a tile): xy the slope of pinholes and orange peel; z nothing; w iron specks above one half, pinholes below it.
 *  broad (half float, BROAD_M metres a tile): xy the slope of the slow waves the glaze set in; z how thick the glaze lies, in soft blots without a direction (a long shape on every surface reads as creased cloth); w a slow patch mask, which places the rust and the dust.
 *  Both have mip levels, so what is too small for a pixel averages out instead of flickering. */
import * as THREE from 'three';
import { plainly, type Whole } from '../first-picture.ts';
import { aside } from '../ground/detail.ts';

export const FINE_M = 2, BROAD_M = 8;
/** What the stored slopes are divided by, so they use the 8 bits. */
export const FINE_SLOPE = 0.8;

const NOISE = /* glsl */`
varying vec2 vAt; uniform float uPx;
vec2 hash2( vec2 p, vec2 n, float s ) { p = mod( p, n ); vec3 q = fract( vec3( p.xyx + s * 17.13 ) * vec3( 0.1031, 0.1030, 0.0973 ) ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.xx + q.yz ) * q.zy ); }
vec2 hash2( vec2 p, float n, float s ) { return hash2( p, vec2( n ), s ); }
vec2 way( vec2 p, vec2 n, float s ) { return hash2( p, n, s ) * 2.0 - 1.0; }
// gradient noise that repeats after n cells (n is what the tile holds, or its border shows as a line), about -0.7 to 0.7
float noise( vec2 p, vec2 n, float s ) { vec2 i = floor( p ), f = p - i, u = f * f * f * ( f * ( f * 6.0 - 15.0 ) + 10.0 );
	return mix( mix( dot( way( i, n, s ), f ), dot( way( i + vec2( 1, 0 ), n, s ), f - vec2( 1, 0 ) ), u.x ), mix( dot( way( i + vec2( 0, 1 ), n, s ), f - vec2( 0, 1 ) ), dot( way( i + 1.0, n, s ), f - 1.0 ), u.x ), u.y ); }
float noise( vec2 p, float n, float s ) { return noise( p, vec2( n ), s ); }
float fbm( vec2 at, float n, float s ) { float v = 0.0, a = 0.6; for ( int i = 0; i < 4; i ++ ) { v += a * noise( at * n, n, s ); n *= 2.0; a *= 0.5; s += 3.7; } return v; }
// a melt levels its small waves first: hardly anything finer than twice n, or its shine looks like foil
float melt( vec2 at, float n, float s ) { return 0.6 * noise( at * n, n, s ) + 0.09 * noise( at * n * 2.0, n * 2.0, s + 3.7 ); }`;

/** Lengths in metres, heights in metres. */
const FINE = /* glsl */`
// one round thing in some cells, in loose clusters. x: its share of the radius, 1 outside; y: a number of its own
vec2 dots( vec2 at, float n, float s, float share, float least, float most ) { vec2 p = at * n, i = floor( p ), d = vec2( 1.5, 0.0 );
	for ( int y = -1; y <= 1; y ++ ) for ( int x = -1; x <= 1; x ++ ) { vec2 c = i + vec2( x, y ), h = hash2( c, n, s ), k = hash2( c, n, s + 9.0 );
		if ( k.x > share * smoothstep( 0.02, 0.34, fbm( ( c + 0.5 ) / n, 5.0, s + 3.0 ) ) ) continue;
		float r = mix( least, most, k.y * k.y * k.y ) * n / TILE; vec2 o = p - c - h; o += 0.22 * r * vec2( noise( p * 5.0, n * 5.0, s ), noise( p * 5.0, n * 5.0, s + 2.0 ) ) * 3.0;
		float l = length( o ) / r; if ( l < d.x ) d = vec2( l, fract( k.x * 91.7 / share ) ); }
	return d; }
float pits( vec2 at ) { return min( dots( at, 34.0, 11.0, 0.30, 0.0014, 0.0050 ).x, dots( at, 90.0, 12.0, 0.16, 0.0010, 0.0020 ).x ); }
float height( vec2 at ) { float p = pits( at );
	float h = 0.00012 * melt( at, 76.0, 21.0 ) + 0.00055 * melt( at, 17.0, 22.0 );                        // orange peel, and a slower swim
	h -= 0.0009 * ( 1.0 - smoothstep( 0.2, 1.0, p ) ) - 0.00022 * smoothstep( 1.0, 0.8, abs( p - 1.25 ) * 3.0 ) * step( p, 1.7 );        // a pinhole and its lip
	return h; }
void main() { float e = 0.7 / uPx, h = height( vAt ); vec2 slope = vec2( height( vAt + vec2( e, 0 ) ) - h, height( vAt + vec2( 0, e ) ) - h ) / ( e * TILE );
	// most specks lie deep and only shade the glaze, one in twelve or so came up to its surface and is dark
	vec2 big = dots( vAt, 26.0, 31.0, 0.55, 0.0020, 0.0085 ), small = dots( vAt, 74.0, 32.0, 0.40, 0.0012, 0.0034 );
	float iron = max( ( 1.0 - smoothstep( 0.2, 1.3, big.x ) ) * mix( 0.18, 1.0, pow( big.y, 9.0 ) ), ( 1.0 - smoothstep( 0.2, 1.3, small.x ) ) * mix( 0.12, 0.7, pow( small.y, 9.0 ) ) );
	float pit = 1.0 - smoothstep( 0.55, 1.0, pits( vAt ) );
	gl_FragColor = vec4( slope / SLOPE * 0.5 + 0.5, 0.0, 0.5 + 0.5 * iron * ( 1.0 - pit ) - 0.5 * pit ); }`;

const BROAD = /* glsl */`
float height( vec2 at ) { vec2 bent = at + 0.02 * vec2( fbm( at, 4.0, 41.0 ), fbm( at, 4.0, 42.0 ) );
	return 0.030 * melt( at, 5.0, 43.0 ) + 0.0170 * melt( bent, 11.0, 46.0 ) + 0.0045 * melt( bent, 23.0, 44.0 ) + 0.0003 * melt( bent, 71.0, 45.0 ); }
void main() { float e = 1.0 / uPx, h = height( vAt ); vec2 slope = vec2( height( vAt + vec2( e, 0 ) ) - h, height( vAt + vec2( 0, e ) ) - h ) / ( e * TILE );
	vec2 bent = vAt + 0.012 * vec2( fbm( vAt, 6.0, 51.0 ), fbm( vAt, 6.0, 52.0 ) );
	float blot = noise( bent * 11.0, 11.0, 55.0 ) + 0.3 * noise( bent * 23.0, 23.0, 56.0 );
	gl_FragColor = vec4( slope, clamp( 0.5 + 0.7 * blot, 0.0, 1.0 ), clamp( 0.5 + 0.8 * noise( bent * 5.0, 5.0, 57.0 ) + 0.3 * noise( bent * 12.0, 12.0, 58.0 ), 0.0, 1.0 ) ); }`;

export type CeramicMaps = { fine: THREE.Texture; broad: THREE.Texture; /** Draws them, or what was left out before; true once they are there. */ draw(whole?: Whole): boolean; dispose(): void };

export function ceramicMaps(renderer: THREE.WebGLRenderer, px: number): CeramicMaps {
  const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2)), scene = new THREE.Scene().add(quad), camera = new THREE.Camera();
  quad.frustumCulled = false;
  const map = (name: string, size: number, tile: number, type: THREE.TextureDataType, text: string) => {
    const target = new THREE.WebGLRenderTarget(size, size, { type, depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy: Math.min(8, renderer.capabilities.getMaxAnisotropy()) });
    target.texture.name = name;
    const material = new THREE.ShaderMaterial({ depthTest: false, depthWrite: false, blending: THREE.NoBlending, toneMapped: false, uniforms: { uPx: { value: size } }, vertexShader: 'varying vec2 vAt;\nvoid main() { vAt = uv; gl_Position = vec4( position.xy, 0.0, 1.0 ); }', fragmentShader: `#define TILE ${tile.toFixed(1)}\n#define SLOPE ${FINE_SLOPE}\n${NOISE}\n${text}` });
    return { target, material };
  };
  const fine = map('ceramic, near', px, FINE_M, THREE.UnsignedByteType, FINE), broad = map('ceramic, broad', px >> 1, BROAD_M, THREE.HalfFloatType, BROAD), both = [fine, broad], left = [...both];
  const draw = ({ target, material }: typeof fine) => aside(renderer, () => { quad.material = material; renderer.autoClear = false; renderer.setRenderTarget(target); renderer.render(scene, camera); });
  return { fine: fine.target.texture, broad: broad.target.texture,
    draw(whole = plainly) { for (const m of [...left]) if (whole(() => draw(m), true)) { m.material.dispose(); left.splice(left.indexOf(m), 1); if (!left.length) quad.geometry.dispose(); } return !left.length; },
    dispose() { for (const m of both) { m.target.dispose(); m.material.dispose(); } quad.geometry.dispose(); } };
}
