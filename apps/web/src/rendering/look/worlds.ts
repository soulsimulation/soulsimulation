// Each world's look values, by world id. One person owns the numbers; a lane adds its own block's lines and no others.
// `on: true` turns the look on for everyone: the project owner's call.
import { dome, domeOnPhones } from './worlds/verdelis-eden-dome.ts';
import type { WorldLookEntry } from './record.ts';
import { tiered } from './tiered.ts';

export const WORLD_LOOKS: Readonly<Record<string, WorldLookEntry>> = {
  'verdelis-eden-1': {
    on: true,
    phone: ['detail', 'subjects', 'glass', 'ground'], // of the ground: what is tended, a hair nearer, #11399

    // what the look applies to: one line per subject (groups/subjects.ts)
    subjects: {
      // glass
      glass: ['eden-glass'],

      // orbs: glass that gives light, floating or standing on the trees (the plain glass ribbons are 'kit:glass:0')
      orbs: ['*kit:glass:2', '*kit:glass:3', '*kit:glass:4'],

      // lamps
      lamps: ['entity garden-bubble-*', '*kit:paint:4*'], // and what the kit's painted shapes with the strongest glow draw

      // bodies that throw a sun shadow, #10211
      bodies: tiered(['body:*'], []),

      // box
      box: [-108, -3, -76, 108, 58, 76],

    },

    // the sun against the fill, #9592
    light: { sun: 1.45, hemi: 0.72, wholeShadows: true }, // shadows: #10211

    // light from the sky and the ground, #9591
    environment: { on: tiered(true, false), strength: 0.72, skyHue: 0.4, ground: '#b79a6f', bounce: 0.4,
      // the neutral curve keeps a quarter of what is this dark: the open land needs that least light to be as light by night as
      // without the look
      nightSky: 2.1, nightLeast: 0.07, nightColour: '#d4e2ff', anisotropy: tiered(8, 0) },

    // tone curve, #9593
    tone: { curve: 'neutral', exposure: 1.15, nightExposure: 1.96 },

    // panes, #9594
    glass: { centre: 0.10, rim: 0.75, power: 3, bothSidesFrom: tiered(20, 0),
      // thick coloured panes, #9597; `outside`: at 2 the roof was nearly black at noon, and nothing behind a front showed
      thickness: 0.2, edge: 1, covered: 0.05, tilt: 0.4, waves: 0.25, lip: 0.6, dust: 0.12, dustWidth: 0.12, body: 0.8, outside: 0.8, insideSoft: 1.6, middle: 0.75, rimDepth: 1.3, rimWidth: 0.7, sunlight: 1, sunMiddle: 0.33, lowSunMiddle: 2.2, sunRimWidth: 1.2, sunBright: 1.05, lowSunBright: 1.1, sunHue: 1, lowSunHue: 1, sunSoft: true, sunPale: 0.8, lowSunPale: 1, lowSunRed: 1.8, sunOnThings: 0.7 },

    // round glass, #9595
    orbs: { centre: 0.08, rim: 1.32, power: 3, shine: 1.4, mirrorCentre: 0.1, glowByDay: 0, sortEvery: 0.25, roundNearest: tiered(24, 0) },

    // mirrored surroundings, #9596
    reflections: { orbs: tiered(true, false), strength: 2.5, floor: -2.2 },

    // glow after dusk, #9598
    night: { glow: 0.3, middle: 1, tight: 9, core: 1 },

    // light volume, #9599 and #9600
    volume: { strength: 10, color: '#ffd4a6', shell: ['eden-ceramic', 'eden-glass'] },

    // real lights near the camera, #9601
    glints: { lamps: 6 },

    // halos, #9602
    glow: { on: true, amber: tiered(1, 0) },
    halos: { strength: 0.3, reach: 2.7, start: 0.3, crowd: 1 },

    // ceramic, #9607
    ceramic: {
      of: ['eden-ceramic'], lift: 1.5, // bars and arches as pale as bone, as in the artist's picture
      // the Little Martians' heads; off until the pictures are approved; 0.5 is meant
      scans: { of: ['verdelis', 'kalama', 'kweku', 'mycos', 'ada', 'shuijing', 'nyx'].map((of) => `body:${of}`), share: 0, rough: 0.28, matt: [0.65, 0.9] },
      trim: [{ of: 'eden-seal', colour: '#8c9080', rough: 0.85, metal: 0 }, { of: 'eden-metal', colour: '#8c8274', rough: 0.8, metal: 0.15 }],
    },

    // plants, #9941
    plants: { kinds: tiered([
      { of: 'eden-succulents', part: 'kit:ceramic:0*', round: 'kit:paint:4*', variants: 5, lean: 3, stray: 0.09, size: 0.2, rules: [
        { from: { kind: 'sphere', radial: true }, as: 'rosette' }, { from: { kind: 'sweep' }, as: 'stem', ribs: 4, foot: 2.2, lowHigh: 0.35 }, { from: { kind: 'capsule' }, as: 'bud' }, { from: { kind: 'sphere' }, as: 'none' } ] },
      { of: 'eden-canopy-plant', part: 'kit:ceramic:0*', variants: 3, lean: 2.5, stray: 0.07, size: 0.16, rules: [
        { from: { kind: 'sphere', r: [0.5, 9] }, as: 'crown', extra: 2 }, { from: { kind: 'sphere' }, as: 'bud', swell: 1.25 }, { from: { kind: 'sweep' }, as: 'stem', twigs: 2, lowHigh: 1.6 }, { from: { kind: 'capsule' }, as: 'stem', taper: 0.6 }, { from: { kind: 'cyl' }, as: 'tangle', strands: 9, lowHigh: 1.2, dye: '#c2c4a4', dyed: 0.8 } ] },
      { of: 'eden-ceramic-tree', part: 'kit:ceramic:0*', variants: 1, lean: 0, stray: 0.12, size: 0.14, rules: [
        { from: { kind: 'sphere', r: [1, 9] }, as: 'crown', extra: 6, leaves: [11, 14], fine: 0.7 }, { from: { kind: 'sphere' }, as: 'bud' }, { from: { kind: 'lathe' }, as: 'trunk', ribs: 13, rib: 0.1, strands: 26, dye: '#bfc1a2', dyed: 0.72 }, { from: { kind: 'sweep', r: [0.32, 0.5] }, as: 'stem', dye: '#bfc1a2', dyed: 0.8, lowHigh: 1 }, { from: { kind: 'sweep' }, as: 'stem', twigs: 2, lowHigh: 3, taper: 0.42 } ] },
    ], []) },

    // ground, #9942
    ground: {
      of: ['entity-terrain *', 'lawn *', 'far land: ground', 'far land: ground beyond'], tended: ['lawn garden-soil'], earth: true, plants: ['kit plant foliage', 'grown forms'], // leaves the world draws, and the plants of #9941: what they are, not which
      rocks: ['scatter*mars-rock-litter*', 'scatter*mars-boulder*', 'scatter*slab-outcrop*', 'scatter*basalt-blocks*'], instead: ['scatter*sand-ripples*'],
      ripples: 1, crust: 0.9, lumps: 1, grains: 1, sparkle: 0, bedrock: 1, stones: 1, stoneColors: ['#6b5c55', '#786459', '#856a5c', '#8c6e5e', '#977766'],
      dustColor: '#a17f69', sandColor: '#574a43', rockColor: '#a48c79', sand: 0.85, own: 0.12, ownTended: 0.62, tendedLight: 0.68,
      border: 4, dust: 0.9, drift: 0.42, skyline: 1, wind: 25,
    },

    // bloom, #9616
    bloom: { strength: 0.06 },

    // soft darkening where things meet, #9943
    occlusion: { strength: 2, wideReach: 10, wide: 1.2, thickness: 2, fine: 0.334 },

    // air, #9944
    air: { tint: '#ffe2c4', beams: 4, open: 0.03, sky: 0.12, glow: 0.015, specks: 800, haze: 5000 },

    // light from the ground, #9945
    bounce: { strength: 1, lamps: 0.5, lampsFar: 0.7, lampsHigh: 20, lampsTint: '#ffe7f6', wallsTint: 0.25, wallsTone: '#ffeceb', wallsToned: 1, wallsDay: 3.5, floorDay: 2.7, across: 256 },

    // motion, #9946: slow, but plain to see within a few seconds
    motion: { sway: tiered(0.5, 0), leaf: 0.025, period: 5.5 },

    // sky, #9997: Mars, with less brown in it than there
    sky: { kind: 'mars-held' },

    // levels of detail, #9606
    detail: { edgePx: 80, many: tiered([dome], [domeOnPhones]) },

    // scanned surfaces, #9609 and #9610
    surface: { maps: tiered(['body:verdelis', 'body:kalama'].map((of) => ({ of, px: { map: 2048, normalMap: 2048 } })), []) },
  },

  // Eden: the shared default and green Earth; its lamps light rooms and streets as the page paints them, #10238
  'eden-2026-1': {
    on: true,
    phone: [],
    preset: 'green-earth',
    // a curve that keeps a thing's own colour; the exposures give today's brightness back, by night in a dark room too
    tone: { curve: 'neutral', exposure: 1.2, nightExposure: 1.5 },
    subjects: { box: [18, -3, -48, 166, 24, 96] },
    // round trees with leaves, the placed ones and the scattered ones, #10813; no red dust and little wax
    plants: { dust: 0, wax: 0, relief: 0.6, lichen: 0.25, kinds: tiered([
      { of: 'core-tree', part: '*', variants: 4, lean: 2.5, stray: 0.14, size: 0.08, tones: 1.7, farShade: true, also: [{ of: 'scatter:oak', size: 0.69 }], rules: [
        { from: { kind: 'sphere' }, as: 'foliage', fresh: 1.3 }, { from: { kind: 'cyl' }, as: 'stem', foot: 1.9, footHigh: 3, toes: 5, taper: 0.6, lowMuch: 0, furrow: '#4a321c', dye: '#8a5c36', dyed: 0.4 } ] },
      // narrow flames with their leaves up along the twigs; no kind of that name stands in Eden, so the shapes are here
      { of: 'poplar', part: '*', variants: 4, lean: 1.5, stray: 0.05, size: 0.12, tones: 1.7, farShade: true, also: [{ of: 'scatter:poplar', size: 1 }], shapes: [
        { kind: 'cyl', at: [0, 0.75, 0], r: 0.14, r2: 0.1, h: 1.5, color: '#6b4a30' },
        ...([[0.03, 1.85, -0.02, 0.58, 1.65], [-0.05, 2.95, 0.04, 0.74, 1.6], [0.04, 4.15, 0.03, 0.6, 1.9], [-0.01, 5.15, -0.02, 0.36, 2.2]] as const).map(([x, y, z, r, tall]) => ({ kind: 'sphere', at: [x, y, z] as const, r, scale: [1, tall, 1] as const, color: '#5d8f3c' })) ], rules: [
        { from: { kind: 'sphere' }, as: 'foliage', fresh: 1.3, hang: -1.3, tuft: 0.36, tall: 1.9, long: 0.24, wide: 0.55, leaves: 48, bare: 0, stray: 0.008 }, { from: { kind: 'cyl' }, as: 'stem', foot: 1.4, footHigh: 2.4, toes: 5, taper: 0.7, wander: 0.4, lowMuch: 0, furrow: '#4a321c' } ] },
      // light and airy, its small leaves hanging; the trunk stays white, with its dark marks
      { of: 'core-birch', part: '*', variants: 4, lean: 3, stray: 0.16, size: 0.12, tones: 1.7, farShade: true, also: [{ of: 'scatter:birch', size: 0.69 }], rules: [
        { from: { kind: 'sphere' }, as: 'foliage', fresh: 1.3, sunnyMuch: 0.3, thin: 0.4, gaps: 0.24, hang: 0.95, tuft: 0.35, tall: 1.3, out: 0.74, long: 0.19, leaves: 52, wide: 0.7, bare: 0.3, stray: 0.008 },
        { from: { kind: 'cyl', r: [0.1495, 0.151] }, as: 'stem', foot: 1.15, footHigh: 1.6, toes: 4, taper: 0.5, wander: 0, rib: 0, knots: 0, uneven: 0, girth: 0.94, lowMuch: 0.1, furrow: '#b5afa2' }, { from: { kind: 'cyl', r: [0.05, 0.08] }, as: 'stem', lowMuch: 0, furrow: '#b5afa2' },
        { from: { kind: 'cyl', r: [0.11, 0.16] }, as: 'trunk', rib: 0, knots: 0, uneven: 0, girth: 1.06 } ] },
    ], []) },
    // they move in the air as the trees they stand in for did
    motion: { sway: tiered(0.4, 0), leaf: 0.02, period: 5 },
    // no light volume: it keeps one direction a cell for all lamps, so in a small room with several of them the walls and the
    // ceiling go dark and blotched (the café by night: 44 % darker than the page has it)
  },

  // Mars College: pale desert on Earth, so the Mars preset without its sky and its ground. Its sand is nearly white: the sky
  // lends it light and no colour, and there is a little less of everything, #10238
  'mars-2027-1': {
    on: true,
    phone: [],
    preset: 'mars',
    environment: { ground: '#c9b79a', bounce: 0.2, skyHue: 0 },
    // a dry lake bed: the evening sun shows none of the land's metre-wide waves in full
    light: { calmLand: 0.5 },
    // caravans up to 3 m high stand here: their tops are ground seen from above, not roofs of rooms, or a pale island lies round their wheels at 17:10
    bounce: { cut: 3 },
    tone: { curve: 'neutral', exposure: 1.12, nightExposure: 1.35, nightColour: 0.5 },
    sky: { kind: 'page' },
    air: { tint: '#fff1de' },
    ground: { of: [] },
    // dry lake bed at one's feet: the land, and what is laid over it as one picture of a hundred metres (11 points a metre), #10808
    dirt: { of: ['entity-terrain *', 'far land: ground', 'mesh *camp-ground*'], tracks: ['tire-tracks *'], sparkle: 0.3 },
  },
};
