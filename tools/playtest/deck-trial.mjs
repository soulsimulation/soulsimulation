// Trial of #9218 (not for merge): a real client on a real local world takes the lectern and prepares decks.
import assert from 'node:assert/strict';
import { rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { scratchDir, simulatedHarness } from './rack-bay/site.mjs';

const dir = await scratchDir(), harness = await simulatedHarness(dir, new AbortController().signal);
let failed = null;
const show = (what, a) => { console.log(`trial: ${what}: ${JSON.stringify(a)?.slice(0, 1500)}`); return a; };
try {
  const { god, addSeat } = await harness.start();
  const file = join(dir, 'lecture.json');
  await writeFile(file, JSON.stringify({ schema: 'souls-scene/1', name: 'lecture', what: 'A lectern and its screen', about: 'Trial of #9218', footprint_m: [6, 8], ops: [{ op: 'place', kind: 'eden:screen_lecture', name: 'hall', at: [0, 0, 0] }] }));
  const placed = show('scene', await god('scene', 'place', file, '--at', '30,30'));
  const id = Object.values(placed.things)[0];
  const { cli } = await addSeat('Ada');
  show('walk', await cli('walk', '30,34', '--wait'));
  const took = show('lectern', await cli('act', `take_the_lectern:${id}`, '--wait'));
  assert.equal(took.ok, true);
  const deck = async (...more) => cli('act', `prepare_deck:${id}`, ...more, '--wait');
  const state = async (when) => show(`the lecture ${when}`, (await cli('inspect', id)));
  const wrong = show('a wrong count', await deck('deck=Tides | --- | Springs | --- | Neaps', 'slides=5'));
  assert.deepEqual([wrong.code, wrong.sent], ['deck.count-differs', false]);
  const unknown = show('an unknown picture', await deck('deck=Tides | --- | Springs | picture: sunrise'));
  assert.deepEqual([unknown.code, unknown.sent], ['deck.picture-unknown', false]);
  assert.match(unknown.detail, /colour_study/);
  await state('after two refused decks');
  const good = show('a deck with no count', await deck('deck=Tides | Twice a day | --- | Springs | picture: colour_study | --- | Neaps'));
  assert.equal(good.ok, true);
  const after = JSON.stringify(await state('after the good deck'));
  assert.match(after, /slides_left\W+(?:\w+\W+){0,3}3\b/);
  console.log('trial: pass');
} catch (e) { failed = e; console.log(`trial: FAIL ${e.stack}`); } finally {
  await harness.close().catch((e) => { failed ??= e; });
  await rm(dir, { recursive: true, force: true }).catch(() => {});
}
process.exit(failed ? 1 : 0);
