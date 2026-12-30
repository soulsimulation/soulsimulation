// #12041: what an entry says of the hands that play its thing: the page's example is right as it stands, and what no hand could do is refused with its reason.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {PLAYS, validateEntry} from './format.mjs';

const guide = readFileSync(fileURLToPath(new URL('../../docs/soul-actions/entry-format.md', import.meta.url)), 'utf8');
const harp = () => JSON.parse(/A harp one stands at, whole:\n\n```json\n([\s\S]*?)\n```/.exec(guide)[1]);
const refused = (change) => { const e = harp(); change(e); return validateEntry(e); };

test('the harp in the guide is a kind as it stands, and the guide says every word', () => {
  assert.deepEqual(validateEntry(harp()), []);
  for (const word of PLAYS) assert.ok(guide.includes(`| \`${word}\` |`), word);
});

test('a word that is none, and one on a point nobody touches, are refused', () => {
  assert.match(refused((e) => { e.points.strings.plays = 'strum'; })[0].reason, /press, pluck, hold, strike, beat/);
  assert.equal(refused((e) => { e.points.player.plays = 'pluck'; })[0].path, 'points.player.plays');
});

test('a point no hand gets to is refused, with how far it is and from where; a stick gets further', () => {
  const high = refused((e) => { e.geometry.bounds_mm[1] = 2400; e.points.strings.at_mm[1] = 2300; });
  assert.deepEqual(high.map((x) => x.path), ['points.strings.at_mm']);
  assert.match(high[0].reason, /^out of reach: 1040 mm from the shoulders of whoever stands at points\.player, .* a hand gets 750 mm$/);
  const far = (plays) => refused((e) => { e.points.player.at_mm[2] = 900; e.points.strings.plays = plays; }).length;
  assert.deepEqual([far('strike'), far('beat')], [1, 0]);
  // who sits has their shoulders lower
  const sits = (y) => refused((e) => { delete e.points.player; e.slots = {seat: {admits: 'body', posture: 'sit', most: 1, at_mm: [0, 450, 400]}}; e.forms.play.steps = [{step: 'walk_to', point: 'seat'}, {step: 'sit', slot: 'seat'}]; e.points.strings.at_mm[1] = y; }).filter((x) => x.path === 'points.strings.at_mm').length;
  assert.deepEqual([sits(1000), sits(1700)], [0, 1]);
});

test('a thing nobody can be seen to play is told so', () => {
  assert.ok(refused((e) => { delete e.links; delete e.forms; }).some((x) => x.path === 'points.strings.plays' && /player.*music/.test(x.reason)));
});
