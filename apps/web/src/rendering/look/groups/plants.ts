// #9941: shapes, variation, surface and light through thin parts of plants. grown-plants.ts says how a kind is given them.
import type * as THREE from 'three';
import type { GrownKind } from '../growth/plan.ts';
import { grownPlants } from '../grown-plants.ts';
import { plantSurface } from '../plant-surface.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';

export const plants = {
  /** The kinds the page grows itself. Never on phones: more triangles, and a shader of their own. */
  kinds: [] as readonly GrownKind[],
  /** Light through thin leaves and rims, 1 as bright as the leaf's own colour allows. */
  through: 1,
  /** Relief of veins, furrows and pores; 0 smooth. */
  relief: 1,
  /** The pale powder of wax on petals. */
  wax: 1,
  /** Dust low down: how much, its colour, and how high it reaches (metres). */
  dust: 1, dustColour: '#a85f38', dustHigh: 0.45,
  /** A coarser level is drawn once its flat faces stray less than this many CSS pixels from the curve. */
  strayPx: 2.8,
  /** The least roughness of the crowns of trees, bushes and pot plants, 0: what each has. Such a crown is one smooth body, and
   *  towards a low sun its edge mirrored the sun, white like varnish; leaves do not. Computers only. */
  crownRough: 0,
};
/** The materials of crowns: plants built from shapes (gen-mesh/kit.mesh.ts) and scattered ones (gen-mesh/ecology.mesh.ts). */
const CROWNS = new Set(['kit plant foliage', 'scatter plants crown']);
registerLookPatch({
  id: 'crown-rough', order: 6,
  applies: (material, _object, { plants: k }, tier) => tier === 'full' && k.crownRough > 0 && CROWNS.has(material.name) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true,
  // a number the card is told, no shader text: no program more, and none longer
  enter: (material, _object, { record: { plants: k } }) => { const m = material as THREE.MeshStandardMaterial, was = m.roughness; m.roughness = Math.max(was, k.crownRough); return () => { m.roughness = was; }; },
});
registerLookPatch(plantSurface);
registerLookFrame(grownPlants());
