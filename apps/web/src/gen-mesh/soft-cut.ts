// An edge that is cut out of a surface by the pixel, softly (#10723): how much of a pixel the surface covers goes to the pixel's
// samples (alpha to coverage), so it needs no sorting and still hides what lies behind it.
import * as THREE from 'three';

/** For the shader: from how much of a pixel on it is drawn at all. Little where the pixel has samples to share out, half where it has not. */
export const SOFT_CUT = { value: 0.5 };
/** The picture keeps its own alpha: a canvas with holes in it would let the page behind it shine through at every edge. */
export const SOFT_EDGE = { alphaToCoverage: true, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.ZeroFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor } as const;
/** Before such a surface is drawn: has the picture it goes into samples? */
export function readSamples(renderer: THREE.WebGLRenderer): void {
  const target = renderer.getRenderTarget(); SOFT_CUT.value = (target ? target.samples > 0 : !!renderer.getContextAttributes()?.antialias) ? 0.12 : 0.5;
}
/** Such a surface asks for them itself before it is drawn. One of the same class that isn't cut keeps three's own (empty) hook, so that its things may be
 *  joined into one draw (StaticBatchOwner.ts): a hook of its own would keep every one of them apart. */
export function asksForSamples<M extends THREE.Material>(of: { prototype: M }, cut: (m: M) => boolean): void {
  const asks = (renderer: THREE.WebGLRenderer) => readSamples(renderer), none = THREE.Material.prototype.onBeforeRender;
  Object.defineProperty(of.prototype, 'onBeforeRender', { configurable: true, get(this: M) { return cut(this) ? asks : none; },
    set(this: M, value: unknown) { Object.defineProperty(this, 'onBeforeRender', { configurable: true, enumerable: true, writable: true, value }); } });
}
