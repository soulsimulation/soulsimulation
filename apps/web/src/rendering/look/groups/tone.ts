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
  /** An eye opens only when it is nearly dark, or dusk would look as bright as the day it follows: how late, as a power of
   *  the dark that has come since the page's own exposure began to rise, which then waits as well. 0: as early as the page's own exposure. */
  late: 0,
  /** Takes off up to this much of the light every colour channel shares (linear, 0 to about 0.1): dark parts get deeper
   *  and colours fuller. Neutral has 0.04 of it built in. */
  veil: 0,
};

/** The daylight at which the page's own exposure begins to rise (`lookExposure`). */
const OPENS_FROM = 0.6;
/** How far the page's own exposure is on its way from day (0) to night (1). */
const nightShare = (daylight: number | null) => 1 - lookExposure(daylight, 0);
/** Where that way ends, read from where it is now. */
const pageNight = (page: number, share: number) => share > 1e-6 ? 1 + (page - 1) / share : 1;
type Exposures = { exposure: number; nightExposure: number; late: number };
/** The exposure under the look, from the page's own and the daylight (0 night .. 1 day). */
export function lookedExposure(page: number, daylight: number | null, k: Exposures): number {
  const share = nightShare(daylight);
  if (!(k.late > 0)) return page * (k.exposure + (k.nightExposure - k.exposure) * share);
  return k.exposure + (pageNight(page, share) * k.nightExposure - k.exposure) * Math.max(0, 1 - Math.max(0, daylight ?? 1) / OPENS_FROM) ** k.late;
}
/** The page's exposure under the look, and what the look last wrote: any other number there is the page's. */
type Held = { page: number; written: number | null };
const held = new WeakMap<THREE.WebGLRenderer, Held>();
const readPage = (renderer: THREE.WebGLRenderer, h: Held) => { if (renderer.toneMappingExposure !== h.written) h.page = renderer.toneMappingExposure; };
const veil = { value: 0 };
/** How many times brighter the screen shows a light at night than it shows the same light now. A lamp that shines as it does
 *  at night would grow brighter all evening with the opening eye, long after the sky has nothing left to lose: what belongs
 *  to the night is taken times this. 1: without `late`, and by day. */
export function toNight(renderer: THREE.WebGLRenderer, daylight: number | null, k: typeof tone): number {
  const h = held.get(renderer); if (!h || !(k.late > 0)) return 1;
  readPage(renderer, h); return nightOver(h.page, daylight, k);
}
/** The same from the page's exposure. */
export const nightOver = (page: number, daylight: number | null, k: Exposures) => pageNight(page, nightShare(daylight)) * k.nightExposure / lookedExposure(page, daylight, k);

registerLookFrame({
  id: 'tone',
  start: ({ renderer }) => {
    const h: Held = { page: renderer.toneMappingExposure, written: null };
    held.set(renderer, h);
    return () => { readPage(renderer, h); renderer.toneMappingExposure = h.page; held.delete(renderer); };
  },
  frame: ({ renderer, daylight, changed, record: { tone: k } }) => {
    const h = held.get(renderer)!;
    if (changed) veil.value = k.veil;
    readPage(renderer, h);
    renderer.toneMappingExposure = h.written = lookedExposure(h.page, daylight, k);
  },
});

/* The curve is set in each material's own text, not as renderer.toneMapping: the page's setting is never touched, and far
 * land can take the same curve as the ground. All of three's curves are in every tone mapped program already. */
const CURVES: Partial<Record<ToneCurve, string>> = { neutral: 'NeutralToneMapping', agx: 'AgXToneMapping' };
const VEIL = /* glsl */`{ // the toe of Khronos PBR Neutral, by any amount
		float toneLeast = max( min( gl_FragColor.r, min( gl_FragColor.g, gl_FragColor.b ) ) * toneMappingExposure, 0.0 );
		gl_FragColor.rgb -= ( toneLeast < 2.0 * uToneVeil ? toneLeast - toneLeast * toneLeast / ( 4.0 * uToneVeil ) : uToneVeil ) / toneMappingExposure;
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
  id: 'tone', order: 900, uniforms: { uToneVeil: veil }, // last: what the others add goes through the same curve
  variant: (record) => asks(record).join('+'),
  applies: (material, _object, record) => asks(record).some(Boolean) && place(material) !== null,
  patch: (shader, { material, record }) => {
    const [curve, veiled] = asks(record), at = place(material)!, before = veiled && VEIL;
    const text = at === CHUNK ? curve && `#define toneMapping ${curve}` : `gl_FragColor.rgb = ${curve || 'toneMapping'}( gl_FragColor.rgb );`;
    if (!insertShaderText(shader, 'fragmentShader', at, `#ifdef TONE_MAPPING\n${before}\n${text}\n#endif`, 'before')) return false;
    if (curve && at === CHUNK) insertShaderText(shader, 'fragmentShader', CHUNK, '#undef toneMapping');
    if (veiled) shader.fragmentShader = `uniform float uToneVeil;\n${shader.fragmentShader}`;
  },
});
