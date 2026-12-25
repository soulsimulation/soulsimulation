// #9941: shapes, variation, surface and light through thin parts of plants. grown-plants.ts says how a kind is given them.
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
  /** Grey-green lichen on stems. */
  lichen: 1,
  /** Dust low down: how much, its colour, and how high it reaches (metres). */
  dust: 1, dustColour: '#a85f38', dustHigh: 0.45,
  /** A coarser level is drawn once its flat faces stray less than this many CSS pixels from the curve. */
  strayPx: 2.8,
};
registerLookPatch(plantSurface);
registerLookFrame(grownPlants());
