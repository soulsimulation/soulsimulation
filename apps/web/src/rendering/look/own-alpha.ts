// A surface whose edge is cut softly (gen-mesh/soft-cut.ts) hides what lies behind it like any solid one, but its alpha is spoken for: it says
// how much of a pixel the surface covers. It takes the solid ones' text, so the driver needs not make another (same-text.ts), and a
// number keeps what they write into alpha out of it.
import * as THREE from 'three';

export const cutSoftly = (m: THREE.Material) => m.alphaToCoverage && !m.transparent && m.blending === THREE.CustomBlending && m.blendDst === THREE.ZeroFactor;
export const solid = (m: THREE.Material) => !m.transparent && (cutSoftly(m) || !m.alphaToCoverage && m.blending === THREE.NormalBlending);
/** Drawn among the solid things, with ordinary blending written out: the sea past the view's end (gen-mesh/beyond.ts). */
export const laidOver = (m: THREE.Material) => !m.transparent && m.blending === THREE.CustomBlending && m.blendSrc === THREE.SrcAlphaFactor && m.blendDst === THREE.OneMinusSrcAlphaFactor;
/** For the uniform that what is written into alpha is multiplied by. */
export const alphaFree = (m: THREE.Material) => ({ value: cutSoftly(m) ? 0 : 1 });
