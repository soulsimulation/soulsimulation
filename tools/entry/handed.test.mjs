// #10932: an act that hands a thing on, as the author's tool checks it. The world runs the same cases
// (v2/crates/replica/src/kinds/handed.rs).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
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
