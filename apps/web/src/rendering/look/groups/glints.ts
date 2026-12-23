// #9601: the lamps nearest the camera glint on what is smooth enough: canopy undersides, stems, fruit. The light volume
// (volume.ts) already lights every surface from all lamps, evenly; this adds the highlight only, so nothing is lit twice.
// A few lamps in uniforms, not three.js lights: those would be worked out on every lit material, rough ground too, would
// all bring a diffuse part, and a change in their number links every program again.
import * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import { NearLamps } from '../near-lamps.ts';
import type { LookRecord } from '../record.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import { isFilm } from '../glass-film.ts';
import type { LookTier } from '../tiered.ts';
import { lookMatches } from './subjects.ts';
import { volumeLamps } from './volume.ts';

export const glints = {
  /** How many of the nearest lamps glint, at most 8; 0: none, and no shader text. Another number is another program. */
  lamps: 0,
  /** 1: as bright as the light the volume shows for the same lamp, which on ceramic is hard to see. Colour, hour and that
   *  light's strength are the volume's. */
  strength: 6,
  /** No glint gets brighter than this (linear, before the exposure): along the edges of a stem it would burn to a white line. */
  brightest: 0.25,
  /** Only on surfaces of at most this roughness (the material's own number; its map may lower it), and on glazed ceramic
   *  (#9607) whatever its body's. */
  roughest: 0.6,
  /** Share of it on clear panes; 0: none. A glint there stands alone in front of the sky and reads as a smudge unless the
   *  pane mirrors the rest of the room too. Round glass bodies never glint: they are the lamps. */
  onGlass: 0,
  /** Metres from a lamp at which its glints have faded out. */
  reach: 16,
  /** Metres: a lamp's radius. A larger one draws a wider, softer glint. */
  size: 0.25,
  /** Lamps this near to each other (metres) glint as one; 0: each for itself. */
  gather: 4,
  /** Metres in front of the camera around which the nearest lamps are looked for. */
  ahead: 8,
};
const MOST = 8;
const count = ({ glints: g, subjects, volume }: LookRecord, tier: LookTier) => tier === 'full' && subjects.box && volume.strength > 0 && g.strength > 0 ? Math.max(0, Math.min(MOST, Math.round(g.lamps))) : 0;

const uniforms = {
  /** World x, y, z and strength. */
  uGlintAt: { value: Array.from({ length: MOST }, () => new THREE.Vector4(0, 0, 0, 0)) },
  /** Colour, strength; strength 0 by day, and then nothing is worked out. */
  uGlintLight: { value: new THREE.Vector4(1, 1, 1, 0) },
  /** The ball (world, radius squared) outside which no lamp of these reaches. */
  uGlintNear: { value: new THREE.Vector4() },
  /** 1 / reach², size / 2, brightest, onGlass. */
  uGlintLamp: { value: new THREE.Vector4() },
};
/* three's own highlight (BRDF_GGX), worked out in world space, where the lamps are. The lobe is widened by the angle the
 * lamp fills, or a lamp near a smooth surface would be a single flickering pixel. */
const glint = (share: string) => /* glsl */`#ifdef STANDARD
if ( uGlintLight.a > 0.0 ) {
	vec3 glintFrom = vEdenNightWorld - uGlintNear.xyz;
	if ( dot( glintFrom, glintFrom ) < uGlintNear.w ) {
		vec3 glintN = transformNormalByInverseViewMatrix( normal, viewMatrix );
		vec3 glintV = transformNormalByInverseViewMatrix( geometryViewDir, viewMatrix );
		float glintNV = saturate( dot( glintN, glintV ) );
		float glintAlpha = pow2( max( material.roughness, 0.045 ) );
		vec3 glintSum = vec3( 0.0 );
		for ( int i = 0; i < GLINTS; i ++ ) {
			vec3 glintL = uGlintAt[ i ].xyz - vEdenNightWorld;
			float glintD2 = dot( glintL, glintL ), glintNL = dot( glintN, glintL ), glintWindow = 1.0 - glintD2 * uGlintLamp.x;
			if ( uGlintAt[ i ].w > 0.0 && glintNL > 0.0 && glintWindow > 0.0 ) {
				float glintNear = inversesqrt( glintD2 );
				glintL *= glintNear; glintNL *= glintNear;
				vec3 glintH = normalize( glintL + glintV );
				float glintWide = min( 1.0, glintAlpha + uGlintLamp.y * glintNear );
				float glintSeen = V_GGX_SmithCorrelated( glintWide, glintNL, glintNV ) * D_GGX( glintWide, saturate( dot( glintN, glintH ) ) )
					* glintNL * uGlintAt[ i ].w * glintWindow * glintWindow / ( glintD2 + 4.0 ) * uGlintLight.a;
#ifdef GLINT_PEAK
				// the lamp dimmed until the middle of its image is this bright, and a faint sheen four times as wide around it: all of
				// it fades outward, where the cut below would leave a patch with an edge
				float glintMiddle = V_GGX_SmithCorrelated( glintWide, glintNV, glintNV ) * glintNV * uGlintAt[ i ].w * glintWindow * glintWindow / ( glintD2 + 4.0 ) * uGlintLight.a, glintNH = saturate( dot( glintN, glintH ) );
				float glintCore = D_GGX( glintWide, 1.0 ), glintSheen = min( 1.0, 4.0 * glintWide );
				glintSeen = ( glintSeen + 0.15 * smoothstep( 0.0, 0.5, glintNL ) * glintMiddle * glintCore * D_GGX( glintSheen, glintNH ) / D_GGX( glintSheen, 1.0 ) )
					* GLINT_PEAK / ( GLINT_PEAK + glintMiddle * glintCore * F_Schlick( material.specularColorBlended, material.specularF90, glintNV ).g );
#endif
				glintSum += F_Schlick( material.specularColorBlended, material.specularF90, saturate( dot( glintV, glintH ) ) ) * glintSeen;
			}
		}
#ifndef GLINT_PEAK
		glintSum *= uGlintLamp.z / ( uGlintLamp.z + max( glintSum.r, max( glintSum.g, glintSum.b ) ) );
#endif
		reflectedLight.directSpecular += glintSum * uGlintLight.rgb${share};
	}
}
#endif`;

// vEdenNightWorld: the world position the page's painted night map reads (WorldNightLights.installNightLighting)
for (const pane of [false, true]) registerLookPatch({
  id: pane ? 'glints-glass' : 'glints', order: 160, uniforms,
  variant: (record) => String(count(record, 'full')),
  applies: (material, object, record, tier) => {
    const m = material as THREE.MeshStandardMaterial;
    return count(record, tier) > 0 && m.isMeshStandardMaterial === true && (m.roughness <= record.glints.roughest || lookMatches(record.ceramic.of, m, object))
      && isFilm('glass', m, object, record) === pane && (!pane || record.glints.onGlass > 0) && !isFilm('orbs', m, object, record);
  },
  patch: (shader, { record, tier }) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'fragmentShader', '#include <common>', `#define GLINTS ${count(record, tier)}\nuniform vec4 uGlintAt[ GLINTS ];\nuniform vec4 uGlintNear;\nuniform vec4 uGlintLight;\nuniform vec4 uGlintLamp;`)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', glint(pane ? ' * uGlintLamp.w' : ''), 'before'),
});

let near: NearLamps | null = null, known = -1;
const eye = new THREE.Vector3(), ahead = new THREE.Vector3(), colour = new THREE.Color();
function dark() { uniforms.uGlintLight.value.w = 0; for (const at of uniforms.uGlintAt.value) at.w = 0; near = null; known = -1; }

registerLookFrame({
  id: 'glints', order: 10, // after the volume has found its lamps
  start: () => dark,
  frame({ record, tier, camera, night, dt, shot, changed }) {
    const { glints: g, volume } = record, n = count(record, tier);
    if (!n || !(night > 0)) { if (near) dark(); return; }
    if (changed || !near) { if (near?.places.length !== n) near = new NearLamps(n); known = -1; }
    if (known !== volumeLamps.version) { known = volumeLamps.version; near.follow(g.gather > 0 ? volumeLamps.clusters(g.gather) : volumeLamps.all, Math.max(2, g.gather)); }
    camera.getWorldPosition(eye); camera.getWorldDirection(ahead).multiplyScalar(g.ahead).add(eye);
    near.step(ahead, shot ? Infinity : dt);
    const { uGlintAt: { value: at }, uGlintNear: { value: ball }, uGlintLamp: { value: lamp }, uGlintLight: { value: light } } = uniforms;
    let far = 0;
    near.places.forEach((p, i) => { at[i].set(p.x, p.y, p.z, p.strength); if (p.strength > 0) far = Math.max(far, Math.hypot(p.x - eye.x, p.y - eye.y, p.z - eye.z) + g.reach); });
    ball.set(eye.x, eye.y, eye.z, far * far); lamp.set(1 / g.reach ** 2, g.size / 2, g.brightest, g.onGlass);
    colour.set(volume.color); light.set(colour.r, colour.g, colour.b, volume.strength * night * Math.PI * g.strength);
  },
});
