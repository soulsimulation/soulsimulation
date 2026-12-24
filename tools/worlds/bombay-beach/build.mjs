// Makes worlds/templates/mars-bombay-beach.json: the Mars College camp of worlds/templates/mars-two.json, unchanged, in the
// land of layout.mjs, with the road to Bombay Beach, its streets, houses, inn, café, beach and pier, the highway, the
// railway, the power line, the wash and the sea.
//
//   node tools/worlds/bombay-beach/build.mjs [--stage first|whole] [--out <file>]
//
// Every thing is a def of the core library or a kind of this template's own made from one (the roofless house, the
// signs): nothing here needs a new model. The camp's batches are taken from
// mars-two.json as they are; only its `land` batch is replaced, keeping the names later batches speak of.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as L from './layout.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const ROOT = resolve(import.meta.dirname, '../../..');
const STAGE = arg('--stage', L.STAGE), BOX = L.STAGES[STAGE], OUT = resolve(arg('--out', `${ROOT}/worlds/templates/mars-bombay-beach.json`));
if (!BOX) throw new Error(`no stage ${STAGE}: ${Object.keys(L.STAGES).join(', ')}`);
const mars = JSON.parse(readFileSync(`${ROOT}/worlds/templates/mars-two.json`, 'utf8'));
const old = mars.batches.find((b) => b.group === 'land'), was = (name) => structuredClone(old.ops.find((o) => o.name === name || o.def === name));

const INNER = [BOX[0] + 2, BOX[1] + 2, BOX[2] - 2, BOX[3] - 2];
const inBox = ([x, z], m = 0) => x >= BOX[0] + m && x <= BOX[2] - m && z >= BOX[1] + m && z <= BOX[3] - m;
const yawOf = { s: 0, e: Math.PI / 2, n: Math.PI, w: -Math.PI / 2 };
const r3 = (v) => Math.round(v * 1000) / 1000;
/** A polygon cut to the world's box (Sutherland–Hodgman). */
function cut(poly, [x0, z0, x1, z1] = INNER) {
  for (const [ok, k, v] of [[(p) => p[0] >= x0, 0, x0], [(p) => p[0] <= x1, 0, x1], [(p) => p[1] >= z0, 1, z0], [(p) => p[1] <= z1, 1, z1]]) {
    const out = [];
    poly.forEach((b, i) => {
      const a = poly.at(i - 1), edge = () => { const t = (v - a[k]) / (b[k] - a[k]); return [0, 1].map((j) => (j === k ? v : Math.round(a[j] + (b[j] - a[j]) * t))); };
      if (ok(b)) { if (!ok(a)) out.push(edge()); out.push(b); } else if (ok(a)) out.push(edge());
    });
    poly = out; if (!poly.length) break;
  }
  return poly;
}
/** The bounds and `m` metres more: the page draws whole 64 m tiles of ground, and the far land takes its colour from the
 *  bare ground at their edge, so what is painted here goes on past the bounds and meets the far land's own paint. */
const wide = (m) => [BOX[0] - m, BOX[1] - m, BOX[2] + m, BOX[3] + m];
const place = (def, name, shape, params, about) => ({ op: 'place', def, name, shape, params, ...(about ? { about } : {}) });
const path = (def, name, line, params, about, box = INNER) => { const p = L.clip(line, box); return p.length < 2 ? [] : [place(def, name, { path: p }, params, about)]; };
/** To where the page's whole tiles of ground end and the far land's own roads begin. */
const TILES = [...BOX.slice(0, 2).map((v) => Math.floor(v / 64) * 64), ...BOX.slice(2).map((v) => Math.ceil(v / 64) * 64)];
const area = (def, name, poly, params, about, box) => { const p = cut(poly, box); return p.length < 3 ? [] : [place(def, name, { area: p }, params, about)]; };
/** A line as a band `w` wide: its one side there, its other side back. */
const band = (line, w) => [...L.beside(line, w / 2), ...L.beside(line, -w / 2).reverse()];

// --- the land -----------------------------------------------------------------------------------------------------------
const BANK_EDGE = 4;
const thick = { cluster: 0.6, veins: 0.1, minHeight: 0.8, maxHeight: 2.6, grass: 4 };
/** The open ground is the page's `clay`, the camp's with it, so no edge shows between them. Pale land lies only below the old shore:
 *  grey flats, white salt, damp earth. */
const TONE = { dark: '#6f6a58', flat: '#a5a097', salt: '#c6c8c8', mud: '#8d8172' };
/** The sea: a green so dark that it looks black from above. */
const SEA = '#26382c';
const paint = (name, poly, tone, about, edge = 0) => area('core/ground-paint@1', name, poly, { material: tone === 'dark' || tone === 'mud' ? 'dirt' : 'sand', color: TONE[tone], edge }, about, wide(110));
const land = [
  was('tire-ring'), was('race-track-tracks'), was('camp-tracks'),
  ...area('core/lake@1', 'salton-sea', [...L.SHORE, [2600, 2600], [-2800, 2600]], { level: L.SEA_LEVEL, depth: 3, edge: 60 },
    { title: 'Salton Sea', what: 'The wide shallow salt lake south of the town and the camp.', aliases: ['the sea', 'the lake', 'sea'], kind: 'lake', role: 'landmark', salience: 3 },
    // past the bounds by a ground tile (64 m) and its soft edge, so that no bank stands between it and the far water
    wide(100)),
  ...paint('salt-flats', L.FLATS, 'flat', { title: 'Salt Flats', what: 'Pale open ground between the old shore and the Salton Sea.', aliases: ['flats', 'mud flats'], kind: 'flats', role: 'district', salience: 1 }),
  ...L.FLATS_RIMS.flatMap((rim, i) => paint(['upper-flats', 'flats-below-town'][i], rim, 'flat')),
  // in bands along the water as well: the white crust at its edge, then streaks of salt and damp earth
  ...L.SHORE_BANDS.flatMap((b, i) => paint(i ? `shore-streak-${i}` : 'salt-crust', L.shoreBand(b), b[2],
    i ? undefined : { title: 'The Salt Crust', what: 'The white rim of dried salt along the water of the Salton Sea.', aliases: ['crust', 'water’s edge'], kind: 'shore', role: 'minor', salience: 1 })),
  ...L.BANK.lines.flatMap((line, i) => area('core/plateau@1', i ? `bank-${i + 1}` : 'the-bank', band(line, L.BANK.width - 2 * BANK_EDGE), { height: L.BANK.height, edge: BANK_EDGE },
    i ? undefined : { title: 'The Bank', what: 'A long low bank of earth between Bombay Beach and its shore. From its top the whole Salton Sea lies open.', aliases: ['bank', 'dike', 'levee'], kind: 'bank', role: 'landmark', salience: 2 })),
  // the old shore's dark ground carries the line of its bushes where they are too small to see; the salt lines lie below it
  ...L.BANDS.flatMap((b, i) => paint(b[2] === 'dark' ? 'old-shore-ground' : `${b[2] === 'salt' ? 'old-salt-line' : 'flats-strip'}-${i}`, L.band(b), b[2])),
  { ...was('creosote-scrub'), shape: { area: cut([[BOX[0], BOX[1]], [BOX[2], BOX[1]], [BOX[2], 800], [BOX[0], 800]]) }, params: { density: 0.0006, toward: 'e', gradient: 0.5, clear: [[24, -53, 120], [-170, -104, 45]] } },
  ...L.WASHES.flatMap(([line, w], i) => paint(`wash-ground-${i + 1}`, band(line, w), 'dark')),
  ...paint('basin-ground', L.BASIN, 'dark'),
  ...area('core/desert-scrub@1', 'old-shore-bushes', band(L.OLD_SHORE, 28), { density: 0.045, ...thick },
    { title: 'The Old Shore', what: 'A long curve of dark bushes where the water once stood, from the town round to the green basin.', aliases: ['old shore line', 'line of bushes'], kind: 'scrub', role: 'minor', salience: 1 }),
  ...L.WASHES.flatMap(([line, w], i) => area('core/desert-scrub@1', i ? `wash-strand-${i + 1}` : 'scrub-toward-the-wash', band(line, w), { density: 0.012, ...thick },
    i ? undefined : { title: 'The Bushy Wash', what: 'Dry stream beds side by side, full of green bushes, from the highway down to the green basin east of camp.', aliases: ['wash', 'ravine', 'bushy ravine'], kind: 'wash', role: 'landmark', salience: 2 })),
  ...area('core/desert-scrub@1', 'green-basin', L.BASIN, { density: 0.014, ...thick },
    { title: 'The Green Basin', what: 'Where the strands of the wash meet: a dense green thicket east of the camp, above the flats.', aliases: ['basin', 'thicket'], kind: 'scrub', role: 'landmark', salience: 2 }),
  // dry bushes on the open lots; none grows on a street or against a house
  ...area('core/desert-scrub@1', 'town-bushes', [L.TOWN_BOX[0], [L.TOWN_BOX[1][0], L.TOWN_BOX[0][1]], L.TOWN_BOX[1], [L.TOWN_BOX[0][0], L.TOWN_BOX[1][1]]], { density: 0.0016, cluster: 0.5, minHeight: 0.3, maxHeight: 1.1, grass: 4 }),
  ...area('core/desert-scrub@1', 'basin-fan', L.FAN, { density: 0.003, ...thick }),
];
// A later batch of mars-two speaks of this scrub by its name: where no wash is inside the box, its old patch stays.
if (!land.some((o) => o.name === 'scrub-toward-the-wash')) land.push({ ...was('scrub-toward-the-wash'), shape: { area: cut([[300, -600], [600, -600], [600, 500], [300, 500]]) } });

/** Highway 111: dark asphalt, a yellow line in the middle and white ones at the edges. */
const HIGHWAY = { color: '#474c53', middle: '#c79a1e' };
// What is seen past the bounds: mars-two's own far land, with this file's highway, flats, wash and shore.
const far = was('core/far-land@1'), rel = (l) => l.map(([x, z]) => [r3(x - far.p[0]), r3(z - far.p[1])]);
far.params = {
  radius: 2400,
  areas: [{ pts: rel(L.FAR_FLATS), m: 'mud', c: TONE.flat, edge: 4 }, { pts: rel(L.BASIN), m: 'delta', edge: 40, shrubs: 80 }, { pts: rel(L.FAN), m: 'delta', edge: 80, shrubs: 20 }],
  strips: [...L.WASHES.map(([line, w]) => ({ pts: rel(line), w: w * 1.3, m: 'wash', shrubs: 60 })), { pts: rel(L.OLD_SHORE), w: 20, edge: 4, m: 'delta', c: TONE.dark, shrubs: 60 }],
  roads: [{ pts: rel([[-3127, 737], ...L.HIGHWAY]), w: 12, lines: 'dashed', c: HIGHWAY.color, middle: HIGHWAY.middle }],
  sea: { ...far.params.sea, c: SEA, beach: L.CRUST, pts: rel([...L.SHORE, [3600, 2120], [3600, 30000], [-30000, 30000], [-30000, 1390]]) },
};

const panorama = was('core/panorama@1'); panorama.params.water = { ...panorama.params.water, c: SEA, far: '#71857f' };

// --- roads, rails, poles ------------------------------------------------------------------------------------------------
/** Old asphalt: grey, cracked and patched, its edge still clear, sand only over the edges. */
const PAVED = { material: 'asphalt', color: '#6b7078', wear: 0.4, kerb: false, shoulder: 0, lines: false };
const street = (name, line, title, aliases) => path('core/road@1', name, line, { width: L.WIDTH.street, ...PAVED }, { title, what: 'A street of Bombay Beach.', aliases, kind: 'street', role: 'minor', salience: 1 });
const [[west, north], [east, south]] = L.TOWN_BOX;
const roads = [
  ...path('core/street@1', 'highway-111', L.dense(L.HIGHWAY, 40), { width: L.WIDTH.highway, material: 'asphalt', kerb: false, shoulder: 0, lines: true, ...HIGHWAY },
    { title: 'Highway 111', what: 'The two-lane highway north of the town and the camp, from the south-west to the north-east.', aliases: ['the highway', '111', 'main road'], kind: 'road', role: 'landmark', salience: 2 }, TILES),
  ...path('core/road@1', 'camp-road', L.CAMP_ROAD, { width: 9, material: 'gravel', kerb: false, shoulder: 0, lines: false },
    { title: 'Camp Road', what: 'The dirt road from the camp, past the tyre ring, to 1st Street in Bombay Beach.', aliases: ['road to town', 'road to camp', 'dirt road'], kind: 'road', role: 'landmark', salience: 2 }),
  ...path('core/road@1', 'north-road', L.NORTH_ROAD, { width: L.WIDTH.dirt, material: 'gravel', kerb: false, shoulder: 0, lines: false },
    { title: 'North Road', what: 'The dirt road from the camp, past the tyre ring, north to Highway 111.', aliases: ['road to the highway', 'way to the highway'], kind: 'road', role: 'landmark', salience: 2 }),
  // the bus's one closed way; it lies on the camp road and the streets, whose surface shows, and has one of its own only where it turns
  ...path('core/track@1', 'bus-round', L.BUS_ROUND, { width: 3, surface: false, shoulder: 0, maxGrade: 0 },
    { title: 'Bus Round', what: 'The way the bus drives: from the camp to Bombay Beach, past the inn, down to the beach, past the café and back.', aliases: ['bus road', 'bus line', 'bus route'], kind: 'road', role: 'minor', salience: 1 }),
  ...L.TURNS.flatMap((line, i) => path('core/track@1', `bus-turn-${i + 1}`, line, { width: 3, material: 'gravel', shoulder: 0, maxGrade: 0 })),
  ...street('town-entry', L.ENTRY, 'Avenue A North', ['town entry']),
  ...L.AVENUES.flatMap(([id]) => street(`avenue-${id}`, [[L.avenueX(id), north], [L.avenueX(id), south]], id === 'palms' ? 'Aisle of Palms' : `Avenue ${id.toUpperCase()}`, [id === 'palms' ? 'palms' : `${id} avenue`])),
  ...L.STREETS.flatMap(([id]) => street(`street-${id}`, [[west, L.streetZ(id)], [east, L.streetZ(id)]], `${id} Street`, [`${id} st`])),
  ...path('core/road@1', 'beach-road', L.BEACH_ROAD, { width: 9, material: 'gravel', kerb: false, shoulder: 0, lines: false },
    { title: 'Beach Road', what: 'The dirt road from the end of Avenue D down to the beach.', aliases: ['road to the beach'], kind: 'road', role: 'minor', salience: 1 }),
  ...path('core/track@1', 'beach-path', [[L.avenueX('e'), south], [L.avenueX('e'), south + 90], [L.BEACH[0] + 45, L.BEACH[1] - 25], L.PIER.from], { width: 3.5, material: 'gravel', shoulder: 0 },
    { title: 'Beach Path', what: 'The dirt track from the end of Avenue E down to the beach and the pier.', aliases: ['way to the beach'], kind: 'path', role: 'minor', salience: 1 }),
  // rails, sleepers and bed in one: the way the train goes along
  ...path('core/railway@1', 'railway-bed', L.RAILWAY, { width: 4, maxGrade: 0.02 },
    { title: 'Railway', what: 'The railway line that runs beside the highway on its far side. A small train goes there and back on it.', aliases: ['railroad', 'train tracks', 'rails'], kind: 'railway', role: 'landmark', salience: 2 }),
  ...L.HALT_PATHS.flatMap(([id, line]) => path('core/track@1', `halt-path-${id}`, line, { width: 2.5, material: 'gravel', shoulder: 0, maxGrade: 0 },
    id === 'town' ? { title: 'Halt Path', what: 'The short path from the highway, at the top of Avenue A, to the train’s halt.', aliases: ['way to the train'], kind: 'path', role: 'minor', salience: 1 }
      : { title: 'Halt Track', what: 'The straight track from the tyre ring over the flats and the highway to the train’s halt.', aliases: ['way to the train', 'way to the camp halt'], kind: 'path', role: 'minor', salience: 1 })),
  ...path('core/power-line@1', 'power-line', L.POWER, { spacing: 60, height: 11, wires: 3 },
    { title: 'Power Line', what: 'A line of wooden poles with wires, beside the railway.', aliases: ['power poles', 'electric line'], kind: 'line', role: 'minor', salience: 1 }),
  ...L.TOWN_POWER.flatMap((line, i) => path('core/power-line@1', `town-poles-${i + 1}`, line, { spacing: 48, height: 9, wires: 2 })),
];
/** The train at its halt by the town, as it stands there: the engine and two wagons, their doors abreast of the shelter. */
const HALT = { town: ['Bombay Beach Halt', 'by the railway, across the highway from the top of Avenue A'], camp: ['Camp Halt', 'by the railway, where it comes nearest to the camp'] };
const halts = L.HALTS.map(({ id, at, dir }) => ({ op: 'place', def: 'core/tram-stop@1', name: `halt-${id}`, p: at, r: r3(Math.atan2(dir[0], dir[1]) + Math.PI),
  about: { title: HALT[id][0], what: `A small shelter with a bench ${HALT[id][1]}, where the train stops.`, aliases: [`${id} halt`, `train stop ${id}`, ...(id === 'town' ? ['train station'] : [])], kind: 'stop', role: 'landmark', salience: 2 } }));
const [first] = L.HALTS, onRails = (a) => first.rail.map((v, i) => r3(v + first.dir[i] * a)), along = r3(Math.atan2(first.dir[0], first.dir[1]));
const train = [
  { op: 'place', def: 'core/locomotive@2', name: 'the-train', p: onRails(7), r: along,
    about: { title: 'The Train', what: 'A small steam engine with two open wagons. It goes by itself along the railway, between Bombay Beach Halt and Camp Halt; get on and off where it stands.', aliases: ['train', 'steam train'], kind: 'train', role: 'landmark', salience: 2 } },
  ...[7 - 6.35, 7 - 6.35 - 4.34].map((a, i) => ({ op: 'place', def: 'core/rail-wagon@2', name: `train-wagon-${i + 1}`, p: onRails(a), r: along })),
];

// --- the town -------------------------------------------------------------------------------------------------------------
const TONES = { trailer: ['#d8dcd4', '#cfe0dc', '#e6dcc6', '#d9c9b4', '#c9d3dc'], cabin: ['#8a5a3a', '#9c7a56', '#7d8a72', '#a88f72'], cottage: ['#f1e7d2', '#e4c9a8', '#d7dfd8', '#e8b9a0'], caravan: ['#efe8d8', '#dfe6e4', '#e9dcc0'], shack: ['#a08a6c', '#8f9a92', '#b89a78', '#93857a'], ruin: ['#d9d0c0', '#c9b9a4', '#bfc4bd'] };
/** Walls without a roof, sand on the floor and the paint gone. */
const RUIN = { schema: 'def/1', name: 'roofless-house', version: 1, extends: 'core/shed@1', description: 'A small house long left alone: its roof is gone, sand lies on the floor and the paint has faded.', tags: ['structure', 'building', 'ruin'], form: 'point', size: { box: [6, 2.7, 6] }, make: { kind: 'gen', gen: 'building/1', args: { style: 'shed' } },
  params: { ...Object.fromEntries(Object.entries({ w: 6, d: 6 }).map(([k, v]) => [k, { type: 'number', min: 2, max: 6, default: v }])), roof: { type: 'enum', values: ['none'], default: 'none' }, material: { type: 'enum', values: ['plaster', 'brick', 'stone', 'wood'], default: 'plaster' }, windows: { type: 'number', min: 0, max: 1, default: 0.6 }, flowerBoxes: { type: 'bool', default: false }, doorLamp: { type: 'bool', default: false }, wear: { type: 'number', min: 0, max: 1, default: 1 } } };
/** The library's sign with its words in the kind: a template's own state carries no words into a world. */
const SIGN = JSON.parse(readFileSync(`${ROOT}/packages/world-compiler/src/core-kit/signage.json`, 'utf8')).find((d) => d.name === 'core-sign' && d.version === 1);
const signs = {}, sign = (name, lines, board = '#efe2c0') => {
  const def = structuredClone(SIGN); Object.assign(def, { name, description: `A wooden sign on a post that says ${lines.join(', ')}.`, components: { sign: { lines } } });
  def.params.board.default = def.palette.board = board; def.make.args.faces[0].bg = board; def.size.scale = [0.5, 3]; signs[name] = def; return `${name}@1`;
};
const KIND = {
  trailer: (wall) => ({ def: 'core/mobile-home@1', params: { wall } }), cabin: (wall) => ({ def: 'core/cabin@1', params: { wall } }),
  cottage: (wall) => ({ def: 'core/cottage@1', params: { wall, roofPitch: 18, roofColor: '#8d8a82' } }), caravan: (paint) => ({ def: 'core/caravan@1', params: { paint } }),
  shack: (wall) => ({ def: 'core/shed@1', params: { wall, w: 5, d: 5.5, roofColor: '#8b7a68' } }),
  ruin: (wall) => ({ def: `${RUIN.name}@1`, params: { wall } }),
};
const town = L.houses().map((h, i) => { const tones = TONES[h.kind]; return { op: 'place', name: `house-${i + 1}`, p: h.p, r: r3(yawOf[h.front]), ...KIND[h.kind](tones[Math.floor(h.tone * tones.length)]) }; });
/** The bus stops: the open side (−x) toward the road. */
const STOP_SAYS = { camp: ['Camp Bus Stop', 'at the west end of the camp, on the Camp Road'], inn: ['Inn Bus Stop', 'across Avenue A from the inn'], cafe: ['Café Bus Stop', 'in front of the café on 2nd Street'], beach: ['Beach Bus Stop', 'on Beach Road, above the beach'] };
const stops = L.STOPS.map(({ id, at, dir }) => ({ op: 'place', def: 'core/tram-stop@1', name: `bus-stop-${id}`, p: at, r: r3(Math.atan2(dir[0], dir[1]) + Math.PI),
  about: { title: STOP_SAYS[id][0], what: `A small shelter with a bench ${STOP_SAYS[id][1]}, where the bus stops.`, aliases: [`${id} stop`, `bus stop ${id}`], kind: 'stop', role: 'landmark', salience: 2 } }));
/** The bus: on its line before the camp's stop, turned the way it drives. The world lays its line from the round and the
 *  stops beside it, and its timetable with it; nothing of that is written here. */
const bus = L.STOPS.filter((s) => s.id === 'camp').map(({ at, dir }) => ({ op: 'place', def: 'core/open-bus@1', name: 'the-bus', p: [r3(at[0] + dir[1] * L.STOP), r3(at[1] - dir[0] * L.STOP)], r: r3(Math.atan2(dir[0], dir[1])),
  about: { title: 'The Bus', what: 'An open bus that goes round by itself: from the camp to the inn, the beach, the café and back.', aliases: ['bus', 'the town bus'], kind: 'bus', role: 'landmark', salience: 3 } }));
const THING = { car: ['core/family-car@1', { condition: 'worn' }], estate: ['core/family-car@1', { condition: 'worn', variant: 'estate', paint: '#a8947a' }], boat: ['core/mars-boat-1@2'], palm: ['core/palm@1'], swings: ['core/swings@1'], log: ['core/log@1'], tire: ['core/tire@1'],
  wreck: ['core/family-car@1', { condition: 'damaged', paint: '#8f6248' }], 'wreck-caravan': ['core/caravan@1', { condition: 'damaged', paint: '#cdbb9c', stripe: '#8f6248' }], debris: ['core/debris-pile@1'] };
const thing = (what, p, r = 0) => { const [def, params] = THING[what]; return { op: 'place', def, p: p.map(r3), r: r3(r), ...(params ? { params } : {}) }; };
/** From a house, `a` metres toward its street and `b` along it. */
const from = (h, a, b) => { const y = yawOf[h.front], s = Math.sin(y), c = Math.cos(y); return [r3(h.p[0] + s * a + c * b), r3(h.p[1] + c * a - s * b)]; };
const polesAt = (x) => L.TOWN_POWER.some(([[a], [b]]) => a === b && Math.abs(a - x) < 1.6);
const yards = L.houses().flatMap((h, i) => {
  const parked = L.PARKED[i % L.PARKED.length], what = h.busy && parked === 'none' ? 'estate' : parked, out = [], along = yawOf[h.front] + Math.PI / 2;
  // a car stands at the roadside, beside its lane, wherever no pole stands and no bus stops
  const p = from(h, what === 'palm' || what === 'boat' ? 1 : 9.2, what === 'palm' || what === 'boat' ? 11.5 : 6);
  if (THING[what] && !(what === 'boat' && L.fenced(h, i)) && !(what !== 'palm' && polesAt(p[0])) && !L.STOPS.some((s) => Math.hypot(s.at[0] - p[0], s.at[1] - p[1]) < 14)) out.push(thing(what, p, along + (what.startsWith('wreck') ? 0.25 : 0)));
  if (h.kind === 'ruin') out.push(thing('debris', from(h, 5.2, 3), h.tone * 6));
  if (L.fenced(h, i)) out.push(place('core/fence@1', undefined, { path: [from(h, -9, -9.5), from(h, 6.5, -9.5), from(h, 6.5, 9.5), from(h, -9, 9.5)] }, { style: 'wire', height: 1.2, postSpacing: 3, color: '#8d8478', gates: [{ at: 25, width: 3 }] }));
  return out;
});
const shore = [...L.POSTS.map((line, i) => place('core/fence@1', undefined, { path: line }, { style: 'wire', height: 1.6 - i * 0.2, postSpacing: 3, color: '#6b5a48' })), ...L.LEFT_THERE.map(([what, p, r]) => thing(what, p, r))];
const palms = L.PALMS.map((p) => ({ op: 'place', def: 'core/palm@1', p }));
/** Round the inn: its lot toward the avenue with cars, an old sign and a power pole at the road, letterboxes, a tree, palms, a
 *  mast to the south and a wooden terrace with chairs of every colour. [a, b] metres from the inn: south, and west to the road. */
const byInn = (b, a) => [r3(L.INN.at[0] - a), r3(L.INN.at[1] + b)];
const BRIGHT = ['#c8432f', '#e2b13a', '#2f8f8b', '#3f6fb0', '#d9772e', '#6f9a3e'];
const PAINTS = ['#8f6248', '#a8947a', '#6f8a92', '#b9b2a2', '#7d8a6a', '#9c7a56', '#7a5140', '#c9bfa8'];
const wreck = (p, r, k) => ({ op: 'place', def: 'core/family-car@1', p, r: r3(r), params: { condition: k % 3 ? 'damaged' : 'worn', paint: PAINTS[k % PAINTS.length], ...(k % 4 === 1 ? { variant: 'estate' } : {}) } });
const inn = [
  ...[[-8, 15, 0.2], [-3.5, 16.5, -0.1], [6, 15.5, 0.15], [15, 17, -0.3]].map(([b, a, t], k) => ({ op: 'place', def: 'core/family-car@1', p: byInn(b, a), r: r3(Math.PI / 2 + t), params: { condition: 'worn', paint: PAINTS[(k * 3 + 1) % PAINTS.length] } })),
  { op: 'place', def: sign('old-inn-sign', ['The Inn', 'open'], '#e8d3a4'), name: 'inn-sign', p: byInn(9, 27), r: r3(Math.PI - 0.5), s: 2.6 },
  { op: 'place', def: 'core/power-pole@1', p: byInn(12.5, 27), params: { condition: 'worn' } },
  ...[0, 1, 2, 3, 4].map((k) => ({ op: 'place', def: 'core/mailbox@1', p: byInn(14 + k * 0.55, 28), r: r3(-Math.PI / 2), params: { box: '#8d9092', post: '#6b5a48' } })),
  { op: 'place', def: 'core/tree@1', p: byInn(-12, 2), s: 1.15, params: { leaf: '#35542c', leaf2: '#3f6133', leaf3: '#486b39' } },
  ...[[-7.5, 7], [8.5, 10]].map(([b, a]) => ({ op: 'place', def: 'core/palm@1', p: byInn(b, a), s: 1.35 })),
  { op: 'place', def: 'core/antenna-mast@1', p: byInn(30, 4), params: { condition: 'worn' } },
  place('core/deck@1', 'inn-terrace', { area: [[8, -4], [20, -4], [20, 5], [8, 5]].map(([b, a]) => byInn(b, a)) }, { height: 0.15, rails: false, color: '#9a7650' }),
  ...[[11, 2], [16.5, 2], [13.5, -1.5]].flatMap(([b, a], t) => [{ op: 'place', def: 'core/round-table@1', p: byInn(b, a) }, ...[0, 1, 2].map((k) => { const w = (k * 2 * Math.PI) / 3 + t, c = BRIGHT[(t * 3 + k) % BRIGHT.length]; return { op: 'place', def: 'core/chair@1', p: byInn(b + 0.85 * Math.cos(w), a - 0.85 * Math.sin(w)), r: r3(-Math.PI / 2 - w), params: { wood: c, cushion: c } }; })]),
];
const driveIn = [
  { op: 'place', def: sign('drive-in-sign', ['Drive-In'], '#f4f2ec'), name: 'the-drive-in', p: L.DRIVE_IN.sign, r: r3(Math.PI / 2), s: 1.6,
    about: { title: 'The Drive-In', what: 'An open sandy lot on Avenue E where rows of old wrecked cars stand before a white wall.', aliases: ['drive-in', 'drive in', 'drive-in cinema', 'the old cars'], kind: 'cinema', role: 'landmark', salience: 3 } },
  { op: 'place', def: 'core/wall@1', name: 'drive-in-screen', p: L.DRIVE_IN.wall, r: r3(Math.PI / 2), params: { w: 18, h: 8, d: 0.4, color: '#ffffff' } },
  { op: 'place', def: 'core/cottage@1', name: 'drive-in-house', p: L.DRIVE_IN.house, r: 0, params: { w: 18, d: 6, porch: 2.2, roofPitch: 12, floorHeight: 2.6, wall: '#b3ccd8', trim: '#e9e4d8', roofColor: '#8d8a82' } },
  ...L.DRIVE_IN.rows.map((p, k) => (k % 8 === 5 ? { op: 'place', def: 'core/caravan@1', p: p.map(r3), r: r3(-Math.PI / 2), params: { condition: 'damaged', paint: '#cdbb9c', stripe: '#8f6248' } }
    : k === 0 ? { op: 'place', def: 'core/family-car@1', p: p.map(r3), r: r3(-Math.PI / 2 + 0.7), params: { condition: 'damaged', paint: '#2d2927', trim: '#3a2f28', glass: '#1c1b1a', lamp: '#2a2624', rear: '#2a2624' } }   // burnt out
      : wreck(p.map(r3), -Math.PI / 2 + ((k * 5) % 7 - 3) * 0.05, k))),
];
const places = [
  { op: 'place', def: 'core/bar@1', name: 'the-inn', p: L.INN.at, r: r3(yawOf[L.INN.front]), params: { roofPitch: 14, wall: '#b4674c', trim: '#7a4634', roofColor: '#7d6a5c', material: 'plaster' },
    about: { title: 'The Inn', what: 'The town’s low roadside bar and kitchen, on Avenue A at 1st Street, where people sit at the counter.', aliases: ['inn', 'the bar'], kind: 'inn', role: 'landmark', salience: 3 } },
  { op: 'place', def: 'core/cafe@1', name: 'the-cafe', p: L.CAFE.at, r: r3(yawOf[L.CAFE.front]), params: { roofPitch: 16 },
    about: { title: 'The Café', what: 'The town’s small café on 2nd Street, with tables inside and a porch.', aliases: ['cafe', 'the cafe', 'coffee'], kind: 'cafe', role: 'landmark', salience: 3 } },
  place('core/pier@1', 'the-pier', { path: [L.PIER.from, L.PIER.to] }, { width: 3, height: 0.9, rails: false, platform: 6 },
    { title: 'The Pier', what: 'A wooden pier out over the Salton Sea, south of the town.', aliases: ['pier', 'jetty'], kind: 'pier', role: 'landmark', salience: 3 }),
  // a sign, not a drawn zone: a named zone is a thing and a place of one name, and a Soul that asks for it has to choose
  { op: 'place', def: sign('beach-sign', ['The Beach', 'Salton Sea']), name: 'the-beach', p: [L.BEACH[0] + 12, L.BEACH[1] + 6], r: 2.8,
    about: { title: 'The Beach', what: 'The pale shore of the Salton Sea below the town, beside the pier.', aliases: ['beach', 'shore'], kind: 'beach', role: 'landmark', salience: 3 } },
  place('core/zone@1', 'bombay-beach', { area: [[west - 20, north - 20], [east + 20, north - 20], [east + 20, south + 30], [west - 20, south + 30]] }, { use: 'residential' },
    { title: 'Bombay Beach', what: 'A small desert town on the Salton Sea: a grid of quiet streets with trailers and low houses, an inn and a café.', aliases: ['town', 'the town'], kind: 'town', role: 'district', salience: 3 }),
];

// --- the template -----------------------------------------------------------------------------------------------------------
const centred = BOX[0] === BOX[1] && BOX[2] === BOX[3] && BOX[0] === -BOX[2];
const template = {
  hidden: true, schema: mars.schema, name: 'Bombay Beach',
  description: 'The Mars College camp in its land by the Salton Sea: the tyre ring, the dirt road to the small town of Bombay Beach with its streets, inn, café and pier, Highway 111 with the railway and the power line beside it, and the bushy wash in the east. The houses are invented. Contains information from OpenStreetMap, which is made available under the Open Database License (ODbL). https://www.openstreetmap.org/copyright',
  constants: { ...mars.constants, extent: centred ? BOX[2] - BOX[0] : mars.constants.extent },
  state: { ...mars.state, ground: { palette: 'clay' }, constitution: '# Bombay Beach\nA small desert town on the Salton Sea and the Mars College camp north-east of it, below Highway 111.' },
  batches: [
    ...(centred ? [] : [{ note: 'the world’s bounds', group: 'land', ops: [{ op: 'expand', bounds: BOX }] }]),
    ...mars.batches.map((b) => (b === old ? { note: 'the land round the camp: the tyre ring, the scrub, the bushy wash, the old shore, the flats and the sea', group: 'land', ops: [...land, far, panorama] } : b)),
    { note: 'the highway, the railway, the power line, the camp road and the streets', group: 'roads', ops: roads },
    { note: 'the train and its two halts', group: 'rails', ops: [...halts, ...train] },
    { note: 'the town: the inn, the café, the pier, the beach, the bus with its stops and the houses', group: 'town', ops: [{ op: 'define', def: RUIN }, ...Object.values(signs).map((def) => ({ op: 'define', def })), ...places, ...inn, ...driveIn, ...stops, ...bus, ...town] },
    { note: 'what stands in the yards, along the streets and on the beach', group: 'town', ops: [...yards, ...palms, ...shore] },
  ],
};
writeFileSync(OUT, JSON.stringify(template) + '\n');
console.log(`${OUT}: stage ${STAGE}, ${template.batches.reduce((n, b) => n + b.ops.length, 0)} ops, ${town.length} houses`);
