// Bombay Beach and its land, as numbers: where the camp, the tyre ring, the town, the highway, the railway, the power
// line, the wash and the sea lie. `plan.mjs` draws it, `build.mjs` makes the world template from it.
//
// Frame: the frame of worlds/templates/mars-two.json. Metres, x = east, z = south (north is −z), the camp at [0, 0].
//
// Contains information from OpenStreetMap (https://www.openstreetmap.org/copyright), which is made available under the
// Open Database License (ODbL). Used: 24 features of one small extract (13 street ways A Avenue to H Avenue, Aisle of
// Palms and 1st to 4th Street, the 7 ways of 5th Street, Route 111, two railway ways, the café's point), rounded to
// 5 m. No building outline is used: every house here is invented; how the lots lie follows, by eye, what is seen from the air.
//
// The tyre ring and the middle strand of the wash are mars-two's own. The shore, the bank, the beach and the pier are this file's:
// set by eye after what is seen from the air and from the town, not off the map and not traced from a picture.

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
/** The outline of the gravel, metres from the middle of a street: the stones begin some 2 m inside it (soft-ground.ts), at the asphalt. */
const GRAVEL_AT = 1.9;
/** The blocks between two streets as one outline: it goes from block to block and back on one and the same line, so nothing lies on the avenues. */
const SIDE = 3;   // points on one side of a block: an outline has 512 at most
const inOne = (row) => {
  const [top, right, bottom, left] = [0, 1, 2, 3].map((k) => (b) => b.slice(k * SIDE, (k + 1) * SIDE)), last = row.length - 1;
  const there = row.flatMap((b, i) => [...(i ? left(b).slice(SIDE - 1) : []), ...top(b), ...(i < last ? right(b).slice(0, 2) : right(b))]), back = row.slice().reverse().flatMap((b, k) => { const i = last - k; return [...(i < last ? right(b).slice(1) : []), ...bottom(b), ...(i ? left(b).slice(0, SIDE) : left(b))]; });
  return [...there, ...back];
};
/** Several pieces as one outline: from each to the next over their shortest gap, and back on the same line. */
export const together = ([a, ...more]) => {
  if (!more.length) return [...a, a[0]];
  let best = Infinity, o = 0, s = 0; const b = more[0];
  a.forEach((p, i) => b.forEach((q, j) => { const d = Math.hypot(p[0] - q[0], p[1] - q[1]); if (d < best) [best, o, s] = [d, i, j]; }));
  return [...a.slice(0, o + 1), ...together([[...b.slice(s), ...b.slice(0, s)], ...more.slice(1)]), ...a.slice(o), a[0]];
};
/** The ground of the lots, one row of blocks at a time: it stops some metres short of the middle of every street, nowhere in a straight line. */
export const YARDS = STREETS.slice(1).map(([, s1], j) => inOne(AVENUES.slice(1).map(([, e1], i) => {
  const [x0, z0] = at(AVENUES[i][1] + GRAVEL_AT, STREETS[j][1] + GRAVEL_AT), [x1, z1] = at(e1 - GRAVEL_AT, s1 - GRAVEL_AT), by = (v) => Math.sin(v / 9) * 0.15 + Math.sin(v / 23 + i) * 0.2, some = (a, b) => Array.from({ length: SIDE }, (_, k) => a + ((b - a) * k) / SIDE);
  return [...some(x0, x1).map((x) => [r1(x), r1(z0 + by(x))]), ...some(z0, z1).map((z) => [r1(x1 + by(z)), r1(z)]), ...some(x1, x0).map((x) => [r1(x), r1(z1 + by(x))]), ...some(z1, z0).map((z) => [r1(x0 + by(z)), r1(z)])];
})));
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
  return [...line, [...ENTRY[1], WIDTH.street], [...ENTRY[0], WIDTH.street], [ENTRY[0][0], ENTRY[0][1] + 62, WIDTH.street]];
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
/** The shore: a rough line of this file's own, by eye after what is seen from the air, not taken off any map and not traced. It
 *  comes down from the north-west, lies farthest south below the town, 380 m from 5th Street, and goes on unevenly to the east with small points. */
export const SHORE = [[-2900, 1390], [-2480, 1520], [-2050, 1680], [-1860, 1768], [-1620, 1808], [-1480, 1798], [-1340, 1820], [-1180, 1826], [-930, 1842], [-710, 1772], [-450, 1712],
  [-230, 1738], [0, 1750], [270, 1690], [500, 1704], [740, 1680], [930, 1740], [1120, 1790], [1580, 1890], [2020, 1920], [2600, 2000]];
/** Where the shore lies at `x`, metres south of the camp. */
export const shoreZ = (x) => { const i = Math.max(1, SHORE.findIndex(([a]) => a > x)), [a, b] = [SHORE[i - 1], SHORE[i]]; return a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]); };
/** Where the page's own ground ends and the far land's begins. Not at the stage's bounds: the page takes the box of the ground's tiles, rounds it
 *  to whole hundreds toward the middle (`streamSnapshot` in v2-engine/source/stream-scene.ts), and draws the tiles that box touches. */
export const DRAWN = (() => { const tiles = (b, m) => b.map((v, i) => (i < 2 ? Math.floor(v / m) : Math.ceil(v / m)) * m); return tiles(tiles(STAGES[STAGE], 64).map((v) => Math.trunc(v / 100) * 100), 64); })();
/** Metres past the edge of the page's own ground, west or east. */
const pastDrawn = (x) => Math.max(DRAWN[0] - x, 0, x - DRAWN[2]);
/** The far land draws its shore smoothed (`roundPast` in gen-mesh/beyond.ts), what is painted and the lake follow the line itself. So past the edge the
 *  line is given as smooth as it will be drawn, by the same rule, or the water would stand metres away from its own rim there. */
const settled = (line) => { let now = line; for (let k = 0; k < 1000; k++) now = now.map((p, i) => { const w = i && i < line.length - 1 ? 0.5 * Math.min(1, pastDrawn(line[i][0]) / 150) : 0; return w ? p.map((v, j) => v + ((now[i - 1][j] + now[i + 1][j]) / 2 - v) * w) : p; }); return now.map((p) => p.map(r1)); };
/** The water's edge as it is drawn: the shore with small points and shallow bays, never more than 6 m from it; past the edge of the page's own
 *  ground they run out. What stands on the beach is laid by the plain line (`shoreZ`), so nothing moves with them. */
export const COAST = settled((() => { const [w, e] = [Math.min(...Object.values(STAGES).map((b) => b[0])) - 100, Math.max(...Object.values(STAGES).map((b) => b[2])) + 100];
  return dense(SHORE, 22).map(([x, z]) => (x < w || x > e ? [r1(x), r1(z)] : [r1(x), r1(z + 3.4 * Math.sin(x / 47) + 1.7 * Math.sin(x / 19 + 2) + 0.7 * Math.sin(x / 8.3 + 1))])); })());
/** The long low bank of earth between the town and its beach, open where the beach road and the beach path go through. It is low
 *  enough that the sea shows over it from 5th Street. */
export const BANK = { height: 1.1, width: 13, lines: [[[-1925, 1450], [-1800, 1468], [-1588, 1478]], [[-1552, 1478], [-1484, 1480]], [[-1456, 1480], [-1200, 1484], [-1078, 1482]]] };
/** The sea is shallow far out. Its bed falls fast at the line, so that the water begins where the engine lets a walker go no further. */
export const SEA_LEVEL = -0.28, SEA_DEPTH = 1, SEA_EDGE = 12;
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
const WAY = dense(OLD_SHORE, 40);
/** A line of points with anything measured along it, its corners cut off (Chaikin), a short one's twice: what is worn has no corners. */
const rounder = (line) => { const once = rounded1(line); return once.length <= 12 ? rounded1(once) : once; };
const rounded1 = (line) => [line[0], ...line.slice(1).flatMap((b, i) => { const a = line[i]; return [0.25, 0.75].map((t) => a.map((v, k) => r1(v + (b[k] - v) * t))); }), line.at(-1)];
/** A line as an outline that is `half[i]` metres wide to either side of its point `i`. */
function uneven(line, half) { const to = right(line, 1), side = (s) => line.map((p, i) => whole([p[0] + (to[i][0] - p[0]) * half[i] * s, p[1] + (to[i][1] - p[1]) * half[i] * s])); return [...side(1), ...side(-1).reverse()]; }
/** The line `d` metres below the old shore's middle; near its two ends the dark ground runs out to a point. */
const below = (d) => { const line = right(WAY, 1); return WAY.map((p, i) => { const e = Math.abs(d) > 10 ? d + sway(i, d) * 3 : (d + sway(i, d) * 4) * Math.min(1, (i + 0.2) / 3, (WAY.length - 0.8 - i) / 3); return whole([p[0] + (line[i][0] - p[0]) * e, p[1] + (line[i][1] - p[1]) * e]); }); };
const band = ([from, to]) => [...below(from), ...below(to).reverse()];
/** The shores of other years, one below the other: salt and dark weed in uneven lines, from a little above the old shore down to the flats. */
export const OLD_SALT = band([-24, 150]);
/** The dark bushes along it stand in clumps: wide here, a few metres there. */
export const OLD_BUSHES = uneven(OLD_SHORE, OLD_SHORE.map((_, i) => 9 + 8 * Math.sin(i * 1.9) + 5 * Math.sin(i * 0.73 + 1)));
/** The same line as the far land draws it: short pieces of uneven width that lie beside each other, with gaps. */
export const OLD_SHORE_PIECES = OLD_SHORE.slice(0, -2).flatMap((_, i) => (i % 3 === 2 ? [] : [{ line: beside(OLD_SHORE.slice(i, i + 3), Math.round(9 * Math.sin(i * 2.3))), w: Math.round(6 + 4 * Math.sin(i * 1.7)) }]));
/** The salt crust: how far up the beach it reaches from the water. */
export const CRUST = 16;
const upBeach = (d) => SHORE.map(([x, z]) => [x, z - d]), townSide = dense([[-2900, 1180], [-2300, 1290], [-1960, 1440], [-1800, 1486], [-1075, 1494]], 60).map(([x, z], i) => whole([x, z + sway(i, 2) * 5]));
/** Pale ground by the water, streaked with salt and damp earth, and the wet mud at the water itself. */
const UNDER = 3.3;   // the painted ground goes on to where the water stands: the bed is still above it for the first 3.5 m
/** The world's bounds as the page has them: `DRAWN` before it is widened to whole tiles. */
export const BOUNDS = (() => DRAWN.map((v) => Math.trunc(v / 100) * 100))();
/** How far past the shore's line the water is seen to begin at the latest: there the bed has sunk to its level. */
export const WATER_FROM = 3.5;
/** The outline of the water. In the page's bounds it is the shore's line: the bed that still stands above the water covers the rest, and the page counts
 *  its way into the water from there. Past them no bed does that, and the outline lies where the water is seen to begin; the page's own ground goes a
 *  little farther and hides how the one becomes the other, on a slant of 15 m or more, for it draws the water in strips along this line. */
export const WATERLINE = (() => {
  const [west, , east] = BOUNDS, seam = [[west - 8, west + 8], [east - 8, east + 8]], at = (x) => { const i = COAST.findIndex((p) => p[0] > x), [a, b] = [COAST[i - 1], COAST[i]]; return [x, a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0])]; };
  const line = [...COAST.filter(([x]) => !seam.some(([a, b]) => x > a - 6 && x < b + 6)), ...seam.flat().map(at)].sort((a, b) => a[0] - b[0]), out = right(line, 1);
  return line.map(([x, z], i) => { const o = x < west || x > east ? WATER_FROM : 0; return [r1(x + (out[i][0] - x) * o), r1(z + (out[i][1] - z) * o)]; });
})();
export const BEACH_GROUND = [...COAST.map(([x, z]) => [x, r1(z + UNDER)]), ...upBeach(170).reverse()], WET_RIM = [...COAST.map(([x, z]) => [x, r1(z + UNDER + 8)]), ...COAST.map(([x, z]) => [x, r1(z - 5.2 - 1.3 * Math.sin(x / 31) - 0.8 * Math.sin(x / 12 + 1))]).reverse()];
/** What the last high waters left behind the wet strip: broken lines of shell, foam and weed. */
export const WRACK = [...COAST.map(([x, z]) => [x, r1(z - 2.5)]), ...COAST.map(([x, z]) => [x, r1(z - 19 - 4 * Math.sin(x / 41))]).reverse()];
/** The flats: all the open ground between the town, the old shore and the water, in one outline. */
export const FAR_FLATS = [[-2900, 1180], [-2300, 1290], [-1960, 1440], [-1075, 1490], ...OLD_SHORE, [1450, 965], [1700, 965], [1930, 915], [3200, 880], [3200, 2400], [-2900, 2400]];
export const FLATS = [...townSide, ...OLD_SHORE, [1450, 965], [1700, 965], [1930, 915], [2700, 890], ...[...COAST].reverse()];
/** Between Avenue G and H, from the dry shore out over the water. */
export const PIER = { from: [avenueX('g') + 30, 1805], to: [avenueX('g') + 42, 1925] };
export const BEACH = [avenueX('e') - 60, 1765];
/** The way on foot from Avenue E down to the pier. */
export const BEACH_PATH = [[avenueX('e'), TOWN_BOX[1][1]], [avenueX('e'), TOWN_BOX[1][1] + 90], [BEACH[0] + 45, BEACH[1] - 25], PIER.from];
/** Between Highway 111, the tyre ring, the camp and the town nobody built a road: cars, bikes and unicycles went where others had gone.
 *  A web of worn tracks, by eye after what is seen from the air: from the highway past the ring's west side, wide where it bends off
 *  over the pale ground, and together again at the end of 1st Street; thinner ones to the camp, and down to the beach. Each is a line with half its width at every point. */
export const TRACKS = [
  { name: 'worn-tracks', web: 0.95, line: [HIGHWAY_JOINT, [-420, -470], [-335, -300], [-268, -110], [-262, 60], [-322, 190], [-520, 345], [-740, 545], [-930, 722], at(E, N)], half: [5, 16, 26, 32, 36, 44, 52, 56, 36, 6] },
  { name: 'worn-tracks-camp', web: 0.85, line: [[-40, 28], [-130, 62], [-230, 118], [-322, 190], [-430, 275]], half: [4, 9, 16, 24, 10] },
  { name: 'worn-tracks-north', web: 0.65, line: [[-100, 52], [-95, -20], [-92, -190], [-290, -402], HIGHWAY_JOINT], half: [4, 8, 13, 16, 5] },
  { name: 'worn-tracks-beach', web: 0.9, line: [BEACH_ROAD[0], BEACH_ROAD[1], [-1552, 1690], [-1572, 1728]], half: [4, 8, 16, 14] },
  { name: 'worn-tracks-pier', web: 0.8, line: BEACH_PATH, half: [3, 5, 8, 7] },
].map(({ line, half, ...of }) => { const way = rounder(line.map((p, i) => [...p, half[i]])); return { ...of, way, area: uneven(way, way.map((p) => p[2] * 1.1 + 5)) }; });
/** The bushy wash: dark strands side by side from the highway down, [line, width]; the first is mars-two's own line. */
export const WASHES = [
  [[[59, -2348], [354, -1640], [531, -1227], [885, -578], [1239, 12], [1534, 425], [1711, 779]], 50],
  [[[330, -1690], [470, -1050], [720, -640], [1000, -260], [1180, 40], [1330, 330], [1420, 620]], 32],
  [[[560, -1500], [800, -900], [1120, -420], [1400, 0], [1600, 330], [1800, 700]], 28],
];
/** In each dry bed one dark damp thread, winding from bank to bank. */
export const DAMP = WASHES.map(([line, w], k) => { const way = dense(curve(line), 60), side = right(way, 1); return way.map((p, i) => { const o = w * (0.3 * Math.sin(i * 0.55 + k * 2.1) + 0.1 * Math.sin(i * 1.7 + k)); return whole([p[0] + (side[i][0] - p[0]) * o, p[1] + (side[i][1] - p[1]) * o]); }); });
/** The two banks of each bed, where its low bushes stand: [outline, …]. */
export const WASH_BANKS = WASHES.flatMap(([line, w]) => [1, -1].map((s) => [...beside(line, s * (w * 0.65 - 5)), ...beside(line, s * (w * 0.65 + 13)).reverse()]));
/** The green basin they widen into, widest where it meets the old shore, and the loose fan of bushes on the flats below. */
export const BASIN = [[1240, 0], [1420, 0], [1600, 250], [1800, 480], [1930, 760], [1920, 900], [1700, 950], [1450, 940], [1310, 840], [1330, 560], [1290, 250]];
export const FAN = [[1300, 900], [1920, 900], [2050, 1150], [1980, 1500], [1650, 1560], [1350, 1380], [1120, 1200]];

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
/** The flats between the town's shore road and the ways to the camp, down to the beach: where people walk. */
export const NEAR_FLATS = [[-1880, 1500], [-1060, 1500], [-1010, 1190], [-860, 1000], [-600, 860], [-250, 760], [-250, 1500], ...COAST.filter(([x]) => x > -1880 && x < -250).map(([x, z]) => [x, z - 45]).reverse()];
/** The beach where the world's bounds cut it, carried on past them. */
export const [FAR_BEACH, FAR_BEACH_EAST] = [(x) => x < -1900, (x) => x > 480].map((past) => [...COAST.map(([x, z]) => [x, r1(z + UNDER)]), ...upBeach(170).reverse()].filter(([x]) => past(x)));

// --- the open ground between the highway, the town and the beach ----------------------------------------------------------
const HIGHWAY_EDGE = WIDTH.highway / 2 - 0.4, STREET_EDGE = WIDTH.street / 2 - 0.3, WORLD_WEST = STAGES.first[0] - 4;
/** The highway from the west edge of the world to where the town is out of sight: before Avenue A comes in, and after it. */
const [BEFORE_A, AFTER_A] = (() => { const at_ = (x) => { const i = HIGHWAY.findIndex((p) => p[0] > x), [a, b] = [HIGHWAY[i - 1], HIGHWAY[i]]; return [x, a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0])]; }, a = HIGHWAY.findIndex((p) => p[0] === ENTRY.at(-1)[0]);
  return [[at_(WORLD_WEST), HIGHWAY[a]], [HIGHWAY[a], HIGHWAY[a + 1], HIGHWAY[a + 2], at_(-1400)]]; })();
/** Where it runs out: far east of the town, under the first of the flats, and at the west edge of the world, where the far land begins. */
export const OPEN_END = [right(AFTER_A, HIGHWAY_EDGE).at(-1).map(r1), [-1250, 130], [-1030, 480], [-960, 800], [-930, 1000], [-960, 1250], [-1000, 1480], [-1060, 1590], [-1300, 1602], [-1600, 1594], [WORLD_WEST, 1580], right(BEFORE_A, HIGHWAY_EDGE)[0].map(r1)];
/** It is one outline: up the east side of Avenue A, along the highway, round far outside, back along the highway, down the other side of the avenue and round the town, always as far as the asphalt. */
export const OPEN_GROUND = (() => {
  const [x0, z0] = TOWN_BOX[0], [x1, z1] = TOWN_BOX[1], e = STREET_EDGE, after = right(AFTER_A, HIGHWAY_EDGE), before = right(BEFORE_A, HIGHWAY_EDGE), meets = (x) => before[1][1] + (x > x0 ? 2 : 1);
  return [[x0 + e, z0 - e], [x0 + e, ENTRY[1][1]], [ENTRY.at(-1)[0] + e, meets(x0 + e)], ...after.slice(1, -1), ...OPEN_END, [ENTRY.at(-1)[0] - e, meets(x0 - e)], [x0 - e, ENTRY[1][1]], [x0 - e, z0], [x0 - e, z1 + e], [x1 + e, z1 + e], [x1 + e, z0 - e]].map((p) => p.map(r1));
})();
/** And a strip of it beyond the highway, as far as the railway. */
export const OPEN_NORTH = [...right([...BEFORE_A, ...AFTER_A.slice(1)], -HIGHWAY_EDGE), ...right([...BEFORE_A, ...AFTER_A.slice(1)], -40).reverse()].map((p) => p.map(r1));
export const OPEN_NORTH_END = [OPEN_NORTH[0], ...OPEN_NORTH.slice(OPEN_NORTH.length / 2).reverse(), OPEN_NORTH[OPEN_NORTH.length / 2 - 1]];
