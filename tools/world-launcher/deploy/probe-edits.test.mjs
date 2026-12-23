// The release probe's creator edits (#9551) against a stand-in for the served client: a world in one file, the client's
// own words and answers. Four releases passed with 0 of about 90 edits placed; none may again.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { folder } from './probe-edits.stand-in.mjs';
import { ROUND, editLoop, failureCodes, notMeasured, seatMissing } from './probe-edits.mjs';

/** Runs the loop for `edits` names. */
async function loop(f, edits = 4, more = {}) {
  let asked = 0; const t0 = Date.now();
  return editLoop({ dir: f.dir, runId: 'r', stopped: () => asked++ >= edits, at: () => Date.now() - t0, every: 0, file: join(f.dir, 'export.json'), sleep: async () => {}, settleMs: 0, ...more });
}

test('edits are placed through the served client, read back, and taken away; its client is ended', async (t) => {
  const f = folder(); t.after(f.done);
  const c = await loop(f), w = f.world();
  assert.deepEqual([c.placed.length, c.lost, c.duplicates, c.unclean, c.inWorld, c.cleanup.left], [4, [], [], 0, 4, 0]);
  assert.equal(notMeasured(c, 0), null);
  assert.deepEqual(w.things, []); assert.deepEqual(w.words.at(-1), ['god', 'quit']);
});

test('barrels a stopped run left are taken away by the next one, and nothing else is; they count as neither placed nor lost', async (t) => {
  const f = folder(); t.after(f.done);
  await loop(f, 3, { runId: 'old1', keep: true });   // left standing on the first spots
  const w = f.world(); w.things.push({ id: 'bb-90', name: 'a bench', at: '0,0' }, { id: 'bb-91', name: 'z1-by hand', at: '1,0' });
  writeFileSync(join(f.dir, 'world.json'), JSON.stringify(w));
  const c = await loop(f);
  assert.deepEqual(c.swept, { found: 3, refused: [] });
  assert.deepEqual([c.placed.length, c.failures.length, c.lost, c.duplicates, c.inWorld, c.cleanup.left], [4, 0, [], [], 4, 0]);
  assert.deepEqual(f.world().things.map((x) => x.name), ['a bench', 'z1-by hand']);
});

test('every edit refused, as in 0.194 to 0.197: not measured, with the refusal by name', async (t) => {
  const f = folder({ refuse: 'true' }); t.after(f.done);
  const c = await loop(f, 2);
  assert.deepEqual([c.placed.length, c.lost, c.duplicates, c.unclean], [0, [], [], 0], 'the numbers that passed four releases');
  assert.match(notMeasured(c, 0), /^no edit was placed; 8 of 8 calls answered edit\.refused-here$/);
  assert.deepEqual(failureCodes([c]), { 'edit.refused-here': 8 });
});

test('edits that stop at the release are not measured across it, whatever landed before', async (t) => {
  const f = folder({ refuse: "verb === 'place' && n > 2" }); t.after(f.done);
  const c = await loop(f, 3), last = c.placed.at(-1).from;
  assert.equal(c.placed.length, 2);
  assert.match(notMeasured(c, last + 1), /^no edit was placed after the release; 4 of 6 calls answered edit\.refused-here$/);
  assert.equal(notMeasured(c, last), null);
});

test('an edit answered as placed that the world does not hold is lost', async (t) => {
  const f = folder({ lose: 'n === 2' }); t.after(f.done);
  const c = await loop(f);
  assert.deepEqual([c.placed.length, c.lost, c.inWorld], [4, ['z1-r-2'], 3]);
  assert.equal(notMeasured(c, 0), null);
});

test('an edit that landed without its answer is found in the world, not placed twice', async (t) => {
  const f = folder({ answerLost: 'n === 2' }); t.after(f.done);
  const c = await loop(f);
  assert.deepEqual([c.placed.length, c.placed[1].byRetry, c.duplicates, c.lost, c.inWorld], [4, true, [], [], 4]);
});

test('a client that crashes is unclean; a folder with no seat, or none at all, says why', async (t) => {
  const f = folder({ crash: 'n === 1' }); t.after(f.done);
  const c = await loop(f, 1);
  assert.deepEqual([c.unclean, c.placed.length, c.failures[0].code], [1, 1, 'no-answer']);
  writeFileSync(join(f.dir, 'seat.json'), JSON.stringify({ ok: false, why: 'the test person owns no world named release-look' }));
  const none = await loop(f);
  assert.equal(none.calls, 0);
  assert.equal(notMeasured(none, 0), "no creator's seat: the test person owns no world named release-look");
  assert.match(seatMissing(join(f.dir, 'nowhere')), /holds no paired client/);
});

test('a release waited for longer than there are spots: each round read back and taken away, none refused for the probe\'s own', async () => {
  // the client's answers in this process: some 400 calls
  const things = new Map(), words = []; let next = 1, most = 0;
  const f = folder(), file = join(f.dir, 'export.json');
  const god = async ([verb, ...a]) => {
    words.push(verb); let answer = { ok: true };
    if (verb === 'describe') answer = { ok: true, nodes: [{ id: 'g', kind: 'souls:ground@1' }] };
    if (verb === 'place') { const at = a[a.indexOf('--at') + 1]; if ([...things.values()].some((t) => t.at === at)) answer = { ok: false, code: 'edit.overlaps-thing' }; else { const id = `b${next++}`; things.set(id, { at, name: a.at(-1) }); answer = { ok: true, names: { 1: id } }; } most = Math.max(most, things.size); }
    if (verb === 'export') writeFileSync(file, JSON.stringify({ nodes: [...things].map(([id]) => ({ id, fields: { 4: { map: [[21, { id }]] } } })), words: Object.fromEntries([...things].map(([id, t]) => [id, t.name])) }));
    if (verb === 'batch') for (const o of JSON.parse(a[0])) things.delete(o.node);
    return { code: 0, ms: 1, answer, out: '' };
  };
  try {
    const c = await loop(f, 2 * ROUND + 10, { god });
    assert.deepEqual([c.placed.length, c.failures.length, c.lost, c.duplicates, c.inWorld, c.cleanup.left], [2 * ROUND + 10, 0, [], [], 2 * ROUND + 10, 0]);
    assert.equal(most, ROUND); assert.equal(things.size, 0);
  } finally { f.done(); }
});
