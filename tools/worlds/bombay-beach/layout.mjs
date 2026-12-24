// Bombay Beach and its land, as numbers: where the camp, the tyre ring, the town, the highway, the railway, the power
// line, the wash and the sea lie. `plan.mjs` draws it, `build.mjs` makes the world template from it.
//
// Frame: the frame of worlds/templates/mars-two.json. Metres, x = east, z = south (north is −z), the camp at [0, 0].
//
// Contains information from OpenStreetMap (https://www.openstreetmap.org/copyright), which is made available under the
// Open Database License (ODbL). Used: 24 features of one small extract (13 street ways A Avenue to H Avenue, Aisle of
// Palms and 1st to 4th Street, the 7 ways of 5th Street, Route 111, two railway ways, the café's point), rounded to
// 5 m. No building outline is used: every house here is invented, on this file's own spacing.
//
// The tyre ring, the middle strand of the wash and the shore are mars-two's own.

/** The town's centre (the coordinates in mars/viewer/engine/env/sun.ts) from the camp, m. */
export const TOWN = [-1460, 1230];
const at = (e, s) => [TOWN[0] + e, TOWN[1] + s];

/** How much of the land the world holds: one choice. Bounds are [west, north, east, south] in metres. `whole` is 4 km square with
 *  everything on the plan; `first` is 2.45 km from west to east and 2.7 km from north to south, with the camp, the road, the town, its
 *  beach and as much water as somebody wades or swims in; the open sea past it is drawn, not held. */
export const STAGES = { whole: [-2000, -2000, 2000, 2000], first: [-1950, -650, 500, 2048] };
export const STAGE = 'first';
const unit = (a, b) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]); return [(b[0] - a[0]) / l, (b[1] - a[1]) / l]; };
const r1 = (v) => Math.round(v * 10) / 10;
/** The same line with a point at every `step` metres or less. */
export const dense = (path, step) => [path[0], ...path.slice(1).flatMap((b, i) => { const a = path[i], n = Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / step); return Array.from({ length: n }, (_, k) => [0, 1].map((j) => a[j] + ((b[j] - a[j]) * (k + 1)) / n)); })];

export const RING = { at: [-170, -104], rx: 52, rz: 104, yaw: -0.087 };

// --- the town: avenues run north to south, 100 m apart; streets run west to east -----------------------------------
export const AVENUES = [['a', -410], ['b', -310], ['c', -210], ['d', -110], ['e', -10], ['f', 90], ['g', 190], ['h', 290], ['palms', 385]];
export const STREETS = [['1st', -405], ['2nd', -305], ['3rd', -205], ['4th', -5], ['5th', 190]];
const W = -410, E = 385, N = -405, S = 190;
export const TOWN_BOX = [at(W, N), at(E, S)];
export const avenueX = (id) => TOWN[0] + AVENUES.find(([a]) => a === id)[1];
export const streetZ = (id) => TOWN[1] + STREETS.find(([a]) => a === id)[1];

/** Avenue A goes on north to the highway: the way into town by car. */
export const ENTRY = [at(W, N), at(W, -595), at(-415, -780)];
export const HIGHWAY = [[-1970, -770], [-1670, -665], [-1410, -615], [-1220, -600], [-1035, -610], [-810, -645], [-605, -700], [-415, -780],
  [-260, -865], [-110, -965], [365, -1345], [710, -1625], [1865, -2555], [2210, -2775], [2510, -2890], [2875, -2950], [3425, -2875], [3775, -2745]].map(([e, s]) => at(e, s));
export const RAILWAY = [[-1865, -780], [-1675, -720], [-1435, -665], [-1150, -650], [-895, -675], [-660, -735], [-450, -815], [-260, -920],
  [-135, -1005], [75, -1175], [660, -1650], [1870, -2620],
  // past the extract's last railway point it is taken on beside the highway
  [2180, -2845], [2490, -2960], [2870, -3020], [3435, -2945], [3800, -2810]].map(([e, s]) => at(e, s));

/** A line `d` metres to the left of `path` as it runs (north-west of a line running north-east). */
export function beside(path, d) {
  return path.map((p, i) => {
    const a = path[Math.max(0, i - 1)], b = path[Math.min(path.length - 1, i + 1)], l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    return [Math.round(p[0] + ((b[1] - a[1]) / l) * d), Math.round(p[1] - ((b[0] - a[0]) / l) * d)];
  });
}
/** Not on the map data: the poles stand beyond the railway, along it. */
export const POWER = beside(RAILWAY, 22);

/** The camp's road: a dirt road from the camp, south of the tyre ring, to the east end of 1st Street. */
export const CAMP_ROAD = [[-30, 25], [-130, 62], [-300, 165], [-520, 335], [-740, 540], [-930, 720], [-1010, 795], at(E, N)];

/** The way to the highway: a dirt road from the camp's west end north, between the tyre ring and the camp, then straight
 *  over the flats to the highway where it comes nearest. */
export const HIGHWAY_JOINT = [-484, -609];
const NORTH = [[-95, 49], [-92, -190], HIGHWAY_JOINT];
/** The page draws a road as a curve through its points; close together they keep it straight up to its corner. */
export const NORTH_ROAD = dense(NORTH, 15).map((p) => p.map(r1));
/** How wide the ways are, metres: dirt roads, paved streets (the bus's wheels run 3.7 m from the middle), the highway. */
export const WIDTH = { dirt: 8, street: 8, highway: 12 };
/** From the camp to the town by car: the middle line, [x, z, width of the road from here on]. Between two points the
 *  straight line stays on the road. It ends on Avenue A before the inn. */
export const CAR_WAY = (() => {
  const line = [[NORTH[0][0], NORTH[0][1] - 6, WIDTH.dirt], ...NORTH.slice(1).map((p) => [...p, WIDTH.dirt])], here = HIGHWAY.findIndex((p) => p[0] > HIGHWAY_JOINT[0]), out = HIGHWAY.findIndex((p) => p[0] === ENTRY.at(-1)[0] && p[1] === ENTRY.at(-1)[1]);
  line.at(-1)[2] = WIDTH.highway;
  for (let i = here - 1; i >= out; i--) line.push([...HIGHWAY[i], i === out ? WIDTH.street : WIDTH.highway]);
  return [...line, [...ENTRY[1], WIDTH.street], [...ENTRY[0], WIDTH.street], [ENTRY[0][0], ENTRY[0][1] + 27, WIDTH.street]];
})();

// --- the bus's round -----------------------------------------------------------------------------------------------------
/** A bus is 10 m long and turns on a middle line of 10 m radius or more. LANE: how far its line lies from the road's
 *  middle. TURN: the radius of the round at the camp and of the one at the beach. The stops stand on the door's side.
 *  The bus has its door on the right and keeps to the right of the road; for a bus with its door on the left, DOOR turns
 *  the round about and the stops stay where they are. */
export const DOOR = 'right';
export const LANE = 2.5, TURN = 15, CORNER = 14;
/** The round in whole centimetres: its bends are pieces 1 m long, and 10 cm on those makes corners too sharp for a bus. */
const r2 = (v) => Math.round(v * 100) / 100;
/** The line `d` metres to the right of `path` as it is driven, its corners where the two moved sides meet. */
export function right(path, d) {
  return path.map((p, i) => {
    const u = i ? unit(path[i - 1], p) : unit(p, path[1]), v = i < path.length - 1 ? unit(p, path[i + 1]) : u;
    const n = [-u[1] - v[1], u[0] + v[0]], k = (2 * d) / (n[0] * n[0] + n[1] * n[1]);
    return [p[0] + n[0] * k, p[1] + n[1] * k];
  });
}
/** Every corner sharper than 10 degrees as an arc of radius `r`. */
export function rounded(path, r = CORNER) {
  const out = [path[0]];
  for (let i = 1; i + 1 < path.length; i++) {
    const p = path[i], u = unit(path[i - 1], p), v = unit(p, path[i + 1]), turn = Math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
    if (Math.abs(turn) < 0.17) { out.push(p); continue; }
    const t = r * Math.tan(Math.abs(turn) / 2), s = Math.sign(turn), a = [p[0] - u[0] * t, p[1] - u[1] * t], c = [a[0] - u[1] * s * r, a[1] + u[0] * s * r];
    const n = Math.max(3, Math.ceil(Math.abs(turn) / 0.2)), from = Math.atan2(a[1] - c[1], a[0] - c[0]);
    for (let k = 0; k <= n; k++) out.push([c[0] + r * Math.cos(from + (turn * k) / n), c[1] + r * Math.sin(from + (turn * k) / n)]);
  }
  return [...out, path.at(-1)];
}
/** The round at a road's end: in on the right-hand lane, a bend to the right, left about round `TURN` metres, a bend
 *  back and out on the other lane. */
function turnRound(end, before) {
  const u = unit(before, end), n = [-u[1], u[0]], f = LANE + CORNER, far = Math.sqrt((TURN + CORNER) ** 2 - f ** 2);
  const at = (a, b) => [end[0] + u[0] * a + n[0] * b, end[1] + u[1] * a + n[1] * b];
  const arc = (ca, cb, r, from, to, n) => Array.from({ length: n + 1 }, (_, i) => { const w = from + ((to - from) * i) / n; return at(ca + r * Math.cos(w), cb + r * Math.sin(w)); });
  const lean = Math.atan2(-f, far), way = Math.atan2(f, -far);
  return [...arc(0, f, CORNER, -Math.PI / 2, lean, 6), ...arc(far, 0, TURN, way, -way, 28), ...arc(0, -f, CORNER, -lean, Math.PI / 2, 6)];
}
const X = (id) => TOWN[0] + AVENUES.find(([a]) => a === id)[1], Z = (id) => TOWN[1] + STREETS.find(([a]) => a === id)[1];
/** The bus stays outside the camp: it turns west of the shelters, where the road leaves. */
export const BUS_ROAD = [[-95, 50], ...CAMP_ROAD.slice(1)];
/** Where the bus turns at the beach: the road goes on from the south end of Avenue D. */
export const BEACH_ROAD = [[X('d'), Z('5th')], [X('d'), 1640], [-1545, 1715]];
/** One closed way, first point again as the last. With the door on the right it is driven as written here: out of the camp, west on 1st Street, south on
 *  Avenue A past the inn, east on 5th Street, down to the beach and round, north on Avenue D, east on 2nd Street past the
 *  café, north on Avenue E and back by 1st Street. It meets no part of itself. */
export const BUS_ROUND = (() => {
  const camp = turnRound(BUS_ROAD[0], BUS_ROAD[1]), beach = turnRound(BEACH_ROAD.at(-1), BEACH_ROAD.at(-2));
  const out = rounded(right([...BUS_ROAD, [X('a'), Z('1st')], [X('a'), Z('5th')], ...BEACH_ROAD], LANE));
  const back = rounded(right([...BEACH_ROAD.slice().reverse(), [X('d'), Z('2nd')], [X('e'), Z('2nd')], [X('e'), Z('1st')], ...BUS_ROAD.slice().reverse()], LANE));
  const all = [...out.slice(0, -1), ...beach, ...back.slice(1, -1), ...camp].map(([x, z]) => [r2(x), r2(z)]);
  const line = all.filter((p, i) => !i || Math.hypot(p[0] - all[i - 1][0], p[1] - all[i - 1][1]) > 0.8);
  return DOOR === 'right' ? [...line, line[0]] : [...line, line[0]].reverse();
})();
/** The two rounds at its ends, off the roads. */
export const TURNS = [[BUS_ROAD[0], BUS_ROAD[1]], [BEACH_ROAD.at(-1), BEACH_ROAD.at(-2)]].map((e) => turnRound(...e).map(([x, z]) => [r2(x), r2(z)]));
/** The stops: at the road's outer edge, `STOP` metres from the bus's line; `drives` is the way of a bus with its door on
 *  the right, and turns the shelter's open side to the road. */
export const STOP = 3.5;
export const STOPS = [
  { id: 'inn', at: [X('a') - LANE - STOP, Z('1st') + 45], drives: 's' },
  { id: 'beach', at: [X('d') - LANE - STOP, 1620], drives: 's' },
  { id: 'cafe', at: [TOWN[0] - 85, Z('2nd') + LANE + STOP], drives: 'e' },
  { id: 'camp', on: [BUS_ROAD[1], BUS_ROAD[0]], t: 0.55 },   // driving in, before the round
].map((s) => {
  if (!s.on) return { ...s, dir: { s: [0, 1], e: [1, 0] }[s.drives] };
  const [a, b] = s.on, u = unit(a, b);
  return { id: s.id, dir: u, at: [r1(a[0] + (b[0] - a[0]) * s.t - u[1] * (LANE + STOP)), r1(a[1] + (b[1] - a[1]) * s.t + u[0] * (LANE + STOP))] };
});

// --- the train's two halts -----------------------------------------------------------------------------------------------
/** The train goes along the railway, there and back, between a halt across the highway from Avenue A and one where the
 *  rails come nearest to the camp. A halt stands `HALT` metres from the middle of the rails, on the highway's side. */
export const HALT = 3.2;
export const HALTS = [
  { id: 'town', on: [RAILWAY[6], RAILWAY[7]], t: 0.14 },
  { id: 'camp', on: [RAILWAY[10], RAILWAY[11]], t: 0.19 },
].map(({ id, on: [a, b], t }) => { const u = unit(a, b), rail = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]; return { id, dir: u, rail, at: [r2(rail[0] - u[1] * HALT), r2(rail[1] + u[0] * HALT)] }; });
/** From behind a halt on foot: over the highway to Avenue A, and over the flats to the tyre ring. */
const behind = ({ at, dir }) => [r1(at[0] - dir[1] * 1.4), r1(at[1] + dir[0] * 1.4)];
export const HALT_PATHS = [['town', [behind(HALTS[0]), [-1876, 444]]], ['camp', [behind(HALTS[1]), [-300, -330], [-185, -212]]]];

// --- the sea and the land above it ----------------------------------------------------------------------------------
/** The shore: a rough line of this file's own, not taken off any map. It is set by a few distances only: it comes down from the
 *  north-west, lies farthest south below the town, 380 m from 5th Street, and goes on unevenly to the east with small points. */
export const SHORE = [[-2900, 1390], [-2480, 1520], [-2050, 1680], [-1860, 1768], [-1620, 1808], [-1480, 1798], [-1340, 1820], [-1180, 1826], [-930, 1842], [-710, 1772], [-450, 1712],
  [-230, 1738], [0, 1750], [270, 1690], [500, 1704], [740, 1680], [930, 1740], [1120, 1790], [1580, 1890], [2020, 1920], [2600, 2000]];
/** Where the shore lies at `x`, metres south of the camp. */
export const shoreZ = (x) => { const i = Math.max(1, SHORE.findIndex(([a]) => a > x)), [a, b] = [SHORE[i - 1], SHORE[i]]; return a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]); };
/** The long low bank of earth between the town and its beach, open where the beach road and the beach path go through. It is low
 *  enough that the sea shows over it from 5th Street. */
export const BANK = { height: 1.1, width: 13, lines: [[[-1925, 1450], [-1800, 1468], [-1588, 1478]], [[-1552, 1478], [-1484, 1480]], [[-1456, 1480], [-1200, 1484], [-1078, 1482]]] };
export const SEA_LEVEL = -1.2;
/** A line's corners cut off twice (Chaikin), so that it runs as a curve. */
function curve(path) {
  for (let k = 0; k < 2; k++) path = [path[0], ...path.slice(1).flatMap((b, i) => { const a = path[i]; return [0.25, 0.75].map((t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]); }), path.at(-1)];
  return path.map(whole);
}
const whole = ([x, z]) => [Math.round(x), Math.round(z)];
/** What the water drew is never even: a sway of up to about 1 to either side, different for every line `d`. */
const sway = (i, d) => 0.6 * Math.sin(i * 1.13 + d * 0.7) + 0.4 * Math.sin(i * 2.41 + d * 1.9);
/** The old shore: from the town's east side it swings up north of 1st Street's level and comes down again at the green
 *  basin, with dark bushes along it. The pale flats lie between it and the water. */
export const OLD_SHORE = curve([[-1060, 1490], [-1040, 1200], [-900, 1000], [-650, 850], [-350, 730], [0, 640], [350, 585], [750, 610], [1100, 700], [1270, 765]]);
/** The flats below it lie in bands along its curve, [from, to] metres from its middle, dark, pale and salt-white in turn. */
export const BANDS = [[-10, 10, 'dark'], [10, 58, 'flat'], [58, 66, 'salt'], [66, 92, 'flat'], [92, 106, 'salt'], [106, 146, 'flat'], [146, 152, 'salt']];
const WAY = dense(OLD_SHORE, 40);
/** The line `d` metres below the old shore's middle; near its two ends the dark ground runs out to a point. */
const below = (d) => { const line = right(WAY, 1); return WAY.map((p, i) => { const e = Math.abs(d) > 10 ? d + sway(i, d) * 3 : (d + sway(i, d) * 4) * Math.min(1, (i + 0.2) / 3, (WAY.length - 0.8 - i) / 3); return whole([p[0] + (line[i][0] - p[0]) * e, p[1] + (line[i][1] - p[1]) * e]); }); };
export const band = ([from, to]) => [...below(from), ...below(to).reverse()];
/** The salt crust: how far up the beach it reaches from the water. */
export const CRUST = 16;
/** Past it the flats lie in bands along the water too, [from, to] metres up the beach: streaks of salt and of damp earth. */
export const SHORE_BANDS = [[0, CRUST, 'salt'], [CRUST, 58, 'flat'], [58, 70, 'salt'], [70, 112, 'mud'], [112, 119, 'salt'], [119, 175, 'flat'], [175, 186, 'mud'], [186, 193, 'salt']];
const upBeach = (d) => SHORE.map(([x, z]) => [x, z - d]), LOW = 8;
/** The line `d` metres up the beach, swaying more the farther it lies from the water. */
const up = (d) => (d <= 0 ? upBeach(d) : dense(upBeach(d), 60).map(([x, z], i) => whole([x, z + sway(i, d / 40) * (LOW + d / 30)])));
export const shoreBand = ([from, to]) => [...up(from), ...up(to).reverse()];
/** The rest of the flats: a rim along the last band of the old shore, the ground below the town, and the wide open part in an
 *  outline of few points (the page measures every point of the ground against every side of it). */
const LAST = BANDS.at(-1)[1], TOP = up(SHORE_BANDS.at(-1)[1]), inner = right(OLD_SHORE, 230).filter((_, i, l) => i % 5 === 0 || i === l.length - 1).map(whole);
const past = TOP.findIndex(([x]) => x > inner[0][0]);
export const FLATS = [...inner, [1450, 965], [1700, 965], [1930, 915], [2700, 890], ...TOP.slice(past).reverse()];
const townSide = dense([[-2900, 1180], [-2300, 1290], [-1960, 1440], [-1800, 1486], [-1075, 1494]], 60).map(([x, z], i) => whole([x, z + sway(i, 2) * 5]));
export const FLATS_RIMS = [[...below(LAST), ...inner.slice().reverse()], [...townSide, ...BANDS.map(([d]) => below(d)[0]), below(LAST)[0], inner[0], ...TOP.slice(0, past + 1).reverse()]];
/** All of them in one outline, for the land past the bounds. */
export const FAR_FLATS = [[-2900, 1180], [-2300, 1290], [-1960, 1440], [-1075, 1490], ...OLD_SHORE, [1450, 965], [1700, 965], [1930, 915], [3200, 880], [3200, 2400], [-2900, 2400]];
export const PIER = { from: [avenueX('e') + 30, 1780], to: [avenueX('e') + 45, 1900] };
export const BEACH = [avenueX('e') - 60, 1765];
/** The bushy wash: dark strands side by side from the highway down, [line, width]; the first is mars-two's own line. */
export const WASHES = [
  [[[59, -2348], [354, -1640], [531, -1227], [885, -578], [1239, 12], [1534, 425], [1711, 779]], 50],
  [[[330, -1690], [470, -1050], [720, -640], [1000, -260], [1180, 40], [1330, 330], [1420, 620]], 32],
  [[[560, -1500], [800, -900], [1120, -420], [1400, 0], [1600, 330], [1800, 700]], 28],
];
/** The green basin they widen into, widest where it meets the old shore, and the loose fan of bushes on the flats below. */
export const BASIN = [[1240, 0], [1420, 0], [1600, 250], [1800, 480], [1930, 760], [1920, 900], [1700, 950], [1450, 940], [1310, 840], [1330, 560], [1290, 250]];
export const FAN = [[1300, 900], [1920, 900], [2050, 1150], [1980, 1500], [1650, 1560], [1350, 1380], [1120, 1200]];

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
export const houses = () => [...spread(HOUSES), ...SOUTH.map(([id, along, back, kind, tone]) => ({ p: [X(id) + along, Z('5th') + back], front: 'n', kind, tone }))];
function spread(count) {
  const lots = [], xs = AVENUES.slice(0, 8), rows = STREETS.map(([id]) => Z(id));
  let i = 0;
  const lot = (p, front, walked = 0, on = '') => {
    if (LOTS.some(([x0, z0, x1, z1]) => p[0] > x0 - 6 && p[0] < x1 + 6 && p[1] > z0 - 6 && p[1] < z1 + 6)) return;
    const near = Math.min(...[INN.at, CAFE.at].map((q) => Math.hypot(q[0] - p[0], q[1] - p[1])));
    i++; if (near >= 32) lots.push({ p, front, on, key: hash(i, 1) + near / 1500 - walked, i });
  };
  for (const [id] of xs) for (let r = 0; r + 1 < rows.length; r++) for (let z = rows[r] + 25; z <= rows[r + 1] - 22; z += 25) for (const side of [-1, 1]) {
    if (id !== 'a' || side > 0) lot([X(id) + side * 17, z], side < 0 ? 'e' : 'w', LIVED[id] ?? 0, id);   // west of Avenue A is desert
  }
  for (const [id] of xs) { if (id === 'h') continue; lot([X(id) + 50, rows[0] + 17], 'n'); for (const e of [37, 63]) { lot([X(id) + e, rows.at(-1) - 17], 's', 0.6); lot([X(id) + e, rows.at(-1) + 19], 'n', 0.2); } }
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
export const PALMS = [...[-1, 1].flatMap((side) => Array.from({ length: 13 }, (_, i) => [X('palms') + side * 9, Z('1st') + 35 + i * 44])), ...[['c', 48], ['d', 15], ['d', 53]].map(([id, along]) => [X(id) + along, Z('5th') + 15])];
export const TOWN_POWER = [...[['a', '1st'], ['e', '1st']].map(([id, from]) => [[X(id) + 5.6, Z(from) + 12], [X(id) + 5.6, Z('5th') - 12]]), ...['b', 'd', 'f', 'h'].map((id) => [[X(id) - 7, Z('1st') + 12], [X(id) - 7, Z('5th') - 12]]), [[X('a') + 12, Z('3rd') + 7], [X('h') - 12, Z('3rd') + 7]], [[X('a') + 12, Z('5th') + 7], [X('h') - 12, Z('5th') + 7]]];

/** The beach: lines of old posts that walk out into the water, and what the water left. [what, [x, metres down the beach from the
 *  water's edge], yaw] */
const onBeach = (x, d) => [x, Math.round(shoreZ(x) + d)];
export const POSTS = [[[-1660, -29], [-1668, 32]], [[-1395, -15], [-1382, 45]], [[-1290, -19], [-1284, 41]]].map((l) => l.map(([x, d]) => onBeach(x, d)));
export const LEFT_THERE = [['boat', [-1600, -22], 0.5], ['boat', [-1352, -22], 2.2], ['wreck-caravan', [-1690, -45], 1.2], ['swings', [-1505, -15], 0.2], ['log', [-1478, -27], 0.9], ['log', [-1570, -18], 2.4], ['debris', [-1640, -36], 0], ['debris', [-1340, -41], 1], ['tire', [-1500, -35], 0.3], ['tire', [-1535, -16], 1.3], ['tire', [-1380, -34], 2]].map(([what, [x, d], r]) => [what, onBeach(x, d), r]);

/** Clip a path to a box [x0, z0, x1, z1] (its longest run inside), ends cut at the box. */
export function clip(path, [x0, z0, x1, z1]) {
  const runs = []; let cur = [];
  const inside = ([x, z]) => x >= x0 && x <= x1 && z >= z0 && z <= z1;
  const cut = (a, b) => {   // the part of a→b inside the box (Liang–Barsky)
    let t0 = 0, t1 = 1; const dx = b[0] - a[0], dz = b[1] - a[1];
    for (const [p, q] of [[-dx, a[0] - x0], [dx, x1 - a[0]], [-dz, a[1] - z0], [dz, z1 - a[1]]]) {
      if (p === 0) { if (q < 0) return null; continue; }
      const t = q / p; if (p < 0) t0 = Math.max(t0, t); else t1 = Math.min(t1, t);
    }
    return t0 < t1 ? [t0, t1].map((t) => [Math.round(a[0] + dx * t), Math.round(a[1] + dz * t)]) : null;
  };
  if (path.every(inside)) return path;
  for (let i = 1; i < path.length; i++) {
    const c = cut(path[i - 1], path[i]);
    if (!c) { if (cur.length > 1) runs.push(cur); cur = []; continue; }
    if (!cur.length) cur.push(c[0]);
    cur.push(c[1]);
    if (!inside(path[i])) { runs.push(cur); cur = []; }
  }
  if (cur.length > 1) runs.push(cur);
  const len = (p) => p.slice(1).reduce((s, q, i) => s + Math.hypot(q[0] - p[i][0], q[1] - p[i][1]), 0);
  return runs.sort((a, b) => len(b) - len(a))[0] ?? [];
}
