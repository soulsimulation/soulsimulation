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
    // the glow: from 0.1 of white a lamp counts, and by night as much as a lamp of glass. A string's small bulbs need more of it than street lamps.
    bloom: { strength: 0.35, from: 0.1, lamps: 3, panes: 2, knee: 1.2, kneeNight: 0.35, close: 0.15, wide: 0.35 },
    faults: ['The library stays dim by night: the lamp in its ceiling gives no light, and five of its six hanging lamps are switched off in the world itself.', 'The canal by night: a little more of the walls near the street lamps is nearly white than today.', 'The page of "after" also has what was built since the live release, not the look alone.'],
  },
  dome: { name: 'Little Martians', world: 'https://soul.game/w/verdelis-eden/', mostLamps: null, places: [{ name: 'hall', eye: [-32, -0.4, 20], at: [20, 6, -10] }], bloom: {}, faults: [] },
  mars: {
    name: 'Mars College 2027', world: 'https://soul.game/w/mars-college-2027/', mostLamps: 20, // 8 today; with the old gallery over the new one it is 88
    places: [
      { name: 'on the patio side', eye: [8, 2.2, -5], at: [-4.2, 1.8, -15] },
      { name: 'in the gallery', eye: [-2.2, 2.2, -39], at: [-2.6, 1.9, -24] },
      { name: 'outside, with the mountains', eye: [-32, 6, 6], at: [4, 2, -26] },
      { name: 'in the kitchen and dining hall', eye: [1, 1.8, -21], at: [-5, 1.2, -17] },
      { name: 'at the tables outdoors', eye: [-4.5, 1.9, -3], at: [-11.5, 1.1, -13] },
    ],
    bloom: { strength: 1.6, from: 0.1, lamps: 3, panes: 2, knee: 1.2, kneeNight: 0.35, close: 0.2, wide: 0.35 },
    faults: ['Only the gallery has lamps. At night the patio, the tables and the open land hardly change: start the night in the gallery (7, then 4).', 'The aisles beside the gallery are dark in both: their strings of lights glow, but the world gives them no light to throw yet.', 'In the gallery at night the yellow roof beams lean a little to orange in "after".', 'The page of "after" also has what was built since the live release, not the look alone.'],
  },
};
/** The releases whose number is known here; any other is named by its commit. */
export const RELEASES = { '5273d9e3dad3': 'v0.197' };
