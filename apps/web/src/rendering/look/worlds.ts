// Each world's look values, by world id. One person owns the numbers; a lane adds its own block's lines and no others.
// `on: true` turns the look on for everyone: the project owner's call.
import type { WorldLookEntry } from './record.ts';
import { tiered } from './tiered.ts';

export const WORLD_LOOKS: Readonly<Record<string, WorldLookEntry>> = {
  'verdelis-eden-1': {
    on: false,

    // what the look applies to: one line per subject (groups/subjects.ts)
    subjects: {
      // glass

      // orbs

      // lamps

      // box

    },

    // the sun against the fill, #9592
    light: {},

    // light from the sky and the ground, #9591
    environment: { on: tiered(true, false), skyHue: 0.4, ground: '#b79a6f', nightSky: 1.5, anisotropy: tiered(8, 0) },

    // tone curve, #9593
    tone: {},

    // panes, #9594
    glass: {},

    // round glass, #9595
    orbs: {},

    // mirrored surroundings, #9596
    reflections: {},

    // glow after dusk, #9598
    night: {},

    // light volume, #9599 and #9600
    volume: {},

    // real lights near the camera, #9601
    glints: {},

    // halos, #9602
    halos: {},

    // levels of detail, #9606
    detail: {},

    // scanned surfaces, #9609 and #9610
    surface: {},
  },
};
