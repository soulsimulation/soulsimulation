import type { PerspectiveCamera } from 'three';
/** The sky's depth in the picture (-1 to 1, the same in every direction): one place for all who put something there or ask
 *  whether a point is sky. `SKY_DEPTH` is a uniform shared by reference: `uniform float uSkyDepth;`.
 *
 *  What is farther than the sky's depth is not seen. With the near plane at 0.1 m and a view of 2,400 m that is everything
 *  beyond 2,143 m, and the mountains stand at 0.99998864, just before the sky. In a longer view both would no longer fit: from
 *  about 2,700 m on the mountains fall behind the sky, and at 6,250 m the land ends at 4,760. So a long view has its sky
 *  farther back, and the mountains stand before it by as much as they do today (`BEFORE_SKY`, eleven steps of a 24-bit depth
 *  buffer; with two the sky shone through). For that to fit behind the land, a view goes on past the land's end (`viewPast`).
 *  Every other view is as it was, to the bit. */
const USUAL = 0.99999, LONG = 0.999999, LONG_VIEW_M = 2450;
/** In a long view: how far before the sky the farthest mountains stand, and each nearer range before the one behind it. */
export const BEFORE_SKY = 1.5e-6, RANGE_STEP = 4e-7;
/** Where a long view ends whose land ends at `land` metres. */
export const viewPast = (land: number): number => land * 1.3;
/** A world too large for the usual view of 2,400 m, which every other has: from every height, and with every look. */
export const longView = (viewEnd: number): boolean => viewEnd > LONG_VIEW_M;
export const skyDepth = (viewEnd: number): number => (longView(viewEnd) ? LONG : USUAL);
/** How far a view that ends at `viewEnd` shows things at their own depth: what stands just before the sky (the mountains, the land that
 *  goes on: gen-mesh/beyond.ts) covers the rest. */
export const shownTo = (viewEnd: number): number => (longView(viewEnd) ? viewEnd : viewEnd * 0.88);
export const SKY_DEPTH = { value: USUAL };
/** Whether the page shows a world that needs a long view. By the page's own view: the small pictures of a place in God Mode are taken by
 *  cameras that see 3 km and more in any world. */
export const inLongView = (): boolean => SKY_DEPTH.value === LONG;

/** The page's camera sees to `end` metres, if it doesn't yet, and the sky stands where its view needs it: also back where it
 *  was, when a small world follows a large one in the same page. */
export function seeTo(camera: PerspectiveCamera, end: number): void {
  SKY_DEPTH.value = skyDepth(Math.max(end, camera.far));
  if (!(end > camera.far)) return;
  camera.far = end; camera.updateProjectionMatrix();
}
