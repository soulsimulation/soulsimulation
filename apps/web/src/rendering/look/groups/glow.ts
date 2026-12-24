// #10198: small lamps that are bodies of their own light, not glass: a glowing ball on a stem, a bulb. The page draws them in
// one flat colour, day and night. Here such a body, of those the record names as lamps (`subjects.lamps`), has form: by day
// it is a frosted ball that is off or barely on, at night it is brightest in the middle and warmer and softer to the rim.
// Hour and strength follow the page's night lights, as for the light volume (volume.ts) and the halos.
import * as THREE from 'three';
import { isFilm } from '../glass-film.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { lookMatches } from './subjects.ts';

export const glow = {
  /** Off: such bodies stay as the page draws them. */
  on: false,
  /** By day: share of its own light it keeps, and how smooth its skin is (roughness), for a highlight. */
  day: 0.06,
  skin: 0.3,
  /** At night: how much of the middle's light is white, how much brighter the middle is, and what the rim keeps. */
  white: 0.5,
  middle: 1.5,
  rim: 0.35,
};
const uniforms = { /** day, white, middle, rim */ uGlowShape: { value: new THREE.Vector4(1, 0, 1, 1) }, /** night, skin */ uGlowNow: { value: new THREE.Vector2(0, 1) } };
const ANCHOR = '#include <lights_physical_fragment>';
const BODY = /* glsl */`{
	float glowFacing = saturate( dot( normal, normalize( vViewPosition ) ) ), glowMiddle = glowFacing * glowFacing * glowFacing;
	float glowLight = dot( totalEmissiveRadiance, vec3( 0.2126, 0.7152, 0.0722 ) );
	// to the rim the light has gone through more of the body, which takes its blue and green first
	vec3 glowRim = totalEmissiveRadiance * vec3( 1.0, 0.75, 0.5 ) * uGlowShape.w;
	vec3 glowCore = mix( totalEmissiveRadiance, vec3( 1.0, 0.9, 0.75 ) * glowLight * 1.4, uGlowShape.y ) * uGlowShape.z;
	totalEmissiveRadiance = mix( totalEmissiveRadiance * uGlowShape.x, mix( glowRim, glowCore, glowMiddle ), uGlowNow.x );
	roughnessFactor = min( roughnessFactor, uGlowNow.y );
}
${ANCHOR}`;

registerLookPatch({
  id: 'glow', order: 205, uniforms, // after the films, whose bodies draw a light of their own
  applies: (m, object, record) => record.glow.on && !!(m as THREE.MeshStandardMaterial).isMeshStandardMaterial && ((m as THREE.MeshStandardMaterial).emissive?.getHex() ?? 0) !== 0
    && lookMatches(record.subjects.lamps, m, object) && !isFilm('orbs', m, object, record),
  patch: (shader) => {
    if (!shader.fragmentShader.includes(ANCHOR)) return false;
    shader.fragmentShader = shader.fragmentShader.replace('#include <common>', '#include <common>\nuniform vec4 uGlowShape;\nuniform vec2 uGlowNow;').replace(ANCHOR, () => BODY);
  },
});
registerLookFrame({
  id: 'glow',
  frame({ record: { glow: v }, night, changed }) {
    if (changed) uniforms.uGlowShape.value.set(v.day, v.white, v.middle, v.rim);
    uniforms.uGlowNow.value.set(Math.min(1, Math.max(0, night)), v.skin);
  },
});
