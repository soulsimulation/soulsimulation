// Older versions in a template are named, not refused (#11337, versions.mjs). Offline: no world, no network.
import assert from 'node:assert/strict';
import test from 'node:test';
import { newest, notes, older, say } from './versions.mjs';

const kit = newest([{ schema: 'def/1', name: 'core-cart', version: 1 }, { schema: 'def/1', name: 'core-cart', version: 2 }, { schema: 'def/1', name: 'core-lamp', version: 1 }]);
const place = (def, name) => ({ op: 'place', def, name });

test('a thing placed in an older version than the newest is named; the newest, a kind of the world\'s own and other steps are not', () => {
  const found = older({ batches: [{ ops: [place('core/cart@1', 'a'), place('core/cart@2', 'b'), place('core/lamp@1', 'c'), place('my-cart@1', 'd'), { op: 'define', def: 'core/cart@1' }] }, { ops: [place('core/cart@1')] }] }, kit);
  assert.deepEqual(found, [{ def: 'core/cart@1', newest: 2, things: ['a', '(no name)'] }]);
  assert.equal(say('garden', found[0]), 'garden: 2 × core/cart@1, the newest is @2: a, (no name)');
});

test('today\'s templates: a note for each older version, no failure', (t) => {
  for (const line of notes()) { t.diagnostic(line); if (process.env.GITHUB_ACTIONS) console.log(`::notice title=An older version in a world template::${line}`); }
});
