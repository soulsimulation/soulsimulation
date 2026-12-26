// #10888: what a copy says and does about the time its computer slept, or it was stopped, from what its world writes.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { long, look, since } from './slept.mjs';

const T = 1_798_260_000_000, health = (at, count, ahead_ms) => ({ at_unix_ms: at, ticks: { count }, clock: ahead_ms === undefined ? { state: 'steady' } : { state: 'stepped', ahead_ms } });
/** Looks in a row, each `[at, count, ahead_ms]`, the machine's clock at `at`; what was said and whether it was started again. */
function looks(state, ...all) {
  const said = [];
  for (const [at, count, ahead] of all) { const r = look(health(at, count, ahead), state, at); state = r.state; if (r.say || r.restart) said.push([r.say, !!r.restart]); }
  return { said, state };
}

test('a world hours behind is started again once, and what is said is true at each look', () => {
  const slept = T + 9 * 3_600_000, { said, state } = looks('', [T, 5000], [slept, 5100, -9 * 3_600_000]);
  assert.match(said[0][0], /^The computer slept for 9 h, and this world with it\..* nothing that would have happened in it is skipped$/);
  assert.deepEqual([said.length, said[0][1]], [1, true]);
  // What the program wrote before it was ended still says so: it is not started again for that.
  assert.deepEqual(look(health(slept - 1, 5101, -9 * 3_600_000), state, slept + 10_000), { state });
  const on = looks(state, [slept + 10_000, 20_000], [slept + 20_000, 50_000], [slept + 70_000, 200_000], [slept + 80_000, 230_000], [slept + 230_000, 648_010], [slept + 240_000, 648_210]);
  assert.deepEqual(on.said, [['The world is catching up: 2 h 47 min of 9 h gone through', false], ['The world is catching up: 9 h of 9 h gone through', false], ['The world has caught up, in about 4 min: it is at the present again', false]]);
  assert.equal(on.state, '');
});

test('a clock put back, a clock a little behind and a world that says nothing yet start nothing again', () => {
  for (const [h, before] of [[health(T, 5, 3_600_000), ''], [health(T, 5, -59_000), ''], [null, ''], [{}, ''], [null, `${T} 600000 -1 0 ${T}`]]) assert.deepEqual(look(h, before, T + 10_000), { state: before });
});

test('a sleep while it catches up is owed too, and the count of one start is never held against another\'s', () => {
  const first = looks('', [T, 10, -3_600_000]).state, half = looks(first, [T + 10_000, 36_000]).state;   // half an hour of the hour gone through
  const twice = look(health(T + 7_210_000, 36_100, -7_200_000), half, T + 7_210_000);
  assert.equal(twice.restart, true);
  assert.equal(Number(twice.state.split(' ')[1]), 7_200_000 + 3_600_000 - 36_100 * 50);
  assert.deepEqual(looks(half, [T + 20_000, 100], [T + 30_000, 30_000]).said, [], 'started again by hand meanwhile: its count began anew');
  assert.deepEqual(looks(half, [T + 20_000, 36_000]).said, [], 'a world that stands still has not caught up');
});

test('a start says how long the world was stopped, what it still owed then included, and nothing under a minute', () => {
  assert.deepEqual(since(health(T, 5), T + 59_000), { state: '' });
  assert.deepEqual(since(null, T), { state: '' });
  assert.match(since(health(T, 5), T + 34_800_000).say, /^This world was stopped for 9 h 40 min\. It goes through that time now/);
  assert.match(since(health(T, 5, -3_600_000), T + 60_000).say, /for 1 h 1 min\./);
  assert.deepEqual([4000, 60_000, 3_540_000, 3_570_000, 3_600_000, 3_661_000, 90_000_000].map(long), ['4 s', '1 min', '59 min', '1 h', '1 h', '1 h 1 min', '25 h']);
});
