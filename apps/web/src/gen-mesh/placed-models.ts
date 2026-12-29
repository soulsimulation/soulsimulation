// The models a view has placed, and how to fetch one more file for them: what gltf-assets.ts offers the look's detail
// levels (rendering/look/detail-levels.ts). A module of its own, so neither imports the other.
import type * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import type { AssetShape, LevelFile } from '../rendering/look/detail-levels.ts';

/** One copy of a loaded file. `object` is fitted to its thing and holds `model`, the file's own scene, in the file's own
 *  coordinates. `levels`: whoever placed it names its levels of detail and has measured it. */
export type PlacedModel = { gltf: GLTF; object: THREE.Group; model: THREE.Object3D; levels?: { files: readonly LevelFile[]; shape: AssetShape } };

/** Weak: a view that closes drops its models without telling each. */
let refs: WeakRef<PlacedModel>[] = [];
let version = 0, pruneAt = 256;
export const placedVersion = () => version;
let changes = 0;
/** Counts up whenever other meshes stand in a model's place: a model came, or another of its levels is drawn. */
export const placedChanges = () => changes;
export function placedAnew() { changes++; }
/** Per file whose only copy draws something else in `object` than `model`: puts `model` back. */
const putBack = new WeakMap<GLTF, () => void>();
export function drawnInstead({ gltf }: PlacedModel, back: (() => void) | null) { placedAnew(); if (back) putBack.set(gltf, back); else putBack.delete(gltf); }
export function placeModel(placed: PlacedModel) {
  // copies of one file share instanced draws, made from the file's own scene (glb-instances.ts): so it must be back
  putBack.get(placed.gltf)?.();
  if (refs.length >= pruneAt) { refs = refs.filter((r) => r.deref()); pruneAt = Math.max(256, refs.length * 2); }
  refs.push(new WeakRef(placed)); version++; placedAnew();
}
export function placedModels(): PlacedModel[] { const out: PlacedModel[] = []; for (const r of refs) { const p = r.deref(); if (p) out.push(p); } return out; }

/** Fetches, parses and prepares one file, by sha or address (set by gltf-assets.ts with the first model placed). */
export const levelSource: { load: ((file: string) => Promise<GLTF>) | null } = { load: null };
