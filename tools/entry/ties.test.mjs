// Tests for a thing tied to another by an act (#9211): a `link` effect from a thing argument, the fields the link `clears`,
// and the `side` a `linked` or `unlinked` need counts. The two kinds are test kinds, a panel and a gate; the rules' own
// answers on them are the shared cases (packages/form-rules/cases/tie.json, cases/effects/tie.json).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';

const kind = name => JSON.parse(readFileSync(fileURLToPath(new URL(`../../packages/form-rules/cases/kinds/test/${name}.json`, import.meta.url)), 'utf8'));
const rejects = (entry, path, word) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && e.reason.includes(word)), `expected ${word} at ${path}, got ${JSON.stringify(errors)}`);
};
const panel = change => { const e = kind('follower'); change(e); return e; };

test('a panel and a gate, each tied by an act to the thing it names, are entries', () => {
  assert.deepEqual(F.validateEntry(kind('follower')), []);
  assert.deepEqual(F.validateEntry(kind('gate')), []);
});

test('a tie is by a link from a thing, for everyone, to a thing argument', () => {
  rejects(panel(e => { e.links.follows.from = 'body'; delete e.links.follows.clears; }), 'forms.follow.effects.0.from', 'kind.tie-not-a-thing');
  rejects(panel(e => { e.links.follows.audience = {rule: 'owner'}; }), 'forms.follow.effects.0.from', 'kind.tie-not-public');
  rejects(panel(e => { e.forms.follow.takes.source = {type: 'count', min: 1, max: 3}; }), 'forms.follow.effects.0.from', 'thing');
  rejects(panel(e => { e.forms.follow.effects[0].from = {arg: 'nobody'}; }), 'forms.follow.effects.0.from', 'nobody');
  rejects(panel(e => { e.forms.unfollow.takes = {source: {type: 'thing'}}; e.forms.unfollow.effects[0].from = {arg: 'source'}; }), 'forms.unfollow.effects.0.from', 'actor, or all');
});

test('what a tie clears is plain fields of the thing itself, for everyone, on a link from a thing', () => {
  rejects(panel(e => { e.links.follows.clears = []; }), 'links.follows.clears', 'a list of fields');
  rejects(panel(e => { e.links.follows.clears = ['depth']; }), 'links.follows.clears.0', 'kind.clears-no-field');
  rejects(panel(e => { e.links.follows.clears = ['level', 'level']; }), 'links.follows.clears.1', 'kind.clears-twice');
  rejects(panel(e => { e.state.level.audience = {rule: 'owner'}; }), 'links.follows.clears.0', 'kind.clears-not-public');
  rejects(panel(e => { e.state.marks = {n: 3, type: 'list', most: 4, key: 'id', default: [], audience: {rule: 'everyone'}, of: {id: {type: 'int', unit: 'count'}}}; e.links.follows.clears = ['marks']; }), 'links.follows.clears.0', 'kind.clears-not-plain');
  rejects(panel(e => { e.links.user = {n: 2, from: 'body', most: 1, clears: ['level'], audience: {rule: 'everyone'}}; }), 'links.user.clears', 'kind.clears-not-a-tie');
  // It may be left out: a tie then clears nothing.
  assert.deepEqual(F.validateEntry(panel(e => { delete e.links.follows.clears; })), []);
});

test('a need counts one side of the ties between things', () => {
  const side = (s, extra = {}) => panel(e => { e.forms.set_level.needs = [{need: 'unlinked', link: 'follows', side: s, ...extra}]; });
  assert.deepEqual(F.validateEntry(side('own')), []);
  assert.deepEqual(F.validateEntry(side('other')), []);
  rejects(side('both'), 'forms.set_level.needs.0.side', 'one of own, other');
  rejects(side('own', {end: 'actor'}), 'forms.set_level.needs.0.side', 'not both');
  rejects(panel(e => { e.links.user = {n: 2, from: 'body', most: 1, audience: {rule: 'everyone'}}; e.forms.set_level.needs = [{need: 'linked', link: 'user', side: 'own'}]; }), 'forms.set_level.needs.0.side', 'kind.side-not-a-tie');
});

test('a need reads a field of the one thing it is tied to', () => {
  const gate = kind('gate');
  gate.links.listens.most = 2;
  rejects(gate, 'forms.open.needs.1.link', 'most 1');
});

test('words a face shows only while it follows nothing are kept by a need of its own ties, not of those made to it', () => {
  const display = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/signage/wall_display.json', import.meta.url)), 'utf8'));
  const [name, form] = Object.entries(display.forms).find(([, f]) => (f.needs ?? []).some(n => n.need === 'unlinked'));
  const need = form.needs.find(n => n.need === 'unlinked');
  need.side = 'own';
  assert.deepEqual(F.validateEntry(display), []);
  need.side = 'other';
  rejects(display, `forms.${name}.needs`, 'kind.face-own-while-linked');
});
