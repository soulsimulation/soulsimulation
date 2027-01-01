// #9806: a thing set down rests on the top that is drawn, not above it and not in it. A kind that says it has a top and
// is off by more than 20 mm fails here, unless it stands in known.json, which only gets shorter: a kind is taken off it
// (or its number lowered) in the change that mends it, and none is added. A new version of a listed kind counts as new: it
// puts the height right in the same change, whatever it was made for.
import test from 'node:test';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {common, row, topAt} from './tops.mjs';
import {OFF, drawnWhen, heights, measure, offAt, topBox, worst} from './heights.mjs';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const known = JSON.parse(readFileSync(new URL('./known.json', import.meta.url), 'utf8'));

/** The list as it stands on main, or null where this checkout has no main or main has no list yet. */
function onMain() {
  const git = (...a) => execFileSync('git', a, {cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore']}).trim();
  try { return JSON.parse(git('show', `${git('merge-base', 'HEAD', 'origin/main')}:tools/check/set-down/known.json`)); } catch { return null; }
}
/** Whether another version of `kind` is on the list. */
const listed = (kind, list) => Object.keys(list).some(k => k.includes('@') && k.split('@')[0] === kind.split('@')[0]);
/** What is wrong, one line each, with the number and what to change. */
function faults(rows, list) {
  const out = [];
  for (const [kind, all] of rows) {
    const w = worst(all), off = Math.abs(w?.off ?? 0), was = list[kind];
    if (off > OFF && !(off <= was)) out.push(`${kind}: ${w.what}, a thing ${w.off > 0 ? `hangs ${off} mm above` : `sinks ${off} mm into`} the top that is drawn${was ? ` (${was} in known.json)` : ''}. It rests at ${w.y} mm, the drawn top is at ${w.y - w.off}: change ${w.change}${was === undefined && listed(kind, list) ? '. A new version of a listed kind has to put its height right in the same change' : ''}`);
    if (was !== undefined && off < was) out.push(off > OFF ? `${kind}: off by ${off} mm now, lower its ${was} in known.json` : `${kind}: mended, take it off known.json`);
  }
  for (const kind of Object.keys(list)) if (!rows.has(kind)) out.push(`${kind}: no longer measured, take it off known.json`);
  return out;
}

// a slab from y0 to y1, `half` mm to each side of the middle: its top and its underside
const slab = (y0, y1, half = 500) => [[true, y1], [false, y0]].flatMap(([up, y]) => [[up, false, [-half, y, -half], [half, y, half], [half, y, -half]], [up, false, [-half, y, -half], [-half, y, half], [half, y, half]]]);

test('offAt: above the top, in it, right on it, and beside it', () => {
  const table = slab(720, 750);
  assert.equal(offAt(table, [0, 750, 0]), 0);
  assert.equal(offAt(table, [0, 943, 0]), 193);
  assert.equal(offAt(table, [0, 700, 0]), -50, 'under the board, less than a cup below it');
  assert.equal(offAt(table, [900, 750, 0]), null);
  assert.equal(offAt([...table, ...slab(1100, 1120)], [0, 750, 0]), 0, 'a shelf with room under it is not the top');
  assert.equal(offAt([...slab(0, 840), ...slab(850, 900)], [0, 825, 0]), -75, 'the worktop is what is seen, not the cupboard under it');
});

test('topBox: the highest box a cup fits on, with none of the others over it', () => {
  const top = [0, 0, 600, 400, 0, 0, 750], lamp = [300, 0, 60, 60, 0, 750, 1000], leg = [0, 0, 30, 30, 0, 0, 800];
  assert.equal(topBox([top]).y1, 750);
  assert.equal(topBox([top, lamp]).y1, 1000);
  assert.equal(topBox([[...top.slice(0, 2), 600, 400, 0, 0, 750], leg]), null, 'a post through its middle');
  assert.equal(topBox(undefined), null);
});

test('heights: a stated top is what is measured, not the box beside it', () => {
  const table = slab(720, 750), leg = [0, 0, 60, 60, 0, 0, 695], tops = [{top_mm: 750, size_mm: [980, 980]}];
  assert.equal(worst(heights(table, {solids: [leg], places: []})).off, -55, 'on the leg, in the top');
  assert.deepEqual(heights(table, {solids: [leg], places: [], tops}).map(r => [r.what, r.mm]), [['set down on it', [0, 0, 0, 0, 0]]]);
  assert.equal(worst(heights(table, {solids: [leg], places: [], tops: [{...tops[0], top_mm: 850}]})).off, 100);
});

test('tops: the largest free rectangle at one height, what all defs of a kind have', () => {
  const lamp = [[true, 1000], [false, 750]].map(([up, y]) => [up, false, [300, y, -500], [500, y, 500], [500, y, -500]]).concat([[true, 1000], [false, 750]].map(([up, y]) => [up, false, [300, y, -500], [300, y, 500], [500, y, 500]]));
  const free = topAt(slab(720, 750), 750), beside = topAt([...slab(720, 750), ...lamp], 750);
  assert.deepEqual(row(free), {top_mm: 750, size_mm: [990, 990]});
  assert.deepEqual(row(beside), {top_mm: 750, size_mm: [790, 990], at_mm: [-100, 0]});
  assert.equal(topAt(slab(720, 750, 60), 750), null, 'no room for a cup');
  assert.deepEqual(row(common([free, beside])), row(beside));
  assert.equal(common([free, {...beside, top: 780}]), null, 'two heights are no one top');
});

test('drawnWhen: a part shows in the default state or not', () => {
  assert.ok(drawnWhen('!@on', {on: false}) && !drawnWhen('@on', {on: false}));
  assert.ok(drawnWhen('@soup>=1&@soup<3', {soup: 2}) && !drawnWhen('@soup>=3', {soup: 2}));
});

test('a new kind that is off fails with its number and its box; the list only gets shorter', () => {
  const measured = (y1, places = []) => new Map([['eden:thing', heights(slab(720, 750), {solids: [[0, 0, 500, 500, 0, 0, y1]], places})]]);
  assert.deepEqual(faults(measured(750), {}), []);
  assert.deepEqual(faults(measured(770), {}), [], `${OFF} mm is let pass`);
  assert.deepEqual(faults(measured(943), {}), ['eden:thing: set down on it, a thing hangs 193 mm above the top that is drawn. It rests at 943 mm, the drawn top is at 750: change box 1 of 1 ([0,0,500,500,0,0,943])']);
  assert.match(faults(measured(750, [{name: 'top', at: [0, 700, 0]}]), {})[0], /put into top, a thing sinks 50 mm into .* change the place top \(\[0,700,0\]\)/);
  assert.deepEqual(faults(measured(943), {'eden:thing': 193}), []);
  assert.match(faults(measured(944), {'eden:thing': 193})[0], /194 mm above .*193 in known\.json/);
  assert.match(faults(measured(800), {'eden:thing': 193})[0], /lower its 193/);
  assert.match(faults(measured(750), {'eden:thing': 193})[0], /take it off/);
  assert.match(faults(new Map(), {'eden:thing': 193})[0], /no longer measured/);
  const v2 = new Map([['core-thing@2', measured(943).get('eden:thing')]]);
  assert.match(faults(v2, {'core-thing@1': 193})[0], /A new version of a listed kind has to put its height right/);
});

test('a corner under a narrow box that stands on the top is not measured: nothing is set down there', () => {
  const top = [0, 0, 500, 500, 0, 0, 750], board = [0, -470, 500, 30, 0, 750, 1100];
  const drawn = [...slab(720, 750), ...slab(750, 1100, 500).map(([up, both, ...p]) => [up, both, ...p.map(([x, y, z]) => [x, y, -470 + z * 0.06])])];
  const [r] = heights(drawn, {solids: [top, board], places: []});
  assert.deepEqual([r.y, r.mm], [750, [0, 0, 0]], 'the middle and the two front corners');
  assert.equal(heights(drawn, {solids: [top], places: []})[0].mm.length, 5, 'with no box for the board its corners count');
});

test('every kind that says it has a top holds a thing within 20 mm of what is drawn, but the known ones', async () => {
  const {rows, left} = await measure();
  assert.ok(rows.size > 50, `${rows.size} kinds measured`);
  // first what could not be measured: without its stored mesh a kind that is right would be told to leave the list
  assert.deepEqual(left, known.notMeasured, 'the kinds it cannot measure, and why. For a missing stored mesh: pnpm assets:pull --only "$(node tools/check/set-down/heights.mjs --media)"');
  assert.deepEqual(faults(rows, known.off), []);
  const main = onMain();
  const grown = Object.keys(known.off).filter(k => main && !(k in main.off) || known.off[k] > (main?.off[k] ?? Infinity));
  assert.deepEqual(grown, [], 'known.json only gets shorter: mend the kind instead');
});
