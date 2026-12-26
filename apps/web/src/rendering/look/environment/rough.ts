import type * as THREE from 'three';
import { insertShaderText } from '../material-hooks.ts';
import type { LookPatch } from '../registry.ts';

/** A surface this rough reflects a blur of the whole half-sphere above it, which the light it has just read already is. */
const ROUGH = 0.9;
const rough = (m: THREE.Material) => { const s = m as THREE.MeshPhysicalMaterial; return s.isMeshStandardMaterial === true && !s.roughnessMap && s.roughness >= ROUGH && !(s.clearcoat > 0) && !(s.anisotropy > 0); };

/** Rough surfaces (most of the ground) read the environment map once instead of twice: about a third of its cost on a wide
 *  view, and no difference to see. The chunk stays in place, so other patches can still anchor on it. */
export const roughReadsOnce: LookPatch = {
  id: 'environment-rough', order: 100,
  applies: (material, _object, { environment: k }) => k.on && rough(material),
  patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', '#define getIBLRadiance( v, n, r ) ( iblIrradiance * RECIPROCAL_PI )', 'before')
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_maps>', '#undef getIBLRadiance'),
};
