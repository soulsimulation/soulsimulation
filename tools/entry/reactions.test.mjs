// What a thing begins by itself (`reactions`, #2853, #11548): this check takes and refuses what the engine does, where it
// does: both are asked packages/form-rules/cases/words/reactions.json (the engine in v2/crates/replica/src/kinds/reactions_tests.rs).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const read = (p) => readFileSync(new URL(`../../${p}`, import.meta.url), 'utf8');
const {entry, near, taken, refused} = JSON.parse(read('packages/form-rules/cases/words/reactions.json'));
const errorsOf = (reactions) => F.validateEntry({...entry, reactions});

test('#11548: a thing may begin something at each happening the world runs', () => {
  assert.deepEqual(errorsOf(taken), []);
  const said = new Set(Object.values(taken).map((r) => r.when.on));
  assert.deepEqual([...said].sort(), [...F.REACTIONS.world_runs].sort());
});

test('#11548: each reaction the engine refuses is refused here, at the same word', () => {
  for (const {at, says, ...row} of refused) {
    const paths = errorsOf({wakes: {...near, ...row}}).map((e) => e.path);
    assert.ok(paths.includes(`reactions.wakes.${at}`), `${JSON.stringify(row)}: ${at} is not in ${paths}`);
    for (const p of paths) assert.ok(p.startsWith('reactions.wakes'), p);
  }
  assert.deepEqual(errorsOf({pour: near}).map((e) => e.path), ['reactions.pour'], 'an act has the name');
  const taken = F.REACTIONS.names_taken;
  assert.ok('take' in taken);
  for (const [name, says] of Object.entries(taken)) assert.deepEqual(errorsOf({[name]: near}), [{path: `reactions.${name}`, reason: `the name "${name}" is taken: ${says}; next: give the reaction another`}]);
  const many = Object.fromEntries(Array.from({length: F.REACTIONS.most + 1}, (_, i) => [`r${i}`, near]));
  assert.deepEqual(errorsOf(many).map((e) => e.path), ['reactions']);
});

test('#11548: the light and the weather a reaction may begin at are those the world has', () => {
  const days = read('v2/crates/sim/src/daylight/mod.rs'), {values} = F.REACTIONS.triggers.world;
  for (const word of [...values.light, ...values.weather]) assert.match(days, new RegExp(`"(?:souls:)?${word}"`), word);
});
