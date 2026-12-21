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
  await writeFile(file, JSON.stringify({ schema: 'souls-scene/1', name: 'lecture', what: 'A lectern and its screen', about: 'Trial of #9218', footprint_m: [6, 8], ops: [{ op: 'place', kind: 'eden:screen_lecture', name: 'hall', in: 'spot', at: [0, 0, 0] }] }));
  const placed = show('scene', await god('scene', 'place', file, '--at', '4,8.5'));
  assert.equal(placed.ok, true, 'the lecture is placed');
  const id = Object.values(placed.things)[0];
  const { cli } = await addSeat('Ada');
  show('walk', await cli('walk', '4,14', '--wait'));
  const took = show('lectern', await cli('act', `take_the_lectern:${id}`, '--wait'));
  assert.equal(took.ok, true);
  const deck = async (...more) => cli('act', `prepare_deck:${id}`, ...more, '--wait');
  const state = async (when) => show(`the lecture ${when}`, (await cli('inspect', id)));
  const wrong = show('a wrong count', await deck('deck=Tides | --- | Springs | --- | Neaps', 'slides=5'));
  assert.equal(wrong.code, 'deck.count-differs');
  const unknown = show('an unknown picture', await deck('deck=Tides | --- | Springs | picture: sunrise'));
  assert.equal(unknown.code, 'deck.picture-unknown');
  assert.match(unknown.detail, /colour_study/);
  await state('after two refused decks');
  assert.equal((await cli('act', `next_slide:${id}`, '--wait')).ok, false, 'no refused deck reached the world');
  const good = show('a deck with no count', await deck('deck=Tides | Twice a day | --- | Springs | picture: colour_study | --- | Neaps'));
  assert.equal(good.ok, true);
  await state('after the good deck');
  // the count the client filled in is the world's: two slides follow the first, and no third
  const next = [];
  for (let i = 0; i < 3; i++) next.push(show(`next slide ${i + 1}`, await cli('act', `next_slide:${id}`, '--wait')).ok);
  assert.deepEqual(next, [true, true, false]);
  console.log('trial: pass');
} catch (e) { failed = e; console.log(`trial: FAIL ${e.stack}`); } finally {
  await harness.close().catch((e) => { failed ??= e; });
  await rm(dir, { recursive: true, force: true }).catch(() => {});
}
process.exit(failed ? 1 : 0);
