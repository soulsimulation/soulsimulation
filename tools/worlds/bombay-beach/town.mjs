// The town of Bombay Beach on its lots, as data: where the homes, sheds, cars, trees and poles stand, the small lanes, and the
// places a Soul asks for by name. The land, the streets and the shore are layout.mjs's; build.mjs lays both.
//
// Every home here is invented and laid by a rule that gives the same town every time: a few zones, each with the share of its lots
// that is lived on, and a small hash that says which ones. How the lots and the small lanes lie, how full the parts of the town are (in round
// figures), where its named places stand (to some metres), and what homes, yards and places look like follow, by eye, what is seen from
// the air and from the streets. Nothing is traced; no building outline and no real house is used.
import { AVENUES, ENTRY, HIGHWAY, STOPS, STREETS, avenueX, shoreZ, streetZ } from './layout.mjs';

const X = avenueX, Z = streetZ, r2 = (v) => Math.round(v * 100) / 100;
/** The same every time: no randomness but this small hash. */
const hash = (i, k) => { let h = Math.imul(i + 11, 374761393) ^ Math.imul(k + 7, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
const yawOf = { s: 0, e: Math.PI / 2, n: Math.PI, w: -Math.PI / 2 };

// --- places a Soul asks for by name -----------------------------------------------------------------------------------
/** The inn stands back from Avenue A near 2nd Street, an open sandy lot before it. */
export const INN = { at: [X('a') + 36, Z('1st') + 69], front: 'w' };
export const CAFE = { at: [X('e') - 75, Z('2nd') + 20], front: 'n' };
export const MARKET = { at: [X('a') + 27, Z('3rd') - 25], front: 'w' };
export const FIRE_HOUSE = { at: [X('b') - 18, Z('3rd') - 21], front: 's' };
export const MAST = [X('a') + 73, Z('2nd') + 24];
/** The hall and its park: trees in two rows down Avenue C, a bare field behind. */
export const COMMUNITY_HALL = { at: [X('c') + 44, Z('3rd') + 26], front: 'n' };
export const PARK = [X('c') + 9, Z('3rd') + 10, X('c') + 48, Z('3rd') + 112];
/** A little theatre on Avenue E below 4th Street. */
export const THEATRE = { at: [X('e') - 20, Z('4th') + 95], front: 'e' };
/** The camping ground: bare sand west of Avenue A, with a track in. Caravans, [from the fire east, south, turn], round a fire. */
export const CAMPING = { at: [X('a') - 38, Z('3rd') + 160], track: [[X('a'), Z('3rd') + 160], [X('a') - 35, Z('3rd') + 160]], vans: [[-14, -9, 0.9], [-15, 4, 1.7], [-6, 13, 2.8], [7, 12, 3.6], [-5, -15, 0.1]] };
export const CHURCH = { at: [X('h') + 40, Z('4th') + 25], front: 'n' };
/** North of the town, across 1st Street, on open ground with a gravel yard. */
export const NORTH_HALL = { at: [X('h') + 55, Z('1st') - 62], front: 's' };
/** In the corner south-west of the turnoff from the highway to Avenue A: 17 m before the avenue and 14.5 m from the middle of the highway, square to it. */
export const WELCOME = (() => {
  const [x, z] = ENTRY.at(-1), i = HIGHWAY.findIndex((p) => p[0] === x), before = HIGHWAY[i - 1], l = Math.hypot(x - before[0], z - before[1]), u = [(x - before[0]) / l, (z - before[1]) / l], n = [-u[1], u[0]];   // along the highway to the north-east; toward the town
  const at = [r2(x - 17 * u[0] + 14.5 * n[0]), r2(z - 17 * u[1] + 14.5 * n[1])], yaw = Math.round(Math.atan2(-n[0], -n[1]) * 1000) / 1000;
  /** A place by the sign: `a` to the right of who reads it, `b` toward them. */
  const by = (a, b) => [r2(at[0] + a * Math.cos(yaw) + b * Math.sin(yaw)), r2(at[1] - a * Math.sin(yaw) + b * Math.cos(yaw))];
  return { at, yaw, bed: [[-5, -1.4], [-4.3, -2.5], [-2, -2.9], [1, -2.8], [3.4, -2.6], [5, -1.6], [5.3, 0.4], [4.7, 1.9], [3.3, 2.9], [1.6, 3.4], [-0.1, 3.1], [-1.4, 2.2], [-3, 1.2], [-4.6, 0.1]].map(([a, b]) => by(a, b)), palm: by(3.85, -0.9), edging: by(1.7, 0.9),
    /** Loose, longer behind the board than before it; the foot of the left log stays free. [place, turn, size] */
    aloes: [[-0.55, 0.5, 0.2, 1.05], [0.5, 0.65, 3.3, 1], [-4.3, -1.15, 0.5, 1], [-3.45, -0.55, 2.9, 1.15], [-2.5, -0.95, 0.1, 1.1], [-1.65, -0.5, 3.5, 1.15], [-0.75, -0.8, 0.4, 1.15], [0.15, -0.45, 1.9, 1.05], [0.95, -0.75, 2.7, 1.15], [1.9, -0.85, 0, 1.05], [-3.3, -1.65, 3.8, 1.15], [-2.15, -1.8, 0.7, 1.2], [-1.05, -1.65, 3, 1.15], [0, -1.7, 0.2, 1.2], [1.1, -1.75, 3.6, 1.1], [2.3, -1.6, 0.6, 1.1], [-2.45, 0.05, 1.9, 0.95]].map(([a, b, turn, s]) => [by(a, b), Math.round((yaw + turn) * 100) / 100, s]) };
})();
/** The wall of old sets, at the edge of 4th Street between Avenues G and H. */
export const SETS = { at: [X('g') + 57, Z('4th') - 9], front: 's' };
/** The drive-in: an open lot on the west side of Avenue E, below 3rd Street. Rows of old cars look west at a white wall; beside
 *  the lot, to the north, stands a long low house. */
export const DRIVE_IN = { sign: [X('e') - 9, Z('3rd') + 62], house: [X('e') - 26, Z('3rd') + 36], wall: [X('e') - 48, Z('3rd') + 88],
  rows: [-14, -22, -30, -38].flatMap((x, r) => Array.from({ length: 5 }, (_, k) => [X('e') + x + ((k * 7 + r * 3) % 5) * 0.3, Z('3rd') + 70 + k * 8 + (r % 2) * 3])).filter((_, i) => ![7, 13].includes(i)) };

/** Ground the lots leave free, [west, north, east, south]. */
const KEPT = [[THEATRE.at[0] - 11, THEATRE.at[1] - 9, X('e') - 4, THEATRE.at[1] + 9], [X('a') + 4, Z('1st') + 51, X('a') + 53, Z('2nd') - 5], [CAFE.at[0] - 11, Z('2nd') + 5, CAFE.at[0] + 11, Z('2nd') + 36], [X('a') + 4, Z('3rd') - 44, X('a') + 45, Z('3rd') - 4],
  [X('b') - 31, Z('3rd') - 44, X('b') - 5, Z('3rd') - 4], [MAST[0] - 6, MAST[1] - 6, MAST[0] + 6, MAST[1] + 6], [PARK[0], PARK[1], X('c') + 62, Z('3rd') + 44], PARK, [X('h') + 28, Z('4th') + 6, X('h') + 52, Z('4th') + 44],
  [SETS.at[0] - 9, Z('4th') - 22, SETS.at[0] + 9, Z('4th') - 4], [X('e') - 50, Z('3rd') + 24, X('e') - 4, Z('3rd') + 114]];
const kept = ([x0, z0, x1, z1]) => KEPT.some((k) => x0 < k[2] && k[0] < x1 && z0 < k[3] && k[1] < z1) || STOPS.some(({ at: [x, z] }) => x > x0 - 4 && x < x1 + 4 && z > z0 - 4 && z < z1 + 4);

// --- the lots ---------------------------------------------------------------------------------------------------------
/** Small dirt lanes through the middle of the blocks north of 3rd Street. */
export const LANE_WIDTH = 4;
export const LANES = [Z('1st') + 47, Z('2nd') + 51].map((z) => [[X('a'), z], [X('palms'), z]]);
/** The lots: north of 3rd Street they hang on the numbered streets, five to a block side; south of it on the avenues, nine to a side. */
const ON_STREETS = [{ front: Z('1st') + 9, to: 'n', deep: 35 }, { front: Z('2nd') - 9, to: 's', deep: 41 }, { front: Z('2nd') + 9, to: 'n', deep: 39 }, { front: Z('3rd') - 9, to: 's', deep: 37 }];
const ON_AVENUES = [{ from: Z('3rd') + 9, to: Z('4th') - 9 }, { from: Z('4th') + 9, to: Z('5th') - 13 }];
/** How full the town is, zone by zone: the share of the zone's lots that is lived on. A lot belongs to the first zone it lies in. */
const ZONES = [
  { name: 'round the park', share: 0.5, holds: (x, z) => x > PARK[0] - 55 && x < PARK[2] + 45 && z > PARK[1] && z < PARK[3] + 20 },
  { name: 'the north-east corner', share: 0.6, holds: (x, z) => x > X('h') && z < Z('2nd') },
  { name: 'north', share: 0.76, holds: (x, z) => z < Z('3rd') },
  { name: 'middle', share: 0.71, holds: (x, z) => z < Z('4th') },
  { name: 'south', share: 0.65, holds: () => true }];
const DEEP = 40;

/** One in so many. Trailers above all; some low houses, a few caravans lived in, a few fallen in. */
const HOMES = ['trailer', 'trailer', 'house', 'trailer', 'caravan', 'trailer', 'trailer', 'house', 'trailer', 'trailer', 'ruin', 'trailer', 'house', 'trailer', 'trailer', 'caravan', 'trailer', 'house', 'trailer', 'trailer'];
/** Every lot of the grid: `p` the middle of its front line, `y` its turn (its front to the street), `w` wide, `deep`; `home` if it is lived on. */
export const lots = (() => {
  const all = [], ids = AVENUES.map(([id]) => id); let n = 0;
  const side = (list) => all.push(...list.filter((l) => !kept(l.box)).map((l) => ({ ...l, i: ++n })));
  const lot = (p, front, w, deep) => { const y = yawOf[front], s = Math.round(Math.sin(y)), c = Math.round(Math.cos(y)), a = [p[0] - (c * w) / 2, p[1] - (s * w) / 2], b = [p[0] + (c * w) / 2 - s * deep, p[1] + (s * w) / 2 - c * deep]; return { p, y, w, deep, box: [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])] }; };
  for (const { front, to, deep } of ON_STREETS) ids.slice(1).forEach((_, k) => { const x0 = X(ids[k]) + 8, w = (X(ids[k + 1]) - 8 - x0) / 5; side(Array.from({ length: 5 }, (_, i) => lot([r2(x0 + (i + 0.5) * w), front], to, w, deep))); });
  for (const { from, to } of ON_AVENUES) ids.slice(1).forEach((_, k) => [0, 1].forEach((e) => { const deep = Math.min(DEEP, (X(ids[k + 1]) - X(ids[k])) / 2 - 10), w = (to - from) / 9, x = e ? X(ids[k + 1]) - 9 : X(ids[k]) + 9; side(Array.from({ length: 9 }, (_, i) => lot([x, r2(from + (i + 0.5) * w)], e ? 'e' : 'w', w, deep))); }));
  // each zone's lots in the order the hash gives, its share of them lived on
  const zoneOf = (l) => ZONES.find((z) => z.holds((l.box[0] + l.box[2]) / 2, (l.box[1] + l.box[3]) / 2));
  for (const zone of ZONES) { const its = all.filter((l) => zoneOf(l) === zone).sort((a, b) => hash(a.i, 1) - hash(b.i, 1)); its.slice(0, Math.round(its.length * zone.share)).forEach((l) => { l.home = true; }); }
  let h = 0; for (const l of all) if (l.home) l.kind = HOMES[h++ % HOMES.length];
  return all;
})();
/** A place on a lot: `a` metres along its front to the right as one looks out to the street, `b` back from the front line. */
export const on = (l, a, b) => { const s = Math.sin(l.y), c = Math.cos(l.y); return [r2(l.p[0] + c * a - s * b), r2(l.p[1] - s * a - c * b)]; };

/** What stands on one lot: [what, place, turn, tone or variant]. The home, and with it sheds, shade, cars, a tree, heaps, a fence. */
function lotThings(l) {
  const h = (k) => hash(l.i, k), out = [], flip = l.home && h(42) < 0.35 ? -1 : 1, put = (what, a, b, turn = 0, tone = 0) => out.push({ what, p: on(l, flip * a, b), r: l.y + turn, tone });   // flip: the home on the other side of its lot
  const full = h(9) < 0.2, side = l.w > 18 ? 1 : 0;
  if (h(50) < (l.home ? 0.18 : 0.45)) put('bush', (h(51) < 0.5 ? -1 : 1) * (l.w / 2 - 1), 3 + h(52) * 26, h(53) * 6, h(54));
  if (!l.home) {   // empty lots: bare sand, here and there a bush, a tree, a wreck or a heap
    if (h(10) < 0.12) return put('tree', (h(11) - 0.5) * 8, 14 + h(12) * 14, h(13) * 6), out;
    if (h(14) < 0.1) put('wreck', (h(15) - 0.5) * 7, 10 + h(16) * 12, h(17) * 6, h(18)); else if (h(14) < 0.24) put('heap', (h(15) - 0.5) * 8, 12 + h(16) * 16, h(17) * 6, h(18));
    return out;
  }
  const back = { trailer: 11.5, house: 11, caravan: 9.5, ruin: 11 }[l.kind] + h(2) * 4, a = { trailer: -4, house: -2, caravan: -3.6, ruin: -2 }[l.kind] - side * (0.4 + h(43) * 0.8);
  out.push({ what: l.kind, p: on(l, flip * a, back), r: l.y + (h(44) - 0.5) * 0.09 + (l.kind === 'trailer' && flip < 0 ? Math.PI : 0), tone: h(3), home: true });   // a trailer's door looks to the yard
  // what leans on the wall by the door, or on the back
  if (l.kind === 'trailer' && h(45) < 0.6) put('lean', flip * (flip * a + 0.5), back - 5.68, 0, h(46)); if (l.kind === 'house' && h(45) < 0.7) put('lean', flip * (flip * a - 3), back - 3.42, 0, h(46));
  const shade = l.kind === 'caravan' && h(5) < 0.5; if (shade) put('shade', 3.6, 8.5);
  if (h(6) < 0.62 && l.kind !== 'ruin') put('hut', h(7) < 0.5 ? 5.2 : -4.6, 25.5 + h(8) * 5, h(7) < 0.5 ? 0.02 : -0.03, h(19));
  if (h(20) < 0.62 && l.kind !== 'ruin' && !shade) put(h(21) < 0.72 ? 'car' : 'pickup', 4.9 + side, l.kind === 'house' ? 3.4 : 4 + h(22) * 3, h(23) < 0.5 ? 0 : Math.PI, h(24));
  // a shaggy hedge along the side its home stands on, or two pieces of it across the back of the yard
  if (l.kind !== 'ruin' && h(55) < 0.26) for (const b of h(56) < 0.5 ? [9] : [9, 15.2]) put('hedge', -(l.w / 2 - 0.5), b, Math.PI / 2, h(57));
  if (l.kind !== 'ruin' && h(58) < 0.14) for (const a2 of [-3.1, 3.1]) put('hedge', a2, l.deep - 2, 0, h(57));
  if (h(25) < 0.25) put('tree', 5.4 + side, 17.5 + h(26) * 3, h(27) * 6, h(28));
  else if (h(25) < 0.33) put('palm', -7.1, 4, h(27) * 6);
  if (full) { put('heap', 5 + side, 13, h(29) * 6, h(30)); put('heap', 0.5, 23.4, h(31) * 6, h(32)); put('wreck', 0.8, 31.5, 1.2 + h(33), h(34)); }
  else if (h(35) < 0.3) put('heap', 0.8, 23.2 + h(36) * 3, h(37) * 6, h(38));
  if (l.kind === 'ruin') put('debris', 4.6, 9, h(39) * 6);
  else if (h(40) < 0.5) out.push(((what) => ({ what, p: on(l, 0, 0.6), r: l.y, tone: 0 }))(h(41) < 0.22 && !side ? 'boards' : side ? 'fence-wide' : 'fence'));
  return out;
}
export const town = () => lots.flatMap(lotThings).map((t, i) => ({ ...t, i }));
/** The homes alone, in the order of their names. */
export const houses = () => town().filter((t) => t.home);

// --- trees and poles ---------------------------------------------------------------------------------------------------
/** Round desert trees: the park's two rows, and a dense row north of 1st Street toward its east end. [place, size] */
export const TREES = [...Array.from({ length: 9 }, (_, i) => [[X('c') + 12 + (i % 2) * 1.5, Z('3rd') + 14 + i * 11], 0.7 + (i % 3) * 0.12]), ...Array.from({ length: 5 }, (_, i) => [[X('c') + 38 + (i % 2) * 3, Z('3rd') + 52 + i * 12], 0.75 + (i % 2) * 0.15]),
  ...Array.from({ length: 24 }, (_, i) => [[X('f') + 52 + i * 5.6 + hash(i, 51), Z('1st') - 13 - hash(i, 52) * 2], 0.55 + hash(i, 53) * 0.25]).filter(([[x]]) => Math.abs(x - X('h') - 4) > 6)];
/** A few road signs where an avenue meets 1st or 3rd Street, and a few hydrants along the streets. [place, turn] */
export const SIGNS = [['b', '1st', 1], ['d', '1st', 1], ['f', '1st', 1], ['h', '1st', 1], ['c', '3rd', -1], ['e', '3rd', -1], ['g', '3rd', 1], ['d', '4th', 1]].map(([a, z, k]) => [[X(a) + k * 6.6, Z(z) + k * 6.6], k > 0 ? 0 : Math.PI]);
export const HYDRANTS = [['b', '2nd'], ['e', '2nd'], ['g', '2nd'], ['c', '4th'], ['f', '4th'], ['e', '5th']].map(([a, z]) => [X(a) + 7, Z(z) - 6.6]);
/** Fan palms are few: some along the Aisle of Palms, four in a row on 2nd Street, one here and there. */
export const PALMS = [...[25, 72, 128, 178, 245, 330, 432, 520].map((z) => [X('palms') - 6.2, Z('1st') + z]), ...[0, 1, 2, 3].map((i) => [X('f') + 52 + i * 3.4, Z('2nd') - 6.4]), [X('d') + 12, Z('2nd') + 6.6], [X('g') + 26, Z('3rd') - 6.4]];
/** Lines of poles: along Avenue A, down the lanes, on the north side of 4th and 5th Street, and down every second avenue below 3rd. Their
 *  poles stand between the avenues, not on them. */
export const POLES = [...[...LANES.map(([[, z]]) => z - LANE_WIDTH / 2 - 0.7), Z('4th') - 6.4, Z('5th') - 6.4].map((z) => ({ line: [[X('a') + 25, z], [X('palms') - 20, z]], spacing: 50 })),
  { line: [[X('a') + 5.8, Z('1st') - 330], [X('a') + 5.8, Z('5th') - 15]], spacing: 41 }, ...['c', 'e', 'g'].map((id) => ({ line: [[X(id) + 6.2, Z('3rd') + 20], [X(id) + 6.2, Z('5th') - 15]], spacing: 40 }))];

/** The beach: lines of old posts that walk out into the water, and what the water left. [what, [x, metres down the beach from the
 *  water's edge], yaw] */
const onBeach = ([x, d]) => [x, Math.round(shoreZ(x) + d)];
export const POSTS = [[[-1660, -29], [-1668, 32]], [[-1395, -15], [-1382, 45]], [[-1290, -19], [-1284, 41]]].map((l) => l.map(onBeach));
export const LEFT_THERE = [['boat', [-1600, -22], 0.5], ['boat', [-1352, -22], 2.2], ['wreck-caravan', [-1690, -45], 1.2], ['swings', [-1505, -15], 0.2], ['log', [-1478, -27], 0.9], ['log', [-1570, -18], 2.4], ['debris', [-1640, -36], 0], ['debris', [-1340, -41], 1], ['tire', [-1500, -35], 0.3], ['tire', [-1535, -16], 1.3], ['tire', [-1380, -34], 2]].map(([what, at, r]) => [what, onBeach(at), r]);

/** What people built on the beach, in the manner of what stands on that beach, none a copy of a real one: [kind, x, metres down the beach from the water's edge (minus: on land), turn, size, name, title, what, other names]. */
export const WORKS = [
  ['sea-swing@1', -1612, 3.2, Math.PI, 1, 'swing-in-the-sea', 'The Swing in the Sea', 'A swing that stands out in the shallow water of the Salton Sea.', ['swing', 'sea swing', 'swing in the water']],
  ['pipe-ribs@1', -1440, -262, 0.15, 1.3, 'the-ribs', 'The Ribs', 'Seven bent ribs of rusty pipe beside the path to the beach. One can walk through them.', ['ribs', 'pipe ribs', 'whale']],
  ['post-ring@1', -1428, -172, 0, 1.3, 'the-post-ring', 'The Ring of Posts', 'Old pier posts in a ring, with coloured bottles on their tops.', ['ring of posts', 'bottle posts', 'bottles']],
  ['tyre-tower@1', -1500, -92, 0.4, 1.5, 'the-tyre-tower', 'The Tyre Tower', 'A leaning tower of painted tyres with a tin star on top.', ['tyre tower', 'tire tower', 'tin star']],
  ['tin-sails@1', -1514, -42, 0.5, 1.8, 'the-tin-sails', 'The Tin Sails', 'Three masts of drift wood with sails of sheet metal.', ['tin sails', 'the ship', 'metal sails']],
  ['drift-figures@1', -1552, -26, 0.1, 1.5, 'the-figures', 'The Figures', 'Five tall figures of drift wood and old cloth that look out over the water.', ['figures', 'statues', 'drift wood people']],
].map(([def, x, d, r, s, name, title, what, aliases]) => ({ def, p: [x, r2(shoreZ(x) + d)], r, s, name, title, what, aliases }));
/** Dark stumps of an old pier, in two uneven rows. */
export const STUMPS = Array.from({ length: 13 }, (_, i) => [r2(-1652 + (i >> 1) * 3.4 + hash(i, 71)), (i % 2) * 2.6 - 24 + (i >> 1) * 2.1 + hash(i, 72)]).map(([x, d]) => [x, r2(shoreZ(x) + d)]);

// --- what people left on a few lots ---------------------------------------------------------------------------------------
const lotOf = (i) => lots.find((l) => l.i === i);
/** On lots nobody lives on, each another story: [thing, lot, metres to the right, metres back, turn]. */
export const LEFT_ON_LOTS = [
  ['boat', 91, 0.5, 17, 0.7], ['flat-tire', 91, 4.6, 12, 0], ['flat-tire', 91, 5.1, 12.7, 1], ['tire', 91, -4.4, 14, 2.1], ['heap-boards', 91, -4.5, 29, 0.3],
  ['heap-boards', 133, 4.6, 24, 1.9], ['wreck', 133, -3.8, 27, 2.4], ['flat-tire', 133, 2.1, 12.4, 0.5],
  ['wreck-caravan', 221, 1.5, 20, 1.3], ['heap-tyres', 221, -5, 29, 0.9], ['flat-tire', 221, 6.1, 15, 0.2], ['tire', 221, 6.8, 16.4, 1.1],
  ['heap-boat', 198, -2, 16, 2.6], ['heap-boards', 198, 5.5, 26, 1.2],
  ['fence-fallen', 103, -7.4, 12, 1.5], ['fence-fallen', 91, 7, 24, 1.4], ['fence-fallen', 221, -8.4, 9, 1.5], ['fence-fallen', 221, -8.1, 19, 1.66], ['pallets', 91, -5.2, 24, 0.35], ['pallets', 133, 5.4, 18, 1.1],
].map(([what, i, a, b, turn]) => { const l = lotOf(i); return { what, p: on(l, a, b), r: r2(l.y + turn) }; });
/** Where somebody burnt what was left: [place, half its width]. */
export const BURNT = [[133, -1, 13, 1.5], [198, 5, 12, 1.05]].map(([i, a, b, r]) => [on(lotOf(i), a, b), r]);
/** Ways trodden from the street to a door. */
export const TRODDEN = [62, 96, 134, 200, 213, 223].map((i) => { const l = lotOf(i), home = houses().find(({ p: [x, z] }) => x > l.box[0] && x < l.box[2] && z > l.box[1] && z < l.box[3]);
  const back = -((home.p[0] - l.p[0]) * Math.sin(l.y) + (home.p[1] - l.p[1]) * Math.cos(l.y)), side = (home.p[0] - l.p[0]) * Math.cos(l.y) - (home.p[1] - l.p[1]) * Math.sin(l.y), door = back - 3.6;
  return [on(l, side * 0.2 + 0.8, -2.5), on(l, side * 0.4 + 0.5, door * 0.35), on(l, side * 0.9 + 0.6, door * 0.7), on(l, side, door)]; });
