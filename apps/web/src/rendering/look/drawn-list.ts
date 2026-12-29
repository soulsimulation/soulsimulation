import type * as THREE from 'three';

export type DrawList = ReturnType<THREE.WebGLRenderer['renderLists']['get']>;
/** The list three filled for the scene last, noted by the runtime. */
export const drawnLists = new WeakMap<THREE.Scene, DrawList>();
/** What was drawn of the scene in the last picture. Not always three's first list (runtime.ts, `gatherFirst`). */
export const drawnList = (renderer: THREE.WebGLRenderer, scene: THREE.Scene): DrawList => drawnLists.get(scene) ?? renderer.renderLists.get(scene, 0);
