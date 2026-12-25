import type * as THREE from 'three';
/** How far the shader of a material moves the points of its meshes, metres, by their height above the root: wind in plants,
 *  clouds that drift. The page knows a mesh by where its points stand at rest; whoever leaves out what isn't in view asks
 *  here how much further it can be drawn. Set by those who change the shader, for the most they ever do. */
const moves = new WeakMap<THREE.Material, (height: number) => number>();
export const setShaderReach = (material: THREE.Material, most: (height: number) => number) => { moves.set(material, most); };
export const clearShaderReach = (material: THREE.Material) => { moves.delete(material); };
/** 0: the shader leaves them where they stand. */
export const shaderReach = (material: THREE.Material, height: number): number => moves.get(material)?.(height) ?? 0;
