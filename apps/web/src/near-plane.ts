import type { PerspectiveCamera } from 'three';
/** Where the picture begins, in metres before the camera. The picture tells near from far in steps that grow with the square of the
 *  distance and shrink with this value: at 0.1 m, two surfaces 1,000 m away must lie 0.6 m apart, and paint on the ground a centimetre
 *  above it comes out in stripes and dashes (#10677). High up nothing stands that near, so there the picture begins farther out. */
export const NEAR_M = 0.1, NEAR_TO_M = 10;
const LOW_M = 20, PER_M = 0.005, STEPS = 8;
/** `height`: metres above what lies under the camera; `subject`: metres to what the camera follows (a Soul on a roof, a balloon),
 *  which is never cut. On foot, indoors and up to 20 m: 0.1 m; 0.5 m at 100 m, 5 m at 1,000 m. In steps of a twelfth, so that a slow
 *  climb doesn't make a new projection for every picture. */
export function nearFor(height: number, subject = Infinity): number {
  const at = Math.min(NEAR_M + Math.max(0, height - LOW_M) * PER_M, subject * 0.05, NEAR_TO_M);
  return at > NEAR_M ? NEAR_M * 2 ** (Math.floor(Math.log2(at / NEAR_M) * STEPS) / STEPS) : NEAR_M;
}
export function seeFrom(camera: PerspectiveCamera, ground: number | null, subject?: number): void {
  const near = nearFor(camera.position.y - (ground ?? 0), subject);
  if (near !== camera.near) { camera.near = near; camera.updateProjectionMatrix(); }
}
