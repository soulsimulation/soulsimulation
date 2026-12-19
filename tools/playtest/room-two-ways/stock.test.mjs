// When the carry run takes a thing as set down in the public stream (#8802): no world, no client.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { landedIn } from './stock.mjs';

const is = { home: 'g.1', from: [10, 0, -10], rest: [18, 0, -10] };
test('a thing is set down in the picture once it is on the ground where the world has it', () => {
  assert.equal(landedIn({ parent: 'g.1', at: [18, 0, -10] }, is), true);
  assert.equal(landedIn({ parent: 'crew', at: [0, -0.9, 0] }, is), false, 'still in the crew\'s hands');
  assert.equal(landedIn({ parent: 'g.1', at: [17.5, 0, -10] }, is), false, 'not yet where the world has it');
});
test('a picture from before the lift shows the thing on the ground too, and is not taken', () => {
  assert.equal(landedIn({ parent: 'g.1', at: [10, 0, -10] }, is), false);
  assert.equal(landedIn({ parent: 'g.1', at: [10, 0, -10] }, { ...is, rest: [10, 0, -10] }), false, 'a thing that never left is not set down');
  assert.equal(landedIn({ parent: 'g.1', at: [18, 0, -10] }, { ...is, rest: null }), false, 'the world has not answered');
  assert.equal(landedIn(null, is), false);
});
