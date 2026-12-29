import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';
import {parseEntry} from './format.mjs';

function load(path) {
  const file = new URL('../../content/kinds/' + path + '.json', import.meta.url);
  const {entry, errors} = parseEntry(readFileSync(file, 'utf8'));
  assert.deepEqual(errors, []);
  return entry;
}

// Without dough the selector stops before the held-input need can give its hint.
// The inspected card must tell the baker where to start even in an empty kitchen.
test('the stove names the source of its held dough before selection', () => {
  const stove = load('kitchen/stove');
  const board = load('food/bread_board');
  const card = stove.text[stove.card.text];
  assert.match(card, /\bknead\b/i);
  assert.match(card, /\bbread board\b/i);
  const {select} = stove.forms.bake.takes.dough;
  assert.equal(select.in, 'held');
  assert.ok(board.forms.knead.effects.some(e =>
    e.change === 'create' && e.kind === select.kind && e.into === 'actor_hand'));
  const names = entry => entry.card.synonyms.map(key => entry.text[key]);
  assert.ok(names(board).includes('bread dough'));
  assert.ok(names(stove).includes('bake a loaf'));
  assert.ok(names(stove).includes('bake bread'));
});
