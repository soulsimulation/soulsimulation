// #9616: the scene in half-float, and what the lens does with what is brighter than white: a soft, wide light round
// lamps, sun glints and wet glaze. Six blurs, each twice as wide as the
// one before, from a few pixels to a tenth of the picture.
import * as THREE from 'three';
import { registerLookPass, type LookPassContext } from '../registry.ts';
import { passMaterial } from '../scene-passes.ts';

export const bloom = {
  /** Share of the light above white that spreads; 0.03 to 0.06 is a clean lens. 0: none, and no pass. */
  strength: 0,
  /** Where it starts and where it counts in full, in times white, by brightness (not by one strong colour). */
  from: 1.1,
  full: 2.4,
  /** The screen's colour cannot say how much brighter than white a lamp is; this is what the brightest it knows stands for. */
  brightest: 14,
  /** Each wider ring's weight against the one within it: higher is wider and softer. */
  wide: 0.75,
  /** Draw the scene in half-float even when no pass asks for it: for comparing the two. */
  halfFloat: false,
};

const LEVELS = 6;
/** Light without alpha in four bytes a pixel. */
const SMALL: THREE.RenderTargetOptions = { format: THREE.RGBFormat, type: THREE.UnsignedInt101111Type };
// Half the size: four pixels to one, each counted less the brighter it is, so that a sparkle one pixel wide does not flash.
const BRIGHT = /* glsl */`
uniform vec4 uBloom; // from, full, brightest, and the shown colour below which nothing can reach the first
void main() {
	vec2 px = 1.0 / uLookSize; vec4 sum = vec4( 0.0 );
	for ( int j = 0; j < 2; j ++ ) for ( int i = 0; i < 2; i ++ ) {
		vec3 shown = lookShown( vUv + ( vec2( i, j ) - 0.5 ) * px ).rgb;
		if ( max( shown.r, max( shown.g, shown.b ) ) < uBloom.w ) { sum.a += 1.0; continue; }
		vec3 light = lookToLight( shown ) * uLookExposure;
		float bright = dot( light, vec3( 0.2126, 0.7152, 0.0722 ) ), t = clamp( ( bright - uBloom.x ) / ( uBloom.y - uBloom.x ), 0.0, 1.0 );
		light *= t * t * mix( 1.0, uBloom.z / max( bright, 1e-3 ), t * t );
		float w = 1.0 / ( 1.0 + dot( light, vec3( 0.2126, 0.7152, 0.0722 ) ) );
		sum += vec4( light, 1.0 ) * w;
	}
	gl_FragColor = vec4( sum.rgb / sum.a, 1.0 );
}`;
// Down by two with thirteen reads in five overlapping boxes: nothing jumps as a light moves across the grid.
const DOWN = /* glsl */`
uniform sampler2D tFrom; uniform vec2 uStep;
vec3 at( float x, float y ) { return texture2D( tFrom, vUv + vec2( x, y ) * uStep ).rgb; }
void main() {
	vec3 c = at( 0.0, 0.0 ) * 0.125;
	c += ( at( -2.0, -2.0 ) + at( 2.0, -2.0 ) + at( -2.0, 2.0 ) + at( 2.0, 2.0 ) ) * 0.03125;
	c += ( at( 0.0, -2.0 ) + at( -2.0, 0.0 ) + at( 2.0, 0.0 ) + at( 0.0, 2.0 ) ) * 0.0625;
	c += ( at( -1.0, -1.0 ) + at( 1.0, -1.0 ) + at( -1.0, 1.0 ) + at( 1.0, 1.0 ) ) * 0.125;
	gl_FragColor = vec4( c, 1.0 );
}`;
// Up by two with a tent, laid over the level that is there.
const UP = /* glsl */`
uniform sampler2D tFrom, tOver; uniform vec2 uStep; uniform float uWide, uGain;
vec3 at( float x, float y ) { return texture2D( tFrom, vUv + vec2( x, y ) * uStep ).rgb; }
void main() {
	vec3 c = at( 0.0, 0.0 ) * 4.0 + ( at( -1.0, 0.0 ) + at( 1.0, 0.0 ) + at( 0.0, -1.0 ) + at( 0.0, 1.0 ) ) * 2.0 + at( -1.0, -1.0 ) + at( 1.0, -1.0 ) + at( -1.0, 1.0 ) + at( 1.0, 1.0 );
	gl_FragColor = vec4( mix( texture2D( tOver, vUv ).rgb, c / 16.0, uWide ) * uGain, 1.0 );
}`;

type Steps = { bright: THREE.ShaderMaterial; down: THREE.ShaderMaterial; up: THREE.ShaderMaterial };
const running = new WeakMap<THREE.WebGLRenderer, Steps>();
const between = (from: THREE.WebGLRenderTarget) => new THREE.Vector2(1 / from.width, 1 / from.height);

registerLookPass({
  id: 'bloom', order: 900, gives: 'light', enlarge: 'smooth',
  wants: ({ bloom: k }) => k.strength > 0 || k.halfFloat,
  start: ({ renderer, uniforms }: LookPassContext) => {
    const own = () => ({ tFrom: { value: null }, uStep: { value: new THREE.Vector2() } });
    const made = { bright: passMaterial(BRIGHT, { ...uniforms, uBloom: { value: new THREE.Vector4() } }), down: passMaterial(DOWN, { ...uniforms, ...own() }),
      up: passMaterial(UP, { ...uniforms, ...own(), tOver: { value: null }, uWide: { value: 0 }, uGain: { value: 1 } }) };
    running.set(renderer, made);
    return () => { for (const m of Object.values(made)) m.dispose(); running.delete(renderer); };
  },
  draw: ({ renderer, record: { bloom: k }, uniforms, map, fill }) => {
    const steps = running.get(renderer);
    if (!steps || !(k.strength > 0)) return null;
    const { bright, down, up } = steps, levels = Array.from({ length: LEVELS }, (_, i) => map(`down ${i}`, 0.5 ** (i + 1), SMALL));
    (bright.uniforms.uBloom.value as THREE.Vector4).set(k.from, k.full, k.brightest, k.from >= 1 ? 0.85 : 0); fill(bright, levels[0]);
    for (let i = 1; i < LEVELS; i++) { down.uniforms.tFrom.value = levels[i - 1].texture; down.uniforms.uStep.value = between(levels[i - 1]); fill(down, levels[i]); }
    let from = levels[LEVELS - 1];
    for (let i = LEVELS - 2; i > 0; i--) { // up to a quarter of the size: the tightest blur is too small to miss
      const to = map(`up ${i}`, 0.5 ** (i + 1), SMALL);
      Object.assign(up.uniforms.tFrom, { value: from.texture }); up.uniforms.tOver.value = levels[i].texture; up.uniforms.uStep.value = between(from); up.uniforms.uWide.value = k.wide;
      up.uniforms.uGain.value = i > 1 ? 1 : k.strength / (uniforms.uLookExposure.value as number); // the units a pass gives its light in
      fill(up, to); from = to;
    }
    return from.texture;
  },
});
