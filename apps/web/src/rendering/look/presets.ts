// The look every world starts from, and what a sort of world lays over it. Order: neutral values (record.ts), the shared
// default, a preset, the world's own lines (worlds.ts).
import type { LookValues, WorldLookEntry } from './record.ts';
import { tiered } from './tiered.ts';

/** What is right for any world: it changes no colour, names no thing and needs no place. Tried on Eden and Mars College (#10238).
 *  A phone gets what costs it no pass, lookup or triangle: the division of the light, clear glass, distance.
 *  The tone curve is not in here: how loud a world's colours are is that world's own choice. */
export const DEFAULT_LOOK: LookValues = {
  // the sun stands clear of the sky; open ground stays as bright as the page makes it
  light: { sunShare: 0.8 },
  // the sky lights what the sun does not, and is mirrored
  environment: { on: tiered(true, false), hold: true, strength: 1, hemi: 0.35, skyHue: 0.12, nightSky: 1.9, ground: '#a39a84', bounce: 0.2, anisotropy: tiered(8, 0) },
  // the ground sends light back up; a room keeps a light of its own, half without colour
  bounce: { strength: 1, lamps: 0.5, roofs: 1, rooms: 1.45, roomGrey: 0.5 },
  // shade where things meet
  occlusion: { strength: 1.35, fine: 0.334, wideReach: 4, wide: 0.9, contactReach: 0.35, contact: 1.3, thickness: 1 },
  // panes: clear in the middle, bright at a slant
  subjects: { glass: ['is:glass'] },
  glass: { centre: 0.35, rim: 1.6, power: 3 },
  // hills pale with distance
  air: { haze: 1600, hazeFrom: 40, hazeMost: 0.3 },
  // a crown towards a low sun is lit at its edge and does not mirror it
  plants: { crownRough: tiered(0.89, 0) },
  // clouds with light and body in the page's own sky, #10809
  sky: { clouds: tiered(true, false) },
};
/** What a sort of world lays over that. */
export const PRESETS = {
  /** Red land under a dusty sky, without lakes or lawns. */
  mars: {
    // the sky keeps its colour here: it is the sand's own
    environment: { ground: '#b79a6f', bounce: 0.4, skyHue: 0.25 },
    sky: { kind: 'mars-held' },
    air: { tint: '#ffe2c4', hazeMost: 0.4 },
    ground: { of: ['entity-terrain *', 'far land: ground', 'far land: ground beyond'], ripples: 0.35, crust: 1, lumps: 0.5, grains: 1, sparkle: 0.3, stones: 0.35 },
  } satisfies LookValues,
  /** Grass, trees and water under a blue sky. */
  'green-earth': {
    // a little of the blue: shade is cool, and grass and brick keep their colour
    environment: { ground: '#7f8a5c', skyHue: 0.12 },
    air: { tint: '#fff6e6', haze: 900 },
  } satisfies LookValues,
};
export type PresetName = keyof typeof PRESETS;

/** The layers under and with a world's own lines. `base` stands for a world without an entry and under every preset. An entry
 *  without a preset keeps the neutral values under it: such a world names all it wants. */
export function lookLayers(world: WorldLookEntry | undefined, base: LookValues = DEFAULT_LOOK): readonly LookValues[] {
  if (!world) return [base];
  return world.preset ? [base, PRESETS[world.preset], world] : [world];
}
