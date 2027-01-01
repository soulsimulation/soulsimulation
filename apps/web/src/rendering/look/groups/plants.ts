// #9941: shapes, variation, surface and light through thin parts of plants. grown-plants.ts says how a kind is given them.
import type * as THREE from 'three';
import type { GrownKind } from '../growth/plan.ts';
import { grownPlants } from '../grown-plants.ts';
import { plantSurface, plantSurfacePlain } from '../plant-surface.ts';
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
  /** Of the kinds that stand in woods (`woods`), how many plants have real leaves: the nearest ones, all such kinds together. The others are plain crowns. */
  leafy: 16,
  /** TRIAL: how the plain leaves are lit. */
  cheap: 'aspd',
  /** The least roughness of placed trees, bushes and pot plants, 0: what each has. Such a crown is one smooth body, and
   *  towards a low sun its edge mirrored the sun, white like varnish; leaves do not. Computers only. Keep it under 0.9: from there
   *  'environment-rough' takes part, and a crown dressed again would need another program than the one asked for ahead. */
  crownRough: 0,
};
/** Their material (gen-mesh/kit.mesh.ts). Scattered trees are at 0.9 by themselves. */
const CROWN = 'kit plant foliage';
registerLookPatch({
  id: 'crown-rough', order: 6,
  applies: (material, _object, { plants: k }, tier) => tier === 'full' && k.crownRough > 0 && material.name === CROWN && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true,
  // a number the card is told, no shader text: no program more, and none longer
  enter: (material, _object, { record: { plants: k } }) => { const m = material as THREE.MeshStandardMaterial, was = m.roughness; m.roughness = Math.max(was, k.crownRough); return () => { m.roughness = was; }; },
});
registerLookPatch(plantSurface); registerLookPatch(plantSurfacePlain);
registerLookFrame(grownPlants());
