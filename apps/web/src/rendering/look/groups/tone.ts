// #9593: the tone curve and its exposure. The sky dome is not tone mapped and fog is mixed in after the curve, so
// neither changes with it; land beyond the ground, drawn by a shader of its own, takes the ground's curve.
import type * as THREE from 'three';
import { lookExposure } from '../../WorldLook.ts';
import { insertShaderText } from '../material-hooks.ts';
import type { LookRecord } from '../record.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';

export type ToneCurve = 'page' | 'neutral' | 'agx';
export const tone = {
  /** How light becomes screen colour. 'page': the page's own, per channel, straight below 0.8. 'neutral': Khronos PBR
   *  Neutral, which keeps a surface's own colour and pales only what is very bright. 'agx': softer, less saturated. */
  curve: 'page' as ToneCurve,
  /** Times the page's own exposure, by day. Curves differ in how bright they show a middle grey: this evens it out. */
  exposure: 1,
  /** The same at night. The page's own rise at night stays underneath. */
  nightExposure: 1,
  /** Takes off up to this much of the light every colour channel shares (linear, 0 to about 0.1): dark parts get deeper
   *  and colours fuller. Neutral has 0.04 of it built in. */
  veil: 0,
};

/** The page's exposure under the look, and what the look last wrote: any other number there is the page's. */
type Held = { page: number; written: number | null };
const held = new WeakMap<THREE.WebGLRenderer, Held>();
const readPage = (renderer: THREE.WebGLRenderer, h: Held) => { if (renderer.toneMappingExposure !== h.written) h.page = renderer.toneMappingExposure; };
const veil = { value: 0 }, night = { value: 0 };

registerLookFrame({
  id: 'tone',
  start: ({ renderer }) => {
    const h: Held = { page: renderer.toneMappingExposure, written: null };
    held.set(renderer, h);
    return () => { readPage(renderer, h); renderer.toneMappingExposure = h.page; held.delete(renderer); };
  },
  frame: ({ renderer, daylight, changed, record: { tone: k } }) => {
    const h = held.get(renderer)!, day = lookExposure(daylight, 0);
    if (changed) veil.value = k.veil;
    night.value = 1 - day;
    readPage(renderer, h);
    renderer.toneMappingExposure = h.written = h.page * (k.nightExposure + (k.exposure - k.nightExposure) * day);
  },
});

/* The curve is set in each material's own text, not as renderer.toneMapping: the page's setting is never touched, and far
 * land can take the same curve as the ground. All of three's curves are in every tone mapped program already. */
const CURVES: Partial<Record<ToneCurve, string>> = { neutral: 'NeutralToneMapping', agx: 'AgXToneMapping' };
const VEIL = /* glsl */`{ // the toe of Khronos PBR Neutral, by any amount
		float toneLeast = max( min( gl_FragColor.r, min( gl_FragColor.g, gl_FragColor.b ) ) * toneMappingExposure, 0.0 );
		gl_FragColor.rgb -= ( toneLeast < 2.0 * uToneVeil ? toneLeast - toneLeast * toneLeast / ( 4.0 * uToneVeil ) : uToneVeil ) / toneMappingExposure;
	}`;
/** A person's surface says in its own text what it is, 1 for skin (human-presets/finish.ts). */
const SKIN = 'edenHumanRole';
/** What Neutral takes off all three colours for the `least` of them, and, for the least that is left, what it took. */
export const TOE_GLSL = 'least < 0.08 ? least - 6.25 * least * least : 0.04', TOOK_GLSL = 'least < 0.04 ? 0.4 * sqrt( least ) - least : 0.04';
/** Neutral takes the least of the three colours off all of them, nearly all of it in the dark. Skin loses its blue that way, and by night
 *  the page then holds it for lamplit and leaves it orange where it greys all else (atmosphere/grade.ts). On skin the same brightness goes
 *  and no colour; what the curve will take is laid on before it. How far is asked of the light on the skin, not of its colour: not at all
 *  by day, nor where a lamp or a fire reaches it (warm light), nor where it is well lit. */
export const SKIN_KEEPS = 'uToneNight * smoothstep( 0.42, 0.68, lit.b / max( lit.r, 1e-4 ) ) * ( 1.0 - smoothstep( 0.35, 0.8, dot( full, luma ) / max( dot( diffuseColor.rgb, luma ), 1e-4 ) ) )';
const TRUE_SKIN = /* glsl */`{
		const vec3 luma = vec3( 0.2126, 0.7152, 0.0722 );
		if ( uToneNight > 0.0 && ${SKIN} < 1.5 ) {
			vec3 full = max( gl_FragColor.rgb * toneMappingExposure, vec3( 0.0 ) ), lit = full / max( diffuseColor.rgb, vec3( 1e-3 ) );
			float least = min( full.r, min( full.g, full.b ) ), toe = ${TOE_GLSL};
			full = mix( full - toe, full * ( 1.0 - toe / max( dot( full, luma ), 1e-4 ) ), ${SKIN_KEEPS} );
			least = max( 0.0, min( full.r, min( full.g, full.b ) ) );
			gl_FragColor.rgb = ( full + ( ${TOOK_GLSL} ) ) / toneMappingExposure;
		}
	}`;
/** The red that comes through skin where the sun just grazes it is drawn as strong whatever grazes it: moonlight made an arm glow orange.
 *  By night, in light that is not warm, the same brightness comes through in moonlit skin's own near grey. */
export const SKIN_GLOW = 'reflectedLight.directDiffuse+=diffuseColor.rgb*vec3(.15,.05,.02)*term;', MOON_GLOW = 'vec3( 0.086, 0.065, 0.06 )', GLOW_TURNS = 'uToneNight * smoothstep( 0.42, 0.68, lit.b / max( lit.r, 1e-4 ) )';
const TRUE_GLOW = `{
		vec3 lit = ( reflectedLight.directDiffuse + reflectedLight.indirectDiffuse ) / max( diffuseColor.rgb, vec3( 1e-3 ) );
		reflectedLight.directDiffuse += diffuseColor.rgb * mix( vec3( 0.15, 0.05, 0.02 ), ${MOON_GLOW}, ${GLOW_TURNS} ) * term;
	}`;
const CHUNK = '#include <tonemapping_fragment>', ENCODE = '#include <colorspace_fragment>';
const asks = ({ tone: k }: LookRecord) => [CURVES[k.curve] ?? '', k.veil > 0 ? 'veil' : ''];
/** Where the curve goes in a material's text: three's own place; in a hand-written shader that stands in the scene's fog
 *  but has no curve (far land), before its display encoding, or it would part from the ground it continues. */
function place(material: THREE.Material): string | null {
  const own = material as THREE.ShaderMaterial;
  if (!material.toneMapped) return null;
  if (!own.isShaderMaterial || own.fragmentShader.includes(CHUNK)) return CHUNK;
  return own.fog && !own.transparent && own.fragmentShader.includes(ENCODE) ? ENCODE : null;
}
registerLookPatch({
  id: 'tone', order: 900, uniforms: { uToneVeil: veil, uToneNight: night }, // last: what the others add goes through the same curve
  variant: (record) => asks(record).join('+'),
  applies: (material, _object, record) => asks(record).some(Boolean) && place(material) !== null,
  patch: (shader, { material, record }) => {
    const [curve, veiled] = asks(record), at = place(material)!, skin = record.tone.curve === 'neutral' && shader.fragmentShader.includes(SKIN), before = [veiled && VEIL, skin && TRUE_SKIN].filter(Boolean).join('\n');
    const text = at === CHUNK ? curve && `#define toneMapping ${curve}` : `gl_FragColor.rgb = ${curve || 'toneMapping'}( gl_FragColor.rgb );`;
    if (!insertShaderText(shader, 'fragmentShader', at, `#ifdef TONE_MAPPING\n${before}\n${text}\n#endif`, 'before')) return false;
    if (curve && at === CHUNK) insertShaderText(shader, 'fragmentShader', CHUNK, '#undef toneMapping');
    if (veiled) shader.fragmentShader = `uniform float uToneVeil;\n${shader.fragmentShader}`;
    if (skin) shader.fragmentShader = `uniform float uToneNight;\n${shader.fragmentShader.replace(SKIN_GLOW, TRUE_GLOW)}`;
  },
});
