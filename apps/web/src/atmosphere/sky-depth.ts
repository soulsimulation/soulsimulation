import type { PerspectiveCamera } from 'three';
/** The sky's depth in the picture (-1 to 1, the same in every direction): one place for all who put something there or ask
 *  whether a point is sky. `SKY_DEPTH` is a uniform shared by reference: `uniform float uSkyDepth;`.
 *
 *  What is farther than the sky's depth is not seen. With the near plane at 0.1 m and a view of 2,400 m that is everything
 *  beyond 2,143 m, and the mountains stand at 0.99998864, just before the sky. In a longer view both would no longer fit: from
 *  about 2,700 m on the mountains fall behind the sky, and at 6,250 m the land ends at 4,760. So a long view has its sky
 *  farther back (land to 6,060 m there), and the mountains just before it. Every other view is as it was, to the bit. */
const USUAL = 0.99999, LONG = 0.999999, LONG_VIEW_M = 2450;
export const skyDepth = (viewEnd: number): number => (viewEnd > LONG_VIEW_M ? LONG : USUAL);
export const SKY_DEPTH = { value: USUAL };

/** The page's camera sees to `end` metres, if it doesn't yet, and the sky stands where such a view needs it. */
export function seeTo(camera: PerspectiveCamera, end: number): void {
  if (!(end > camera.far)) return;
  camera.far = end; camera.updateProjectionMatrix(); SKY_DEPTH.value = skyDepth(end);
}
