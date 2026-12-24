// The town of Bombay Beach on its lots, as data: where the houses, sheds, cars, trees and poles stand, and the places a
// Soul asks for by name. The land, the streets and the shore are layout.mjs's; build.mjs lays both.
//
// Every house here is invented and laid by a rule that gives the same town every time; no building outline is used.
import { AVENUES, STREETS, TOWN, avenueX, streetZ } from './layout.mjs';

// --- places a Soul asks for by name -----------------------------------------------------------------------------------
export const INN = { at: [avenueX('a') + 36, streetZ('1st') + 32], front: 'w' };
/** The drive-in: an open lot on the west side of Avenue E, below 3rd Street. Rows of old cars look west at a white wall; beside
 *  the lot, to the north, stands a long low house. */
export const DRIVE_IN = { sign: [avenueX('e') - 9, streetZ('3rd') + 62], house: [avenueX('e') - 30, streetZ('3rd') + 38], wall: [avenueX('e') - 74, streetZ('3rd') + 88],
  rows: [-20, -30, -40, -50].flatMap((x, r) => Array.from({ length: 5 }, (_, k) => [avenueX('e') + x + ((k * 7 + r * 3) % 5) * 0.3, streetZ('3rd') + 70 + k * 8 + (r % 2) * 3])).filter((_, i) => ![7, 13].includes(i)) };
/** Ground the houses leave free: the inn's lot and the drive-in's. [west, north, east, south] */
const LOTS = [[avenueX('a') + 4, streetZ('1st'), avenueX('a') + 50, streetZ('1st') + 80], [avenueX('e') - 82, streetZ('3rd') + 24, avenueX('e') - 4, streetZ('3rd') + 116]];
export const CAFE = { at: [TOWN[0] - 85, streetZ('2nd') + 20], front: 'n' };

// --- the houses -------------------------------------------------------------------------------------------------------
export const HOUSES = 102;
/** How much closer together the houses stand along an avenue: most on A and E. */
const LIVED = { a: 0.9, e: 0.9, c: 0.3, d: 0.3 };
/** Lots: both sides of every avenue, 25 m apart, 17 m off its middle, and one or two between every two avenues
 *  on 1st Street and on both sides of 5th Street. The houses take lots spread over the whole grid, closer together in the walked streets and
 *  toward the inn and the café; the others lie empty. The same every time: no randomness but this small hash. */
const hash = (i, k) => { let h = Math.imul(i + 11, 374761393) ^ Math.imul(k + 7, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
export const KINDS = ['trailer', 'caravan', 'shack', 'trailer', 'cottage', 'ruin', 'trailer', 'caravan', 'trailer', 'shack', 'cabin', 'trailer', 'shack', 'caravan', 'trailer', 'cottage', 'shack', 'trailer'];
/** The south side of 5th Street, from Avenue A to past Avenue E: [along the street from its avenue, back from it, kind, tone]. */
const SOUTH = [['a', 36, 20, 'trailer', 0.3], ['c', 34, 19, 'cottage', 0.1], ['c', 62, 21, 'shack', 0.6], ['d', 40, 19, 'trailer', 0.8], ['d', 66, 20, 'ruin', 0.4], ['e', 38, 21, 'caravan', 0.5]];
/** The lots taken by the hash, and after them the south side, so that a house more there changes no other. */
export const houses = () => [...spread(HOUSES), ...SOUTH.map(([id, along, back, kind, tone]) => ({ p: [avenueX(id) + along, streetZ('5th') + back], front: 'n', kind, tone }))];
function spread(count) {
  const lots = [], xs = AVENUES.slice(0, 8), rows = STREETS.map(([id]) => streetZ(id));
  let i = 0;
  const lot = (p, front, walked = 0, on = '') => {
    if (LOTS.some(([x0, z0, x1, z1]) => p[0] > x0 - 6 && p[0] < x1 + 6 && p[1] > z0 - 6 && p[1] < z1 + 6)) return;
    const near = Math.min(...[INN.at, CAFE.at].map((q) => Math.hypot(q[0] - p[0], q[1] - p[1])));
    i++; if (near >= 32) lots.push({ p, front, on, key: hash(i, 1) + near / 1500 - walked, i });
  };
  for (const [id] of xs) for (let r = 0; r + 1 < rows.length; r++) for (let z = rows[r] + 25; z <= rows[r + 1] - 22; z += 25) for (const side of [-1, 1]) {
    if (id !== 'a' || side > 0) lot([avenueX(id) + side * 17, z], side < 0 ? 'e' : 'w', LIVED[id] ?? 0, id);   // west of Avenue A is desert
  }
  for (const [id] of xs) { if (id === 'h') continue; lot([avenueX(id) + 50, rows[0] + 17], 'n'); for (const e of [37, 63]) { lot([avenueX(id) + e, rows.at(-1) - 17], 's', 0.6); lot([avenueX(id) + e, rows.at(-1) + 19], 'n', 0.2); } }
  const taken = [];
  for (const l of lots.sort((a, b) => a.key - b.key)) {
    if (taken.length === count) break;
    if (taken.some((t) => Math.hypot(t.p[0] - l.p[0], t.p[1] - l.p[1]) < 24)) continue;
    taken.push({ ...l, kind: KINDS[taken.length % KINDS.length], tone: hash(l.i, 2), jog: Math.round((hash(l.i, 3) - 0.5) * 3) });
  }
  return taken.sort((a, b) => a.p[0] - b.p[0] || a.p[1] - b.p[1]).map(({ p, front, kind, tone, jog, on }) => ({ p: /[ew]/.test(front) ? [p[0], p[1] + jog] : [p[0] + jog, p[1]], front, kind, tone, ...(LIVED[on] > 0.5 ? { busy: true } : {}) }));
}

/** What stands on the lots: a fence round every third (on Avenues A and E every second), and at every other house one thing at the roadside in front of it, some of
 *  them wrecks. */
export const PARKED = ['car', 'estate', 'none', 'wreck', 'car', 'car', 'palm', 'boat', 'none', 'wreck-caravan', 'estate', 'estate', 'palm', 'none', 'wreck'];
export const fenced = (h, i) => (h.busy ? i % 2 === 1 : i % 3 === 1) && h.kind !== 'ruin';
/** Palms on both sides of the Aisle of Palms, and the lines of poles through the town. */
export const PALMS = [...[-1, 1].flatMap((side) => Array.from({ length: 13 }, (_, i) => [avenueX('palms') + side * 9, streetZ('1st') + 35 + i * 44])), ...[['c', 48], ['d', 15], ['d', 53]].map(([id, along]) => [avenueX(id) + along, streetZ('5th') + 15])];
export const TOWN_POWER = [...[['a', '1st'], ['e', '1st']].map(([id, from]) => [[avenueX(id) + 5.6, streetZ(from) + 12], [avenueX(id) + 5.6, streetZ('5th') - 12]]), ...['b', 'd', 'f', 'h'].map((id) => [[avenueX(id) - 7, streetZ('1st') + 12], [avenueX(id) - 7, streetZ('5th') - 12]]), [[avenueX('a') + 12, streetZ('3rd') + 7], [avenueX('h') - 12, streetZ('3rd') + 7]], [[avenueX('a') + 12, streetZ('5th') + 7], [avenueX('h') - 12, streetZ('5th') + 7]]];

/** The beach: lines of old posts that walk out into the water, and what the water left. [what, at, yaw] */
export const POSTS = [[[-1660, 1628], [-1668, 1690]], [[-1395, 1652], [-1382, 1712]], [[-1290, 1655], [-1284, 1715]]];
export const LEFT_THERE = [['boat', [-1600, 1636], 0.5], ['boat', [-1352, 1648], 2.2], ['wreck-caravan', [-1690, 1612], 1.2], ['swings', [-1505, 1645], 0.2], ['log', [-1478, 1634], 0.9], ['log', [-1570, 1641], 2.4], ['debris', [-1640, 1622], 0], ['debris', [-1340, 1630], 1], ['tire', [-1500, 1625], 0.3], ['tire', [-1535, 1643], 1.3], ['tire', [-1380, 1634], 2]];
