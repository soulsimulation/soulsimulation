import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {parseEntry} from './format.mjs';

// A walker may start in another building. A proximity search in the destination's
// frame can miss what the walker carries. The selected input must also be the
// one whose ownership is checked and whose state the action changes.
for (const [path, verb, kind] of [
  ['signage/book_stack', 'put_back', 'eden:book'],
  ['storage/bookshelf', 'put_back', 'eden:book'],
  ['storage/bookcase', 'put_back', 'eden:book'],
  ['garden/firewood', 'stack_log', 'eden:firewood_log'],
  ['camp/campfire', 'add_fuel', 'eden:firewood_log'],
  ['garden/compost_bin', 'fill', 'eden:weed_bundle'],
  ['water/rain_collector', 'draw', 'eden:pitcher'],
  ['signage/postbox', 'post', 'eden:letter'],
]) {
  test(path + ' ' + verb + ' uses the exact item carried to the destination', () => {
    const file = new URL('../../content/kinds/' + path + '.json', import.meta.url);
    const {entry, errors} = parseEntry(readFileSync(file, 'utf8'));
    assert.deepEqual(errors, []);
    const form = entry.forms[verb];
    const transfer = form.effects.find(e => e.change === 'transfer');
    const input = transfer ? transfer.into : form.effects.find(e => e.change === 'remove')?.what;
    assert.ok(input?.arg);
    const {select} = form.takes[input.arg];
    assert.equal(select.in, 'held');
    assert.equal(select.kind, kind);
    assert.ok(form.needs.some(n => n.need === 'held_by_actor' && n.thing?.arg === input.arg));
    assert.ok(form.steps.some(s => s.step === 'walk_to'));
    if (transfer) {
      assert.equal(transfer.amount, 'room');
    } else {
      const count = form.effects.find(e => e.change === 'set' && e.by === 1);
      assert.ok(count);
      const limit = entry.state[count.field].max;
      assert.ok(form.needs.some(n => n.need === 'state' && n.field === count.field && n.at_most === limit - 1));
    }
  });
}
