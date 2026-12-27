// Metal of a creator's own model where the scene has no surroundings to mirror (`scene.environment` is not set).
// A metal has no colour of its own under diffuse light, only what it mirrors, so in the page's plain look it was black
// but for the sun's highlight. Here it mirrors what lights everything else there: the sky's light from above and the
// ground's from below (the scene's hemisphere light), so it follows the hour and the weather by itself. In a scene that
// has surroundings the added text is not compiled. The share is the metal's own: what is not metal looks as before.
// Only for models a creator brings (gltf-assets.ts): the library's things are painted for the look they have.
import * as THREE from 'three';

const ANCHOR = '#include <lights_fragment_end>';
const MIRROR = /* glsl */`
#if defined( RE_IndirectSpecular ) && ! defined( USE_ENVMAP )
	{
		// three's own bend towards the normal for a rough surface (getIBLRadiance)
		vec3 mirrored = normalize( mix( reflect( - geometryViewDir, geometryNormal ), geometryNormal, pow4( material.roughness ) ) );
		vec3 around = ambientLightColor;
		#if ( NUM_HEMI_LIGHTS > 0 )
			#pragma unroll_loop_start
			for ( int i = 0; i < NUM_HEMI_LIGHTS; i ++ ) {
				around += getHemisphereLightIrradiance( hemisphereLights[ i ], mirrored );
			}
			#pragma unroll_loop_end
		#endif
		radiance += around * RECIPROCAL_PI * metalnessFactor;
	}
#endif
`;

/** Let this material's metal mirror the light around it. Does nothing for a material without metal or with a patch of its own. */
export function mirrorPlainLight(material: THREE.Material): void {
  const m = material as THREE.MeshStandardMaterial;
  if (!m.isMeshStandardMaterial || !(m.metalness > 0) || m.userData.plainMetal || m.onBeforeCompile !== THREE.Material.prototype.onBeforeCompile) return;
  m.userData.plainMetal = true;
  m.userData.batchSafePatch = true;   // it reads nothing per object (StaticBatchOwner.ts)
  m.onBeforeCompile = (shader) => { shader.fragmentShader = shader.fragmentShader.replace(ANCHOR, MIRROR + ANCHOR); };
  m.customProgramCacheKey = () => 'plain-metal';
  const { clone } = m;   // Material.copy drops the hooks: a tinted or lit copy would be black again
  m.clone = function (this: THREE.MeshStandardMaterial) {
    const c = clone.call(this) as THREE.MeshStandardMaterial;
    c.onBeforeCompile = m.onBeforeCompile; c.customProgramCacheKey = m.customProgramCacheKey; c.clone = m.clone;
    return c;
  } as typeof m.clone;
}
