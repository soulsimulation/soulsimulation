// #10198: small lamps that are bodies of their own light, not glass: a glowing ball on a stem, a bulb. The page draws them in
// one flat colour, day and night. Here such a body, of those the record names as lamps (`subjects.lamps`), has form: by day
// it is a frosted ball that is off or barely on, at night it is brightest in the middle and warmer and softer to the rim.
// Hour and strength follow the page's night lights, as for the light volume (volume.ts) and the halos.
import * as THREE from 'three';
import { drawOrder } from '../../../drawing/InstanceOrder.ts';
import { isFilm } from '../glass-film.ts';
import { lookPatches, registerLookFrame, registerLookPatch, type LookPatch } from '../registry.ts';
import { amberNow, amberUniforms, putAmber } from '../lamp-glass.ts';
import { BodyHalos, halos } from './halos.ts';
import { lookMatches } from './subjects.ts';

export const glow = {
  /** Off: such bodies stay as the page draws them. */
  on: false,
  /** By day: share of its own light it keeps, how smooth its skin is (roughness), for a highlight, and how milky its body:
   *  ground glass scatters all colours, so it is pale, where paint of the light's own colour looks like brass. */
  day: 0.08,
  skin: 0.35,
  milk: 0.6,
  /** By day it is a ball of thick amber glass instead (../lamp-glass.ts), 0 to 1. At night nothing of that is left. `full` only. */
  amber: 0,
  /** At night: how much of the middle's light is white, how much brighter the middle is, and what the rim keeps. */
  white: 0.35,
  middle: 1.1,
  rim: 0.02,
  /** How bright the middle is for the lens (bloom.ts), in times white, as `bloom.lamps` is for glass: the soft light around it. */
  halo: 5,
  /** The soft light in the air around it (halos.ts), so that it has no hard edge: how bright it is where it starts, how far it
   *  reaches and where it starts, in radii from the middle: at 3 it is gone one more ball's width out. The rim keeps next to
   *  nothing for it, or an edge would show through. It lies over the ball too, and comes in over the first part of its way: it
   *  starts before the middle, or the middle would be a darker spot. 0: none. */
  air: 1.5,
  airReach: 3,
  airStart: -0.55,
};
const around = new BodyHalos(), ambers = new Set<THREE.Material>();
const uniforms = { /** day, white, middle, rim */ uGlowShape: { value: new THREE.Vector4(1, 0, 1, 1) }, /** night, skin, halo, milk */ uGlowNow: { value: new THREE.Vector4(0, 1, 0, 0) } };
const ANCHOR = '#include <lights_physical_fragment>';
const BODY = /* glsl */`{
	float glowFacing = saturate( dot( normal, normalize( vViewPosition ) ) ), glowMiddle = glowFacing * glowFacing * glowFacing;
	float glowLight = dot( totalEmissiveRadiance, vec3( 0.2126, 0.7152, 0.0722 ) );
	// to the rim the light has gone through more of the body, which takes its blue and green first
	vec3 glowRim = totalEmissiveRadiance * vec3( 1.0, 0.75, 0.5 ) * uGlowShape.w;
	vec3 glowCore = mix( totalEmissiveRadiance, vec3( 1.0, 0.9, 0.75 ) * glowLight * 1.4, uGlowShape.y ) * uGlowShape.z;
	totalEmissiveRadiance = mix( totalEmissiveRadiance * uGlowShape.x, mix( glowRim, glowCore, glowMiddle ), uGlowNow.x );
	roughnessFactor = min( roughnessFactor, uGlowNow.y );
	diffuseColor.rgb = mix( diffuseColor.rgb, vec3( 0.80, 0.74, 0.64 ), uGlowNow.w * ( 1.0 - uGlowNow.x ) );
	glowSays = uGlowNow.x * uGlowNow.z * glowMiddle;
}
${ANCHOR}`;

registerLookPatch({
  id: 'glow', order: 205, uniforms, // after the films, whose bodies draw a light of their own
  applies: (m, object, record) => record.glow.on && !!(m as THREE.MeshStandardMaterial).isMeshStandardMaterial && ((m as THREE.MeshStandardMaterial).emissive?.getHex() ?? 0) !== 0
    && lookMatches(record.subjects.lamps, m, object) && !isFilm('orbs', m, object, record),
  patch: (shader) => {
    if (!shader.fragmentShader.includes(ANCHOR)) return false;
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', '#include <common>\nuniform vec4 uGlowShape;\nuniform vec4 uGlowNow;\nfloat glowSays = 0.0;').replace(ANCHOR, () => BODY);
  },
});
const applies: LookPatch['applies'] = (...of) => !!lookPatches().find((p) => p.id === 'glow')?.applies(...of), SAYS = 'gl_FragColor.a += bloomLight;';
registerLookPatch({
  id: 'glow-halo', order: 997, // after 'bloom-light', which says how bright a pixel is
  applies: (...of) => applies(...of) && !!lookPatches().find((p) => p.id === 'bloom-light')?.applies(...of),
  patch: (shader) => { if (!shader.fragmentShader.includes(SAYS) || !shader.fragmentShader.includes('float glowSays')) return false; shader.fragmentShader = shader.fragmentShader.replace(SAYS, 'gl_FragColor.a += bloomLight + glowSays;'); },
});
registerLookPatch({
  id: 'glow-amber', order: 211, uniforms: amberUniforms, // after 'reflections', whose picture it shows
  applies: (m, o, record, tier) => tier === 'full' && record.glow.amber > 0 && applies(m, o, record, tier),
  patch: putAmber,
  enter: (material) => { ambers.add(material); return () => { ambers.delete(material); drawOrder.materials.delete(material); }; },
});
/** By day the nearest of them are drawn in the rounder shape of the glass balls (orbs.ts): a clear ball shows its corners.
 *  Not at night: its halo follows each ball by its place in the pool, which that sorting changes, and hides the corners. */
function roundAmbers(yes: boolean) { for (const m of ambers) if (yes) drawOrder.materials.add(m); else drawOrder.materials.delete(m); }
registerLookFrame({
  id: 'glow', order: 1, // as the halos
  start: () => () => around.forget(),
  frame(now) {
    const { record, night, changed, tier } = now, v = record.glow;
    if (changed) uniforms.uGlowShape.value.set(v.day, v.white, v.middle, v.rim);
    uniforms.uGlowNow.value.set(Math.min(1, Math.max(0, night)), v.skin, v.halo, v.milk);
    amberNow(tier === 'full' && v.on ? v.amber * Math.min(1, Math.max(0, 1 - night)) : 0, record.reflections.strength);
    if (ambers.size) roundAmbers(!(night > 0) && record.orbs.sortEvery > 0 && record.orbs.roundNearest > 0);
    if (tier !== 'full' || !v.on || !(v.air > 0)) { around.forget(); return; }
    if (!(night > 0)) { around.hide(); return; }
    around.draw(now, (m, o) => applies(m, o, record, tier), { ...halos, strength: v.air * Math.min(1, night), reach: v.airReach, start: v.airStart });
  },
});
