import assert from 'node:assert/strict';
import test from 'node:test';
import { refusedName, refusedPlainly } from './refused-plainly.ts';

test('a refusal is said in a sentence, without the world\'s own name for it', () => {
  assert.equal(refusedPlainly('Refused: edit.overlaps-thing'), 'It can\'t stand there: something is there already.');
  assert.equal(refusedPlainly('Refused: edit.in-use (a Soul is using that thing: wait until it is done)'), 'A Soul is using that thing: wait until it is done.');
  assert.equal(refusedPlainly('Refused: edit.root'), 'The world did not take that, and nothing changed.', 'one without words of its own');
  assert.equal(refusedPlainly('Refused: undo.conflict'), 'That can\'t go back as it was: what is there has changed since. Move or remove it by hand.');
  assert.equal(refusedPlainly('Refused: rows-basis-differs'), 'The ground has changed there since. Look again, then try once more.');
  assert.equal(refusedName('Refused: edit.root'), 'edit.root', 'the name is kept for whoever looks into it');
});

test('what is no refusal is said as it was', () => {
  assert.equal(refusedPlainly('The world did not answer.'), 'The world did not answer.');
  assert.equal(refusedName('The world did not answer.'), undefined);
});
