import test from 'node:test';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { failedTests, body, builds, lastRed, night, nightsBody, redJobs, rowsIn, keepNights, readJobs, scheduled } from './nightly-report.mjs';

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

test('#9136: a job that failed or was cut off at its time limit is named; ci-ok and a green run are not', () => {
  const job = (name, conclusion) => ({ name, conclusion });
  // The daily run of 17 Dec: one leg ran into its 45-minute limit, which GitHub calls cancelled, and nothing was posted.
  const cut = [job('scope', 'success'), job('v2-sim', 'success'), job('v2-facts-sim-1', 'cancelled'), job('group-check', 'skipped'), job('ci-ok', 'failure')];
  assert.deepEqual(redJobs(cut).map(j => j.name), ['v2-facts-sim-1']);
  const failed = [job('scope', 'success'), job('v2-worldd-nightly', 'failure'), job('web-0', 'timed_out'), job('ci-ok', 'failure')];
  assert.deepEqual(redJobs(failed).map(j => j.name), ['v2-worldd-nightly', 'web-0']);
  assert.deepEqual(redJobs([job('scope', 'success'), job('repo', 'success'), job('ci-ok', 'success')]), []);
});

test('#5540: a job a cancel stopped has no result: never a failure, nor new; one at its time limit is a failure', async () => {
  const job = (id, name, conclusion) => ({ id, name, conclusion, html_url: `u${id}` });
  const read = (jobs, logs = {}, said = {}) => readJobs({ repo: 'o/r', jobs, call: async path => {
    const id = path.match(/(\d+)\/(?:logs|annotations)$/)[1];
    if (path.endsWith('annotations')) { if (!said[id]) throw new Error('403'); return { json: async () => said[id].map(message => ({ message })) }; }
    return { text: async () => logs[id] ?? '' };
  } });
  const cancel = ['The run was canceled by @someone.', 'The operation was canceled.'];
  const limit = ['The job has exceeded the maximum execution time of 45m0s', 'The operation was canceled.'];
  const say = r => body({ runUrl: 'u', sha: '0123456789', ref: 'main', event: 'schedule', jobs: r.named, cut: r.cut });
  const bot = (text, url) => ({ user: { login: 'github-actions[bot]' }, body: text, html_url: url });
  // run 51130521883: a full run by hand, cancelled two minutes in
  const hand = await read([job(1, 'scope', 'success'), job(2, 'web-0', 'cancelled'), job(3, 'repo', 'cancelled'), job(4, 'ci-ok', 'failure')], {}, { 2: cancel, 3: cancel });
  assert.deepEqual(hand, { down: '', named: [], cut: [{ name: 'web-0', url: 'u2' }, { name: 'repo', url: 'u3' }] });
  const none = say(hand);
  assert.match(none, /^\*\*No result\*\*: schedule run of `ci` on `main` at 012345678 was cancelled: u\n\n\*\*No result\*\* \(a cancel stopped these 2 jobs\): \[web-0\]\(u2\), \[repo\]\(u3\)$/);
  assert.equal(lastRed([bot(none, 'c1')]), null);
  // run 50838144634: v2-client met its 45 minutes; beside it, a job that failed a test and was then cancelled
  const red = await read([job(1, 'v2-client', 'cancelled'), job(2, 'web-0', 'cancelled'), job(3, 'v2-sim', 'cancelled')], { 3: 'test a4 ... FAILED' }, { 1: limit, 2: cancel, 3: cancel });
  const text = say(red);
  assert.match(text, /^\*\*Red\*\*/);
  assert.match(text, /- \[v2-client \(stopped at its time limit\)\]\(u1\): no test named/);
  assert.match(text, /- \[v2-sim\]\(u3\): `a4`/);
  assert.match(text, /\*\*No result\*\* \(a cancel stopped this job\): \[web-0\]\(u2\)/);
  assert.deepEqual([...lastRed([bot(text, 'c1')]).keys], ['job v2-client', 'a4']);
  // annotations that can't be read hide nothing
  assert.equal((await read([job(1, 'v2-client', 'cancelled')])).named.length, 1);
  // run 51196922689: it stood down, and its page says why; one stopped by hand as early is no result
  const jobs = [job(1, 'scope', 'cancelled'), job(2, 'repo', 'cancelled'), job(3, 'ci-ok', 'failure')];
  const echoed = '2026-12-22T23:23:39.6Z \x1b[36;1m  echo "$why; this scheduled run stands down"\x1b[0m\n';
  assert.equal((await read(jobs, { 1: `${echoed}2026-12-22T23:23:41.4290491Z main had 2 full runs in 20 hours, all red; this scheduled run stands down\n` })).down, 'main had 2 full runs in 20 hours, all red');
  const early = await read(jobs, { 1: echoed }, { 1: cancel, 2: cancel });
  assert.deepEqual([early.down, early.named.length, early.cut.length], ['', 0, 2]);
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

// Offline logs, including all builds named by member_variants.rs. The angle row is from run 50900017767.
const bay = ['join order', 'fourth a minute late', 'join from 15 m', 'stock from the plan', 'stock 0.3 m off',
  'one leaves, a fifth joins', 'bystander', 'a stranger by the way', 'stock 0.2 m off',
  'stock 0.2 m off, a quarter round', 'stock 0.2 m off, half round', 'stock 0.2 m off, three quarters round',
  'stock 0.3 m off, half round', 'bay turned by 37 degrees', 'somebody walks into the way', 'somebody just beyond the place',
  'onlookers', 'two inside', 'two at one end', 'two at the other end', 'two at the side',
  "one frame on the other's place"];
const shade = ['the shade', 'the shade, its cloth behind it', 'the shade, stock from the plan',
  'shade turned by 37 degrees', 'the shade, one leaves, a fifth joins', 'the shade, somebody in the way',
  'onlookers, the shade', 'two inside the shade', "two at the shade's side"];
const engine = { id: 1, name: 'v2-worldd-nightly', conclusion: 'success', rows: [
  '| build | plan | places | joints | leaves | longest unexplained stop | ticks with a body over loose stock | world time | result |',
  '|---|---|---|---|---|---|---|---|---|',
  ...bay.map(name => `| ${name} | mars:deck_single | 13/13 | 24/24 | 4/4 | 2.9 s | 45 | 211 s | pass |`),
  ...shade.map(name => `| ${name} | mars:shade_site | 5/5 | 6/6 | 4/4 | 2.6 s | 361 | 36 s | pass |`),
  '| gap 5453 one beam is taken down | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #5453 |',
] };
const clients = { id: 2, name: 'client-builds', conclusion: 'success', rows: [
  ...[1, 2, 3, 4, 5].map(i => `| mars:deck_single | ${i} | 13 | 24 | 4 | 214 s | 0 | together.too-far 3 | pass |`),
  '| mars:shade_site | 1 | 5 | 6 | 4 | 42 s | 0 | 0 | pass |',
] };
const say = (old, day, run = day, jobs = [engine, clients], attempt = 1) => {
  const rows = builds(jobs);
  return nightsBody({ old, rows, now: night({ rows, run, attempt, url: `u${run}`, sha: '0123456789ab', date: `2026-12-${day}` }) });
};

test('#6503: the bay nights: every build of both jobs in one table, and the clean nights in a row', () => {
  const source = readFileSync(new URL('../../v2/crates/worldd/tests/edit_served/member_variants.rs', import.meta.url), 'utf8');
  assert.equal(source.match(/^fn variant_/gm).length, bay.length + shade.length);
  for (const name of [...bay, ...shade]) assert.ok(source.includes(`"${name}"`), name);
  let text;
  for (const day of [19, 20, 21, 22, 23]) text = say(text, day);
  assert.match(text, /in a row: \*\*5\*\*/);
  assert.ok(text.includes('| bay turned by 37 degrees | the engine alone | 13/13 | 24/24 | 4/4 | 2.9 s | 45 | 211 s | pass |'));
  assert.ok(text.includes('| deck_single, run 1 | four real clients | 13 | 24 | 4 | - | - | 214 s | pass |'));
  assert.match(text, /gap 5453.*NOT PROVED/);
  assert.match(text, /\| 37 \| 0 \| 0 \| yes \|/);
  const gap = { ...engine, rows: engine.rows.map(row => row.startsWith('| stock from the plan |')
    ? '| variant 4 the stock is laid out from the plan | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #9202 |' : row) };
  const broken = say(text, 24, 24, [gap, clients]);
  assert.match(broken, /in a row: \*\*0\*\*/);
  assert.match(broken, /\| 36 \| 0 \| 1 \| no \|/);
  assert.match(say(broken, 25), /in a row: \*\*1\*\*/);
});

test('#9325: the latest scheduled run per UTC date supplies the verdict, even with a late rerun', () => {
  let text = say(null, 21, 100);
  text = say(text, 21, 101);
  assert.match(text, /in a row: \*\*1\*\*/);
  assert.match(text, /2026-12-21 \| \[101\].*012345678.*yes.*\[100\]/);
  assert.equal(say(text, 21, 101), text);
  text = say(text, 21, 101, [clients], 2);
  assert.match(text, /in a row: \*\*0\*\*/);
  assert.equal(say(text, 21, 101), text);
  text = say(text, 22, 102);
  text = say(text, 21, 100, [], 3);
  assert.match(text, /The builds of 2026-12-22 .*102/);
  assert.match(text, /bay turned by 37 degrees/);
  assert.match(text, /in a row: \*\*1\*\*/);
  assert.match(say(text, 24, 104), /in a row: \*\*1\*\*/);
  assert.ok(scheduled('schedule', 'main', []));
  assert.ok(!scheduled('workflow_dispatch', 'main', []));
  assert.ok(!scheduled('schedule', 'branch', []));
  assert.ok(!scheduled('schedule', 'main', [{ name: 'scope', conclusion: 'cancelled' }]));
});

test('#9325: no missing, partial, repeated or failed job can earn a night, even with plausible rows', () => {
  for (const jobs of [[], [engine], [clients], [engine, engine, clients], [engine, { ...clients, rows: [] }],
    [engine, { ...clients, rows: clients.rows.slice(0, 5) }],
    [engine, { ...clients, rows: [...clients.rows.slice(1), clients.rows[1]] }],
    [{ ...engine, rows: engine.rows.slice(3) }, clients],
    [{ ...engine, conclusion: 'failure', rows: engine.rows.slice(2, 3) }, { ...clients, conclusion: 'cancelled', rows: clients.rows.slice(0, 1) }],
    ...['cancelled', 'timed_out', 'failure', undefined].flatMap(conclusion => [[engine, { ...clients, conclusion }], [{ ...engine, conclusion }, clients]])]) {
    assert.match(say(null, 21, 21, jobs), /in a row: \*\*0\*\*/);
  }
  const extra = { ...engine, rows: [...engine.rows, '| extra | mars:deck_single | 0 | 0 | 0 | - | - | - | FAIL: at a | b |'] };
  assert.ok(say(null, 21, 21, [extra, clients]).includes('FAIL: at a \\| b'));
  assert.match(say(null, 21, 21, [extra, clients]), /in a row: \*\*0\*\*/);
});

test('#9325: prior history stays visible but a partial old result cannot certify a streak', () => {
  const old = [
    { run: '50900017767', url: 'newer', sha: '86cf1c756', date: '2026-12-21', passed: 24, gaps: 4, failed: 0 },
    { run: '50838144634', url: 'older', sha: 'ecf463b50', date: '2026-12-21', passed: 21, gaps: 2, failed: 0 },
    { run: '10', url: 'unknown', sha: '012345678', date: '2026-12-20', passed: 2, gaps: 0, failed: 0 },
  ];
  let text = say(`<!-- bay nights: ${JSON.stringify(old)} -->`, 22, 50910000000);
  assert.match(text, /2026-12-21 .*newer.*24 \| 0 \| 4 \| no.*older/);
  assert.match(text, /2026-12-20 .*unverified/);
  assert.match(text, /in a row: \*\*1\*\*/);
  for (let i = 1; i <= 20; i++) text = say(text, 22, 50910000000 + i);
  assert.doesNotMatch(text, /50910000000/);
  assert.match(text, /2026-12-21 .*newer/);
});

test('#9325: read a scheduled run’s own UTC date and job conclusions with an offline API fixture', async () => {
  let posted;
  const call = async (path, init) => {
    if (init) {
      assert.equal(path, '/repos/test/example/issues/5540/comments');
      posted = JSON.parse(init.body).body;
      return Response.json({ html_url: 'fixture' });
    }
    if (path.endsWith('/runs/99')) return Response.json({ event: 'schedule', head_branch: 'main', head_sha: '0123456789ab', created_at: '2026-12-22T23:58:00Z', run_attempt: 2 });
    if (path.startsWith('/search/')) return Response.json({ items: [{ title: 'Nightly battery', number: 5540 }] });
    if (path.includes('/comments?')) return Response.json([]);
    if (path.endsWith('/jobs/2/logs')) throw new Error('no log');
    assert.ok(path.endsWith('/jobs/1/logs'));
    return new Response(engine.rows.map(row => 'nightly row: ' + row).join('\n'));
  };
  await keepNights({ call, repo: 'test/example', run: '99', jobs: [{ ...engine, conclusion: 'cancelled' }, clients] });
  assert.match(posted, /The builds of 2026-12-22 .*99, attempt 2/);
  assert.match(posted, /FAIL: cancelled/);
  assert.match(posted, /FAIL: missing mars:deck_single 1/);
  assert.match(posted, /in a row: \*\*0\*\*/);
});

test('#9325: keep two weeks of dates and limit the visible table without losing a late failure', () => {
  let text;
  for (let day = 10; day <= 24; day++) text = say(text, day);
  assert.match(text, /in a row: \*\*14 or more\*\*/);
  assert.doesNotMatch(text, /2026-12-10/);
  const extra = Array.from({ length: 500 }, (_, i) => `| extra ${i} | mars:deck_single | 13/13 | 24/24 | 4/4 | 2.9 s | 45 | 211 s | pass |`);
  extra.push('| last | mars:deck_single | 0 | 0 | 0 | - | - | - | FAIL: stopped |');
  text = say(text, 25, 25, [{ ...engine, rows: [...engine.rows, ...extra] }, clients]);
  assert.ok(text.length < 65536);
  assert.match(text, /See the run for the remaining rows/);
  assert.match(text, /in a row: \*\*0\*\*/);
});

test('#9325: empty, malformed, failed and missing rows remain visible failures', () => {
  for (const line of ['| join order | pass |', '| join order | mars:deck_single | 13/13 | 24/24 | 4/4 | | 45 | 212 s | pass |',
    '| join order | mars:deck_single | 13/13 | 24/24 | 4/4 | - | - | 212 s | pass |',
    '| join order | mars:deck_single | 13/13 | 24/24 | 4/4 | 2.8 s | 42 | 212 s | FAIL: stopped at a -> b |']) {
    const source = { ...engine, rows: engine.rows.map(row => row.startsWith('| join order |') ? line : row) };
    const text = say(null, 21, 21, [source, clients]);
    assert.match(text, /in a row: \*\*0\*\*/);
    assert.match(text, /FAIL:/);
  }
  for (const source of [undefined, [], [engine.rows.at(-1)]]) {
    const rows = builds([{ ...engine, rows: source }, clients]);
    assert.ok(rows.some(r => r.at(-1).startsWith('FAIL: missing join order')));
  }
  assert.match(say(null, 21, 21, [engine]), /client-builds .*FAIL: no completed job/);
});

test('#9325: a kept report after the first hundred comments is updated in place', async () => {
  const pages = [];
  let updated = false;
  const call = async (path, init) => {
    if (init) {
      assert.equal(path, '/repos/test/example/issues/comments/9');
      assert.equal(init.method, 'PATCH');
      assert.match(JSON.parse(init.body).body, /in a row: \*\*2\*\*/);
      updated = true;
      return Response.json({ html_url: 'fixture' });
    }
    if (path.endsWith('/runs/22')) return Response.json({ event: 'schedule', head_branch: 'main', head_sha: 'abcdef0123456', created_at: '2026-12-22T06:23:00Z', run_attempt: 1 });
    if (path.startsWith('/search/')) return Response.json({ items: [{ title: 'Nightly battery', number: 5540 }] });
    if (path.includes('/comments?')) {
      const page = Number(path.match(/&page=(\d+)$/)[1]);
      pages.push(page);
      return Response.json(page === 1 ? Array(100).fill({}) : [{ user: { login: 'github-actions[bot]' }, body: say(null, 21), id: 9 }]);
    }
    const source = [clients, engine].find(j => path.endsWith(`/jobs/${j.id}/logs`));
    return new Response(source.rows.map(row => 'nightly row: ' + row).join('\n'));
  };
  await keepNights({ call, repo: 'test/example', run: '22', jobs: [engine, clients] });
  assert.deepEqual(pages, [1, 2]);
  assert.ok(updated);
});

test('#9415: the two stopped layouts count twice, the failed job is separate', () => {
  const rows = engine.rows.map(line => {
    if (/^\| stock 0\.2 m off, (a quarter|three quarters) round \|/.test(line)) return line.replace('pass', 'FAIL: stopped');
    if (line.startsWith('| somebody walks into the way |')) return '| variant 11 somebody walks into a crews way for a minute | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #9242 |';
    if (line.startsWith('| the shade, somebody in the way |')) return '| variant shade somebody walks into a rails way for a minute | - | - | - | - | - | - | not run | **NOT PROVED**, fails for #9172 |';
    return line;
  });
  const red = say(null, 22, 100, [{ ...engine, conclusion: 'failure', rows }, clients]);
  assert.match(red, /\| 33 \| 2 \| 2 \| no \| v2-worldd-nightly \|/);
  assert.match(red, /v2-worldd-nightly \| job check .*FAIL: failure/);
  assert.match(red, /gap 5453/);
  assert.match(red, /in a row: \*\*0\*\*/);
  const retry = say(red, 22, 100, [engine, clients], 2);
  assert.match(retry, /attempt 2 .*\| 37 \| 0 \| 0 \| yes \| - \|/);
  assert.equal(say(retry, 22, 100, []), retry);
  assert.match(say(retry, 23, 101), /in a row: \*\*2\*\*/);
});

test('#9415: job problems veto green rows without adding a failed build', () => {
  const broken = rowsIn('nightly row: | truncated', true);
  for (const bad of [
    { ...clients, conclusion: 'failure' }, { ...clients, conclusion: 'cancelled' },
    { ...clients, rows: [...clients.rows, clients.rows[0]] },
    { ...clients, rows: [...clients.rows, ...broken] },
    { ...clients, rows: [...clients.rows, '| plan | truncated |'] },
  ]) {
    const text = say(null, 22, 100, [engine, bad]);
    assert.match(text, /\| 37 \| 0 \| 0 \| no \| client-builds \|/);
    assert.match(text, /in a row: \*\*0\*\*/);
  }
  const repeated = { ...engine, rows: [...engine.rows, engine.rows.at(-1)] };
  assert.match(say(null, 22, 100, [repeated, clients]), /\| 37 \| 0 \| 0 \| no \| v2-worldd-nightly \|/);
  const partial = { ...clients, rows: clients.rows.slice(0, 3), conclusion: 'failure' };
  assert.match(say(null, 22, 100, [engine, partial]), /\| 34 \| 0 \| 0 \| no \| client-builds \|/);
  assert.match(say(null, 22, 100, [engine, clients, clients]), /\| 37 \| 0 \| 0 \| no \| client-builds \|/);
});

test('#9415: earlier totals with mixed failures stay visible and cannot count as clean', () => {
  const prior = { run: '100', date: '2026-12-22', url: 'run', sha: '8ea132961', passed: 24, failed: 3, gaps: 2, checked: true };
  const next = say(`<!-- bay nights: ${JSON.stringify([prior])} -->`, 23, 101);
  assert.match(next, /2026-12-22 .*\| 24 \| 3 combined \| 2 \| no \| not separated \|/);
  assert.match(next, /in a row: \*\*1\*\*/);
  assert.ok(next.includes(JSON.stringify(prior)));
});

test('#9415: client error and refusal counts must be numeric', () => {
  for (const column of [7, 8]) {
    const row = clients.rows[0].split('|');
    row[column] = 'missing';
    const altered = { ...clients, rows: [row.join('|'), ...clients.rows.slice(1)] };
    assert.match(say(null, 22, 100, [engine, altered]), /\| 36 \| 0 \| 0 \| no \| client-builds \|/);
  }
});

test('#9415: a client log from another run or attempt cannot complete a night', async () => {
  let posted;
  const call = async (path, init) => {
    if (init) {
      posted = JSON.parse(init.body).body;
      return Response.json({ html_url: 'fixture' });
    }
    if (path.endsWith('/runs/99')) return Response.json({ event: 'schedule', head_branch: 'main', head_sha: '0123456789ab', created_at: '2026-12-22T14:00:00Z', run_attempt: 1 });
    if (path.startsWith('/search/')) return Response.json({ items: [{ title: 'Nightly battery', number: 5540 }] });
    if (path.includes('/comments?')) return Response.json([]);
    const job = path.endsWith('/jobs/1/logs') ? engine : clients;
    return new Response(job.rows.map(row => 'nightly row: ' + row).join('\n'));
  };
  for (const other of [{ run_id: 98 }, { run_id: 99, run_attempt: 2 }]) {
    posted = null;
    await keepNights({ call, repo: 'test/example', run: '99', jobs: [{ ...engine, run_id: 99, run_attempt: 1 }, { ...clients, ...other }] });
    assert.match(posted, /\| 31 \| 0 \| 0 \| no \| client-builds \|/);
  }
});
