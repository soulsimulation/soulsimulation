// #9616: what the lens does with a light it looks at: a soft, wide glow round lamps and round the sun's and the lamps'
// mirror images on glaze and glass. Chosen by what a pixel shows, not by how bright it is: opaque materials say how much
// light they give off or mirror beyond white, see-through bodies that they are lamps or panes. Sand, white walls, sky and
// labels say nothing, so they never glow. Six blurs, each twice as wide as the one before, from a few pixels to a tenth
// of the picture.
import * as THREE from 'three';
import { isFilm } from '../glass-film.ts';
import { insertShaderText } from '../material-hooks.ts';
import { registerLookFrame, registerLookPass, registerLookPatch, type LookPassContext } from '../registry.ts';
import type { LookRecord } from '../record.ts';
import { endWith, passMaterial } from '../scene-passes.ts';
import type { LookTier } from '../tiered.ts';

export const bloom = {
  /** Share of that light that spreads; 0.03 to 0.06 is a clean lens. 0: none, and no pass. */
  strength: 0,
  /** Light given off or mirrored counts from here on, in times white. */
  from: 1,
  /** And no more than this: the sun's mirror image on something smooth is thousands of times white, and would flash. */
  brightest: 600,
  /** How bright a round glass body's glowing middle is at full night, in times white: the screen's colour cannot say. 0 by day. */
  lamps: 70,
  /** The same for what panes mirror, where it is about white or brighter. */
  panes: 20,
  /** Each wider ring's weight against the one within it: higher is wider and softer. */
  wide: 0.7,
  /** Draw the scene in half-float even when no pass asks for it: for comparing the two. */
  halfFloat: false,
};
const on = ({ bloom: k }: LookRecord, tier: LookTier) => tier === 'full' && k.strength > 0;

const says = { value: new THREE.Vector2(1, 600) };
registerLookPatch({
  id: 'bloom-light', order: 995, uniforms: { uBloomSays: says },
  applies: (m, _object, record, tier) => on(record, tier) && (['isMeshStandardMaterial', 'isMeshLambertMaterial', 'isMeshPhongMaterial'] as const).some((k) => k in m)
    && !m.transparent && !m.alphaToCoverage && m.blending === THREE.NormalBlending && !((m as THREE.MeshPhysicalMaterial).transmission > 0),
  patch: (shader) => {
    if (!insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform vec2 uBloomSays; float bloomLight = 0.0;')
      || !insertShaderText(shader, 'fragmentShader', '#include <dithering_fragment>', /* glsl */`{
	vec3 given = reflectedLight.directSpecular + totalEmissiveRadiance;
	#ifdef USE_CLEARCOAT
	given += clearcoatSpecularDirect * material.clearcoat;
	#endif
	bloomLight = dot( given, vec3( 0.2126, 0.7152, 0.0722 ) );
	#ifdef TONE_MAPPING
	bloomLight *= toneMappingExposure;
	#endif
	#ifdef USE_FOG
	bloomLight *= 1.0 - fogFactor;
	#endif
	bloomLight = clamp( bloomLight - uBloomSays.x, 0.0, uBloomSays.y );
}`)) return false;
    endWith(shader, 'bloomDrawn', 'gl_FragColor.a += bloomLight;');
  },
});
// A film's alpha is its cover, and most of that is the light it shows. Blending it into alpha a constant times makes that
// constant its brightness, thinned by the cover; the colour is blended as before.
const films = { orbs: new Set<THREE.Material>(), glass: new Set<THREE.Material>() };
for (const group of ['orbs', 'glass'] as const) registerLookPatch({
  id: `bloom-${group}`, order: 996,
  applies: (m, object, record, tier) => on(record, tier) && isFilm(group, m, object, record),
  enter: (m) => {
    const { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha } = m;
    Object.assign(m, { blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      blendSrcAlpha: THREE.ConstantAlphaFactor, blendDstAlpha: THREE.OneMinusSrcAlphaFactor, blendAlpha: 1 });
    films[group].add(m);
    return () => { films[group].delete(m); Object.assign(m, { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha }); };
  },
});
registerLookFrame({ id: 'bloom', frame: ({ record: { bloom: k }, night }) => {
  says.value.set(k.from, k.brightest);
  for (const m of films.orbs) m.blendAlpha = 1 + k.lamps * Math.min(1, Math.max(0, night || 0));
  for (const m of films.glass) m.blendAlpha = 1 + k.panes;
} });

const LEVELS = 6;
/** Light without alpha in four bytes a pixel. */
const SMALL: THREE.RenderTargetOptions = { format: THREE.RGBFormat, type: THREE.UnsignedInt101111Type };
// Half the size: four pixels to one, each counted less the brighter it is, so that a sparkle one pixel wide does not flash.
const BRIGHT = /* glsl */`
void main() {
	vec2 px = 1.0 / uLookSize; vec4 sum = vec4( 0.0 );
	for ( int j = 0; j < 2; j ++ ) for ( int i = 0; i < 2; i ++ ) {
		vec2 uv = vUv + ( vec2( i, j ) - 0.5 ) * px; float says = texture2D( tLookColour, uv ).a - 1.0;
		if ( ! ( says > 0.004 ) ) { sum.a += 1.0; continue; }
		vec3 light = lookScene( uv ) * uLookExposure; float most = max( light.r, max( light.g, light.b ) );
		light *= smoothstep( 0.5, 1.2, most ) * min( says, 1000.0 ) / max( most, 1e-3 ); // its hue, as bright as it says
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
    const made = { bright: passMaterial(BRIGHT, { ...uniforms }), down: passMaterial(DOWN, { ...uniforms, ...own() }),
      up: passMaterial(UP, { ...uniforms, ...own(), tOver: { value: null }, uWide: { value: 0 }, uGain: { value: 1 } }) };
    running.set(renderer, made);
    return () => { for (const m of Object.values(made)) m.dispose(); running.delete(renderer); };
  },
  draw: ({ renderer, record: { bloom: k }, uniforms, map, fill }) => {
    const steps = running.get(renderer);
    if (!steps || !(k.strength > 0)) return null;
    const { bright, down, up } = steps, levels = Array.from({ length: LEVELS }, (_, i) => map(`down ${i}`, 0.5 ** (i + 1), SMALL));
    fill(bright, levels[0]);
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
