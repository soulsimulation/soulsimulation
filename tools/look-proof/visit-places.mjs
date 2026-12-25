// Where a visitor of each world goes: on foot along two ways, into one house, up high once. World metres, eye then what it looks at.
const p = (name, eye, at) => ({ name, eye, at });
export const WALKS = {
  martians: { address: 'https://soul.game/w/verdelis-eden/', places: [
    p('hall', [-5.8, -0.5, -27.1], [-16.7, 4.9, -6]), p('tree', [18, -0.5, 9], [30, 1.8, -3]), p('door', [-20.8, -0.5, -36], [-21.4, 0, -60]),
    p('outside', [-62, 1.2, -96], [-10, 12, -20]), p('plain', [130, 1.5, 12], [300, 4, -20]), p('habitat', [172, 1.2, -22], [190, 0.6, -45]),
    p('over', [-190, 70, 170], [0, 18, 0]), p('high', [-10, 260, 260], [0, 0, 0])] },
  eden: { address: 'https://soul.game/w/eden/', places: [
    p('canal', [130, 2.2, 32], [150, 4, 2]), p('market', [80, 1.8, 40], [68, 2, 30]), p('old-town', [139, 1.7, 80], [124, 3, 62]), p('harbour', [72, 5, 146], [96, 8, 188]),
    p('library', [78, 1.7, -4], [70, 1.2, -10]), p('cafe', [103, 1.7, 28], [100.5, 1.2, 22.5]), p('hill', [18, 34, 104], [84, 0, 14]), p('high', [60, 220, 260], [60, 0, 20])] },
  mars: { address: 'https://soul.game/w/mars-college-2027/', places: [
    p('patio', [2.2, 1.9, -4], [-6, 1.9, -15]), p('gallery', [-2.2, 2.2, -39], [-2.6, 1.9, -24]), p('outside', [-10, 4.5, 14], [-2, 1.5, -22]), p('kitchen', [9.3, 2.5, -24.5], [3, 1.6, -31]),
    p('yard', [26, 1.7, 10], [40, 1.5, -30]), p('campers', [-34, 1.7, -50], [-14, 1.5, -40]), p('over', [26, 9, 12], [-4, 1, -24]), p('high', [0, 150, 180], [0, 0, -20])] },
};
