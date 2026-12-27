import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { FIELDS, MAX_AGE_HOURS, SUM_JOB, fullRun, handStoppedAt, standDown, stoppedByHand, verdict } from './release-nightly.mjs';

const SCRIPT = fileURLToPath(new URL('./release-nightly.mjs', import.meta.url));
const NOW = '2026-12-08T14:00:00Z';
const runAt = (conclusion, createdAt = '2026-12-08T06:23:00Z') =>
  [{ databaseId: 1, event: 'schedule', status: 'completed', conclusion, createdAt, updatedAt: createdAt, headSha: '1dea6f56d1cd01da21834dd59d9c9073f521d37e', url: 'https://github.com/o/r/actions/runs/1' }];
/** The script as the step runs it: the fixture on stdin, the step's environment. */
function step(runs, env) {
  const dir = mkdtempSync(join(tmpdir(), 'release-nightly-'));
  const summary = join(dir, 'summary.md');
  writeFileSync(summary, '');
  const r = spawnSync(process.execPath, [SCRIPT], { input: JSON.stringify(runs), encoding: 'utf8', env: { PATH: process.env.PATH, NOW, GITHUB_STEP_SUMMARY: summary, ...env } });
  const out = { status: r.status, stdout: r.stdout, summary: readFileSync(summary, 'utf8') };
  rmSync(dir, { recursive: true });
  return out;
}

test('a dry run prints the nightly\'s result, commit and age, and what a real run would do', () => {
  const green = step(runAt('success'), { DRY_RUN: 'true' });
  assert.equal(green.status, 0);
  assert.match(green.stdout, /^Nightly: success at 1dea6f56d, 7\.6 h old: https:\/\/github\.com\/o\/r\/actions\/runs\/1$/m);
  const red = step(runAt('failure'), { DRY_RUN: 'true' });
  assert.equal(red.status, 0);
  assert.match(red.stdout, /^Nightly: failure at 1dea6f56d, 7\.6 h old/m);
  assert.match(red.stdout, /^A real run would stop here: the nightly is not green \(it is failure\)/m);
});

test('a real run stops on a red or stale nightly without nightly_red_reason, and goes on with it, the reason first', () => {
  const red = step(runAt('failure'), { DRY_RUN: 'false' });
  assert.equal(red.status, 1);
  assert.match(red.stdout, /::error title=Nightly not green::Stopped: the nightly is not green \(it is failure\)/);
  const stale = step(runAt('success', '2026-12-06T06:23:00Z'), { DRY_RUN: 'false' });
  assert.equal(stale.status, 1);
  assert.match(stale.stdout, new RegExp(`it is over ${MAX_AGE_HOURS} h old`));
  assert.equal(step([], { DRY_RUN: 'false' }).status, 1, 'no scheduled run at all stops too');
  const reasoned = step(runAt('failure'), { DRY_RUN: 'false', NIGHTLY_RED_REASON: 'only the rack lane\'s a4 is red (#6397)\nmore' });
  assert.equal(reasoned.status, 0);
  assert.equal(reasoned.summary.split('\n')[0], 'Released on a nightly that is not green: only the rack lane\'s a4 is red (#6397)');
  assert.match(reasoned.summary, /^Nightly: failure at 1dea6f56d/m);
  const green = step(runAt('success'), { DRY_RUN: 'false' });
  assert.equal(green.status, 0);
  assert.match(green.summary, /^Nightly: success at 1dea6f56d/);
});

test('the boundary: 36 hours old is still green, a cancelled or unfinished run is not', () => {
  const now = new Date(NOW);
  assert.equal(verdict(runAt('success', '2026-12-07T02:00:00Z'), { now }).ok, true);
  assert.equal(verdict(runAt('success', '2026-12-07T01:59:00Z'), { now }).ok, false);
  assert.equal(verdict(runAt('cancelled'), { now, dryRun: false }).stop, true);
  assert.match(verdict(runAt(''), { now }).lines[0], /^Nightly: unfinished/);
});

/** A run on main: id, event, conclusion ('' while it runs), start, minutes it took. */
const run = (databaseId, event, conclusion, createdAt, minutes = 1) => ({ databaseId, event, conclusion, createdAt,
  status: conclusion ? 'completed' : 'in_progress', updatedAt: new Date(Date.parse(createdAt) + minutes * 60_000).toISOString(),
  headSha: `${databaseId}`.padStart(40, '0'), url: `https://github.com/o/r/actions/runs/${databaseId}` });

test('#8017: scheduled runs that stood down are skipped and counted; the day\'s full run is judged', () => {
  // 13 Dec: two backups stood down after the day's full run had passed, and the preflight called main not green
  const now = new Date('2026-12-13T22:00:00Z');
  const day = [run(9, 'schedule', 'cancelled', '2026-12-13T21:56:46Z'), run(8, 'schedule', 'cancelled', '2026-12-13T07:38:53Z'), run(7, 'schedule', 'success', '2026-12-13T04:43:32Z', 31)];
  const v = verdict(day, { now, dryRun: false });
  assert.deepEqual([v.ok, v.stop], [true, false]);
  assert.equal(v.lines[0], 'Nightly: success at 000000000, 17.3 h old (2 newer runs stood down, skipped): https://github.com/o/r/actions/runs/7');
  // stood down for a run started by hand, listed after the scheduled ones: that run is the day's, red or green
  const hand = [run(9, 'schedule', 'cancelled', '2026-12-13T21:56:46Z'), run(7, 'workflow_dispatch', 'failure', '2026-12-13T20:00:00Z', 40)];
  const red = verdict(hand, { now, dryRun: false });
  assert.equal(red.stop, true);
  assert.match(red.lines[0], /^Nightly: failure .* \(1 newer run stood down, skipped\): \S+\/7$/);
  // stood down for a run that is still going: the last completed full run is judged, by its own age
  const going = [run(9, 'schedule', 'cancelled', '2026-12-13T21:56:46Z'), run(8, 'schedule', '', '2026-12-13T21:40:00Z'), run(6, 'schedule', 'success', '2026-12-12T21:00:00Z', 31)];
  assert.deepEqual(fullRun(going), { run: going[2], skipped: 1, byHand: [] });
});

test('#8017: a run cancelled for any other reason is judged, not skipped, and skipping never lifts the age limit', () => {
  const now = new Date('2026-12-13T22:00:00Z');
  const stops = (runs, line) => { const v = verdict(runs, { now, dryRun: false }); assert.equal(v.stop, true); assert.match(v.lines[0], line); };
  const green = run(6, 'schedule', 'success', '2026-12-12T21:00:00Z', 31);
  // no full run in the 20 hours before it: it was the day's full run, and someone cancelled it
  stops([run(9, 'schedule', 'cancelled', '2026-12-13T19:00:00Z', 46), green], /^Nightly: cancelled .* old: \S+\/9$/);
  // ci.yml counts 20 hours back from its step, not from the run's start: a run that waited past them ran in full
  stops([run(9, 'schedule', 'cancelled', '2026-12-13T16:50:00Z', 46), green], /^Nightly: cancelled .*\/9$/);
  // a run by hand never stands down
  stops([run(9, 'workflow_dispatch', 'cancelled', '2026-12-13T12:00:00Z'), green], /^Nightly: cancelled .*\/9$/);
  // the run before it was cancelled too: no full run that day
  stops([run(9, 'schedule', 'cancelled', '2026-12-13T21:00:00Z'), run(8, 'schedule', 'cancelled', '2026-12-13T20:30:00Z', 46), run(5, 'schedule', 'success', '2026-12-12T20:00:00Z')], /^Nightly: cancelled .*\/9$/);
  // the run it stood down for is over 36 h old
  stops([run(9, 'schedule', 'cancelled', '2026-12-12T21:00:00Z'), run(4, 'schedule', 'success', '2026-12-12T09:00:00Z', 31)], /^Nightly: success .* 37\.0 h old \(1 newer run stood down, skipped\)/);
});

test('#5540: a scheduled run stands down for a green or unfinished full run; after a red one it runs once more, if main moved', () => {
  const now = new Date('2026-12-20T17:27:00Z');
  const why = (...runs) => standDown(runs, { id: 9, sha: 'new', now });
  // 20 Dec: the run of 12:38 was red, main moved, and nothing ran main in full until the next day
  const red = run(7, 'schedule', 'failure', '2026-12-20T12:38:00Z', 46);
  assert.equal(why(red), '');
  assert.match(why({ ...red, headSha: 'new' }), /^run 7 was red at this same commit$/);
  assert.match(why(red, run(8, 'schedule', 'failure', '2026-12-20T16:00:00Z', 46)), /^main had 2 full runs in 20 hours, all red$/);
  assert.match(why(red, run(8, 'workflow_dispatch', 'success', '2026-12-20T16:00:00Z', 46)), /^run 8 on main is today's full run \(success\)$/);
  assert.match(why(run(8, 'schedule', '', '2026-12-20T17:20:00Z')), /still going/);
  // a leg cut off at its time limit ends the run cancelled: red; a run that stood down says nothing
  assert.match(why(red, run(8, 'schedule', 'cancelled', '2026-12-20T14:00:00Z', 46)), /2 full runs/);
  assert.equal(why(red, run(8, 'schedule', 'cancelled', '2026-12-20T17:00:00Z')), '');
  assert.equal(why({ ...run(8, 'schedule', 'cancelled', '2026-12-20T14:00:00Z', 46), headSha: 'new' }), '', 'cut off at this commit: 17 Dec, the next run passed there');
  // none in the window, and a later run never counts
  assert.equal(why(run(7, 'schedule', 'success', '2026-12-19T21:00:00Z', 40), run(10, 'schedule', 'success', '2026-12-20T17:26:00Z')), '');
});

test('#5540: as ci.yml runs it, the script prints why, or nothing', () => {
  const ask = (runs) => execFileSync(process.execPath, [SCRIPT, 'stand-down'], { input: JSON.stringify(runs), encoding: 'utf8', env: { PATH: process.env.PATH, GITHUB_RUN_ID: '9', GITHUB_SHA: 'new' } });
  const start = new Date(Date.now() - 3_600_000).toISOString();
  assert.match(ask([run(7, 'schedule', 'success', start, 40)]), /^run 7 on main is today's full run/);
  assert.equal(ask([run(7, 'schedule', 'failure', start, 46)]), '');
});

test('#8017, #5540: ci.yml asks the stand-down rule here, with the fields it reads', () => {
  const ci = readFileSync(fileURLToPath(new URL('../workflows/ci.yml', import.meta.url)), 'utf8');
  const step = /- name: One full run a day[\s\S]*?(?=\n      (?:- |#))/.exec(ci)?.[0] ?? '';
  assert.match(step, /if: github\.event_name == 'schedule'/);
  assert.match(step, /set -o pipefail/);
  assert.match(step, /for event in schedule workflow_dispatch; do/);
  assert.equal(/--json (\S+)/.exec(step)[1], FIELDS);
  assert.match(step, /\| jq -s add \| node \.github\/scripts\/release-nightly\.mjs stand-down\)/);
});

test('release-v2.yml\'s preflight pipes main\'s scheduled and hand-started ci runs into it, with pipefail; release.yml passes the reason', () => {
  const v2 = readFileSync(fileURLToPath(new URL('../workflows/release-v2.yml', import.meta.url)), 'utf8');
  const preflight = /^  preflight:[\s\S]*?(?=^  \S)/m.exec(v2)?.[0] ?? '';
  const nightly = /- name: The nightly[\s\S]*?(?=\n      - )/.exec(preflight)?.[0] ?? '';
  assert.ok(preflight.indexOf('- name: The nightly') < preflight.indexOf('- id: refs'), 'the first step after checkout: its line leads the summary');
  assert.match(nightly, /set -o pipefail/);
  assert.match(nightly, /for event in schedule workflow_dispatch; do\n\s*gh run list -R "\$GITHUB_REPOSITORY" --workflow ci\.yml --event "\$event" --branch main --limit 30 --json \S+ \|\| exit 1\n\s*done \| jq -s add \| node \.github\/scripts\/release-nightly\.mjs/);
  assert.equal(/--json (\S+)/.exec(nightly)[1], FIELDS);
  assert.match(nightly, /DRY_RUN: \$\{\{ inputs\.dry_run \}\}/);
  assert.match(nightly, /NIGHTLY_RED_REASON: \$\{\{ inputs\.nightly_red_reason \}\}/);
  assert.equal((v2.match(/^      nightly_red_reason:/gm) ?? []).length, 2, 'an input of both the call and the dispatch');
  const release = readFileSync(fileURLToPath(new URL('../workflows/release.yml', import.meta.url)), 'utf8');
  assert.match(release, /^      nightly_red_reason:/m);
  assert.equal((release.match(/^      nightly_red_reason: \$\{\{ inputs\.nightly_red_reason \}\}$/gm) ?? []).length, 2, 'passed to both calls');
});

// The night of 0.201: the fallback cancelled by hand for a run on the release commit, the green one before it.
const night = (newest = '') => [
  { ...runAt('success', '2026-12-08T03:40:00Z')[0], databaseId: 5 },
  { ...runAt('cancelled', '2026-12-08T05:10:00Z')[0], databaseId: 6, event: 'workflow_dispatch' },
  { ...runAt(newest, '2026-12-08T06:05:00Z')[0], databaseId: 7, event: 'workflow_dispatch', status: newest ? 'completed' : 'in_progress' },
];
const HAND = [{ name: 'web', conclusion: 'success' }, { name: 'memory-flat', conclusion: 'cancelled', notes: ['The run was canceled by @someone.', 'The operation was canceled.'] }, { name: SUM_JOB, conclusion: 'failure' }];

test('#11358: a run cancelled by hand with nothing red in it is told from one that was red or cut off', () => {
  assert.equal(stoppedByHand(HAND), true);
  assert.equal(stoppedByHand([...HAND, { name: 'web', conclusion: 'failure' }]), false, 'a job of it was red');
  assert.equal(stoppedByHand([...HAND, { name: 'facts', conclusion: 'cancelled', notes: ['The job has exceeded the maximum execution time of 45m0s', 'The operation was canceled.'] }]), false, 'a leg of it was cut off');
  assert.equal(stoppedByHand([{ name: 'web', conclusion: 'cancelled', notes: [] }]), false, 'nobody is named');
  assert.equal(stoppedByHand([{ name: 'web', conclusion: 'success' }]), false);
});

/** GitHub's answers for a run's jobs, their annotations and logs; a job without `log` never started. */
const github = (jobs) => async (path) => {
  const json = (x) => new Response(JSON.stringify(x)), [, id] = /(?:check-runs|jobs)\/(\d+)\//.exec(path) ?? [];
  if (/^actions\/runs\/6\/jobs\?/.test(path)) {
    const page = Number(/&page=(\d+)/.exec(path)[1]), all = jobs.filter((j) => path.includes('filter=all') || !j.old);
    return json({ jobs: all.slice((page - 1) * 100, page * 100).map(({ name, conclusion }) => ({ id: jobs.findIndex((j) => j.name === name && j.conclusion === conclusion), name, conclusion })) });
  }
  const j = jobs[id];
  if (path.startsWith('check-runs/')) return json((j.notes ?? []).map((message) => ({ message })));
  return j.log === undefined ? new Response('no log', { status: j.status ?? 404 }) : new Response(j.log);
};
const by = ['The run was canceled by @someone.'], ok = '2026-12-27T06:05:00.0Z test a_walk ... ok\n';

test('#11358: a red that a cancel or a second attempt would hide is still judged', async () => {
  const asked = (jobs) => handStoppedAt({ databaseId: 6 }, github(jobs));
  const cut = { name: 'facts', conclusion: 'cancelled', notes: by, log: ok }, waits = { name: 'memory', conclusion: 'cancelled', notes: by };
  const sum = { name: SUM_JOB, conclusion: 'failure' };
  assert.equal(await asked([cut, waits, sum]), true, 'nothing red, and one job never started');
  assert.equal(await asked([{ name: 'packages', conclusion: 'failure', old: true }, { name: 'packages', conclusion: 'cancelled', notes: by, log: ok }, sum]), false, 'red in its first attempt');
  assert.equal(await asked([{ ...cut, log: `${ok}2026-12-27T06:06:00.0Z test a_door ... FAILED\n` }, sum]), false, 'a test had failed before the cancel');
  assert.equal(await asked([...Array.from({ length: 100 }, (_, i) => ({ name: `j${i}`, conclusion: 'success' })), cut, { name: 'web', conclusion: 'failure' }]), false, 'red on the second page');
  assert.equal(await asked([{ ...cut, log: undefined, status: 500 }]), false, 'a log that could not be read');
});

test('#11358: a scheduled run cancelled by hand is judged', () => {
  const runs = night().map((r) => (r.databaseId === 6 ? { ...r, event: 'schedule', createdAt: '2026-12-09T00:00:00Z', updatedAt: '2026-12-09T00:10:00Z' } : r));
  assert.equal(fullRun(runs, () => true).run.databaseId, 6);
});

test('#11358: it is passed over only while a newer run is going, and the older one is judged', () => {
  const now = new Date(NOW), judge = (runs, by) => verdict(runs, { now, dryRun: false, handStopped: () => by });
  const passed = judge(night(), true);
  assert.equal(passed.stop, false);
  assert.match(passed.lines[0], /^Nightly: success .* \(cancelled by hand, passed over while a newer run is going: 6\)/);
  assert.equal(judge(night(), false).stop, true, 'red or cut off: judged, as before');
  assert.equal(judge(night().slice(0, 2), true).stop, true, 'no newer run: judged, as before');
  assert.equal(judge(night('failure'), true).run.databaseId, 7, 'the newer one is over: it is the one judged');
  assert.equal(judge([{ ...night()[0], conclusion: 'failure' }, ...night().slice(1)], true).stop, true, 'the older one was red');
});

test('#11358: the second part of a release judges the run the first part read, and its age', () => {
  const dir = mkdtempSync(join(tmpdir(), 'release-nightly-')), out = join(dir, 'out');
  writeFileSync(out, '');
  step([night()[0]], { DRY_RUN: 'false', GITHUB_OUTPUT: out });
  const read = /^nightly=(.*)\n$/.exec(readFileSync(out, 'utf8'))[1];
  rmSync(dir, { recursive: true });
  const second = step(night('failure'), { DRY_RUN: 'false', NIGHTLY_READ: read });
  assert.equal(second.status, 0);
  assert.match(second.stdout, /^Nightly: success at 1dea6f56d, 10\.3 h old \(as this release read it at its start\)/m);
  assert.equal(step([], { DRY_RUN: 'false', NIGHTLY_READ: read, NOW: '2026-12-09T15:41:00Z' }).status, 1, 'over 36 h old by then');
  const red = JSON.stringify({ ...JSON.parse(read), conclusion: 'failure' });
  assert.equal(step([], { DRY_RUN: 'false', NIGHTLY_READ: red }).status, 1);
  assert.equal(step([], { DRY_RUN: 'false', NIGHTLY_READ: red, NIGHTLY_RED_REASON: 'why' }).status, 0);
});

test('#11358: the step asks GitHub for the jobs of the cancelled run, and judges it when they can\'t be read', () => {
  // GitHub's answers in place of the script's fetch, given to it with node's --import.
  const at = (answer) => step(night(), { DRY_RUN: 'false', GITHUB_REPOSITORY: 'o/r', GITHUB_API_URL: 'https://github.test',
    NODE_OPTIONS: `--import=data:text/javascript,${encodeURIComponent(`globalThis.fetch = async (url) => { const u = String(url); ${answer} };`)}` });
  const jobs = JSON.stringify({ jobs: HAND.map((j, i) => ({ id: i + 1, name: j.name, conclusion: j.conclusion })) });
  const ok = at(`if (u.startsWith('https://github.test/repos/o/r/actions/runs/6/jobs?filter=all')) return new Response(${JSON.stringify(jobs)});
    if (u.endsWith('/check-runs/2/annotations')) return new Response('[{"message":"The run was canceled by @someone."}]');
    if (u.endsWith('/actions/jobs/2/logs')) return new Response('', { status: 404 }); throw new Error('asked ' + u);`);
  assert.equal(ok.status, 0, ok.stdout);
  assert.match(ok.stdout, /passed over while a newer run is going: 6/);
  const none = at(`return new Response('', { status: 500 });`);
  assert.equal(none.status, 1);
  assert.match(none.stdout, /^The jobs of the cancelled run 6 could not be read, so it is judged/m);
});

test('#11358: release.yml hands the first part\'s run to the second', () => {
  const at = (f) => readFileSync(fileURLToPath(new URL(`../workflows/${f}`, import.meta.url)), 'utf8');
  const v2 = at('release-v2.yml'), move = /^  v2-move:[\s\S]*?(?=^  \S)/m.exec(at('release.yml'))[0];
  assert.match(v2, /^      nightly: \$\{\{ steps\.nightly\.outputs\.nightly \}\}$/m);
  assert.match(v2, /value: '\$\{\{ jobs\.preflight\.outputs\.nightly \}\}'/);
  assert.match(v2, /NIGHTLY_READ: \$\{\{ inputs\.nightly_read \}\}/);
  assert.match(move, /needs: \[preflight, v2\]/);
  assert.match(move, /^      nightly_read: \$\{\{ needs\.v2\.outputs\.nightly \}\}$/m);
});

test('the script runs as the step runs it, from a pipe', () => {
  const out = execFileSync('bash', ['-c', `set -o pipefail; echo '${JSON.stringify(runAt('success'))}' | node "${SCRIPT}"`], { encoding: 'utf8', env: { ...process.env, NOW, GITHUB_STEP_SUMMARY: '' } });
  assert.match(out, /^Nightly: success/);
});
