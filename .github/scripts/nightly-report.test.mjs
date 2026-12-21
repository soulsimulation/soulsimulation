import test from 'node:test';
import assert from 'node:assert/strict';
import { failedTests, body, redJobs, rows } from './nightly-report.mjs';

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
  assert.match(text, /`t19`, and 3 more/);
  assert.doesNotMatch(text, /`t20`/);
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
  assert.deepEqual(rows(log), table);
  const text = body({ runUrl: 'u', sha: '0123456789', ref: 'main', event: 'schedule', jobs: [{ name: 'v2-worldd-nightly', url: 'u1', tests: ['variant_7'], rows: rows(log) }, { name: 'web-0', url: 'u2', tests: [], rows: [] }] });
  assert.ok(text.includes(`\n\nv2-worldd-nightly:\n\n${table.join('\n')}\n`), text);
  assert.doesNotMatch(text, /web-0:\n/);
});
