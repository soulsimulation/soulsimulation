// The two worlds: address, five places each, and what is known not to be right yet (printed in the terminal).
export const WORLDS = {
  eden: {
    name: 'Eden', world: 'https://soul.game/w/eden/', mostLamps: null, // more painted lamps than this: the page still draws a building that is gone
    places: [
      { name: 'by the canal', eye: [130, 2.2, 32], at: [150, 4, 2] },
      { name: 'at the market', eye: [80, 1.8, 40], at: [68, 2, 30] },
      { name: 'in the library', eye: [78, 1.7, -4], at: [70, 1.2, -10] },
      { name: 'over the town, from the hill', eye: [18, 34, 104], at: [84, 0, 14] },
      { name: 'at the harbour', eye: [72, 5, 146], at: [96, 8, 188] },
    ],
    // the glow: strength 0.03 to 0.06 is a clean lens; from 0.3 of white a lamp counts, as bright as it must be on the screen by day and by night
    bloom: { strength: 0.05, from: 0.3, lamps: 5, panes: 3, knee: 1.2, kneeNight: 0.45, close: 0.1, wide: 0.4 },
    faults: ['In the library five of the six hanging lamps are switched off in the world itself, so its evenings stay dim.', 'The canal by night: close to a street lamp a little more of the wall is nearly white than today.', 'The page of "after" also has what was built since the live release, not the look alone.'],
  },
  mars: {
    name: 'Mars College 2027', world: 'https://soul.game/w/mars-college-2027/', mostLamps: 20, // 8 today; with the old gallery over the new one it is 88
    places: [
      { name: 'on the patio side', eye: [8, 2.2, -5], at: [-1, 1.8, -17] },
      { name: 'in the gallery', eye: [-2.2, 2.2, -39], at: [-2.6, 1.9, -24] },
      { name: 'outside, with the mountains', eye: [-32, 6, 6], at: [4, 2, -26] },
      { name: 'in the kitchen', eye: [-3.2, 2.1, -16.5], at: [0.8, 1.3, -21] },
      { name: 'by the caravans', eye: [8, 1.8, -16], at: [28, 1.6, -28] },
    ],
    bloom: { strength: 0.05, from: 0.3, lamps: 5, panes: 3, knee: 1.2, kneeNight: 0.45, close: 0.1, wide: 0.4 },
    faults: ['The gallery was rebuilt on 24 December: a page can still draw its old building over the new one. The window then opens it again by itself.', 'In the gallery at night the yellow roof beams lean a little to orange in "after".', 'On the patio in the low sun a small part of the pale ground is nearly white in "after".', 'The page of "after" also has what was built since the live release, not the look alone.'],
  },
};
/** The releases whose number is known here; any other is named by its commit. */
export const RELEASES = { '5273d9e3dad3': 'v0.197' };
