// camera-reel/replay/worths.mjs: what ten typical happenings are worth by truth.mjs, as they begin and when they have gone on for a while. The
// table in README.md is this file's output; score.test.mjs holds the two together.
import { GRID, truthOf } from './truth.mjs';

const item = (what, who, since, end, more = {}) => ({ what, name: null, who: new Set(who), target: null, since, begun: what === 'walk' ? null : since, end, ended: true, lines: [], ...more });
const talk = (who, end, every = 5) => { const lines = Array.from({ length: Math.floor(end / every) }, (_, k) => item('line', [who[k % who.length]], k * every, k * every + 4)); return [item('talk', who, 0, end, { lines }), ...lines]; };
const busy = (who, end) => [item('activity', who, 0, end), ...[...who].map((b) => item('move', [b], 0, end))];
/** Name, its items, and after how many seconds it is "going on". */
export const TEN = [
  ['Five dance together', busy('abcde', 200), 100],
  ['Three dance together', busy('abc', 200), 100],
  ['Four talk, a line every 5 s', talk('abcd', 200), 101],
  ['Two talk, a line every 5 s', talk('ab', 200), 101],
  ['Two carry a beam', busy('ab', 200), 100],
  ['Two sit at a game together', [item('activity', ['a', 'b'], 0, 200)], 100],
  ['One paints', [item('act', ['a'], 0, 200)], 100],
  ['Two high-five (1 s)', [item('activity', ['a', 'b'], 0, 1)], null],
  ['One walks', [item('walk', ['a'], 0, 200)], 100],
  ['One glances about (1 s)', [item('act', ['a'], 0, 1)], null],
];
export const worths = () => TEN.map(([name, items, later]) => { const t = truthOf({ items, souls: new Set('abcde'), seconds: 200 }), at = (s) => t.worth[0][s / GRID]; return { name, first: at(.5), later: later === null ? null : at(later) }; });
export const worthTable = () => ['| Happening | As it begins | After 100 s |', '|---|---|---|', ...worths().map((w) => `| ${w.name} | ${w.first.toFixed(1)} | ${w.later === null ? 'over' : w.later.toFixed(1)} |`)].join('\n');
if (process.argv[1]?.endsWith('replay/worths.mjs')) console.log(worthTable());
