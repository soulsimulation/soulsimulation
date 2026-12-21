// Trial of #9254 (not for merge): a real client on a real local world takes the lectern and prepares decks.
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
  await writeFile(file, JSON.stringify({ schema: 'souls-scene/1', name: 'lecture', what: 'A lectern and its screen', about: 'Trial of #9254', footprint_m: [6, 8], ops: [{ op: 'place', kind: 'eden:screen_lecture', name: 'hall', in: 'spot', at: [0, 0, 0] }] }));
  const placed = show('scene', await god('scene', 'place', file, '--at', '4,8.5'));
  assert.equal(placed.ok, true, 'the lecture is placed');
  const id = Object.values(placed.things)[0];
  const { cli } = await addSeat('Ada');
  show('walk', await cli('walk', '4,14', '--wait'));
  const took = show('lectern', await cli('act', `take_the_lectern:${id}`, '--wait'));
  assert.equal(took.ok, true);
  // from here the client is told what to do by its own answers alone: the last command in \`next\`
  const last = (a) => [...String(a.next ?? '').matchAll(/`([^`]+)`/g)].at(-1)?.[1] ?? null;
  let a = show('three slides', await cli('act', `prepare_deck:${id}`, 'deck=Tides | Twice a day | --- | Springs | --- | Neaps', 'slides=3', '--wait'));
  assert.equal(a.ok, true);
  const ran = [];
  for (let i = 0; i < 6 && last(a) && last(a) !== 'wait'; i++) {
    ran.push(last(a));
    a = show(`follows next: ${last(a)}`, await cli(...last(a).split(' '), '--wait'));
    assert.equal(a.ok, true);
  }
  show('ran', ran);
  assert.deepEqual(ran, [`act next_slide:${id}`, `act next_slide:${id}`]);
  const end = show('the lecture at the end', await cli('inspect', id));
  assert.equal(last(a), 'wait', 'with no slide left it is told to wait, not to go on');
  assert.equal((await cli('act', `next_slide:${id}`, '--wait')).ok, false, 'the third was the last');
  console.log('trial: pass');
} catch (e) { failed = e; console.log(`trial: FAIL ${e.stack}`); } finally {
  await harness.close().catch((e) => { failed ??= e; });
  await rm(dir, { recursive: true, force: true }).catch(() => {});
}
process.exit(failed ? 1 : 0);
