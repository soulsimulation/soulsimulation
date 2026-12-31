// A Soul that paints, builds or writes made one short touch and then stood with its arms down for the rest of the act. The check says so
// of a new act; the library's own that still do are listed, and the list only gets shorter.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as C from './check.mjs';

const dir = fileURLToPath(new URL('../../content/kinds/', import.meta.url));
const read = f => JSON.parse(readFileSync(dir + f, 'utf8'));
const still = e => { const r = C.checkText(JSON.stringify(e)); assert.deepEqual(r.findings, []); return r.warnings.filter(w => w.rule === 'stands-still'); };
/** The easel, its painting made of `steps`. */
const easel = (...steps) => { const e = read('art/mural_panel.json'); e.kind = 'eden:mural_panel'; e.forms.paint.steps = [{step: 'walk_to', point: 'front'}, ...steps]; return e; };
const touch = {step: 'move', move: 'slide', at: 'face'}, wait = us => ({step: 'wait', us});

test('one short touch and a long wait is worth a look, and the entry passes', () => {
  const [w, more] = still(easel(touch, wait(20_000_000)));
  assert.equal(more, undefined);
  assert.equal(w.path, 'forms.paint.steps[2]');
  assert.match(w.reason, /stands still for 20 s/);
  assert.match(w.fix, /"for_s": 19\b/);
  assert.equal(still(easel(wait(10_000_000))).length, 1, 'no move at all');
});

test('work that lasts, a short wait, a Soul that sits or that looks at something first: nothing is said', () => {
  for (const steps of [[{step: 'move', move: 'craft', at: 'face', for_s: 19}, wait(800_000)], [touch, wait(9_900_000)], [{step: 'settle', posture: 'sit'}, wait(20_000_000), {step: 'rise'}], [{step: 'move', move: 'look', at: 'face'}, wait(20_000_000)]])
    assert.deepEqual(still(easel(...steps)), [], JSON.stringify(steps));
});

test('a thing looked for where the stock is, taken out and put back after the wait: nothing is said (#11938)', () => {
  const look = {step: 'move', move: 'look', at: 'face'}, stock = {books: {kind: 'eden:book', count: 'books', take: 'take'}}, kept = (...steps) => ({...easel(...steps), stock});
  const named = e => C.warnings(e).filter(w => w.rule === 'stands-still').length, time = wait(10_000_000);
  assert.equal(named(kept(look, touch, time, touch)), 0);
  assert.equal(named(easel(look, touch, time, touch)), 1, 'nothing is kept there');
  assert.equal(named(kept(touch, time, touch)), 1, 'nothing was looked for');
  assert.equal(named(kept(look, touch, time)), 1, 'nothing is put back');
  assert.equal(named(kept(look, {...touch, at: 'front'}, time, touch)), 1, 'the hand goes elsewhere');
});

test('the library: every listed act does stand still, no other does, and the list only gets shorter', () => {
  const {right, still_to_write: write} = C.STANDS_STILL, listed = [...Object.keys(right), ...Object.keys(write)], found = [];
  for (const f of readdirSync(dir, {recursive: true}).filter(f => f.endsWith('.json')).sort()) {
    const e = read(f); if (!e.forms) continue;
    const kind = e.kind;
    // (under a name the list does not have)
    for (const w of C.checkText(JSON.stringify({...e, kind: `${kind}_unlisted`})).warnings) if (w.rule === 'stands-still') found.push(`${kind} ${w.form}`);
  }
  assert.deepEqual(found.sort(), listed.sort());
  assert.ok(Object.keys(write).length <= 36, `${Object.keys(write).length} acts of the library still to write, over 36: give the new one its moves`);
});
