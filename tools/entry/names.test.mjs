// Every kind a committed world places can be found by a second name (docs/soul-actions/words.md). A kind added to a
// world without an entry, or without one, is listed here by name: `node tools/entry/names.mjs` prints the same list.
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { kindOf, lacking, report, secondNames } from './names.mjs';

test('no world places a kind without an entry or a second name, and no kind of the library lacks one', () => {
  const r = report();
  for (const [world, rows] of Object.entries(r.worlds)) assert.deepEqual(rows, [], `${world}: give each a card with other names in content/kinds`);
  assert.deepEqual(r.library, []);
});
test('a second name says a word the kind does not; a kind with no entry is named with its count', () => {
  const e = (synonyms) => ({ kind: 'eden:bench_seat', text: { pew: 'pew' }, card: { text: 'card', synonyms } });
  assert.deepEqual(secondNames(e(['bench', 'seats'])), []);
  assert.deepEqual(secondNames(e(['bench', 'pew'])), ['pew']);
  assert.equal(kindOf('core-old-car@1'), 'eden:old_car');
  const ops = [{ op: 'place', def: 'old-car@1' }, { op: 'place', def: 'old-car@1' }, { op: 'place', def: 'core/bench-seat@2' }, { op: 'place', def: 'core/boat@1' }];
  const rows = [{ def: 'core-boat@1', entry: 'eden:parked_vehicle' }];
  assert.deepEqual(lacking([{ ops }], rows, new Map([['eden:bench_seat', e([])], ['eden:parked_vehicle', { kind: 'eden:parked_vehicle', card: { synonyms: ['truck'] } }]])),
    [{ kind: 'eden:old_car', things: 2, lacks: 'entry' }, { kind: 'eden:bench_seat', things: 1, lacks: 'second name' }]);
});
