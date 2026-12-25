/** #10212: a shadow on the land begins where the thing that throws it stands. Every surface asks the sun's maps from a little off
 *  itself, 8 cm nearer to the sun and 5 cm or two texels out along its normal, so that nothing speckles itself with its own shadow. On
 *  the land that is a gap: a ball a metre in radius that touches it has a ring of light half a metre wide about its foot at noon, and
 *  its shadow begins beside it. But the land is never drawn into those maps (WorldEntityLayer.ts, `entity-terrain`), so it has nothing
 *  to speckle itself with, and asks from where it lies, but for a centimetre against the maps' rounding. */
import type * as THREE from 'three';
import { lookMatches } from './groups/subjects.ts';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch } from './registry.ts';

/** How much of the step towards the sun is taken back: all but a centimetre of its eight. */
const BACK = 0.875, LAND = ['entity-terrain *'];
const contact = { value: 1 }; (globalThis as { __contact?: unknown }).__contact = contact;   // trial only
export const groundContact: LookPatch = {
  uniforms: { uContact: contact },
  id: 'ground-contact', order: 6, named: true,
  applies: (material, object, _record, tier) => tier === 'full' && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(LAND, material, object),
  // the maps are asked in several ways (../WorldLook.ts, sun-shade.ts), all from this one place
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <common>', 'uniform float uContact;') && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', `#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS > 0
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHT_SHADOWS; i ++ ) {
		if ( uContact > 0.5 ) {
		vDirectionalShadowCoord[ i ] = directionalShadowMatrix[ i ] * worldPosition;
		#ifdef USE_REVERSED_DEPTH_BUFFER
			vDirectionalShadowCoord[ i ].z += ${BACK} * directionalLightShadows[ i ].shadowBias;
		#else
			vDirectionalShadowCoord[ i ].z -= ${BACK} * directionalLightShadows[ i ].shadowBias;
		#endif
		}
	}
	#pragma unroll_loop_end
#endif`),
};
