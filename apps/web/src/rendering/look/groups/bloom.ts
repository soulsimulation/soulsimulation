// #9616: what the lens does with a light it looks at: a soft, wide glow round lamps and round the sun's and the lamps'
// mirror images on glaze and glass. Chosen by what a pixel shows, not by how bright it is: opaque materials say how much
// light they give off or mirror beyond white, see-through bodies that they are lamps or panes. Sand, white walls, sky and
// labels say nothing, so they never glow. Three blurs, each four times as wide as the one before, from a few
// pixels to a tenth of the picture, in four passes: a pass costs more than the pixels in it.
import * as THREE from 'three';
import { isFilm } from '../glass-film.ts';
import { insertShaderText } from '../material-hooks.ts';
import { alphaFree, solid } from '../own-alpha.ts';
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
  brightest: 40,
  /** How bright a round glass body's glowing middle is at full night, in times white: the screen's colour cannot say. 0 by day. */
  lamps: 6,
  /** The same for what panes mirror, where it is about white or brighter. */
  panes: 12,
  /** How much of the drawn halos (halos.ts) stays while bloom runs, 0 to 1: the two do the same thing twice. */
  halos: 0,
  /** Share of the glow that stays within a few pixels of the light. Much of it makes a lamp's core a larger white disc. */
  close: 0.06,
  /** Of the rest, the share of the widest ring against the middle one: higher is softer, and nearer to a veil. */
  wide: 0.6,
  /** How bright on screen a pixel must be for its light to count in full, in times white; from 0.4 of this it counts at all.
   *  By day high: a clear pane over bright sand must not glow, only what it mirrors. */
  knee: 1.2,
  /** The same at full night. Low, it takes in a lamp's coloured edge with its white middle: the glow has the lamp's own colour. */
  kneeNight: 0.5,
  /** Draw the scene in half-float even when no pass asks for it: for comparing the two. */
  halfFloat: false,
};
const on = ({ bloom: k }: LookRecord, tier: LookTier) => tier === 'full' && k.strength > 0;

const says = { value: new THREE.Vector2(1, 40) }, knee = { value: 1.2 };
registerLookPatch({
  id: 'bloom-light', order: 995, uniforms: { uBloomSays: says },
  applies: (m, _object, record, tier) => on(record, tier) && (['isMeshStandardMaterial', 'isMeshLambertMaterial', 'isMeshPhongMaterial'] as const).some((k) => k in m)
    && solid(m) && !((m as THREE.MeshPhysicalMaterial).transmission > 0),
  patch: (shader, { material }) => {
    shader.uniforms.uBloomFree = alphaFree(material);
    if (!insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform vec2 uBloomSays; uniform float uBloomFree; float bloomLight = 0.0;')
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
	bloomLight = uBloomFree * clamp( bloomLight - uBloomSays.x, 0.0, uBloomSays.y );
}`)) return false;
    endWith(shader, 'bloomDrawn', 'gl_FragColor.a += bloomLight;');
  },
});
// A film's alpha is its cover, and most of that is the light it shows. Blending it into alpha a constant times makes that
// constant its brightness, thinned by the cover; the colour is blended as before, also where a body has a blend of its own.
const films = { orbs: new Set<THREE.Material>(), glass: new Set<THREE.Material>() };
for (const group of ['orbs', 'glass'] as const) registerLookPatch({
  id: `bloom-${group}`, order: 996,
  applies: (m, object, record, tier) => on(record, tier) && isFilm(group, m, object, record),
  enter: (m) => {
    const { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha } = m;
    if (blending !== THREE.CustomBlending) Object.assign(m, { blending: THREE.CustomBlending, blendEquation: THREE.AddEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor });
    Object.assign(m, { blendSrcAlpha: THREE.ConstantAlphaFactor, blendDstAlpha: THREE.OneMinusSrcAlphaFactor, blendAlpha: 1 });
    films[group].add(m);
    return () => { films[group].delete(m); Object.assign(m, { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha }); };
  },
});
registerLookFrame({ id: 'bloom', frame: ({ record: { bloom: k }, night }) => {
  const dark = Math.min(1, Math.max(0, night || 0)); knee.value = k.knee + (k.kneeNight - k.knee) * dark;
  says.value.set(k.from, k.brightest);
  for (const m of films.orbs) m.blendAlpha = 1 + k.lamps * dark;
  for (const m of films.glass) m.blendAlpha = 1 + k.panes;
} });

/** Light without alpha in four bytes a pixel. */
const SMALL: THREE.RenderTargetOptions = { format: THREE.RGBFormat, type: THREE.UnsignedInt101111Type };
// Sixteen pixels to one, a plain mean: a light is as strong wherever it falls on the grid. (Counting bright pixels less, the
// usual cure for sparkles, made a lamp's glow jump as the camera moved by two centimetres.) Sparkles are held by `brightest`.
const BRIGHT = /* glsl */`
uniform float uKnee;
void main() {
	ivec2 first = ivec2( gl_FragCoord.xy ) * 4, last = ivec2( uLookSize ) - 1; vec3 sum = vec3( 0.0 );
	for ( int i = 0; i < 16; i ++ ) {
		vec4 drawn = texelFetch( tLookColour, min( first + ivec2( i & 3, i >> 2 ), last ), 0 ); float says = drawn.a - 1.0;
		if ( ! ( says > 0.004 ) ) continue;
		vec3 light = lookToLight( drawn.rgb ) * uLookExposure; float most = max( light.r, max( light.g, light.b ) );
		sum += light * smoothstep( 0.4 * uKnee, uKnee, most ) * min( says, 1000.0 ) / max( most, 1e-3 ); // its hue, as bright as it says
	}
	gl_FragColor = vec4( sum / 16.0, 1.0 );
}`;
// Down by four with sixteen reads whose boxes overlap: nothing jumps as a light moves across the grid.
const DOWN = /* glsl */`
uniform sampler2D tFrom; uniform vec2 uStep;
void main() {
	vec3 c = vec3( 0.0 );
	for ( int j = 0; j < 4; j ++ ) for ( int i = 0; i < 4; i ++ ) {
		vec2 at = vec2( i, j ) * 2.0 - 3.0, w = mix( vec2( 0.125 ), vec2( 0.375 ), step( abs( at ), vec2( 2.0 ) ) );
		c += texture2D( tFrom, vUv + at * uStep ).rgb * w.x * w.y;
	}
	gl_FragColor = vec4( c, 1.0 );
}`;
// The three together at the first one's size: that one softened a little, the others enlarged by a cubic, which has no corners.
const JOIN = /* glsl */`
uniform sampler2D tNear, tMid, tFar; uniform vec2 uNear, uMid, uFar; uniform float uClose, uWide, uGain;
vec3 cubic( sampler2D map, vec2 size ) {
	vec2 at = vUv * size - 0.5, base = floor( at ), f = at - base, g = 1.0 - f;
	vec2 w0 = g * g * g / 6.0, w1 = 2.0 / 3.0 - 0.5 * f * f * ( 2.0 - f ), w3 = f * f * f / 6.0, w2 = 1.0 - w0 - w1 - w3, a = w0 + w1, b = w2 + w3;
	vec2 p = ( base - 0.5 + w1 / a ) / size, q = ( base + 1.5 + w3 / b ) / size;
	return ( texture2D( map, p ).rgb * a.x + texture2D( map, vec2( q.x, p.y ) ).rgb * b.x ) * a.y + ( texture2D( map, vec2( p.x, q.y ) ).rgb * a.x + texture2D( map, q ).rgb * b.x ) * b.y;
}
void main() {
	vec2 h = 0.5 / uNear;
	vec3 near = 0.25 * ( texture2D( tNear, vUv - h ).rgb + texture2D( tNear, vUv + h ).rgb + texture2D( tNear, vUv + vec2( h.x, -h.y ) ).rgb + texture2D( tNear, vUv + vec2( -h.x, h.y ) ).rgb );
	gl_FragColor = vec4( mix( mix( cubic( tMid, uMid ), cubic( tFar, uFar ), uWide ), near, uClose ) * uGain, 1.0 );
}`;

type Steps = { bright: THREE.ShaderMaterial; down: THREE.ShaderMaterial; join: THREE.ShaderMaterial };
const running = new WeakMap<THREE.WebGLRenderer, Steps>();

registerLookPass({
  id: 'bloom', order: 900, gives: 'light', enlarge: 'smooth',
  wants: ({ bloom: k }) => k.strength > 0 || k.halfFloat,
  start: ({ renderer, uniforms }: LookPassContext) => {
    const size = () => ({ value: new THREE.Vector2() }), map = () => ({ value: null });
    const made = { bright: passMaterial(BRIGHT, { ...uniforms, uKnee: knee }), down: passMaterial(DOWN, { ...uniforms, tFrom: map(), uStep: size() }),
      join: passMaterial(JOIN, { ...uniforms, tNear: map(), tMid: map(), tFar: map(), uNear: size(), uMid: size(), uFar: size(), uClose: { value: 0 }, uWide: { value: 0 }, uGain: { value: 1 } }) };
    running.set(renderer, made);
    return () => { for (const m of Object.values(made)) m.dispose(); running.delete(renderer); };
  },
  draw: ({ renderer, record: { bloom: k }, uniforms, map, fill }) => {
    const steps = running.get(renderer);
    if (!steps || !(k.strength > 0)) return null;
    const { bright, down, join: { uniforms: u } } = steps, near = map('near', 1 / 4, SMALL), mid = map('mid', 1 / 16, SMALL), far = map('far', 1 / 64, SMALL), to = map('bloom', 1 / 4, SMALL);
    fill(bright, near);
    for (const [from, onto] of [[near, mid], [mid, far]]) { down.uniforms.tFrom.value = from.texture; down.uniforms.uStep.value.set(1 / from.width, 1 / from.height); fill(down, onto); }
    for (const [name, m] of [['Near', near], ['Mid', mid], ['Far', far]] as const) { u[`t${name}`].value = m.texture; u[`u${name}`].value.set(m.width, m.height); }
    u.uClose.value = k.close; u.uWide.value = k.wide; u.uGain.value = k.strength / (uniforms.uLookExposure.value as number); // the units a pass gives its light in
    fill(steps.join, to);
    return to.texture;
  },
});
