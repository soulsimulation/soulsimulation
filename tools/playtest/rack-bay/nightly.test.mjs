import assert from 'node:assert/strict';
import test from 'node:test';
import { HEADING, input, nights, row, why } from './nightly.mjs';

const good = { ok: true, placed: 13, joints: 24, left: 4, seconds: 212.4, refusals: { 'site.occupied': 2, 'role-taken': 1 }, clientErrors: {} };

test('a row says the plan, the run, its time, its client errors and every refusal by code', () => {
  assert.equal(row('mars:deck_single', 3, good),
    '| mars:deck_single | 3 | 13 | 24 | 4 | 212 s | 0 | role-taken 1, site.occupied 2 | pass |');
  const bad = { ok: false, placed: 13, acts: 5, seconds: 300, failed: { step: 'leave 3', code: 'daemon-not-answering' }, refusals: {}, clientErrors: { 'daemon-not-answering': 1 } };
  assert.equal(row('mars:deck_single', 4, bad),
    '| mars:deck_single | 4 | 13 | 0 | 0 | 300 s | daemon-not-answering 1 | 0 | FAIL: leave 3: daemon-not-answering |');
});

test('a client error, a slow run and a client that was not stopped each fail a run whose bay stands', () => {
  assert.equal(why(good), null);
  assert.equal(why({ ...good, clientErrors: { other: 1 } }), 'client errors');
  assert.equal(why({ ...good, seconds: 361 }), 'over 6 minutes');
  assert.equal(why({ ...good, ok: false, cleanup: 'cleanup-failed' }), 'no result; cleanup-failed');
});

test('every plan runs its count whatever fails, one row each, and the failures are counted', async () => {
  const lines = [], asked = [];
  const failed = await nights({ plans: ['a', 'b'], runs: 3, tell: line => lines.push(line), onReady: 'film',
    rehearse: async ({ plan, onReady }) => {
      asked.push([plan, onReady]);
      if (asked.length === 2) throw Error('/private/words that stay out of a row');
      return asked.length === 5 ? { ...good, seconds: 400 } : good;
    } });
  assert.equal(failed, 2);
  assert.deepEqual(asked, [['a', 'film'], ...['a', 'a', 'b', 'b', 'b'].map(plan => [plan, undefined])]);
  assert.deepEqual(lines.slice(0, 2), HEADING);
  assert.deepEqual(lines.slice(2).map(line => /FAIL/.test(line)), [false, true, false, false, true, false]);
  assert.doesNotMatch(lines.join(), /private/);
});

test('the plans and the count are arguments', () => {
  assert.deepEqual(input(['--plan', 'a', '--plan', 'b', '--runs', '2']), { plans: ['a', 'b'], runs: 2, film: null });
  assert.deepEqual(input(['--plan', 'a']).runs, 5);
  for (const argv of [[], ['--runs', '2'], ['--plan', 'a', '--runs', '0'], ['--plan'], ['--other', 'x']]) assert.throws(() => input(argv));
});
