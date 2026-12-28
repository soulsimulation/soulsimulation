/** The land is painted after every other solid thing. It fills most of a picture, and most of what stands or is laid on it hides a part
 *  of it: painted first, as the page's oldest material, all of that was worked out in full and then covered. On an Apple M1 Pro a
 *  picture of Eden's park took 19.4 ms so, and 17.9 ms with the land last.
 *
 *  Where two surfaces lie at the same depth the later one is seen. That was whatever lies on the land; now that the land comes later it
 *  has to be nearer to be seen, so the picture stays what it was. */
import * as THREE from 'three';

/** Above 0, where all solid things are, and the tiny orders of grounds laid over one another (gen-mesh/soup.ts, `layerOf`). */
export const LAND_ORDER = 1;
export function paintedLast(land: THREE.Mesh): void {
  land.renderOrder = LAND_ORDER;
  for (const m of [land.material].flat()) m.depthFunc = THREE.LessDepth;
}
