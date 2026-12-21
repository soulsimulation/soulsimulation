import test from 'node:test';
import assert from 'node:assert/strict';
import { failedTests, body, builds, lastRed, night, nightsBody, redJobs, rowsIn } from './nightly-report.mjs';

test('failed tests are read from cargo, node TAP and node spec lines, once each', () => {
  const log = [
    '2026-11-28T15:50:12.1234567Z test a4_two_teams ... FAILED',
    '2026-11-28T15:50:12.1234567Z test a3_four_souls ... ok',
    'not ok 3 - the walk keeps its baseline # TODO',
    "2026-11-28T15:41:50.4684101Z packages/camera test: not ok 21 - \\#3379 a world's facts give the camera its solids",
    '\x1b[31m✖ server shard reads its own world (12.5ms)\x1b[39m',
    '✖ failing tests:',
    '✖ server shard reads its own world (12.5ms)',
    'test a4_two_teams ... FAILED',
  ].join('\n');
  assert.deepEqual(failedTests(log), ['a4_two_teams', 'the walk keeps its baseline', "#3379 a world's facts give the camera its solids", 'server shard reads its own world']);
});

test('the comment names each failed job and its tests, a long list cut at 20', () => {
  const many = Array.from({ length: 23 }, (_, i) => `t${i}`);
  const text = body({ runUrl: 'https://github.com/o/r/actions/runs/1', sha: '0123456789abcdef', ref: 'main', event: 'schedule',
    jobs: [{ name: 'v2-worldd-edit', url: 'u1', tests: ['a4'] }, { name: 'packages', url: 'u2', tests: [] }, { name: 'server-1', url: 'u3', tests: many }] });
  assert.match(text, /^\*\*Red\*\* schedule run of `ci` on `main` at 012345678: /);
  assert.match(text, /- \[v2-worldd-edit\]\(u1\): `a4`/);
  assert.match(text, /- \[packages\]\(u2\): no test named/);
  assert.match(text, /`t19`\n- server-1: and 3 more/);
  assert.doesNotMatch(text, /`t20`/);
  assert.doesNotMatch(text, /New since/, 'with no red run before it there is one plain list');
});

test('#5540: what the last red run on main did not name comes first, then what it named too, one line each', () => {
  const bot = (body, n) => ({ user: { login: 'github-actions[bot]' }, body, html_url: `c${n}` });
  const run = (jobs, last, ref = 'main') => body({ runUrl: 'u', sha: '0123456789', ref, event: 'schedule', jobs, last });
  // the comment as it was before this change, a branch's run after it, and a person's words are read rightly
  const before = bot('**Red** schedule run of `ci` on `main` at 05787a512: u\n\n- [v2-client](https://x/1): no test named in the log (a step failed; open the job)\n- [launcher-2](https://x/2): `a page that never loads`, `a > b`', 1);
  const last = lastRed([before, bot(run([{ name: 'j', url: 'u', tests: ['branch only'] }], null, 'agent/1-x'), 2), { ...before, user: { login: 'someone' }, html_url: 'c3' }]);
  assert.equal(last.url, 'c1');
  assert.deepEqual([...last.keys], ['job v2-client', 'a page that never loads', 'a > b']);
  // a test that moved to another leg is not new
  const text = run([{ name: 'launcher-1', url: 'u1', tests: ['a > b'] }, { name: 'v2-sim', url: 'u2', tests: ['fresh', 'fresher'] }, { name: 'v2-client', url: 'u3', tests: [] }], last);
  assert.deepEqual(text.split('\n').slice(2, -3), ["**New since [main's last red run](c1):**", '', '- [v2-sim](u2): `fresh`', '- [v2-sim](u2): `fresher`', '',
    '**Failed in that run too:**', '', '- [launcher-1](u1): `a > b`', '- [v2-client](u3): no test named in the log (a step failed; open the job)']);
  // the next run reads this one's hidden list, a `>` in a name and all
  assert.deepEqual([...lastRed([before, bot(text, 4)]).keys], ['a > b', 'fresh', 'fresher', 'job v2-client']);
  assert.match(run([{ name: 'v2-sim', url: 'u2', tests: ['fresh'] }], lastRed([bot(text, 4)])), /last red run\]\(c4\):\*\* nothing\n\n\*\*Failed in that run too:/);
  assert.equal(lastRed([]), null);
});

test('#9136: a job that failed or was cut off at its time limit is named; ci-ok, a green run and one that stood down are not', () => {
  const job = (name, conclusion) => ({ name, conclusion });
  // The daily run of 17 Dec: one leg ran into its 45-minute limit, which GitHub calls cancelled, and nothing was posted.
  const cut = [job('scope', 'success'), job('v2-sim', 'success'), job('v2-facts-sim-1', 'cancelled'), job('group-check', 'skipped'), job('ci-ok', 'failure')];
  assert.deepEqual(redJobs(cut).map(j => j.name), ['v2-facts-sim-1']);
  const failed = [job('scope', 'success'), job('v2-worldd-nightly', 'failure'), job('web-0', 'timed_out'), job('ci-ok', 'failure')];
  assert.deepEqual(redJobs(failed).map(j => j.name), ['v2-worldd-nightly', 'web-0']);
  assert.deepEqual(redJobs([job('scope', 'success'), job('repo', 'success'), job('ci-ok', 'success')]), []);
  assert.deepEqual(redJobs([job('scope', 'cancelled'), job('repo', 'cancelled'), job('smoke', 'cancelled'), job('ci-ok', 'failure')]), []);
});

test('#6503: a red run\'s comment carries the rows its job printed, the failed ones among them', () => {
  const log = ['2026-12-21T12:50:45.7684002Z nightly row: | build | places | result |', '2026-12-21T12:50:45.7684002Z nightly row: |---|---|---|',
    '2026-12-21T12:50:45.7684002Z nightly row: | join order | 13/13 | pass |', '2026-12-21T12:50:45.7684002Z | bystander | 4/13 | FAIL |',
    '2026-12-21T12:50:45.7684002Z nightly row: | bystander | 4/13 | FAIL: stopped |', ''].join('\n');
  const table = ['| build | places | result |', '|---|---|---|', '| join order | 13/13 | pass |', '| bystander | 4/13 | FAIL: stopped |'];
  assert.deepEqual(rowsIn(log), table);
  const text = body({ runUrl: 'u', sha: '0123456789', ref: 'main', event: 'schedule', jobs: [{ name: 'v2-worldd-nightly', url: 'u1', tests: ['variant_7'], rows: rowsIn(log) }, { name: 'web-0', url: 'u2', tests: [], rows: [] }] });
  assert.ok(text.includes(`\n\nv2-worldd-nightly:\n\n${table.join('\n')}\n`), text);
  assert.doesNotMatch(text, /web-0:\n/);
});

test('#6503: the bay nights: every build of both jobs in one table, and the clean nights in a row', () => {
  const engine = result => ['| build | plan | places | joints | leaves | longest unexplained stop | ticks with a body over loose stock | world time | result |', '|---|---|---|---|---|---|---|---|---|',
    `| join order | mars:deck_single | 13/13 | 24/24 | 4/4 | 2.8 s | 42 | 212 s | ${result} |`, '| gap 5453 one beam is taken down | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #5453 |'];
  const clients = ['| plan | run | places | joints | leaves | time | client errors | refusals | result |', '|---|---|---|---|---|---|---|---|---|', '| mars:deck_single | 1 | 13 | 24 | 4 | 214 s | 0 | together.too-far 3 | pass |'];
  const of = (result, ...more) => builds([{ name: 'client-builds', rows: clients }, { name: 'v2-worldd-nightly', rows: [...engine(result), ...more] }]);
  assert.deepEqual(of('pass'), [['join order', 'the engine alone', '13/13', '24/24', '4/4', '212 s', 'pass'],
    ['gap 5453 one beam is taken down', 'the engine alone', '-', '-', '-', 'not run', '**NOT PROVED**, fails for #5453'],
    ['deck_single, run 1', 'four real clients', '13', '24', '4', '214 s', 'pass']]);
  const say = (old, run, rows) => nightsBody({ old, rows, now: night({ rows, run, url: `u${run}`, sha: '0123456789ab', date: `2026-12-${run}` }) });
  let text = say(null, 22, of('pass'));
  assert.match(text, /in a row: \*\*1\*\*/);
  assert.match(text, /\| \[2026-12-22\]\(u22\) \| 012345678 \| 2 \| 0 \| 0 \| yes \|/);
  assert.match(text = say(text, 23, of('pass')), /in a row: \*\*2\*\*/);
  assert.equal(say(text, 23, of('pass')), text, 'a run told again is one night');
  const gap = say(text, 24, of('pass', '| variant shade | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #9172 |'));
  assert.match(gap, /in a row: \*\*0\*\*/, 'a build set aside is no clean night');
  assert.match(gap, /\| 2 \| 0 \| 1 \| no \|/);
  assert.match(say(gap, 25, of('pass')), /in a row: \*\*1\*\*/);
  assert.match(say(text, 24, of('FAIL: stopped at a -> b')), /in a row: \*\*0\*\*/);
  assert.equal(of('FAIL: at a | b')[0][6], 'FAIL: at a \\| b', 'a bar in the words loses no row');
  // A job that said nothing, or only its gaps, is a failed row: nobody saw those builds.
  for (const jobs of [[{ name: 'v2-worldd-nightly', rows: engine('pass') }], [{ name: 'v2-worldd-nightly', rows: engine('pass') }, { name: 'client-builds', rows: [] }]]) {
    assert.match(say(text, 24, builds(jobs)), /in a row: \*\*0\*\*/);
    assert.match(builds(jobs).at(-1).at(-1), /^FAIL: the job said no row/);
  }
});
