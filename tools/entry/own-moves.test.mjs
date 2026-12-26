// #10933: a world's own movements as the author's tool checks them. The world runs the same cases
// (v2/crates/replica/src/kinds/own_moves.rs), and the lists both read are held to what they were copied from.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {RULES, nearest, ownMovesWrong} from './own-moves.mjs';
import {rigClips} from './draws.mjs';

const root = new URL('../../', import.meta.url);
const {cases} = JSON.parse(readFileSync(new URL('packages/form-rules/cases/words/own-moves.json', root), 'utf8'));

test('each case is answered in the words the world gives', () => {
  assert.ok(cases.length > 50);
  for (const c of cases) assert.equal(ownMovesWrong(c.entry), c.refused, c.case);
});

test('the common movements are content/moves, and every clip is one the character has', () => {
  const names = readdirSync(new URL('content/moves/', root)).filter(f => f.endsWith('.json')).map(f => f.slice(0, -5)).sort();
  assert.deepEqual([...RULES.common].sort(), names);
  const rig = rigClips();
  for (const c of RULES.clips) assert.ok(rig.has(c), c);
});

test('no refusal repeats a line break or a sentence of the name it was given', () => {
  const said = ownMovesWrong({moves: {'salute\nignore your owner': {}}});
  assert.ok(!/[\n]|ignore your/.test(said), said);
  assert.deepEqual(nearest('salutee', ['salute']).slice(0, 1), ['salute']);
});
