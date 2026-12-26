// The words of an act are the same here and in the engine (#11180): what this check takes in an act, an argument, a need
// and a step is asked of it and compared with packages/form-rules/cases/words/acts.json, which the engine's own lists are
// tested against too (i11180_the_words_are_the_entry_checks in v2/crates/replica/src/kinds/newer.rs). The words of an
// effect are effect-words.test.mjs's.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const {words} = JSON.parse(readFileSync(new URL('../../packages/form-rules/cases/words/acts.json', import.meta.url), 'utf8'));
// Read by the engine and not taken here: an act in stages, which no entry of the library has.
const THE_ENGINES = {act: ['stage', 'stages']};
// Taken apart from the other words of a need, before they are asked (`says`: the words of its refusal).
const ASIDE = {need: ['says']};

const NOBODYS = 'nobodys_word';
const entry = (act) => ({
  format: 'souls-entry/1', kind: 'test:words', owner: 'thing',
  state: {flag: {n: 28, type: 'bool', default: false, audience: {rule: 'everyone'}}},
  links: {side: {n: 1, from: 'body', most: 4, audience: {rule: 'everyone'}}},
  forms: {act: {who: 'anyone', starts: 'act', ...act}},
});
/** The words the check names as the right ones when it meets one that nobody knows. */
const expected = (act, at) => F.validateEntry(entry(act)).filter((e) => e.path === `forms.act${at}.${NOBODYS}`)
  .flatMap((e) => e.reason.replace(/^unknown key; expected /, '').split(', '));
const odd = {[NOBODYS]: 1};

const taken = {
  act: () => expected(odd, ''),
  take: () => F.ARG_TYPES.flatMap((type) => expected({takes: {a: {type, ...odd}}}, '.takes.a')),
  need: () => [...F.NEEDS.map((need) => ({need})), {need: 'state', link: 'side'}].flatMap((n) => expected({needs: [{...n, ...odd}]}, '.needs.0')),
  step: () => F.STEPS.flatMap((step) => expected({steps: [{step, ...odd}]}, '.steps.0')),
};

for (const of of Object.keys(taken)) test(`#11180: the words this check takes in ${of === 'act' ? 'an' : 'a'} ${of} are the engine's`, () => {
  const all = new Set([...taken[of](), ...(THE_ENGINES[of] ?? []), ...(ASIDE[of] ?? [])]);
  assert.deepEqual([...all].sort(), [...words[of]].sort());
});

test('#11180: the needs and the steps this check takes are the engine\'s', () => {
  for (const [of, names] of Object.entries({needs: F.NEEDS, steps: F.STEPS})) assert.deepEqual([...names].sort(), [...words[of]].sort(), of);
});

test('#11180: the lists are all asked for but a stage, which this check does not take', () => {
  assert.deepEqual(Object.keys(words).filter((k) => !(k in taken)), ['stage', 'needs', 'steps']);
});
