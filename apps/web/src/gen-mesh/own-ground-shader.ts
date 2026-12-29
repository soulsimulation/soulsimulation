// Where a place gives the ground its own colours (#11569), the land's turf shader (WorldEdenRealism.ts `ground`) lays its
// green and straw no more: a corner of the land says in `ownGround` how much of such colours it wears, 0 to 1, and as much
// of the shader's tint is left out there. Its fine relief stays.
import type * as THREE from 'three';
export const OWN_GROUND = 'ownGround';
const TINT = 'diffuseColor.rgb*=mix(vec3(1.),tint,amt);', done = new WeakSet<THREE.Material>();
/** For a material that has the turf's shader already; once each. */
export function bareOwnGround(material: THREE.Material) {
  if (done.has(material)) return; done.add(material);
  const before = material.onBeforeCompile, key = material.customProgramCacheKey;
  material.onBeforeCompile = function (shader, renderer) {
    before.call(this, shader, renderer);
    if (!shader.fragmentShader.includes(TINT)) return;
    shader.vertexShader = `attribute float ${OWN_GROUND};varying float vOwnGround;\n${shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>\n vOwnGround=${OWN_GROUND};`)}`;
    shader.fragmentShader = `varying float vOwnGround;\n${shader.fragmentShader.replace(TINT, 'diffuseColor.rgb*=mix(vec3(1.),tint,amt*(1.-vOwnGround));')}`;
  };
  material.customProgramCacheKey = function () { return `${key.call(this)}|own-ground`; };
  material.needsUpdate = true;
}
