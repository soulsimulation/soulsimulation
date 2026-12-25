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
  // two rooms, and their ceilings with the camera looking up
  'eden-rooms': { address: 'https://soul.game/w/eden/', places: [
    p('library', [78, 1.7, -4], [70, 1.2, -10]), p('library-up', [78, 1.7, -4], [73, 5, -8]), p('cafe', [103, 1.7, 28], [100.5, 1.2, 22.5]), p('cafe-up', [103, 1.7, 28], [101.2, 4.2, 24.5])] },
  mars: { address: 'https://soul.game/w/mars-college-2027/', places: [   // the camp as it stands since 25 Dec 2026: 10 m farther east, 5 m farther south
    p('patio', [12.2, 1.9, 1], [4, 1.9, -10]), p('gallery', [7.8, 2.2, -34], [7.4, 1.9, -19]), p('outside', [0, 4.5, 19], [8, 1.5, -17]), p('kitchen', [19.3, 2.5, -19.5], [13, 1.6, -26]),
    p('yard', [36, 1.7, 15], [50, 1.5, -25]), p('campers', [-24, 1.7, -45], [-4, 1.5, -35]), p('over', [36, 9, 17], [6, 1, -19]), p('high', [10, 150, 185], [10, 0, -15])] },
  // far land and horizon (#10677): from 300 m, 100 m and a Soul's height, out of the world
  'far-martians': { address: 'https://soul.game/w/verdelis-eden/', places: [
    p('300-north', [-10, 300, -30], [-200, 180, -1000]), p('300-southwest', [-10, 300, -30], [-760, 180, 610]), p('100-north', [-10, 100, -30], [-200, 80, -1000]), p('eye-out', [130, 1.5, 12], [300, 4, -20])] },
  'far-mars': { address: 'https://soul.game/w/mars-college-2027/', places: [
    p('300-north', [-10, 300, -30], [-200, 180, -1000]), p('300-southwest', [-10, 300, -30], [-760, 180, 610]), p('100-southwest', [-10, 100, -30], [-760, 72, 610]), p('eye-out', [36, 1.7, 60], [-760, 8, 700])] },
};
