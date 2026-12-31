// Nobody on screen is left in the middle of a spoken line, but for something worth twice as much.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WholeLine } from '../src/camera/whole-line.ts';
import { Sequences } from '../src/camera/broadcast-sequences.ts';
import { WorldDirector, type DirectorInput } from '../src/camera/WorldDirector.ts';

test('a cut waits for the lines being said when it is first wanted, and not for those that begin after', () => {
  const line = new WholeLine();
  assert.equal(line.waits(['a', 'b'], ['c'], new Map([['a', 10]])), true);
  assert.equal(line.waits(['a', 'b'], ['c'], new Map([['a', 10.01], ['b', 14]])), true);
  assert.equal(line.waits(['a', 'b'], ['c'], new Map([['b', 14]])), false, 'the answer does not hold it');
  line.done();
  assert.equal(line.waits(['a', 'b'], ['c'], new Map([['b', 14]])), true, 'the next cut waits again');
  line.done();
  assert.equal(line.waits(['a', 'b'], ['b', 'c'], new Map([['b', 14]])), false, 'the speaker is in the next picture too');
});

test('a group is not cut to in the middle of what the Soul on screen says', () => {
  const crowd = { id: 'group:9', age: 10, members: ['p', 'q', 'r'], cast: ['p', 'q', 'r'] }, starts = (talks: boolean) => {
    const p = new Sequences(8);
    for (let t = 0; t < 60; t += .25) { const b = p.next(t, { key: 'soul:z', focus: 'z', members: ['z'] }, null, 0, 0, () => true, [crowd], talks && t >= 6 && t < 15 ? { speaking: new Map([['z', 6]]) } : {}); if ('lead' in b && b.lead === 'group:9') return t; }
    return Infinity;
  };
  assert.ok(starts(false) < 15, `with nobody speaking it comes at ${starts(false)} s`);
  assert.equal(starts(true), 15);
});

/** When the director leaves two who talk; `event`: the score of what somebody else begins at 12 s. */
function leaves(speaks: boolean, saying: boolean): number {
  const d = new WorldDirector(3), body = (id: string, x: number, activity?: string) => ({ id, p: [x, 0, 0], ...(activity ? { activity } : {}) });
  let first: string | undefined;
  for (let t = 0; t < 120; t += .25) {
    const on = t < 40, input: DirectorInput = { bodies: [body('a', 0), body('b', 1), body('c', 60, 'dance'), body('e', 61, 'dance')], landmarks: [], now: 100 + t,
      speaking: new Map(on || speaks ? [['a', { thread: 't', at: 100 + (t < 40 ? t : 40) }]] : []), ...(saying ? { saying: new Map([['a', 100]]) } : {}) };
    const c = d.choose(input); if (!c || c.kind !== 'subjects') continue;
    first ??= c.members.includes('a') ? c.key : undefined;
    if (first && !c.members.includes('a')) return t;
  }
  return Infinity;
}
test('the director does not leave who is in the middle of a line, and does so once it is over', () => {
  const without = leaves(false, false);
  assert.ok(Number.isFinite(without), 'with no line said it goes on to others');
  assert.ok(leaves(false, true) > without, 'in the line it stays');
});
