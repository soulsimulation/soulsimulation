import assert from 'node:assert/strict';
import { test } from 'node:test';
import { publicSoul } from './source.ts';

const id = [new Uint8Array(16).fill(7), 4];
const relation = (other = id, audience = new Map([[1, 1]])) => [id, 'souls:body-of@revision', other, audience];
const grant = `soul-${'07'.repeat(16)}-4`;

test('public query link projection uses exact R1 layout and refuses private, malformed or ambiguous identity', () => {
  assert.equal(publicSoul([relation()]), grant);
  assert.equal(publicSoul([relation(), relation()]), grant);
  assert.equal(publicSoul([relation(), relation([new Uint8Array(16).fill(8), 0])]), null);
  assert.equal(publicSoul([relation(id, new Map([[1, 2]]))]), null);
  assert.equal(publicSoul([relation([new Uint8Array(1), 0])]), null);
  assert.equal(publicSoul([[id, new Map([[1, 'souls:body-of']])]]), null, 'not the Merkle encoding');
  assert.equal(publicSoul([]), null);
});
