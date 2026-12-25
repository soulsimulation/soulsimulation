// Where a visitor of each world goes: on foot along two ways, into one house, up high once. World metres, eye then what it looks at.
const p = (name, eye, at) => ({ name, eye, at });
export const WALKS = {
  martians: { address: 'https://soul.game/w/verdelis-eden/', places: [p('up', [-10, 260, 200], [-10, 0, 0])] },
  eden: { address: 'https://soul.game/w/eden/', places: [p('up', [60, 260, 260], [60, 0, 40])] },
  mars: { address: 'https://soul.game/w/mars-college-2027/', places: [p('up', [0, 160, 160], [0, 0, 0])] },
};
