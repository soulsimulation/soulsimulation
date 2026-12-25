// A picture that lies on the graphics card as plain points is packed there, by the card itself, into a format it reads
// packed (#10595): a quarter of the memory at the same size, no other download. For each 4 x 4 points a fragment shader
// works out the 16 bytes of the block and draws them as one point of whole numbers (RGBA32UI); that drawing is copied
// into a buffer on the card and taken from there as the packed picture. Nothing is read back by the page.
//   bc7: colour, roughness and the like. Mode 6 only: one line through the block's colours (ends of 7 bits and one shared
//        last bit), 16 steps on it. Good for whatever is one line in 4 x 4 points, poor for fine writing in several
//        colours, so somebody measures first.
//   bc5: directions (normal maps): x and y apart, 8 steps each; three works out z for this format.
// Raw WebGL2, no imports: tools/look-proof/packed/proof.mjs runs the same file in an empty page.
// Uploads from a buffer: https://registry.khronos.org/webgl/specs/latest/2.0/ (compressedTexSubImage2D with an offset);
// sizes must be multiples of 4: https://registry.khronos.org/webgl/extensions/EXT_texture_compression_bptc/

export type Packing = 'bc7' | 'bc5';
/** Card formats: plain and for shown (sRGB) colours. */
export const PACKED_FORMAT = { bc7: { plain: 0x8E8C, shown: 0x8E8D }, bc5: { plain: 0x8DBD, shown: 0x8DBD } } as const;
export const levelsOf = (w: number, h: number) => 1 + Math.floor(Math.log2(Math.max(w, h)));

const HEAD = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D from; uniform int level; uniform bool shown; out uvec4 block;
// the numbers the file holds (0 to 255), also where the card hands out linear light
vec4 point( int i ) {
	vec4 c = texelFetch( from, min( ivec2( gl_FragCoord.xy ) * 4 + ivec2( i & 3, i >> 2 ), textureSize( from, level ) - 1 ), level );
	if ( shown ) c.rgb = mix( c.rgb * 12.92, 1.055 * pow( max( c.rgb, vec3( 0.0031308 ) ), vec3( 1.0 / 2.4 ) ) - 0.055, step( 0.0031308, c.rgb ) );
	return round( c * 255.0 );
}`;
const BC7 = HEAD + `
vec4 p[ 16 ]; uint at[ 16 ];
const float W[ 16 ] = float[]( 0., 4., 9., 13., 17., 21., 26., 30., 34., 38., 43., 47., 51., 55., 60., 64. );
// the nearest end a block can hold: 7 bits a channel, and one last bit for all four
vec4 end( vec4 e ) {
	e = clamp( e, 0.0, 255.0 );
	vec4 a = clamp( round( e * 0.5 ), 0.0, 127.0 ) * 2.0, b = clamp( round( ( e - 1.0 ) * 0.5 ), 0.0, 127.0 ) * 2.0 + 1.0;
	return dot( a - e, a - e ) <= dot( b - e, b - e ) ? a : b;
}
void main() {
	vec4 mean = vec4( 0.0 );
	for ( int i = 0; i < 16; i ++ ) { p[ i ] = point( i ); mean += p[ i ]; }
	mean /= 16.0;
	mat4 c = mat4( 0.0 );
	for ( int i = 0; i < 16; i ++ ) { vec4 d = p[ i ] - mean; c += outerProduct( d, d ); }
	// the line along which the block's colours differ most, from the column that has most of it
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
	block = uvec4( 64u | u7.r << 7 | w7.r << 14 | u7.g << 21 | w7.g << 28, w7.g >> 4 | u7.b << 3 | w7.b << 10 | u7.a << 17 | w7.a << 24 | u.r << 31, ( w.r & 1u ) | at[ 0 ] << 1, 0u );
	for ( int i = 1; i < 8; i ++ ) block.z |= at[ i ] << ( 4 * i );
	for ( int i = 8; i < 16; i ++ ) block.w |= at[ i ] << ( 4 * ( i - 8 ) );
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

/** One per card. Leaves the card's settings changed: with three, renderer.resetState() afterwards, and never while it draws. */
export class CardPacker {
  private gl: WebGL2RenderingContext;
  private programs = new Map<Packing, { program: WebGLProgram; level: WebGLUniformLocation | null; shown: WebGLUniformLocation | null }>();
  private target: { texture: WebGLTexture; frame: WebGLFramebuffer; w: number; h: number } | null = null;
  private buffer: WebGLBuffer | null = null; private room = 0; private corners: WebGLVertexArrayObject | null = null;
  constructor(gl: WebGL2RenderingContext) { this.gl = gl; }
  /** What this card reads; asking also turns the format on. */
  reads(p: Packing): boolean { return !!this.gl.getExtension(p === 'bc7' ? 'EXT_texture_compression_bptc' : 'EXT_texture_compression_rgtc'); }
  private programOf(p: Packing) {
    const hit = this.programs.get(p); if (hit) return hit;
    const gl = this.gl, program = gl.createProgram()!, notes: string[] = [];
    for (const [type, text] of [[gl.VERTEX_SHADER, '#version 300 es\nvoid main() { gl_Position = vec4( gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0 ); }'], [gl.FRAGMENT_SHADER, p === 'bc7' ? BC7 : BC5]] as const) {
      const s = gl.createShader(type)!; gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) notes.push(gl.getShaderInfoLog(s) ?? '');
      gl.deleteShader(s);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) { gl.deleteProgram(program); throw new Error('packing shader: ' + notes.join(' ')); }
    gl.useProgram(program); gl.uniform1i(gl.getUniformLocation(program, 'from'), 0);
    const made = { program, level: gl.getUniformLocation(program, 'level'), shown: gl.getUniformLocation(program, 'shown') };
    this.programs.set(p, made); return made;
  }
  /** `from`: complete with all its smaller steps. `to`: made with texStorage2D in the packed format, with `levels` steps. */
  pack(p: Packing, from: WebGLTexture, to: WebGLTexture, w: number, h: number, levels: number, shown: boolean): void {
    const gl = this.gl, use = this.programOf(p), blocks = (n: number, i: number) => Math.ceil(Math.max(1, n >> i) / 4), bytes = (i: number) => blocks(w, i) * blocks(h, i) * 16;
    let all = 0; for (let i = 0; i < levels; i++) all += bytes(i);
    if (!this.target || this.target.w < blocks(w, 0) || this.target.h < blocks(h, 0)) {
      const tw = Math.max(blocks(w, 0), this.target?.w ?? 0), th = Math.max(blocks(h, 0), this.target?.h ?? 0);
      if (this.target) { gl.deleteTexture(this.target.texture); gl.deleteFramebuffer(this.target.frame); }
      const texture = gl.createTexture()!, frame = gl.createFramebuffer()!;
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, texture); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32UI, tw, th);
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      this.target = { texture, frame, w: tw, h: th };
    }
    this.buffer ??= gl.createBuffer(); this.corners ??= gl.createVertexArray();
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.buffer);
    if (this.room < all) { gl.bufferData(gl.PIXEL_PACK_BUFFER, all, gl.STREAM_COPY); this.room = all; }
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.target.frame); gl.bindVertexArray(this.corners); gl.useProgram(use.program); gl.uniform1i(use.shown, shown ? 1 : 0);
    for (const x of [gl.DEPTH_TEST, gl.STENCIL_TEST, gl.SCISSOR_TEST, gl.CULL_FACE, gl.BLEND, gl.RASTERIZER_DISCARD, gl.SAMPLE_ALPHA_TO_COVERAGE]) gl.disable(x);
    gl.colorMask(true, true, true, true); gl.pixelStorei(gl.PACK_ALIGNMENT, 4); gl.pixelStorei(gl.PACK_ROW_LENGTH, 0);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, from); gl.bindSampler(0, null);
    let at = 0;
    for (let i = 0; i < levels; i++) {
      gl.viewport(0, 0, blocks(w, i), blocks(h, i)); gl.uniform1i(use.level, i); gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.readPixels(0, 0, blocks(w, i), blocks(h, i), gl.RGBA_INTEGER, gl.UNSIGNED_INT, at); at += bytes(i);
    }
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, this.buffer); gl.bindTexture(gl.TEXTURE_2D, to);
    at = 0; const format = PACKED_FORMAT[p][shown ? 'shown' : 'plain'];
    for (let i = 0; i < levels; i++) { gl.compressedTexSubImage2D(gl.TEXTURE_2D, i, 0, 0, Math.max(1, w >> i), Math.max(1, h >> i), format, bytes(i), at); at += bytes(i); }
    gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, null); gl.bindTexture(gl.TEXTURE_2D, null); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.bindVertexArray(null);
  }
  dispose(): void {
    const gl = this.gl; for (const { program } of this.programs.values()) gl.deleteProgram(program); this.programs.clear();
    if (this.target) { gl.deleteTexture(this.target.texture); gl.deleteFramebuffer(this.target.frame); this.target = null; }
    gl.deleteBuffer(this.buffer); this.buffer = null; this.room = 0; gl.deleteVertexArray(this.corners); this.corners = null;
  }
}
