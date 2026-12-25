// A picture that lies on the graphics card as plain points is packed there, by the card itself, into a format it reads
// packed (#10595): a quarter of the memory at the same size, no other download. For each 4 x 4 points a fragment shader
// works out the 16 bytes of the block and draws them as one point of whole numbers (RGBA32UI); that drawing is copied
// into a buffer on the card and taken from there as the packed picture. Nothing is read back by the page.
//   bc7: colour, roughness and the like. One line through the block's colours, 16 steps on it (mode 6); where that is not
//        close enough, two groups of points with a line of 8 steps each (mode 1). Others of its 8 modes are not used.
//   bc5: directions (normal maps): x and y apart, 8 steps each; three works out z for this format.
// Raw WebGL2, no imports: tools/look-proof/packed/proof.mjs runs the same file in an empty page.
// Uploads from a buffer: https://registry.khronos.org/webgl/specs/latest/2.0/ (compressedTexSubImage2D with an offset);
// sizes must be multiples of 4: https://registry.khronos.org/webgl/extensions/EXT_texture_compression_bptc/

export type Packing = 'bc7' | 'bc5';
/** Card formats: plain and for shown (sRGB) colours. */
export const PACKED_FORMAT = { bc7: { plain: 0x8E8C, shown: 0x8E8D }, bc5: { plain: 0x8DBD, shown: 0x8DBD } } as const;
export const levelsOf = (w: number, h: number) => 1 + Math.floor(Math.log2(Math.max(w, h)));

/** A block is far off when its 48 colour numbers differ by more than this in squares together: about 32 dB. */
const FAR = 1970;
const HEAD = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D from; uniform int level; uniform bool shown; out uvec4 block;
// the numbers the file holds (0 to 255), also where the card hands out linear light
vec4 point( int i ) {
	vec4 c = texelFetch( from, min( ivec2( gl_FragCoord.xy ) * 4 + ivec2( i & 3, i >> 2 ), textureSize( from, level ) - 1 ), level );
	if ( shown ) c.rgb = mix( c.rgb * 12.92, 1.055 * pow( max( c.rgb, vec3( 0.0031308 ) ), vec3( 1.0 / 2.4 ) ) - 0.055, step( 0.0031308, c.rgb ) );
	return round( c * 255.0 );
}`;
/** Two groups are tried where one line is off by more than this (sum of squares over the block's 16 points and their channels:
 *  48 is one number in 255 each), with the most promising of the 64 groupings. */
const BC7 = HEAD + `
#define ENOUGH 24.0
#define TRIES 2
vec4 p[ 16 ]; uint at[ 16 ];
const float W[ 16 ] = float[]( 0., 4., 9., 13., 17., 21., 26., 30., 34., 38., 43., 47., 51., 55., 60., 64. );
// the nearest end a block can hold: 7 bits a channel, and one last bit for all four
vec4 end( vec4 e ) {
	e = clamp( e, 0.0, 255.0 );
	vec4 a = clamp( round( e * 0.5 ), 0.0, 127.0 ) * 2.0, b = clamp( round( ( e - 1.0 ) * 0.5 ), 0.0, 127.0 ) * 2.0 + 1.0;
	return dot( a - e, a - e ) <= dot( b - e, b - e ) ? a : b;
}
// one line through all 16 points: mode 6
float one( out uvec4 o ) {
	vec4 mean = vec4( 0.0 );
	for ( int i = 0; i < 16; i ++ ) mean += p[ i ];
	mean /= 16.0;
	mat4 c = mat4( 0.0 );
	for ( int i = 0; i < 16; i ++ ) { vec4 d = p[ i ] - mean; c += outerProduct( d, d ); }
	// the line along which the colours differ most, from the column that has most of it
	vec4 own = vec4( c[ 0 ][ 0 ], c[ 1 ][ 1 ], c[ 2 ][ 2 ], c[ 3 ][ 3 ] );
	float top = max( max( own.x, own.y ), max( own.z, own.w ) );
	vec4 v = own.x == top ? c[ 0 ] : own.y == top ? c[ 1 ] : own.z == top ? c[ 2 ] : c[ 3 ];
	for ( int k = 0; k < 5; k ++ ) { float l = length( v ); if ( l > 0.0 ) v = c * ( v / l ); }
	float l = length( v ); if ( l > 0.0 ) v /= l;
	float least = 0.0, most = 0.0;
	for ( int i = 0; i < 16; i ++ ) { float t = dot( p[ i ] - mean, v ); least = min( least, t ); most = max( most, t ); }
	vec4 a = mean + least * v, b = mean + most * v, A = vec4( 0.0 ), B = vec4( 0.0 );
	float best = 1e20;
	for ( int k = 0; k < 3; k ++ ) {
		vec4 qa = end( a ), qb = end( b ), d = qb - qa, sa = vec4( 0.0 ), sb = vec4( 0.0 );
		float dd = dot( d, d ), e = 0.0, aa = 0.0, ab = 0.0, bb = 0.0; uint now[ 16 ];
		for ( int i = 0; i < 16; i ++ ) {
			int s = dd > 0.0 ? int( clamp( round( dot( p[ i ] - qa, d ) / dd * 15.0 ), 0.0, 15.0 ) ) : 0;
			float w = W[ s ] / 64.0; vec4 off = p[ i ] - floor( ( qa * ( 64.0 - W[ s ] ) + qb * W[ s ] + 32.0 ) / 64.0 );
			e += dot( off, off ); now[ i ] = uint( s );
			aa += ( 1.0 - w ) * ( 1.0 - w ); ab += w * ( 1.0 - w ); bb += w * w; sa += ( 1.0 - w ) * p[ i ]; sb += w * p[ i ];
		}
		if ( e < best ) { best = e; A = qa; B = qb; at = now; }
		float det = aa * bb - ab * ab; if ( e == 0.0 || det < 1e-4 ) break;
		a = ( bb * sa - ab * sb ) / det; b = ( aa * sb - ab * sa ) / det;   // the ends that fit these steps best
	}
	if ( at[ 0 ] > 7u ) { vec4 t = A; A = B; B = t; for ( int i = 0; i < 16; i ++ ) at[ i ] = 15u - at[ i ]; }   // the first point's step has 3 bits
	uvec4 u = uvec4( A ), w = uvec4( B ), u7 = u >> 1, w7 = w >> 1;
	o = uvec4( 64u | u7.r << 7 | w7.r << 14 | u7.g << 21 | w7.g << 28, w7.g >> 4 | u7.b << 3 | w7.b << 10 | u7.a << 17 | w7.a << 24 | u.r << 31, ( w.r & 1u ) | at[ 0 ] << 1, 0u );
	for ( int i = 1; i < 8; i ++ ) o.z |= at[ i ] << ( 4 * i );
	for ( int i = 8; i < 16; i ++ ) o.w |= at[ i ] << ( 4 * ( i - 8 ) );
	return best;
}
// two groups of points, a line through each: mode 1. Which points are the second group (bit i: point i), and which of them
// has the shorter step
const uint GROUP[ 64 ] = uint[]( 52428u, 34952u, 61166u, 60616u, 51328u, 65260u, 65224u, 60544u, 51200u, 65516u, 65152u, 59392u, 65512u, 65280u, 65520u, 61440u, 63248u, 142u, 28928u, 2254u, 140u, 29456u, 12544u, 36046u, 2188u, 12560u, 26214u, 13932u, 6120u, 4080u, 29070u, 14748u, 43690u, 61680u, 23130u, 13260u, 15420u, 21930u, 38550u, 42330u, 29646u, 5064u, 12876u, 15324u, 27030u, 49980u, 39270u, 1632u, 626u, 1252u, 20032u, 10016u, 51510u, 37740u, 14790u, 25500u, 37686u, 40134u, 33150u, 59160u, 52464u, 4044u, 30532u, 60962u );
const int FIRST[ 64 ] = int[]( 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2, 15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15 );
const float W3[ 8 ] = float[]( 0., 9., 18., 27., 37., 46., 55., 64. );
// how far a group is from one line: all its spread but the part along its longest direction
float beside( float n, vec3 s, vec3 own, vec3 mix3 ) {
	if ( n < 2.5 ) return 0.0;
	own -= s * s / n; mix3 -= s.xyz * s.yzx / n;   // xy, yz, zx
	mat3 c = mat3( own.x, mix3.x, mix3.z, mix3.x, own.y, mix3.y, mix3.z, mix3.y, own.z );
	vec3 v = own.x >= own.y && own.x >= own.z ? c[ 0 ] : own.y >= own.z ? c[ 1 ] : c[ 2 ];
	for ( int k = 0; k < 3; k ++ ) { float m = max( max( abs( v.x ), abs( v.y ) ), abs( v.z ) ); if ( m <= 0.0 ) return 0.0; v = c * ( v / m ); }
	return own.x + own.y + own.z - dot( v, c * v ) / max( dot( v, v ), 1e-9 );
}
void put( inout uvec4 o, uint v, int at, int bits ) { int k = at >> 5, s = at & 31; o[ k ] |= v << s; if ( s + bits > 32 ) o[ k + 1 ] |= v >> ( 32 - s ); }
float two( int g, out uvec4 o ) {
	uint second = GROUP[ g ]; float sum = 0.0; uint steps[ 16 ];
	o = uvec4( 2u | uint( g ) << 2, 0u, 0u, 0u );
	for ( int h = 0; h < 2; h ++ ) {
		vec3 mean = vec3( 0.0 ); float n = 0.0;
		for ( int i = 0; i < 16; i ++ ) if ( int( second >> i & 1u ) == h ) { mean += p[ i ].rgb; n ++; }
		mean /= n; mat3 c = mat3( 0.0 );
		for ( int i = 0; i < 16; i ++ ) if ( int( second >> i & 1u ) == h ) { vec3 d = p[ i ].rgb - mean; c += outerProduct( d, d ); }
		vec3 v = c[ 0 ][ 0 ] >= c[ 1 ][ 1 ] && c[ 0 ][ 0 ] >= c[ 2 ][ 2 ] ? c[ 0 ] : c[ 1 ][ 1 ] >= c[ 2 ][ 2 ] ? c[ 1 ] : c[ 2 ];
		for ( int k = 0; k < 5; k ++ ) { float l = length( v ); if ( l > 0.0 ) v = c * ( v / l ); }
		float l = length( v ); if ( l > 0.0 ) v /= l;
		float least = 0.0, most = 0.0;
		for ( int i = 0; i < 16; i ++ ) if ( int( second >> i & 1u ) == h ) { float t = dot( p[ i ].rgb - mean, v ); least = min( least, t ); most = max( most, t ); }
		vec3 a = mean + least * v, b = mean + most * v; float best = 1e20; uvec3 A = uvec3( 0u ), B = A; uint last = 0u, mine[ 16 ];
		for ( int k = 0; k < 3; k ++ ) {
			vec3 na = a, nb = b; float had = best;
			for ( int q = 0; q < 2; q ++ ) {   // ends of 6 bits, one last bit for both
				vec3 ka = clamp( round( ( clamp( a, 0.0, 255.0 ) * 127.0 / 255.0 - float( q ) ) * 0.5 ), 0.0, 63.0 ), kb = clamp( round( ( clamp( b, 0.0, 255.0 ) * 127.0 / 255.0 - float( q ) ) * 0.5 ), 0.0, 63.0 );
				vec3 ea = ka * 2.0 + float( q ), eb = kb * 2.0 + float( q ); ea = ea * 2.0 + floor( ea / 64.0 ); eb = eb * 2.0 + floor( eb / 64.0 );
				vec3 d = eb - ea, sa = vec3( 0.0 ), sb = vec3( 0.0 ); float dd = dot( d, d ), e = 0.0, aa = 0.0, ab = 0.0, bb = 0.0; uint now[ 16 ];
				for ( int i = 0; i < 16; i ++ ) {
					now[ i ] = 0u; if ( int( second >> i & 1u ) != h ) continue;
					int s = dd > 0.0 ? int( clamp( round( dot( p[ i ].rgb - ea, d ) / dd * 7.0 ), 0.0, 7.0 ) ) : 0;
					float w = W3[ s ] / 64.0; vec3 off = p[ i ].rgb - floor( ( ea * ( 64.0 - W3[ s ] ) + eb * W3[ s ] + 32.0 ) / 64.0 );
					e += dot( off, off ); now[ i ] = uint( s );
					aa += ( 1.0 - w ) * ( 1.0 - w ); ab += w * ( 1.0 - w ); bb += w * w; sa += ( 1.0 - w ) * p[ i ].rgb; sb += w * p[ i ].rgb;
				}
				if ( e < best ) { best = e; A = uvec3( ka ); B = uvec3( kb ); last = uint( q ); mine = now; float det = aa * bb - ab * ab; if ( det > 1e-4 ) { na = ( bb * sa - ab * sb ) / det; nb = ( aa * sb - ab * sa ) / det; } }
			}
			if ( best >= had || best == 0.0 ) break;
			a = na; b = nb;
		}
		int short3 = h == 0 ? 0 : FIRST[ g ];
		if ( mine[ short3 ] > 3u ) { uvec3 t = A; A = B; B = t; for ( int i = 0; i < 16; i ++ ) mine[ i ] = 7u - mine[ i ]; }
		for ( int i = 0; i < 16; i ++ ) if ( int( second >> i & 1u ) == h ) steps[ i ] = mine[ i ];
		for ( int k = 0; k < 3; k ++ ) { put( o, A[ k ], 8 + 24 * k + 12 * h, 6 ); put( o, B[ k ], 14 + 24 * k + 12 * h, 6 ); }
		put( o, last, 80 + h, 1 ); sum += best;
	}
	int to = 82;
	for ( int i = 0; i < 16; i ++ ) { int bits = i == 0 || i == FIRST[ g ] ? 2 : 3; put( o, steps[ i ], to, bits ); to += bits; }
	return sum;
}
void main() {
	bool solid = true;
	for ( int i = 0; i < 16; i ++ ) { p[ i ] = point( i ); if ( p[ i ].a < 255.0 ) solid = false; }
	float e = one( block );
	if ( ! solid || e < ENOUGH ) return;
	vec3 all = vec3( 0.0 ), own = vec3( 0.0 ), mixed = vec3( 0.0 );
	for ( int i = 0; i < 16; i ++ ) { vec3 q = p[ i ].rgb - p[ 0 ].rgb; all += q; own += q * q; mixed += q.xyz * q.yzx; }
	float least[ TRIES ]; int which[ TRIES ]; for ( int k = 0; k < TRIES; k ++ ) { least[ k ] = 1e20; which[ k ] = 0; }
	for ( int g = 0; g < 64; g ++ ) {
		uint m = GROUP[ g ]; vec3 s = vec3( 0.0 ), o = s, x = s; float n = 0.0;
		for ( int i = 0; i < 16; i ++ ) if ( ( m >> i & 1u ) == 1u ) { vec3 q = p[ i ].rgb - p[ 0 ].rgb; s += q; o += q * q; x += q.xyz * q.yzx; n ++; }
		float d = beside( n, s, o, x ) + beside( 16.0 - n, all - s, own - o, mixed - x );
		int at = g; for ( int k = 0; k < TRIES; k ++ ) if ( d < least[ k ] ) { float t = least[ k ]; int w = which[ k ]; least[ k ] = d; which[ k ] = at; d = t; at = w; }
	}
	for ( int k = 0; k < TRIES; k ++ ) { uvec4 o; float d = two( which[ k ], o ); if ( d < e ) { e = d; block = o; } }
}`;
const BC5 = HEAD + `
uvec2 one( float v[ 16 ] ) {
	float a = 0.0, b = 255.0; for ( int i = 0; i < 16; i ++ ) { a = max( a, v[ i ] ); b = min( b, v[ i ] ); }
	a = ceil( a ); b = floor( b );
	uvec2 o = uvec2( uint( a ) | uint( b ) << 8, 0u ); if ( a == b ) return o;
	for ( int i = 0; i < 16; i ++ ) {
		uint k = uint( round( ( v[ i ] - b ) / ( a - b ) * 7.0 ) ), s = k == 7u ? 0u : k == 0u ? 1u : 8u - k; int at = 16 + 3 * i;
		if ( at < 32 ) o.x |= s << at;
		if ( at > 29 ) o.y |= at < 32 ? s >> ( 32 - at ) : s << ( at - 32 );
	}
	return o;
}
void main() {
	float x[ 16 ], y[ 16 ];
	for ( int i = 0; i < 16; i ++ ) {   // length one first: smaller steps are averages and shorter, and z is worked out from x and y
		vec3 n = point( i ).xyz / 127.5 - 1.0; float l = length( n ); n = l > 0.0 ? n / l : vec3( 0.0, 0.0, 1.0 ); x[ i ] = ( n.x + 1.0 ) * 127.5; y[ i ] = ( n.y + 1.0 ) * 127.5;
	}
	block = uvec4( one( x ), one( y ) );
}`;

/** What came of a picture: the squared difference of each block's 48 colour numbers, added up over the picture. */
const MEASURE = HEAD + `
uniform sampler2D packed;
void main() {
	float e = 0.0, a = 0.0;
	for ( int i = 0; i < 16; i ++ ) {
		vec4 c = texelFetch( packed, min( ivec2( gl_FragCoord.xy ) * 4 + ivec2( i & 3, i >> 2 ), textureSize( packed, level ) - 1 ), level );
		if ( shown ) c.rgb = mix( c.rgb * 12.92, 1.055 * pow( max( c.rgb, vec3( 0.0031308 ) ), vec3( 1.0 / 2.4 ) ) - 0.055, step( 0.0031308, c.rgb ) );
		vec4 d = point( i ) - c * 255.0; e += dot( d.rgb, d.rgb ); a += d.a * d.a;
	}
	uint n = uint( min( e, 65535.0 ) );   // so that no sum over the picture's blocks runs over and looks small
	block = uvec4( n, n > ${FAR}u ? 1u : 0u, n, uint( min( a, 65535.0 ) ) );
}`;
const ADD = `#version 300 es
precision highp float; precision highp int; precision highp usampler2D;
uniform usampler2D from; uniform ivec4 span; out uvec4 sum;   // how much of it there is, and where the drawing begins
void main() {
	ivec2 at = ( ivec2( gl_FragCoord.xy ) - span.zw ) * 16; sum = uvec4( 0u );
	for ( int y = 0; y < 16; y ++ ) for ( int x = 0; x < 16; x ++ ) { ivec2 q = at + ivec2( x, y ); if ( q.x < span.x && q.y < span.y ) { uvec4 v = texelFetch( from, q, 0 ); sum = uvec4( sum.xy + v.xy, max( sum.z, v.z ), sum.w + v.w ); } }
}`;
const TEXT = { bc7: BC7, bc5: BC5, measure: MEASURE, add: ADD };
type Use = keyof typeof TEXT;
type Made = { program: WebGLProgram; notes: WebGLShader[]; checked: boolean; at: Record<string, WebGLUniformLocation | null> };

/** A plain picture on the card, complete with its smaller steps, and room for the packed one (texStorage2D, `levels` steps). */
export type Task = { from: WebGLTexture; to: WebGLTexture; w: number; h: number; levels: number; shown: boolean };
/** One step of a picture: how close it came in dB (all points), the share of blocks further off than FAR, and the worst block in dB. */
export type Closeness = { dB: number; far: number; worst: number; alpha: number };
const dBOf = (sum: number, numbers: number) => (sum ? 10 * Math.log10(65025 * numbers / sum) : 99);
/** The longest side the measuring takes. */
export const LARGEST = 1024;
const MEASURED = 8;

/** One per card. Leaves the card's settings changed: with three, renderer.resetState() afterwards, and never while it draws. */
export class CardPacker {
  private gl: WebGL2RenderingContext;
  private programs = new Map<Use, Made>();
  private targets: { texture: WebGLTexture; frame: WebGLFramebuffer; w: number; h: number }[] = [];
  private buffer: WebGLBuffer | null = null; private room = 0; private corners: WebGLVertexArrayObject | null = null; private answer: WebGLBuffer | null = null;
  constructor(gl: WebGL2RenderingContext) { this.gl = gl; }
  /** What this card reads; asking also turns the format on. */
  reads(p: Packing): boolean { return !!this.gl.getExtension(p === 'bc7' ? 'EXT_texture_compression_bptc' : 'EXT_texture_compression_rgtc'); }
  private make(u: Use): Made {
    const hit = this.programs.get(u); if (hit) return hit;
    const gl = this.gl, program = gl.createProgram()!, notes: WebGLShader[] = [];
    for (const [type, text] of [[gl.VERTEX_SHADER, '#version 300 es\nvoid main() { gl_Position = vec4( gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0 ); }'], [gl.FRAGMENT_SHADER, TEXT[u]]] as const) {
      const s = gl.createShader(type)!; gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s); notes.push(s);
    }
    gl.linkProgram(program); const made = { program, notes, checked: false, at: {} }; this.programs.set(u, made); return made;
  }
  /** Has the programs built, beside the page where the browser can; true once they are there. Throws when one cannot be built. */
  ready(uses: readonly Use[] = ['bc7', 'measure', 'add']): boolean {
    const all = uses.map((u) => this.make(u)), beside = this.gl.getExtension('KHR_parallel_shader_compile');
    if (beside && !all.every((m) => m.checked || this.gl.getProgramParameter(m.program, beside.COMPLETION_STATUS_KHR))) return false;
    for (const u of uses) this.use(u); return true;
  }
  private use(u: Use): Made {
    const gl = this.gl, m = this.make(u);
    if (!m.checked) {
      if (!gl.getProgramParameter(m.program, gl.LINK_STATUS)) throw new Error(`${u} shader: ` + m.notes.map((s) => gl.getShaderInfoLog(s) ?? '').join(' '));
      m.checked = true; for (const s of m.notes) gl.deleteShader(s);
      for (const n of ['from', 'packed', 'level', 'shown', 'span']) m.at[n] = gl.getUniformLocation(m.program, n);
      gl.useProgram(m.program); gl.uniform1i(m.at.from, 0); if (u === 'measure') gl.uniform1i(m.at.packed, 1);
    }
    gl.useProgram(m.program); return m;
  }
  /** Drawing whole numbers into target `n`, which has room for w x h; nothing else about the card's settings matters. */
  private into(n: number, w: number, h: number): void {
    const gl = this.gl; let t = this.targets[n];
    if (!t || t.w < w || t.h < h) {
      const tw = Math.max(w, t?.w ?? 0), th = Math.max(h, t?.h ?? 0);
      if (t) { gl.deleteTexture(t.texture); gl.deleteFramebuffer(t.frame); }
      const texture = gl.createTexture()!, frame = gl.createFramebuffer()!;
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, texture); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32UI, tw, th);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      t = this.targets[n] = { texture, frame, w: tw, h: th };
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.frame); gl.bindVertexArray(this.corners ??= gl.createVertexArray());
    for (const x of [gl.DEPTH_TEST, gl.STENCIL_TEST, gl.SCISSOR_TEST, gl.CULL_FACE, gl.BLEND, gl.RASTERIZER_DISCARD, gl.SAMPLE_ALPHA_TO_COVERAGE]) gl.disable(x);
    gl.colorMask(true, true, true, true); gl.pixelStorei(gl.PACK_ALIGNMENT, 4); gl.pixelStorei(gl.PACK_ROW_LENGTH, 0); gl.pixelStorei(gl.PACK_SKIP_PIXELS, 0); gl.pixelStorei(gl.PACK_SKIP_ROWS, 0);
    gl.bindSampler(0, null); gl.bindSampler(1, null); gl.viewport(0, 0, w, h);
  }
  private leave(): void {
    const gl = this.gl; gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, null); gl.disable(gl.SCISSOR_TEST);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, null); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, null); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.bindVertexArray(null);
  }
  /** Packs a picture in parts of about `most()` blocks; between two parts the page may draw. One picture at a time.
   *  Gives true after a part of the full size. */
  *parts(p: Packing, { from, to, w, h, levels, shown }: Task, most = () => Infinity): Generator<boolean> {
    const gl = this.gl, across = (n: number, i: number) => Math.ceil(Math.max(1, n >> i) / 4), bytes = (i: number) => across(w, i) * across(h, i) * 16;
    const starts: number[] = []; let all = 0; for (let i = 0; i < levels; i++) { starts.push(all); all += bytes(i); }
    const format = PACKED_FORMAT[p][shown ? 'shown' : 'plain']; let left = most(), used = false;
    for (let i = 0; i < levels; i++) {
      const bw = across(w, i), bh = across(h, i);
      for (let y = 0; y < bh;) {
        if (used && left < bw) { yield true; left = most(); } used = true;
        const rows = Math.min(bh - y, Math.max(1, Math.floor(left / bw))), m = this.use(p); this.into(0, across(w, 0), across(h, 0));
        gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.buffer ??= gl.createBuffer()); if (this.room < all) { gl.bufferData(gl.PIXEL_PACK_BUFFER, all, gl.STREAM_COPY); this.room = all; }
        gl.uniform1i(m.at.shown, shown ? 1 : 0); gl.uniform1i(m.at.level, i); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, from);
        gl.viewport(0, 0, bw, bh); gl.enable(gl.SCISSOR_TEST); gl.scissor(0, y, bw, rows); gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.readPixels(0, y, bw, rows, gl.RGBA_INTEGER, gl.UNSIGNED_INT, starts[i] + y * bw * 16);
        this.leave(); y += rows; left -= rows * bw;
      }
    }
    yield false;
    gl.activeTexture(gl.TEXTURE0); gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, this.buffer); gl.bindTexture(gl.TEXTURE_2D, to);
    for (let i = 0; i < levels; i++) gl.compressedTexSubImage2D(gl.TEXTURE_2D, i, 0, 0, Math.max(1, w >> i), Math.max(1, h >> i), format, bytes(i), starts[i]);
    this.leave();
  }
  pack(p: Packing, task: Task): void { for (const _ of this.parts(p, task)) { /* all at once */ } }
  /** The card compares the packed picture with the plain one. The answer (a few numbers) is taken with `closeness`, once the card
   *  says that it is through (fenceSync): asked for sooner, the page would wait for it. */
  *measure({ from, to, w, h, levels, shown }: Task, most = () => Infinity): Generator<boolean> {
    const gl = this.gl, across = (n: number, i: number) => Math.ceil(Math.max(1, n >> i) / 4); let left = most(), used = false;
    for (let i = 0; i < Math.min(levels, MEASURED); i++) {
      const bw = across(w, i), bh = across(h, i), mw = Math.ceil(bw / 16), mh = Math.ceil(bh / 16);
      if (used && left < bw * bh) { yield false; left = most(); } used = true; left -= bw * bh;
      const m = this.use('measure'); this.into(0, bw, bh); gl.uniform1i(m.at.level, i); gl.uniform1i(m.at.shown, shown ? 1 : 0);
      gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, to); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, from); gl.drawArrays(gl.TRIANGLES, 0, 3);
      const a = this.use('add'); this.into(1, 16, 16); gl.viewport(0, 0, mw, mh); gl.uniform4i(a.at.span, bw, bh, 0, 0); gl.bindTexture(gl.TEXTURE_2D, this.targets[0].texture); gl.drawArrays(gl.TRIANGLES, 0, 3);
      this.into(2, MEASURED, 1); gl.viewport(i, 0, 1, 1); gl.uniform4i(a.at.span, mw, mh, i, 0); gl.bindTexture(gl.TEXTURE_2D, this.targets[1].texture); gl.drawArrays(gl.TRIANGLES, 0, 3);
      this.leave();
    }
    this.into(2, MEASURED, 1); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.answer ??= gl.createBuffer()); gl.bufferData(gl.PIXEL_PACK_BUFFER, MEASURED * 16, gl.STREAM_READ);
    gl.readPixels(0, 0, MEASURED, 1, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 0); this.leave();
  }
  closeness({ w, h, levels }: Task): Closeness[] {
    const gl = this.gl, got = new Uint32Array(MEASURED * 4); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.answer); gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, got); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
    return Array.from({ length: Math.min(levels, MEASURED) }, (_, i) => {
      const n = Math.ceil(Math.max(1, w >> i) / 4) * Math.ceil(Math.max(1, h >> i) / 4), [sum, far, most, alpha] = got.subarray(i * 4, i * 4 + 4);
      return { dB: dBOf(sum, n * 48), far: far / n, worst: dBOf(most, 48), alpha: dBOf(alpha, n * 16) };
    });
  }
  dispose(): void {
    const gl = this.gl; for (const { program } of this.programs.values()) gl.deleteProgram(program); this.programs.clear();
    for (const t of this.targets) { gl.deleteTexture(t.texture); gl.deleteFramebuffer(t.frame); } this.targets = [];
    gl.deleteBuffer(this.buffer); gl.deleteBuffer(this.answer); this.buffer = this.answer = null; this.room = 0; gl.deleteVertexArray(this.corners); this.corners = null;
  }
}
