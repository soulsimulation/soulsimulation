// #10932: an act that hands a thing on, as the author's tool checks it. The world runs the same cases
// (v2/crates/replica/src/kinds/handed.rs).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {expand, shortErrors} from './activity.mjs';
import {validateEntry} from './format.mjs';

const {whole, cases} = JSON.parse(readFileSync(new URL('../../packages/form-rules/cases/words/handed.json', import.meta.url), 'utf8'));

test('each case is answered in the words the world gives', () => {
  assert.ok(cases.length > 20);
  for (const c of cases) {
    assert.ok(whole.includes(c.from), c.case);
    const said = validateEntry(JSON.parse(whole.replace(c.from, () => c.to)))
      .filter((e) => e.path.startsWith('roles.boiler.handed') || /^forms\.hand_on\.effects\.0\.(what|to)$/.test(e.path));
    assert.deepEqual(said.length ? [said[0].path, said[0].reason] : null, c.refused, c.case);
  }
});

test('a record that hands a thing on is whole', () => {
  assert.deepEqual(validateEntry(JSON.parse(whole)), []);
});

test('a role of a short file may be handed a thing by another, as in a full entry: any thing, any two who take part', () => {
  // The full record of those cases, its roles and its act as a short file says them.
  const short = (long) => ({
    format: 'souls-activity/1', kind: long.kind, card: 'A kitchen for several.', category: 'meal',
    geometry: {bounds_mm: [300, 100, 300]}, links: {tie: long.links.tie}, forms: long.forms,
    roles: Object.fromEntries(Object.entries(long.roles).map(([n, r]) => [n, {...r, most: long.links[n].most}])),
  });
  const kitchen = short(JSON.parse(whole)); // with no synonyms: a short file may leave them out
  assert.deepEqual(shortErrors(kitchen), []);
  const e = expand(kitchen);
  assert.deepEqual(e.roles, JSON.parse(whole).roles);
  assert.deepEqual(e.forms.hand_on, JSON.parse(whole).forms.hand_on);
  assert.deepEqual(validateEntry(e), []);
  // What the full record is refused, the short file is, in the same words.
  for (const c of cases) {
    const s = short(JSON.parse(whole.replace(c.from, () => c.to)));
    assert.deepEqual(shortErrors(s), [], c.case);
    const said = validateEntry(expand(s)).filter((x) => x.path.startsWith('roles.boiler.handed') || /^forms\.hand_on\.effects\.0\.(what|to)$/.test(x.path));
    assert.deepEqual(said.length ? [said[0].path, said[0].reason] : null, c.refused, c.case);
  }
  // Another thing, between two others, at places of the activity's own: a party's host hands a guest a candle.
  const s = JSON.parse(readFileSync(new URL('../../content/activities/party.json', import.meta.url), 'utf8'));
  s.roles.guest.handed = {kinds: ['eden:candle'], by: 'host'};
  s.forms = {...s.forms, pass_a_candle: {who: {link: 'host'}, starts: 'act', needs: [{need: 'hand', holds: 'eden:candle'}], steps: [],
    effects: [{change: 'offer', what: {held: 'eden:candle'}, to: {link: 'guest'}, event: 'candle_held_out'}]}};
  assert.deepEqual(shortErrors(s), []);
  const p = expand(s);
  assert.deepEqual(p.roles.guest.handed, {kinds: ['eden:candle'], by: 'host'});
  assert.deepEqual(validateEntry(p), []);
});
