// What a thing gives off, as its record says it (`looks.gives_off`): a creator is told the row and the reason before it is
// sent, and is never told a row is right that the page leaves out, nor the other way round.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {validateEntry} from './format.mjs';
import {checkGivesOff} from '../../packages/form-rules/src/gives-off.ts';

const base = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/signage/wall_display.json', import.meta.url)), 'utf8'));
const everyone = {rule: 'everyone'};
const fields = {heat: {n: 40, type: 'int', unit: 'count', min: 0, max: 100000, default: 0, audience: everyone}, lit: {n: 41, type: 'bool', default: false, audience: everyone},
  work: {n: 42, type: 'enum', values: ['rest', 'hammer'], default: 'rest', audience: everyone}};
const entry = rows => ({...base, state: {...base.state, ...fields}, looks: {...base.looks, gives_off: rows}});
const wrong = rows => validateEntry(entry(rows)).filter(e => e.path.startsWith('looks.gives_off'));
const steam = {like: 'steam', from: [0, 240, 0]};

test('the rows the guide shows are right', () => {
  const guide = readFileSync(fileURLToPath(new URL('../../docs/soul-actions/entry-format.md', import.meta.url)), 'utf8'), shown = JSON.parse(`{${/"gives_off": \[\n[^`]*\n\]/.exec(guide)[0]}}`).gives_off;
  assert.equal(shown.length, 4);
  assert.deepEqual(validateEntry({...entry(shown), state: {...base.state, ...fields, struck: fields.lit = {...fields.lit}}}).filter(e => e.path.startsWith('looks.gives_off')), []);
});
test('a wrong row is named with its place and why', () => {
  for (const [row, path, why] of [
    [{like: 'fog', from: [0, 0, 0]}, 'like', /one of steam, smoke, sparks, drops/], [{like: 'steam'}, 'from', /the spot on the thing/],
    [{...steam, colour: '#ffffff'}, 'colour', /./], [{...steam, color: 'white'}, 'color', /#rrggbb/], [{...steam, size_mm: 0}, 'size_mm', /whole number, 1 to 5000/],
    [{...steam, part: 'spout'}, 'part', /role of one of the thing's shapes/], [{...steam, field: 'temperature', range: [0, 1], to: [0, 1000]}, 'field', /this entry's state/],
    [{...steam, field: 'heat', at: {true: 1}}, 'at', /"range" and "to"/], [{...steam, field: 'lit', range: [0, 1], to: [0, 1000]}, 'range', /goes by "at"/],
    [{...steam, field: 'work', at: {hammering: 1000}}, 'at.hammering', /one of rest, hammer/], [{...steam, field: 'lit', at: {true: 1000}, amount: 500}, 'amount', /not both/], [{...steam, range: [0, 1]}, 'range', /only with a field/],
    [{...steam, from: [0, 1e6, 0]}, 'from', /3000 mm outside/], [{...steam, rise_mm_s: 20000, lasts_ms: 30000}, 'lasts_ms', /would go 600 m, 60 at most/]]) {
    const [e] = wrong([steam, row]); assert.ok(e, JSON.stringify(row)); assert.equal(e.path, `looks.gives_off.1.${path}`); assert.match(e.reason, why);
  }
  assert.match(wrong('steam')[0].reason, /a list of rows/); assert.match(wrong(Array(9).fill(steam))[0].reason, /at most 8/);
});
test('a field kept to some gives nothing away', () => {
  const e = entry([{...steam, field: 'lit', at: {true: 1000, false: 0}}]); e.state = {...e.state, lit: {...fields.lit, audience: {rule: 'owner'}}};
  assert.ok(validateEntry(e).some(x => x.path === 'looks.gives_off.0.field' && /kept to some/.test(x.reason)));
});
test('what this check passes the page draws, and what the page leaves out this check names', () => {
  const values = {like: ['steam', 'smoke', 'sparks', 'drops', 'fog', undefined], from: [[0, 0, 0], [0, 240, 0], [0, 1.5, 0], [0, 0], undefined, [900000, 0, 0], [0, -3001, 0]], over: [undefined, [100, 100], [-1, 0], [1, 2, 3], [50000, 0]], amount: [undefined, 0, 1000, 1001], glow: [undefined, 1000, -1],
    size_mm: [undefined, 1, 5000, 0, 5001], spread_mm: [undefined, 0, 20001], rise_mm_s: [undefined, -20000, 20001], out_mm_s: [undefined, [0, -20000, 0], [0, 0, 20001]], lasts_ms: [undefined, 100, 99, 30001, 30000], color: [undefined, '#Ab12ef', 'red', 3],
    more: [{}, {}, {field: 'heat', range: [0, 10], to: [0, 1000]}, {field: 'lit', at: {true: 1000, false: 0}}, {field: 'work', at: {hammer: 1000}}, {field: 'heat', at: {true: 1}}, {field: 'lit', range: [0, 1], to: [0, 1]}, {field: 'nothing', at: {true: 1}}, {field: 'heat', range: [10, 0], to: [0, 1]}, {field: 'work', at: {}}, {range: [0, 1]}]};
  let seed = 7, right = 0, bad = 0; const pick = list => list[(seed = (seed * 48271) % 2147483647) % list.length];
  for (let i = 0; i < 4000; i++) {
    const row = {}; for (const [k, list] of Object.entries(values)) { const v = pick(i % 2 ? list : list.filter((_, j) => j < 2)); if (k === 'more') Object.assign(row, v); else if (v !== undefined) row[k] = v; }
    const here = wrong([row]).length > 0, page = checkGivesOff([row], fields, base.geometry.bounds_mm).length > 0;
    assert.equal(here, page, `${JSON.stringify(row)}\n${JSON.stringify(wrong([row]))}\n${checkGivesOff([row], fields).join('; ')}`); if (here) bad++; else right++;
  }
  assert.ok(right > 100 && bad > 100, `${right} right, ${bad} wrong`);
});
