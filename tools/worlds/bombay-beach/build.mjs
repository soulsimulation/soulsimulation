// Makes worlds/templates/mars-bombay-beach.json: the Mars College camp of worlds/templates/mars-two.json, unchanged, in the
// land of layout.mjs, with the road to Bombay Beach, its streets, houses, inn, café, beach and pier, the highway, the
// railway, the power line, the wash and the sea.
//
//   node tools/worlds/bombay-beach/build.mjs [--stage first|whole] [--out <file>]
//
// Every thing is a def of the core library or one of this template's own kinds: the signs and the mast made here, and the
// plain boxes and posts of kinds.mjs. No model file is added. The camp's batches are taken from mars-two.json as they are; only its `land` batch is replaced, keeping the names later batches speak of.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as L from './layout.mjs';
import * as T from './town.mjs';
import { KINDS } from './kinds.mjs';
import { lights } from './lights.mjs';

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
/** A floor that an edit puts into a running world lies at most 1 km from its thing (#10471): what would be over 2 km across is two halves, one a
 *  metre over the other so that no gap shows. The sea and the scrub have no floor and stay whole. */
const HALVED = 1950;
const halves = (def, name, poly, params, about, box, sides = null) => {
  const p = cut(poly, box), xs = p.map(([x]) => x), x0 = Math.min(...xs), x1 = Math.max(...xs);
  if (x1 - x0 <= HALVED) return area(def, name, poly, { ...params, ...(sides ? { whole: sides } : {}) }, about, box);
  const mid = Math.round((x0 + x1) / 2), [w, n, e, s] = box, its = (more) => { if (sides === null) return params; const { out = '', ...rest } = params, o = out.replace(more, ''); return { ...rest, whole: [...'swe'].filter((c) => (sides + more).includes(c)).join(''), ...(o ? { out: o } : {}) }; };
  return [...area(def, name, poly, its('e'), about, [w, n, mid + 1, s]), ...area(def, `${name}-east`, poly, its('w'), undefined, [mid, n, e, s])];
};
/** A line as a band `w` wide: its one side there, its other side back. */
const band = (line, w) => [...L.beside(line, w / 2), ...L.beside(line, -w / 2).reverse()];

// --- the land -----------------------------------------------------------------------------------------------------------
const BANK_EDGE = 4;
const thick = { cluster: 0.6, veins: 0.1, minHeight: 0.8, maxHeight: 2.6, grass: 4 };
/** The open ground is the page's `clay`, the camp's with it, so no edge shows between them. Pale land lies only below the old shore:
 *  grey flats, whiter toward the water, dried salt in broken streaks along it. */
const TONE = { dark: '#6f6a58', flat: '#9d9b96', beach: '#afb4b8', salt: '#c8ccce', wet: '#959389', mud: '#7e766b', weed: '#6d6b5b', rim: '#a19d92', worn: '#b4b2af', shell: '#d1d7de', yard: '#9e9b98', stone: '#b9bbbd', open: '#a09f9d', bed: '#aeaaa2', damp: '#867e72', burnt: '#554c43', ash: '#b4aea4' };
/** The sea: a muted blue, dark from above; nothing of its bed shows. Far out it is as pale as the haze over it. */
const SEA = '#17527a', SEA_FAR = '#5b7a8c', SEA_SHALLOW = '#6f7f6c';
/** The library's painted ground without an outline to be seen: it begins over `fade` metres, with streaks along its edge. */
const SOFT = (() => {
  const core = JSON.parse(readFileSync(`${ROOT}/packages/world-compiler/src/core-kit/terrain.json`, 'utf8')).find((d) => d.name === 'core-ground-paint' && d.version === 1);
  return { ...core, name: 'soft-ground', version: 1, extends: 'core/ground-paint@1', description: 'Painted ground that begins over some metres, with broken streaks along its edge.',
    params: { ...core.params, fade: { type: 'number', min: 0.2, max: 100, default: 20, doc: 'over how many metres it begins' }, streaks: { type: 'number', min: 0, max: 1, default: 0, doc: 'how strong the streaks along its edge are' }, streak: { type: 'color', default: TONE.salt },
      whole: { type: 'enum', values: ['', 'e', 'w', 's', 'se', 'sw', 'we', 'swe'], default: '', doc: 'the sides toward which it does not fade: it ends there under water, or goes on as another' },
      out: { type: 'enum', values: ['', 'e', 'w', 's', 'es'], default: '', doc: 'the sides where it only runs out, over 45 m, without a streak: the end of the world' },
      lines: { type: 'number', min: 0, max: 1, default: 0, doc: 'how strong the lines are that a falling water left, one below the other' }, every: { type: 'number', min: 2, max: 60, default: 10, doc: 'metres from one such line to the next' },
      mosaic: { type: 'number', min: 0, max: 1, default: 0, doc: 'how much of it is a patchwork of crust (the streaks’ colour) and mud' }, mud: { type: 'color', default: TONE.mud },
      close: { type: 'number', min: 0, max: 1, default: 0, doc: 'plates with cracks between them, lumps, grit and broken shells, seen from a few steps away' },
      wet: { type: 'number', min: 0, max: 1, default: 0, doc: 'how dark and shining it is, inward from its edge' }, tracks: { type: 'number', min: 0, max: 1, default: 0, doc: 'how clear the tyre marks are that cross it' },
      web: { type: 'number', min: 0, max: 1, default: 0, doc: 'it is only what many feet or wheels wore into the ground along `way`: faint tracks that cross, part and fade' },
      fine: { type: 'bool', default: false, doc: 'it is only seen from near by, and left out on a phone' },
      end: { type: 'json', doc: '[[x, z], ...], 2 to 40 points: the line toward which it runs out, in place of its own sides' },
      gravel: { type: 'number', min: 0, max: 1, default: 0, doc: 'small stones thrown over it, and no plates' },
      way: { type: 'json', doc: '[[x, z, half its width], ...], 2 to 24 points: along where it was worn' } } };
})();
/** The library's desert scrub for low bushes and tufts one stands beside. */
const LOW = (() => {
  const core = JSON.parse(readFileSync(`${ROOT}/packages/world-compiler/src/core-kit/desert.json`, 'utf8')).find((d) => d.name === 'core-desert-scrub' && d.version === 1);
  return { ...core, name: 'low-scrub', version: 1, extends: 'core/desert-scrub@1', description: 'Low dry bushes and tufts in loose groups.', params: { ...core.params, twigs: { type: 'bool', default: true, doc: 'its bushes are thin twigs with small leaves' }, small: { type: 'bool', default: false, doc: 'drawn only as far as a tuft can be made out, and not on a phone' } } };
})();
/** The ground cut down to a bed, and no water of its own: `core/plateau` with a height below 0. The bed keeps the shore's line, whatever the water's outline does. */
const BED = { schema: 'def/1', name: 'sea-bed', version: 1, extends: 'core/plateau@1', description: 'The bed of a shallow sea. Area shape.', tags: ['landform'], layer: 'decor', form: 'area', make: { kind: 'gen', gen: 'landform/1' }, size: { box: [400, 60, 400] },
  params: { height: { type: 'number', min: -20, max: -0.1, default: -1, doc: 'metres above the land, below 0' }, edge: { type: 'number', min: 1, max: 100, default: 10 } } };
const past = (poly, m) => { const xs = poly.map(([x]) => x); return `${Math.max(...xs) > BOX[2] + m ? 'e' : ''}${Math.min(...xs) < BOX[0] - m ? 'w' : ''}`; };
const paint = (name, poly, tone, fade, streaks, about, sides = '', out = past(poly, 170), more = {}) => halves('soft-ground@1', name, poly, { material: tone === 'dark' || tone === 'wet' || tone === 'yard' || tone === 'open' || tone === 'burnt' ? 'dirt' : 'sand', color: TONE[tone], fade, ...(streaks ? { streaks } : {}), ...(out ? { out } : {}), ...more }, about, wide(170), sides);
/** A small patch with a torn edge. */
const ragged = ([x, z], r, seed) => Array.from({ length: 22 }, (_, k) => {
  const a = (k / 22) * Math.PI * 2, turn = seed * 2.1, d = r * (1 + 0.2 * Math.sin(a * 2 + seed * 1.7) + 0.13 * Math.sin(a * 3 + seed * 4.1) + 0.09 * Math.sin(a * 7 + seed)), u = Math.cos(a) * d * (1.1 + 0.25 * Math.sin(seed * 3)), v = Math.sin(a) * d;
  return [r3(x + u * Math.cos(turn) - v * Math.sin(turn)), r3(z + u * Math.sin(turn) + v * Math.cos(turn))];
});
const land = [
  { op: 'define', def: SOFT }, { op: 'define', def: LOW }, { op: 'define', def: BED },
  was('tire-ring'), was('race-track-tracks'), was('camp-tracks'),
  ...area('sea-bed@1', 'salton-sea-bed', [...L.COAST, [2600, 2600], [-2800, 2600]], { height: L.SEA_LEVEL - L.SEA_DEPTH, edge: L.SEA_EDGE }, undefined, wide(170)),   // past the bounds by more than a ground tile (64 m) and its soft edge, so that no bank stands there
  // only the water: the least bed a lake can have, so gentle that it changes nothing where the shore is
  ...area('core/lake@1', 'salton-sea', [...L.WATERLINE, [2600, 2600], [-2800, 2600]], { level: L.SEA_LEVEL, depth: 0.3, edge: 60 },
    { title: 'Salton Sea', what: 'The wide shallow salt lake south of the town and the camp.', aliases: ['the sea', 'the lake', 'sea'], kind: 'lake', role: 'landmark', salience: 3 },
    // past the bounds as far as the ground is painted there, so that its shore looks the same up to where the far land's own takes over
    wide(170)),
  ...paint('salt-flats', L.FLATS, 'flat', 60, 0.35, { title: 'Salt Flats', what: 'Pale open ground between the old shore and the Salton Sea.', aliases: ['flats', 'mud flats'], kind: 'flats', role: 'district', salience: 1 }, 's', undefined, { mosaic: 0.9, close: 0.8, tracks: 0.6 }),
  ...paint('salt-crust', L.BEACH_GROUND, 'beach', 50, 0.9, { title: 'The Salt Crust', what: 'The white rim of dried salt along the water of the Salton Sea.', aliases: ['crust', 'water’s edge'], kind: 'shore', role: 'minor', salience: 1 }, 's', undefined, { lines: 0.75, every: 17, mosaic: 0.7, close: 1, tracks: 0.8, streak: TONE.shell }),
  // wet mud, then a film of water: the land goes on under the sea
  ...paint('wrack', L.WRACK, 'beach', 4, 0, undefined, '', undefined, { fine: true, lines: 1, every: 3, mosaic: 0.3, close: 1, mud: TONE.rim, streak: TONE.shell }),
  ...paint('wet-rim', L.WET_RIM, 'wet', 3, 0, undefined, '', undefined, { close: 0.7, wet: 1 }),
  ...L.BANK.lines.flatMap((line, i) => area('core/plateau@1', i ? `bank-${i + 1}` : 'the-bank', band(line, L.BANK.width - 2 * BANK_EDGE), { height: L.BANK.height, edge: BANK_EDGE },
    i ? undefined : { title: 'The Bank', what: 'A long low bank of earth between Bombay Beach and its shore. From its top the whole Salton Sea lies open.', aliases: ['bank', 'dike', 'levee'], kind: 'bank', role: 'landmark', salience: 2 })),
  // the old shore: lines of salt and weed, one below the other, none of them whole
  ...paint('old-salt', L.OLD_SALT, 'flat', 42, 0.2, undefined, '', 'es', { lines: 1, every: 14, mosaic: 0.6, close: 0.8, mud: TONE.weed }),
  // no road was ever built from the camp to the town, nor down to the beach
  ...L.TRACKS.flatMap(({ name, area: a, way, web }) => paint(name, a, 'worn', 5, 0, undefined, '', undefined, { web, way, close: 0.5 })),
  // gravel on the lots, block by block; it runs out before the street
  // the bare earth outside the town: the same grain, and here and there a wheel's mark; it has the colour of the land it lies on
  ...paint('open-ground', L.OPEN_GROUND, 'open', 60, 0, undefined, '', '', { fine: true, end: L.OPEN_END, gravel: 0.6, close: 0.8, mosaic: 0.3, tracks: 0.5, streak: TONE.stone }),
  ...paint('open-ground-north', L.OPEN_NORTH, 'open', 14, 0, undefined, '', '', { fine: true, end: L.OPEN_NORTH_END, gravel: 0.6, close: 0.8, mosaic: 0.3, tracks: 0.4, streak: TONE.stone }),
  ...paint('yards', L.together(L.YARDS), 'yard', 5, 0, undefined, '', undefined, { fine: true, gravel: 1, close: 1, mosaic: 0.35, tracks: 0.5, streak: TONE.stone }),
  // what is left on a few lots, and the ways trodden to a few doors
  ...paint('trodden', L.together(T.TRODDEN.map((line) => band(line, 1.3))), 'worn', 0.5, 0, undefined, '', undefined, { fine: true, close: 0.5 }),
  // burnt ground: a ragged dark rim, pale ash within
  ...paint('burnt', L.together(T.BURNT.map(([at, r], i) => ragged(at, r * 1.15, i))), 'burnt', 0.8, 0, undefined, '', undefined, { fine: true, close: 0.6, mosaic: 0.5, mud: '#3a342e', streak: '#8f8a83' }), ...paint('ash', L.together(T.BURNT.map(([at, r], i) => ragged([at[0] + 0.15, at[1] - 0.1], r * 0.72, i + 4))), 'ash', 0.45, 0, undefined, '', undefined, { fine: true, close: 0.6 }),
  // the bed of the welcome sign: one piece of darker earth up to its logs, with a soft rim (gravel would begin only 1.8 m inside the outline)
  ...paint('welcome-bed', T.WELCOME.bed, 'mud', 0.9, 0, undefined, '', undefined, { fine: true, close: 1, streak: TONE.stone }),
  { ...was('creosote-scrub'), shape: { area: cut([[BOX[0], BOX[1]], [BOX[2], BOX[1]], [BOX[2], 800], [BOX[0], 800]]) }, params: { density: 0.0006, toward: 'e', gradient: 0.5, clear: [[24, -53, 120], [-170, -104, 45]] } },
  ...L.WASHES.flatMap(([line, w], i) => paint(`wash-ground-${i + 1}`, band(line, w), 'bed', 12)),
  ...paint('basin-ground', L.BASIN, 'bed', 40),
  ...area('core/desert-scrub@1', 'old-shore-bushes', L.OLD_BUSHES, { density: 0.04, ...thick, cluster: 0.85 },
    { title: 'The Old Shore', what: 'A long curve of dark bushes where the water once stood, from the town round to the green basin.', aliases: ['old shore line', 'line of bushes'], kind: 'scrub', role: 'minor', salience: 1 }),
  ...L.WASHES.flatMap(([line, w], i) => area('core/desert-scrub@1', i ? `wash-strand-${i + 1}` : 'scrub-toward-the-wash', band(line, w), { density: 0.012, ...thick },
    i ? undefined : { title: 'The Bushy Wash', what: 'Dry stream beds side by side, full of green bushes, from the highway down to the green basin east of camp.', aliases: ['wash', 'ravine', 'bushy ravine'], kind: 'wash', role: 'landmark', salience: 2 })),
  ...area('core/desert-scrub@1', 'green-basin', L.BASIN, { density: 0.014, ...thick },
    { title: 'The Green Basin', what: 'Where the strands of the wash meet: a dense green thicket east of the camp, above the flats.', aliases: ['basin', 'thicket'], kind: 'scrub', role: 'landmark', salience: 2 }),
  // dry bushes on the open lots; none grows on a street or against a house
  ...area('low-scrub@1', 'town-bushes', [L.TOWN_BOX[0], [L.TOWN_BOX[1][0], L.TOWN_BOX[0][1]], L.TOWN_BOX[1], [L.TOWN_BOX[0][0], L.TOWN_BOX[1][1]]], { density: 0.0005, cluster: 0.5, minHeight: 0.3, maxHeight: 1.1, grass: 6, twigs: true }),
  ...area('core/desert-scrub@1', 'basin-fan', L.FAN, { density: 0.003, ...thick }),
  // where people come down to the shore: dry tufts in loose groups with bare ground between them, and stones the water left
  ...area('low-scrub@1', 'flats-tufts', L.NEAR_FLATS, { density: 0.00014, cluster: 1, veins: 0.2, minHeight: 0.2, maxHeight: 0.55, grass: 14, gradient: 0, small: true, twigs: true }),
  ...area('core/rock-field@1', 'flats-stones', L.NEAR_FLATS, { density: 0.003, cluster: 0.85, minSpacing: 0.4, palette: [{ kind: 'rock', weight: 1, scale: [0.04, 0.15], small: true }] }),
  ...area('core/rock-field@1', 'town-stones', [L.TOWN_BOX[0], [L.TOWN_BOX[1][0], L.TOWN_BOX[0][1]], L.TOWN_BOX[1], [L.TOWN_BOX[0][0], L.TOWN_BOX[1][1]]], { density: 0.003, cluster: 0.7, minSpacing: 0.6, palette: [{ kind: 'rock', weight: 1, scale: [0.06, 0.2], small: true }] }),
];
// A later batch of mars-two speaks of this scrub by its name: where no wash is inside the box, its old patch stays.
if (!land.some((o) => o.name === 'scrub-toward-the-wash')) land.push({ ...was('scrub-toward-the-wash'), shape: { area: cut([[300, -600], [600, -600], [600, 500], [300, 500]]) } });

/** Highway 111: dark asphalt, a yellow line in the middle and white ones at the edges. */
const HIGHWAY = { color: '#474c53', middle: '#c79a1e' };
// What is seen past the bounds: mars-two's own far land, with this file's highway, flats, wash and shore.
const FAR_SHELL = '#acb2ba';   // the white beach as it looks from above at the world's edge
const far = was('core/far-land@1'), rel = (l) => l.map(([x, z]) => [r3(x - far.p[0]), r3(z - far.p[1])]);
// Dry stream beds and the basin they end in. Low bushes stand singly along the banks; the pale sand laid over their ground leaves only them to be seen.
const within = (poly) => { const m = [0, 1].map((k) => poly.reduce((s, p) => s + p[k], 0) / poly.length); return poly.map((p) => p.map((v, k) => r3(m[k] + (v - m[k]) * 0.75))); };
const DRY = [
  ...L.OLD_SHORE_PIECES.filter(({ line }) => line.at(-1)[0] > BOX[2] && line[0][0] < 1100).map(({ line, w }) => ({ pts: rel(band(line, Math.max(6, w))), m: 'scrub', c: TONE.dark, edge: 6, shrubs: 40 })),   // the old shore
  ...L.WASH_BANKS.map((pts) => ({ pts: rel(pts), m: 'wash', edge: 1, shrubs: 45 })), { pts: rel(within(L.BASIN)), m: 'wash', edge: 1, shrubs: 18 }, { pts: rel(within(L.FAN)), m: 'wash', edge: 1, shrubs: 7 },
  ...L.WASHES.map(([line, w]) => ({ pts: rel(band(line, w * 1.3 + 84)), m: 'mud', c: TONE.open, edge: 24 })), { pts: rel(L.FAN), m: 'mud', c: TONE.flat, edge: 80 }, { pts: rel(L.BASIN), m: 'mud', c: TONE.bed, edge: 60 },
];
far.params = {
  radius: 2400,
  areas: [{ pts: rel(L.FAR_FLATS), m: 'mud', c: TONE.flat, edge: 40 }, ...[L.FAR_BEACH, L.FAR_BEACH_EAST].map((pts) => ({ pts: rel(pts), m: 'beach', c: FAR_SHELL, edge: 200 })), ...DRY],
  // each strip is a mesh of its own, on a phone too: the three beds and one damp thread, no more than there ever were. The far land is drawn round the world's middle, and past
  // its radius a bed bends away; the thread ends before that
  strips: [...L.WASHES.map(([line, w]) => ({ pts: rel(line), w: w * 1.3, m: 'mud', bed: true, c: TONE.bed })), { pts: rel(L.DAMP[0].filter(([x, z]) => Math.hypot(x - (BOX[0] + BOX[2]) / 2, z - (BOX[1] + BOX[3]) / 2) < far.params.radius - 150)), w: 9, edge: 4, m: 'mud', c: TONE.damp }],
  roads: [{ pts: rel(L.HIGHWAY), w: 12, lines: 'dashed', c: HIGHWAY.color, middle: HIGHWAY.middle }],
  sea: { ...far.params.sea, level: L.SEA_LEVEL, c: SEA, murk: 0.98, calm: 1, shallow: SEA_SHALLOW, wet: { c: TONE.wet, up: 2.5, under: 8 }, beach: L.CRUST, pts: rel([...L.WATERLINE, [3600, 2120], [3600, 30000], [-30000, 30000], [-30000, 1390]]) },
};

const panorama = was('core/panorama@1'); panorama.params.water = { ...panorama.params.water, c: SEA, far: SEA_FAR };

// --- roads, rails, poles ------------------------------------------------------------------------------------------------
/** Bare earth driven pale. */
const DIRT = '#b8b0a6';
/** Cars drive on it both ways: what is driven keeps to it and to its right side. On the paved roads only: on dirt nobody has to keep to
 *  a side, and Camp Road, the straight way to the town, would keep every car off the highway. */
const DRIVEN = { drive: 'both' };
/** Old asphalt: grey, cracked and patched, its edge still clear, sand only over the edges. */
const PAVED = { material: 'asphalt', color: '#6b7078', wear: 0.4, kerb: false, shoulder: 0, lines: false };
const street = (name, line, title, aliases) => path('core/road@1', name, line, { width: L.WIDTH.street, ...PAVED, ...DRIVEN }, { title, what: 'A street of Bombay Beach.', aliases, kind: 'street', role: 'minor', salience: 1 });
const [[west, north], [east, south]] = L.TOWN_BOX;
/** The lanes are bare light sand, a little paler than the ground, worn into it: a way more than a road. */
const SAND_WAY = { material: 'sand', color: '#b5aca2', wear: 0.5, shoulder: 0, maxGrade: 0 };
const campingTrack = path('core/track@1', 'camping-track', T.CAMPING.track, { width: 4, ...SAND_WAY });
/** A lane stops at each avenue and goes on beyond it, so that no sand lies across the paving. The piece by Avenue D has the name. */
const lanes = T.LANES.flatMap(([[, z]], i) => L.AVENUES.slice(1).flatMap(([to], k) => { const [from] = L.AVENUES[k], half = L.WIDTH.street / 2; return path('core/track@1', `lane-${i + 1}-${from}`, [[r3(L.avenueX(from) + half), z], [r3(L.avenueX(to) - half), z]], { width: T.LANE_WIDTH, ...SAND_WAY },
  from === 'd' ? { title: ['First Lane', 'Second Lane'][i], what: `The small sandy lane behind the lots, between ${['1st and 2nd', '2nd and 3rd'][i]} Street. It runs from Avenue A to the Aisle of Palms.`, aliases: [`lane ${i + 1}`, 'back lane'], kind: 'street', role: 'minor', salience: 1 } : undefined); }));
const poles = T.POLES.flatMap(({ line, spacing }, i) => path('core/power-line@1', `town-poles-${i + 1}`, line, { spacing, height: 9, wires: 2 }));
/** Only a line to go along, over open ground: what is seen of it are the worn tracks of the land (`L.TRACKS`). */
const OPEN = { surface: false, shoulder: 0, maxGrade: 0 };
const roads = [
  ...path('core/street@1', 'highway-111', L.dense(L.HIGHWAY, 40), { width: L.WIDTH.highway, material: 'asphalt', kerb: false, shoulder: 0, lines: true, ...HIGHWAY, ...DRIVEN },
    { title: 'Highway 111', what: 'The two-lane highway north of the town and the camp, from the south-west to the north-east.', aliases: ['the highway', '111', 'main road'], kind: 'road', role: 'landmark', salience: 2 }, TILES),
  ...path('core/track@1', 'camp-road', L.CAMP_ROAD, { width: 9, ...OPEN },
    { title: 'Camp Tracks', what: 'Worn tracks over open ground from the camp to 1st Street in Bombay Beach: no road, everybody goes where others went.', aliases: ['camp road', 'road to town', 'road to camp', 'dirt road'], kind: 'road', role: 'landmark', salience: 2 }),
  ...path('core/track@1', 'north-road', L.NORTH_ROAD, { width: L.WIDTH.dirt, ...OPEN },
    { title: 'North Tracks', what: 'Worn tracks over open ground from the camp, past the tyre ring, north to Highway 111.', aliases: ['north road', 'road to the highway', 'way to the highway'], kind: 'road', role: 'landmark', salience: 2 }),
  // the bus's one closed way; it lies on the camp road and the streets, whose surface shows, and has one of its own only where it turns
  ...path('core/track@1', 'bus-round', L.BUS_ROUND, { width: 3, surface: false, shoulder: 0, maxGrade: 0 },
    { title: 'Bus Round', what: 'The way the bus drives: from the camp to Bombay Beach, past the inn, down to the beach, past the café and back.', aliases: ['bus road', 'bus line', 'bus route'], kind: 'road', role: 'minor', salience: 1 }),
  ...L.TURNS.flatMap((line, i) => path('core/track@1', `bus-turn-${i + 1}`, line, { width: 3, ...OPEN })),
  ...street('town-entry', L.ENTRY, 'Avenue A North', ['town entry']),
  ...L.AVENUES.flatMap(([id]) => street(`avenue-${id}`, [[L.avenueX(id), north], [L.avenueX(id), south]], id === 'palms' ? 'Aisle of Palms' : `Avenue ${id.toUpperCase()}`, [id === 'palms' ? 'palms' : `${id} avenue`])),
  ...L.STREETS.flatMap(([id]) => street(`street-${id}`, [[west, L.streetZ(id)], [east, L.streetZ(id)]], `${id} Street`, [`${id} st`])),
  ...path('core/track@1', 'beach-road', L.BEACH_ROAD, { width: 9, ...OPEN },
    { title: 'Beach Road', what: 'The dirt road from the end of Avenue D down to the beach.', aliases: ['road to the beach'], kind: 'road', role: 'minor', salience: 1 }),
  ...path('core/track@1', 'beach-path', L.BEACH_PATH, { width: 3.5, ...OPEN },
    { title: 'Beach Path', what: 'The dirt track from the end of Avenue E down to the beach and the pier.', aliases: ['way to the beach'], kind: 'path', role: 'minor', salience: 1 }),
  // rails, sleepers and bed in one: the way the train goes along
  ...path('core/railway@1', 'railway-bed', L.RAILWAY, { width: 4, maxGrade: 0.02 },
    { title: 'Railway', what: 'The railway line that runs beside the highway on its far side. A small train goes there and back on it.', aliases: ['railroad', 'train tracks', 'rails'], kind: 'railway', role: 'landmark', salience: 2 }),
  ...L.HALT_PATHS.flatMap(([id, line]) => path('core/track@1', `halt-path-${id}`, line, { width: 2.5, material: 'gravel', color: DIRT, shoulder: 0, maxGrade: 0 },
    id === 'town' ? { title: 'Halt Path', what: 'The short path from the highway, at the top of Avenue A, to the train’s halt.', aliases: ['way to the train'], kind: 'path', role: 'minor', salience: 1 }
      : { title: 'Halt Track', what: 'The straight track from the tyre ring over the flats and the highway to the train’s halt.', aliases: ['way to the train', 'way to the camp halt'], kind: 'path', role: 'minor', salience: 1 })),
  ...path('core/power-line@1', 'power-line', L.POWER, { spacing: 60, height: 11, wires: 3 },
    { title: 'Power Line', what: 'A line of wooden poles with wires, beside the railway.', aliases: ['power poles', 'electric line'], kind: 'line', role: 'minor', salience: 1 }),
  ...poles, ...lanes, ...campingTrack,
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
/** The library's sign with its words in the kind: a template's own state carries no words into a world. */
const SIGN = JSON.parse(readFileSync(`${ROOT}/packages/world-compiler/src/core-kit/signage.json`, 'utf8')).find((d) => d.name === 'core-sign' && d.version === 1);
/** The library's mast stands in a fence that is closed all round, so nobody comes to its foot. In this town the fence has lost its front. */
const MAST = (() => {
  const core = JSON.parse(readFileSync(`${ROOT}/packages/world-compiler/src/core-kit/vocab-w2.json`, 'utf8')).find((d) => d.name === 'core-antenna-mast');
  const shapes = core.make.args.shapes.filter((q) => !(q.tint === 'fence' && q.at[2] > 1));
  if (shapes.length !== core.make.args.shapes.length - 1) throw new Error('the mast of the library has another fence now');
  return { ...core, name: 'old-mast', version: 1, extends: 'core/antenna-mast@1', description: 'A slim old lattice mast, 18 m, on a base whose fence has lost its front.', make: { ...core.make, args: { ...core.make.args, shapes } } };
})();
const signs = {}, sign = (name, lines, board = '#efe2c0') => {
  const def = structuredClone(SIGN); Object.assign(def, { name, description: `A wooden sign on a post that says ${lines.join(', ')}.`, components: { sign: { lines } } });
  def.params.board.default = def.palette.board = board; def.make.args.faces[0].bg = board; def.size.scale = [0.5, 3]; signs[name] = def; return `${name}@1`;
};
/** What stands on the lots. Few shapes in few colours: the page draws all things of one kind and colour together, so a hundred
 *  trailers in eight colours cost eight, and a colour more costs as much as a hundred trailers. Most are pale, few are loud. */
const COLORS = {
  trailer: [['#e8e6df', '#d9d8d2', '#8d9a98'], ['#e8e6df', '#d9d8d2', '#8d9a98'], ['#dcd6c8', '#d5d4ce', '#9a7f62'], ['#d3d8d6', '#c9cbc7', '#6f8894'], ['#dcd6c8', '#d5d4ce', '#9a7f62'], ['#cdbfa6', '#bfa58a', '#7d5a44'], ['#85b5af', '#d9d8d2', '#e8e6df'], ['#d3d8d6', '#c9cbc7', '#6f8894'], ['#c7926f', '#cfcdc6', '#8a6a54']],
  house: [['#e4dccb', '#a9a59b', '#8a7a66'], ['#d8cdb8', '#9d9a92', '#6b5a48'], ['#a9bcc4', '#b5b2a9', '#e8e6df'], ['#e4dccb', '#a9a59b', '#8a7a66'], ['#d28c76', '#b5a99b', '#e4dccb']],
};
/** Which colour goes with which front: a set list, so that the looks stay countable. */
const LOOKS = {
  trailer: [[0], [0, 'awning'], [0, 'patched'], [2, 'porch'], [2], [3, 'awning'], [3, 'patched'], [3], [2, 'awning'], [5, 'patched'], [5, 'porch'], [6, 'awning'], [6], [0, 'porch'], [8, 'patched'], [8, 'awning']],
  house: [[0, 'awning'], [1, 'patched'], [2, 'porch'], [0], [4, 'awning'], [1, 'porch'], [0, 'patched'], [2]],
};
const pick = (list, v) => list[Math.min(list.length - 1, Math.floor(v * list.length))];
/** The cars: a set list of looks, most of them the town's own old ones; the library's car, whose doors open and whose seats one
 *  can sit on, stands among them. */
const oldCar = (shape, paint, state) => ({ def: 'old-car@1', params: { shape, paint, ...(state ? { state } : {}) } });
const SEATED = { def: 'core/family-car@1', params: { condition: 'worn', paint: '#b9bcb8' } };
const CARS = [oldCar('sedan', '#d8d2c2'), oldCar('wagon', '#a8947a'), SEATED, oldCar('coupe', '#9a5c4a'), oldCar('van', '#dcdad0'), oldCar('sedan', '#7f929b')];
const WRECKS = [oldCar('sedan', '#8f7058', 'wreck'), oldCar('wagon', '#8b9a98', 'wreck'), oldCar('coupe', '#b3a68c', 'wreck'), oldCar('van', '#a89a80', 'wreck')];
const kitted = (def, params) => ({ def, ...(params ? { params } : {}) });
const LOT = {
  trailer: ({ tone }) => { const [k, side] = pick(LOOKS.trailer, tone), [wall, roof, trim] = COLORS.trailer[k]; return kitted('desert-trailer@1', { wall, roof, trim, ...(side ? { side } : {}) }); },
  house: ({ tone }) => { const [k, side] = pick(LOOKS.house, tone), [wall, roof, trim] = COLORS.house[k]; return kitted('desert-house@1', { wall, roof, trim, ...(side ? { side } : {}) }); },
  caravan: ({ tone }) => kitted('core/caravan@1', { paint: pick(['#efe8d8', '#dfe6e4'], tone), condition: 'worn' }), ruin: () => kitted('fallen-house@1'), hut: ({ tone }) => kitted('yard-hut@1', tone < 0.6 ? undefined : { wall: tone < 0.8 ? '#8f7c63' : '#8fa3a2', roof: '#a98a70' }),
  shade: () => kitted('car-shade@1'), fence: () => kitted('lot-fence@1'), 'fence-wide': () => kitted('lot-fence-wide@1'), boards: () => kitted('lot-fence-boards@1'), debris: () => kitted('core/debris-pile@1'),
  lean: ({ tone }) => kitted(pick(['wall-lean-boards@1', 'wall-lean-gas@1', 'wall-lean-chairs@1'], tone)),
  heap: ({ tone }) => kitted(pick(['yard-heap-boards@1', 'yard-heap-boards@1', 'yard-heap-tyres@1', 'yard-heap-tyres@1', 'yard-heap-boat@1'], tone)),
  car: ({ tone }) => pick(CARS, tone), pickup: ({ tone }) => kitted('old-pickup@1', { paint: pick(['#e4e2dc', '#8a5f4a', '#8fa3a8'], tone) }), wreck: ({ tone }) => pick(WRECKS, tone),
  tree: ({ tone }) => ({ def: 'desert-tree@1', s: r3(0.6 + Math.round(tone * 3) * 0.12) }), palm: () => ({ def: 'fan-palm@1', s: 1.05 }),
  hedge: ({ tone }) => ({ def: 'yard-hedge@1', s: r3(0.8 + Math.round(tone * 2) * 0.15) }), bush: ({ tone }) => ({ def: 'dry-bush@1', s: r3(0.8 + Math.round(tone * 3) * 0.3) }),
};
/** Every nineteenth trailer is the library's furnished one: a sofa, a kitchen and a bath to find. */
const FURNISHED = 19;
let trailers = 0, homes = 0;
const FURNITURE = { trailer: [['core/bed@1', 'bed', [0, 0, -4.3], 0], ['core/bench-seat@1', 'bench', [-1.5, 0, 3.6], 90]], house: [['core/bed@1', 'bed', [-2.6, 0, -2.1], 0], ['core/bench-seat@1', 'bench', [-4.1, 0, 1], 90]] };
const onLots = T.town().flatMap((t) => {
  const at = { p: t.p, r: r3(t.r) };
  if (!t.home) return [{ op: 'place', ...at, ...LOT[t.what](t) }];
  const name = `house-${++homes}`;
  if (t.what === 'trailer' && trailers++ % FURNISHED === 5) return [{ op: 'place', name, ...at, def: 'core/mobile-home@1', params: { wall: '#e8e6df' } }];
  // a bed in every home, a bench in every fourth
  return [{ op: 'place', name, ...at, ...LOT[t.what](t) }, ...(FURNITURE[t.what] ?? []).slice(0, homes % 4 ? 1 : 2).map(([def, what, p, turn]) => ({ op: 'place', def, name: `${name}-${what}`, in: { parent: name, slot: 'home' }, p, ...(turn ? { r: r3((turn * Math.PI) / 180) } : {}) }))];
});
const trees = [...T.TREES.map(([p, s], i) => ({ op: 'place', def: 'desert-tree@1', p, r: i % 6, s: r3(Math.round(s * 10) / 10) })), ...T.PALMS.map((p, i) => ({ op: 'place', def: 'fan-palm@1', p, r: i % 5, s: [1, 1.2, 0.85, 1.1][i % 4] })),
  ...T.SIGNS.map(([p, r]) => ({ op: 'place', def: 'core/road-sign@1', p, r: r3(r) })), ...T.HYDRANTS.map((p) => ({ op: 'place', def: 'core/hydrant@1', p }))];
/** The bus stops: the open side (−x) toward the road. */
const STOP_SAYS = { camp: ['Camp Bus Stop', 'at the west end of the camp, on the Camp Road'], inn: ['Inn Bus Stop', 'across Avenue A from the inn'], cafe: ['Café Bus Stop', 'in front of the café on 2nd Street'], beach: ['Beach Bus Stop', 'on Beach Road, above the beach'] };
const stops = L.STOPS.map(({ id, at, dir }) => ({ op: 'place', def: 'core/tram-stop@1', name: `bus-stop-${id}`, p: at, r: r3(Math.atan2(dir[0], dir[1]) + Math.PI),
  about: { title: STOP_SAYS[id][0], what: `A small shelter with a bench ${STOP_SAYS[id][1]}, where the bus stops.`, aliases: [`${id} stop`, `bus stop ${id}`], kind: 'stop', role: 'landmark', salience: 2 } }));
/** The bus: on its line before the camp's stop, turned the way it drives. The world lays its line from the round and the
 *  stops beside it, and its timetable with it; nothing of that is written here. */
const bus = L.STOPS.filter((s) => s.id === 'camp').map(({ at, dir }) => ({ op: 'place', def: 'core/open-bus@1', name: 'the-bus', p: [r3(at[0] + dir[1] * L.STOP), r3(at[1] - dir[0] * L.STOP)], r: r3(Math.atan2(dir[0], dir[1])),
  about: { title: 'The Bus', what: 'An open bus. With somebody at its wheel it goes from the camp to the inn, the beach, the café and back; with nobody there it stands at a stop.', aliases: ['bus', 'the town bus'], kind: 'bus', role: 'landmark', salience: 3 } }));
const THING = { 'fence-fallen': ['lot-fence-fallen@1'], pallets: ['pallet-stack@1'], 'flat-tire': ['core/tire@1', { pose: 'flat', burial: 0.1 }], wreck: ['old-car@1', { shape: 'sedan', paint: '#8f7058', state: 'wreck' }], 'heap-boards': ['yard-heap-boards@1'], 'heap-tyres': ['yard-heap-tyres@1'], 'heap-boat': ['yard-heap-boat@1'], boat: ['core/mars-boat-1@2'], swings: ['core/swings@1'], log: ['core/log@1'], tire: ['core/tire@1'],
  'wreck-caravan': ['core/caravan@1', { condition: 'damaged', paint: '#cdbb9c', stripe: '#8f6248' }], debris: ['core/debris-pile@1'] };
const thing = (what, p, r = 0) => { const [def, params] = THING[what]; return { op: 'place', def, p: p.map(r3), r: r3(r), ...(params ? { params } : {}) }; };
const shore = [...T.POSTS.map((line, i) => place('core/fence@1', undefined, { path: line }, { style: 'wire', height: 1.6 - i * 0.2, postSpacing: 3, color: '#6b5a48' })), ...T.LEFT_THERE.map(([what, p, r]) => thing(what, p, r)), ...T.LEFT_ON_LOTS.map(({ what, p, r }) => thing(what, p, r)),
  ...T.WORKS.map(({ def, p, r, s: size, name, title, what, aliases }) => ({ op: 'place', def, name, p, r, s: size, about: { title, what, aliases, kind: 'artwork', role: 'landmark', salience: 2 } })),
  ...T.STUMPS.map((p, i) => ({ op: 'place', def: 'pier-stump@1', p, r: 0, s: [0.8, 1, 1.25][i % 3] }))];
/** Round the inn: its lot toward the avenue with cars, an old sign and a power pole at the road, letterboxes, a tree, palms, a
 *  mast to the south and a wooden terrace with chairs of every colour. [a, b] metres from the inn: south, and west to the road. */
const byInn = (b, a) => [r3(T.INN.at[0] - a), r3(T.INN.at[1] + b)];
const BRIGHT = ['#c8432f', '#e2b13a', '#2f8f8b', '#3f6fb0', '#d9772e', '#6f9a3e'];
const inn = [
  ...[[-8, 15, 0.2], [-3.5, 16.5, -0.1], [6, 15.5, 0.15], [15, 17, -0.3]].map(([b, a, t], k) => ({ op: 'place', p: byInn(b, a), r: r3(Math.PI / 2 + t), ...CARS[(k * 2 + 1) % CARS.length] })),
  { op: 'place', def: sign('old-inn-sign', ['The Inn', 'open'], '#e8d3a4'), name: 'inn-sign', p: byInn(9, 27), r: r3(Math.PI - 0.5), s: 2.6 },
  { op: 'place', def: 'core/power-pole@1', p: byInn(12.5, 27), params: { condition: 'worn' } },
  ...[0, 1, 2, 3, 4].map((k) => ({ op: 'place', def: 'core/mailbox@1', p: byInn(14 + k * 0.55, 28), r: r3(-Math.PI / 2), params: { box: '#8d9092', post: '#6b5a48' } })),
  { op: 'place', def: 'desert-tree@1', p: byInn(-12, 2), s: 1.05 },
  ...[[-7.5, 7], [8.5, 10]].map(([b, a]) => ({ op: 'place', def: 'fan-palm@1', p: byInn(b, a), s: 1.15 })),
    place('core/deck@1', 'inn-terrace', { area: [[8, -4], [20, -4], [20, 5], [8, 5]].map(([b, a]) => byInn(b, a)) }, { height: 0.15, rails: false, color: '#9a7650' }),
  ...[[11, 2], [16.5, 2], [13.5, -1.5]].flatMap(([b, a], t) => [{ op: 'place', def: 'core/round-table@1', p: byInn(b, a) }, ...[0, 1, 2].map((k) => { const w = (k * 2 * Math.PI) / 3 + t, c = BRIGHT[(t * 3 + k) % BRIGHT.length]; return { op: 'place', def: 'core/chair@1', p: byInn(b + 0.85 * Math.cos(w), a - 0.85 * Math.sin(w)), r: r3(-Math.PI / 2 - w), params: { wood: c, cushion: c } }; })]),
];
/** What the library's houses carry on their own and no house of this town has: shutters, flower boxes, a chimney, corner stones. */
const PLAIN = { chimney: false, shutters: false, flowerBoxes: false, quoins: false, hood: false, doorLamp: false };
const driveIn = [
  { op: 'place', def: sign('drive-in-sign', ['Drive-In'], '#f4f2ec'), name: 'the-drive-in', p: T.DRIVE_IN.sign, r: r3(Math.PI / 2), s: 1.6,
    about: { title: 'The Drive-In', what: 'An open sandy lot on Avenue E where rows of old wrecked cars stand before a white wall.', aliases: ['drive-in', 'drive in', 'drive-in cinema', 'the old cars'], kind: 'cinema', role: 'landmark', salience: 3 } },
  { op: 'place', def: 'white-screen@1', name: 'drive-in-screen', p: T.DRIVE_IN.wall, r: r3(Math.PI / 2) },
  { op: 'place', def: 'core/cottage@1', name: 'drive-in-house', p: T.DRIVE_IN.house, r: 0, params: { ...PLAIN, w: 18, d: 6, porch: 2.2, roofPitch: 6, floorHeight: 2.6, wall: '#b3ccd8', trim: '#e9e4d8', roofColor: '#8d8a82' } },
  ...T.DRIVE_IN.rows.map((p, k) => (k % 8 === 5 ? { op: 'place', def: 'core/caravan@1', p: p.map(r3), r: r3(-Math.PI / 2), params: { condition: 'damaged', paint: '#cdbb9c', stripe: '#8f6248' } }
    : k === 0 ? { op: 'place', def: 'old-car@1', p: p.map(r3), r: r3(-Math.PI / 2 + 0.7), params: { shape: 'wagon', state: 'wreck', paint: '#2d2927', chrome: '#3a2f28', glass: '#1c1b1a', lamp: '#2a2624' } }   // burnt out
      : { op: 'place', p: p.map(r3), r: r3(-Math.PI / 2 + ((k * 5) % 7 - 3) * 0.05), ...(k % 5 === 2 ? SEATED : k % 3 ? WRECKS[k % WRECKS.length] : CARS[k % CARS.length]) })),
];
const places = [
  { op: 'place', def: 'core/bar@1', name: 'the-inn', p: T.INN.at, r: r3(yawOf[T.INN.front]), params: { ...PLAIN, roof: 'hip', roofPitch: 5, floorHeight: 2.8, windows: 0.3, wear: 0.4, porch: 2, wall: '#cc8562', trim: '#8a5a44', roofColor: '#b3a390', material: 'plaster' },
    about: { title: 'The Inn', what: 'The town’s low roadside bar and kitchen, on Avenue A near 2nd Street, where people sit at the counter.', aliases: ['inn', 'the bar'], kind: 'inn', role: 'landmark', salience: 3 } },
  { op: 'place', def: 'core/cafe@1', name: 'the-cafe', p: T.CAFE.at, r: r3(yawOf[T.CAFE.front]), params: { ...PLAIN, doorLamp: true, roofPitch: 8, wear: 0.3, wall: '#ece6d8', trim: '#8a7a66', roofColor: '#b5a893' },
    about: { title: 'The Café', what: 'The town’s small café on 2nd Street, with tables inside and a porch.', aliases: ['cafe', 'the cafe', 'coffee'], kind: 'cafe', role: 'landmark', salience: 3 } },
  { op: 'place', def: sign('cafe-sign', ['The Cafe', 'open'], '#9db8b2'), p: [T.CAFE.at[0] - 9, T.CAFE.at[1] - 11.5], r: r3(Math.PI - 0.5), s: 2 },
  // the height counts from the water: 0.2 m above the beach, a step a walker takes from the sand
  place('core/pier@1', 'the-pier', { path: [L.PIER.from, L.PIER.to] }, { width: 3, height: r3(0.2 - L.SEA_LEVEL), rails: false, platform: 6, color: '#938c81' },
    { title: 'The Pier', what: 'A wooden pier out over the Salton Sea, south of the town.', aliases: ['pier', 'jetty'], kind: 'pier', role: 'landmark', salience: 3 }),
  { op: 'place', def: 'pier-landing@1', p: L.PIER.from, r: r3(Math.atan2(L.PIER.to[0] - L.PIER.from[0], L.PIER.to[1] - L.PIER.from[1])) },
  { op: 'place', def: 'core/corner-shop@1', name: 'the-market', p: T.MARKET.at, r: r3(yawOf[T.MARKET.front]), params: { ...PLAIN, roof: 'flat', roofPitch: 0, wall: '#d47a5a', trim: '#8f5040', roofColor: '#a98a78', porch: 1.2 },
    about: { title: 'The Market', what: 'The town’s one shop, a low orange-red box on Avenue A at 3rd Street with a wide bare forecourt.', aliases: ['market', 'shop', 'store', 'the shop'], kind: 'shop', role: 'landmark', salience: 3 } },
  { op: 'place', def: sign('market-sign', ['The Market', 'cold drinks'], '#f1e3c2'), p: [T.MARKET.at[0] - 14, T.MARKET.at[1] + 13], r: r3(-Math.PI / 2 - 0.5), s: 2 },
  ...[[-10, -4, 0.1], [-11, 5, 3.2]].map(([x, z, r], k) => ({ op: 'place', def: 'old-pickup@1', p: [T.MARKET.at[0] + x, T.MARKET.at[1] + z], r, params: { paint: k ? '#8a5f4a' : '#e4e2dc' } })),
  { op: 'place', def: 'core/hall@1', name: 'the-little-theatre', p: T.THEATRE.at, r: r3(yawOf[T.THEATRE.front]), params: { ...PLAIN, w: 9, d: 12, floorHeight: 3.6, roof: 'gable', roofPitch: 12, wall: '#4f7f96', trim: '#e0b64c', roofColor: '#8d8a82', porch: 1.6 },
    about: { title: 'The Little Theatre', what: 'A small blue hall on Avenue E below 4th Street, where the town makes music and plays.', aliases: ['theatre', 'theater', 'little theatre', 'music hall'], kind: 'theatre', role: 'landmark', salience: 2 } },
  ...T.CAMPING.vans.map(([x, z, r], k) => ({ op: 'place', def: 'core/caravan@1', p: [T.CAMPING.at[0] + x, T.CAMPING.at[1] + z], r, params: { paint: k % 2 ? '#dfe6e4' : '#efe8d8', condition: 'worn' } })),
  { op: 'place', def: 'core/campfire@2', name: 'the-camping-ground', p: T.CAMPING.at, about: { title: 'The Camping Ground', what: 'Bare sand west of Avenue A where travellers leave their caravans round a fire.', aliases: ['campground', 'camping', 'camp site', 'caravan park'], kind: 'campground', role: 'minor', salience: 2 } },
  { op: 'place', def: 'welcome-board@1', name: 'welcome-sign', p: T.WELCOME.at, r: T.WELCOME.yaw, about: { title: 'The Welcome Sign', what: 'The painted board under a small shingled roof between two thick logs, beside Highway 111 where Avenue A leaves it for the town. It says Welcome to Bombay Beach.', aliases: ['welcome sign', 'welcome board', 'town sign'], kind: 'sign', role: 'landmark', salience: 2 } },
  { op: 'place', def: 'young-fan-palm@1', p: T.WELCOME.palm, r: 0.6 }, { op: 'place', def: 'log-edging@1', p: T.WELCOME.edging, r: T.WELCOME.yaw }, ...T.WELCOME.aloes.map(([p, r, s]) => ({ op: 'place', def: 'aloe-bed@1', p, r, s })),
  { op: 'place', def: 'wall-of-old-sets@1', name: 'the-old-sets', p: T.SETS.at, r: r3(yawOf[T.SETS.front]), about: { title: 'The Wall of Old Televisions', what: 'Dozens of dead television sets stacked beside 4th Street, between Avenue G and Avenue H.', aliases: ['televisions', 'old televisions', 'the tv wall', 'wall of tvs', 'old sets'], kind: 'artwork', role: 'landmark', salience: 3 } },
  { op: 'place', def: 'core/hall@1', name: 'community-hall', p: T.COMMUNITY_HALL.at, r: r3(yawOf[T.COMMUNITY_HALL.front]), params: { ...PLAIN, w: 20, d: 14, floorHeight: 3, roof: 'gable', roofPitch: 4, windows: 0.25, wear: 0.3, wall: '#d6cdb9', trim: '#9a8f7c', roofColor: '#c4beb0', porch: 2.6 },
    about: { title: 'The Community Hall', what: 'The town’s hall on 3rd Street, with a park of round trees along Avenue C.', aliases: ['community hall', 'town hall', 'community center', 'the park'], kind: 'hall', role: 'landmark', salience: 2 } },
  { op: 'place', def: 'core/chapel@1', name: 'the-church', p: T.CHURCH.at, r: r3(yawOf[T.CHURCH.front]), params: { ...PLAIN, w: 11, d: 17, floorHeight: 3.2, roofPitch: 16, wall: '#eceae4', trim: '#8f9a98', roofColor: '#c9cbc7' },
    about: { title: 'The Church', what: 'A plain white church on 4th Street at Avenue H.', aliases: ['church', 'chapel'], kind: 'church', role: 'landmark', salience: 2 } },
  { op: 'place', def: 'fire-hall@1', name: 'the-fire-house', p: T.FIRE_HOUSE.at, r: r3(yawOf[T.FIRE_HOUSE.front]),
    about: { title: 'The Fire House', what: 'The pale hall of the town’s volunteer fire crew, on 3rd Street near Avenue B.', aliases: ['fire house', 'fire station', 'fire department'], kind: 'fire station', role: 'landmark', salience: 2 } },
  { op: 'place', def: 'core/hall@1', name: 'the-north-hall', p: T.NORTH_HALL.at, r: r3(yawOf[T.NORTH_HALL.front]), params: { ...PLAIN, w: 24, d: 9, floorHeight: 3, roof: 'gable', roofPitch: 5, wall: '#eeece6', trim: '#8f9a98', roofColor: '#d5d4ce' },
    about: { title: 'The Veterans’ Hall', what: 'A long low white hall on the open ground north of 1st Street, with a flagpole.', aliases: ['north hall', 'veterans hall'], kind: 'hall', role: 'landmark', salience: 2 } },
  { op: 'place', def: 'core/flagpole@1', p: [T.NORTH_HALL.at[0] + 17, T.NORTH_HALL.at[1] + 9], params: { flag: '#8a9aa0' } },
  { op: 'place', def: 'old-mast@1', name: 'the-mast', p: T.MAST, params: { condition: 'worn' }, about: { title: 'The Mast', what: 'The tall lattice mast on 2nd Street that one sees from every end of town.', aliases: ['mast', 'antenna', 'radio mast'], kind: 'mast', role: 'minor', salience: 1 } },
  // a sign, not a drawn zone: a named zone is a thing and a place of one name, and a Soul that asks for it has to choose
  { op: 'place', def: sign('beach-sign', ['The Beach', 'Salton Sea']), name: 'the-beach', p: [L.BEACH[0] + 12, L.BEACH[1] + 6], r: 2.8,
    about: { title: 'The Beach', what: 'The pale shore of the Salton Sea below the town, beside the pier.', aliases: ['beach', 'shore'], kind: 'beach', role: 'landmark', salience: 3 } },
  place('core/zone@1', 'bombay-beach', { area: [[west - 20, north - 20], [east + 20, north - 20], [east + 20, south + 30], [west - 20, south + 30]] }, { use: 'residential' },
    { title: 'Bombay Beach', what: 'A small desert town on the Salton Sea: a grid of quiet streets with trailers and low houses, an inn and a café.', aliases: ['town', 'the town'], kind: 'town', role: 'district', salience: 3 }),
];

// --- the template -----------------------------------------------------------------------------------------------------------
const centred = BOX[0] === BOX[1] && BOX[2] === BOX[3] && BOX[0] === -BOX[2];
/** A batch holds at most 256 steps. */
const some = (ops, most = 250) => Array.from({ length: Math.ceil(ops.length / most) }, (_, i) => ops.slice(i * most, (i + 1) * most));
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
    { note: 'the town: the inn, the café, the pier, the beach, the bus with its stops', group: 'town', ops: [...KINDS, MAST, ...Object.values(signs)].map((def) => ({ op: 'define', def })).concat(places, inn, driveIn, stops, bus) },
    ...some([...onLots, ...trees, ...shore, ...lights]).map((ops, i) => ({ note: `the homes and what stands on their lots, the trees and the beach, part ${i + 1}`, group: 'town', ops })),
  ],
};
writeFileSync(OUT, JSON.stringify(template) + '\n');
console.log(`${OUT}: stage ${STAGE}, ${template.batches.reduce((n, b) => n + b.ops.length, 0)} ops, ${homes} homes`);
