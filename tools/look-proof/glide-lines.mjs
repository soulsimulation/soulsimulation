// The ways of glide.mjs, world metres: from, to, where the first picture looks (it moves along), metres a picture; `ahead`: the orbit target.
export const LINES = {
  // the page opens at the world's own first view (`open`); after the card the camera looks the other way
  'littlemartians-two': [
    { name: 'stones', from: [-100, 0, 110], to: [-55, 0, 60], look: [-55, 2, 60], above: [1.7, 1.7], down: 9, step: 0.05, speed: 3, every: 15, spots: [{ at: 15 }, { at: 35 }, { at: 55 }] },
    { name: 'stones2', from: [95, 0, -70], to: [50, 0, -20], look: [50, 2, -20], above: [1.7, 1.7], down: 9, step: 0.05, speed: 3, every: 15, spots: [{ at: 15 }, { at: 35 }, { at: 55 }] },
    { name: 'turn', open: { eye: [-27, 12.4, 51], at: [0, 0, 18] }, from: [-27, 8, 51], to: [-27, 8, 71], look: [-10, 2, 160], step: 0.12, speed: 1 }],
  'mars-two': [
    { name: 'walk', from: [-60, 1.7, 62], to: [-12, 1.7, 22], look: [10, 1.7, 2], step: 0.12, speed: 3 },
    { name: 'drive', from: [-150, 2.4, 20], to: [-30, 2.4, 20], look: [0, 1.5, -10], step: 0.24, speed: 12 },
    { name: 'flight', from: [-160, 45, 160], to: [-20, 35, 40], look: [0, 0, 0], lookTo: [10, 0, -20], step: 0.4, speed: 25, ahead: 100 }],
  'mars-bombay-beach': [
    { name: 'walk', from: [-1770, 1.8, 900], to: [-1770, 1.8, 960], look: [-1770, 1.7, 1100], step: 0.12, speed: 3 },
    { name: 'drive', from: [-1860, 2.4, 925], to: [-1720, 2.4, 925], look: [-1000, 2, 925], step: 0.24, speed: 12 },
    { name: 'flight', from: [-1500, 45, 720], to: [-1500, 45, 900], look: [-1500, 0, 850], step: 0.4, speed: 25, ahead: 100 }],
  // the real world (--site), --things: a slow walk to the dome over open ground, one in its hall, one descent from 100 m
  'verdelis-eden': [
    { name: 'walk', from: [170, 0, 315], to: [118, 0, 219], look: [0, 6, 0], lookTo: [0, 6, 0], above: [1.7, 1.7], step: 0.15, speed: 3, every: 4 },
    { name: 'hall', from: [-32, 0, 8], to: [10, 0, 4], look: [70, 1, 0], above: [1.7, 1.7], step: 0.15, speed: 3, every: 4 },
    { name: 'pace', from: [170, 0, 315], to: [151, 0, 280], look: [0, 6, 0], lookTo: [0, 6, 0], above: [1.7, 1.7], step: 0.15, speed: 1.5 },
    { name: 'stroll', from: [151, 0, 280], to: [122, 0, 226], look: [0, 6, 0], lookTo: [0, 6, 0], above: [1.7, 1.7], step: 0.15, speed: 3, spots: [{ at: 44.38, c: [126.8, 9.6, 234.2] }, { at: 35.88, c: [131, 9.3, 237] }, { at: 41.29, c: [130, 9.6, 233.5] }] },
    { name: 'run', from: [230, 0, 425], to: [170, 0, 315], look: [0, 6, 0], lookTo: [0, 6, 0], above: [1.7, 1.7], step: 0.15, speed: 9 },
    { name: 'descent', from: [330, 0, 610], to: [125, 0, 232], look: [0, 6, 0], lookTo: [0, 6, 0], above: [100, 2], step: 0.6, speed: 25, ahead: 60, every: 2 }],
  'eden': [
    { name: 'stroll', from: [-60, 0, 90.5], to: [0, 0, 90.5], look: [200, 1.7, 90.5], above: [1.7, 1.7], step: 0.12, speed: 3 },
    { name: 'run', from: [105, 0, -36], to: [105, 0, 90], look: [105, 2, 300], above: [1.7, 1.7], step: 0.15, speed: 9 },
    { name: 'descent', from: [-220, 0, 260], to: [40, 0, 60], look: [40, 0, 40], lookTo: [60, 0, 30], above: [100, 2], step: 0.6, speed: 25, ahead: 60 }],
  'mars-college-2027': [
    ...[0, 1, 2].map((k) => ({ name: `figure${k}`, figure: k, open: { eye: [9.6, 26.5, -29.7], at: [49.9, 5.8, -79] }, from: [-10, 0, -10], to: [28, 0, -56], look: [50, 4, -79], above: [1.7, 1.7], step: 0.12, speed: 3 })),
    { name: 'stroll', from: [-10, 0, -10], to: [28, 0, -56], look: [50, 4, -79], lookTo: [60, 3, -92], above: [1.7, 1.7], step: 0.12, speed: 3 },
    { name: 'run', from: [-90, 0, 60], to: [-10, 0, -10], look: [50, 4, -79], lookTo: [60, 3, -92], above: [1.7, 1.7], step: 0.15, speed: 9 },
    { name: 'descent', from: [-200, 0, 170], to: [20, 0, -40], look: [50, 4, -79], lookTo: [60, 3, -92], above: [100, 2], step: 0.6, speed: 25, ahead: 60 }],
  'eden-2026': [
    { name: 'walk', from: [-60, 1.7, 90.5], to: [0, 1.7, 90.5], look: [200, 1.7, 90.5], step: 0.12, speed: 3 },
    { name: 'drive', from: [105, 2.4, -36], to: [105, 2.4, 100], look: [105, 2, 300], step: 0.24, speed: 12 },
    { name: 'flight', from: [-100, 40, 110], to: [60, 40, 60], look: [20, 0, 40], step: 0.4, speed: 25, ahead: 100 }],
};
// Places for pairs with and without a mend, eye and target.
export const PLACES = {
  'mars-bombay-beach': { yard: [[-1358, 1.65, 1107], [-1344, 1.2, 1093]], street: [[-1770, 1.8, 900], [-1770, 1.7, 1100]], over: [[-1500, 45, 720], [-1500, 0, 850]], sand: [[-600, 1.7, 500], [-540, 1.2, 470]] },
  'eden-2026': { avenue: [[-60, 1.7, 90.5], [200, 1.7, 90.5]], road: [[105, 2.4, -36], [105, 2, 300]], over: [[-100, 40, 110], [20, 0, 40]] },
  'mars-two': { camp: [[-60, 1.7, 62], [10, 1.7, 2]], over: [[-160, 45, 160], [0, 0, 0]] },
};
// #10772: sheets that lie a little up and throw a shadow, and borders between land and paving.
export const SHEETS = {
  'eden-2026': { pitchedge: [[89.5, 1.5, 110], [86, 0, 107]], pitchcorner: [[92, 2.2, 101], [85, 0, 97]], path: [[-56, 2.6, 90.5], [-49, 0, 90.5]], pathside: [[-40, 2.2, 95.5], [-35, 0, 92]], quay: [[138, 2.4, 29], [146.5, 0, 22]] },
};
// Places for plants with and without their shadow.
export const PLANTS = {
  'eden-2026': { avenue: [[-60, 1.7, 90.5], [200, 1.7, 90.5]], air: [[-75, 32, 125], [-15, 0, 85]] },
  'littlemartians-two': { glazed: [[-24, 1.7, 41], [-60, 0.5, 36]], air: [[-20, 16, 62], [-42, 0, 42]] },
};
