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
  const file = join(dir, 'band.json');
  await writeFile(file, JSON.stringify({ schema: 'souls-scene/1', name: 'band', what: 'A band stand and a piano', about: 'Trial of #9254', footprint_m: [12, 8], ops: [
    { op: 'place', kind: 'eden:band', name: 'band', in: 'spot', at: [-3, 0, 0] }, { op: 'place', kind: 'eden:piano', name: 'piano', in: 'spot', at: [3, 0, 0] }] }));
  const placed = show('scene', await god('scene', 'place', file, '--at', '4,8.5'));
  assert.equal(placed.ok, true, 'the band is placed');
  const { band, piano } = placed.things;
  const { cli } = await addSeat('Ada');
  show('walk', await cli('walk', '4,14', '--wait'));
  const joined = show('join', await cli('join', band, 'player'));
  assert.equal(joined.role, 'player', JSON.stringify(joined));
  assert.equal(joined.part_ended, undefined);
  const sat = show('plays the piano', await cli('act', `play:${piano}`, '--wait'));
  assert.equal(sat.ok, true);
  assert.equal(sat.part_ended?.length, 1, 'told that its part ended');
  assert.match(sat.part_ended[0], new RegExp(`^your own \\`play\\` ended your part as player at .*to be in it again from where you are: \\`join ${band} seated_player\\`$`));
  const command = [...sat.part_ended[0].matchAll(/`([^`]+)`/g)].at(-1)[1];
  const back = show(`runs ${command}`, await cli(...command.split(' ')));
  assert.equal(back.role, 'seated_player');
  assert.equal(back.part_ended, undefined, 'it kept its place at the piano');
  const at = show('look', await cli('look'));
  assert.equal(at.seat?.id, piano, 'still seated at the piano');
  assert.ok(at.to_join.some((l) => String(l).startsWith('you are the seated_player at ') && l.includes(band)));
  console.log('trial: pass');
} catch (e) { failed = e; console.log(`trial: FAIL ${e.stack}`); } finally {
  await harness.close().catch((e) => { failed ??= e; });
  await rm(dir, { recursive: true, force: true }).catch(() => {});
}
process.exit(failed ? 1 : 0);
