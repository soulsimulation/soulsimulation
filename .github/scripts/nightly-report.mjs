#!/usr/bin/env node
// A red full run of ci.yml (the daily run on main, or a manual run with no `pr`) posts one comment on the issue titled
// "Nightly battery", creating it the first time: the run, its head, and each failed job with the tests that failed in
// it (cargo's `test … FAILED`, node's `not ok` and `✖`), read from the job's log. A green run posts nothing (#5536).
// What main's last red comment did not name comes first, then what it named too, one line each (#5540).
// GitHub ends a job at its time limit as `cancelled`, so a cancelled job is named too (#9136).
// The daily run on main, red or green, also keeps one comment on that issue up to date (#6503): every bay build of the
// night in one table, whichever job ran it, and for how many nights in a row all of them passed.
// About 3 + one per failed job REST calls a night. Reads GH_TOKEN, GITHUB_REPOSITORY, GITHUB_RUN_ID, GITHUB_SHA,
// GITHUB_REF_NAME; uses fetch, not the gh CLI, as ci-scope.mjs does on the light runners.
import { pathToFileURL } from 'node:url';

export const TITLE = 'Nightly battery';
const MAX_TESTS = 20;
const CUT_OFF = ' (cut off before it ended: its time limit, or a cancel)';

/** The jobs a run's comment names: every one that failed, passed its time limit or was cut off, but ci-ok, which fails
 * whenever another does and names no test. None when `scope` was cancelled: a scheduled run that stood down (ci.yml). */
export function redJobs(jobs) {
  if (jobs.some(j => j.name === 'scope' && j.conclusion === 'cancelled')) return [];
  return jobs.filter(j => j.name !== 'ci-ok' && ['failure', 'timed_out', 'cancelled'].includes(j.conclusion));
}

/** The failing tests a job log names, in order, once each. */
export function failedTests(log) {
  const seen = new Set();
  for (const raw of log.split('\n')) {
    // The runner's timestamp, colours, and pnpm's `<package> test: ` prefix go first.
    const line = raw.replace(/^\S+Z /, '').replace(/\x1b\[[0-9;]*m/g, '').replace(/^\S+ test: /, '').trimEnd();
    const m = line.match(/^test (\S+) \.\.\. FAILED$/) || line.match(/^\s*not ok \d+ - (.+?)(?: # .*)?$/) ||
      line.match(/^\s*✖ (.+?) \(\d[\d.]*m?s\)$/);
    if (m) seen.add(m[1].replace(/\\#/g, '#').trim());
  }
  return [...seen];
}

/** The table a job log carries (`nightly row: | ... |`, ci.sh nightly_rows), as Markdown lines. */
export const rowsIn = log => log.split('\n').map(l => l.match(/nightly row: (\|.*\|)\s*$/)?.[1]).filter(Boolean);

const KEYS = /<!-- failed: (\[.*\]) -->/;

/** What failed, one row a failing test: { key, line }. A test is one failure whichever job ran it (the facts legs share
 * their tests out by position); a job with no test named is its own. */
export function failures(jobs) {
  return jobs.flatMap(j => j.tests.length
    ? j.tests.map(t => ({ key: t, job: j.name, line: `- [${j.name}](${j.url}): \`${t}\`` }))
    : [{ key: `job ${j.name}`, job: j.name, line: `- [${j.name}](${j.url}): no test named in the log (a step failed; open the job)` }]);
}

/** Main's last red comment among the issue's `comments` (oldest first): { url, keys }, or null. Only this workflow's own
 * comments count. One from before the hidden list has its keys read from its lines. */
export function lastRed(comments) {
  const c = comments.filter(c => c.user?.login === 'github-actions[bot]' && /^\*\*Red\*\* .* on `main` at /.test(c.body)).at(-1);
  if (!c) return null;
  const kept = KEYS.exec(c.body);
  const keys = kept ? JSON.parse(kept[1]) : [...c.body.matchAll(/^- \[(.+?)\]\(\S+?\): (.*)$/gm)].flatMap(([, job, rest]) =>
    rest.startsWith('`') ? [...rest.matchAll(/`([^`]+)`/g)].map(m => m[1]) : [`job ${job}`]);
  return { url: c.html_url, keys: new Set(keys) };
}

/** Rows as lines, at most MAX_TESTS a job. */
function listed(rows) {
  const seen = new Map();
  for (const r of rows) seen.set(r.job, [...(seen.get(r.job) ?? []), r.line]);
  return [...seen].flatMap(([job, lines]) => lines.length > MAX_TESTS ? [...lines.slice(0, MAX_TESTS), `- ${job}: and ${lines.length - MAX_TESTS} more`] : lines);
}

/** The comment for a red run: `jobs` is [{ name, url, tests, rows }], `last` is [lastRed]'s answer. */
export function body({ runUrl, sha, ref, event, jobs, last = null }) {
  const rows = failures(jobs), fresh = rows.filter(r => !last?.keys.has(r.key)), old = rows.filter(r => last?.keys.has(r.key));
  const lines = [`**Red** ${event} run of \`ci\` on \`${ref}\` at ${sha.slice(0, 9)}: ${runUrl}`, ''];
  if (last) lines.push(`**New since [main's last red run](${last.url}):**${fresh.length ? '' : ' nothing'}`, '');
  lines.push(...listed(fresh));
  if (old.length) lines.push(...(fresh.length ? [''] : []), '**Failed in that run too:**', '', ...listed(old));
  for (const j of jobs) if (j.rows?.length) lines.push('', `${j.name}:`, '', ...j.rows);
  lines.push('', 'A red nightly run gets a fix the same day (AGENTS.md, Checks).');
  lines.push(`<!-- failed: ${JSON.stringify([...new Set(rows.map(r => r.key))]).replaceAll('>', '\\u003e')} -->`);
  return lines.join('\n');
}

/** The jobs that build bays, and how each one's row reads in the one table: a member row is `build | plan | places |
 * joints | leaves | longest stop | loose ticks | time | result` (v2 ci.sh), a client row `plan | run | places | joints |
 * leaves | time | errors | refusals | result` (tools/playtest/rack-bay/nightly.mjs). */
const BUILDS = {
  'v2-worldd-nightly': ([build, , places, joints, leaves, , , time, result]) => [build, 'the engine alone', places, joints, leaves, time, result],
  'client-builds': ([plan, run, places, joints, leaves, time, , , result]) => [`${plan.replace(/^mars:/, '')}, run ${run}`, 'four real clients', places, joints, leaves, time, result],
};
const NIGHTS = /<!-- bay nights: (\[.*\]) -->/, KEPT = 14;
// A result's own words may hold a bar: they stay one cell.
const cells = row => { const c = row.split(/(?<!\\)\|/).slice(1, -1).map(c => c.trim()); return [...c.slice(0, 8), c.slice(8).join(' \\| ')]; };

/** The night's bay builds of `jobs` [{ name, rows }] as rows of the one table. A job of [BUILDS] that is missing or said no
 * row is a failed row: a night with builds unseen is not a clean one. */
export function builds(jobs) {
  return Object.entries(BUILDS).flatMap(([name, read]) => {
    const rows = (jobs.find(j => j.name === name)?.rows ?? []).map(cells).filter(c => c[8] && !/^(build|plan)$/.test(c[0]) && !/^-+$/.test(c[0]));
    return rows.some(c => !/NOT PROVED/.test(c[8])) ? rows.map(read) : [...rows.map(read), [name, '-', '-', '-', '-', '-', 'FAIL: the job said no row of a build that ran']];
  });
}

/** What a night came to. A build set aside as a known gap is not proved, so its night is not clean. A gap named for an
 * issue (`gap <n> ...`: no build, such as taking a part down) is listed and not counted. */
export function night({ rows, run, url, sha, date }) {
  const counted = rows.filter(r => !/^gap \d/.test(r[0]));
  const passed = counted.filter(r => r[6] === 'pass').length, gaps = counted.filter(r => /NOT PROVED/.test(r[6])).length;
  return { run: String(run), url, sha: sha.slice(0, 9), date, passed, gaps, failed: counted.length - passed - gaps };
}
const clean = n => n.passed > 0 && !n.failed && !n.gaps;

/** The kept comment: `old` is its text as it is (or null), `now` the night [night] gives, `rows` its builds. A run told
 * twice (tried again) is one night. */
export function nightsBody({ old, now, rows }) {
  const kept = NIGHTS.exec(old ?? '');
  const all = [now, ...(kept ? JSON.parse(kept[1]) : []).filter(n => n.run !== now.run)].slice(0, KEPT);
  const broken = all.findIndex(n => !clean(n)), row = broken < 0 ? all.length : broken;
  return [`**Bay builds, night by night.** Clean nights in a row: **${row}${row === KEPT ? ' or more' : ''}**. A night is clean when every build passed and none is set aside as a known gap.`, '',
    '| night | main at | passed | failed | known gaps | clean |', '|---|---|---|---|---|---|',
    ...all.map(n => `| [${n.date}](${n.url}) | ${n.sha} | ${n.passed} | ${n.failed} | ${n.gaps} | ${clean(n) ? 'yes' : 'no'} |`), '',
    `The builds of ${now.date}:`, '', '| build | by | places | joints | leaves | time | result |', '|---|---|---|---|---|---|---|',
    ...rows.map(r => `| ${r.join(' | ')} |`), '',
    `<!-- bay nights: ${JSON.stringify(all).replaceAll('>', '\\u003e')} -->`].join('\n');
}

async function main() {
  const api = process.env.GITHUB_API_URL || 'https://api.github.com', repo = process.env.GITHUB_REPOSITORY;
  const headers = { authorization: `Bearer ${process.env.GH_TOKEN}`, accept: 'application/vnd.github+json' };
  const call = async (path, init = {}) => {
    const r = await fetch(path.startsWith('http') ? path : `${api}${path}`, { ...init, headers: { ...headers, ...init.headers }, signal: AbortSignal.timeout(30_000) });
    if (!r.ok) throw new Error(`${init.method || 'GET'} ${path}: ${r.status} ${await r.text()}`);
    return r;
  };
  const run = process.env.GITHUB_RUN_ID;
  const { jobs } = await (await call(`/repos/${repo}/actions/runs/${run}/jobs?per_page=100`)).json();
  const stoodDown = jobs.some(j => j.name === 'scope' && j.conclusion === 'cancelled');
  if (process.env.GITHUB_EVENT_NAME === 'schedule' && process.env.GITHUB_REF_NAME === 'main' && !stoodDown) {
    // The nights' comment never keeps the red run's comment from being posted.
    try { await keepNights({ call, repo, run, jobs }); } catch (e) { console.log(`nightly-report: the bay nights were not kept: ${e.message}`); process.exitCode = 1; }
  }
  const red = redJobs(jobs);
  if (!red.length) { console.log('nightly-report: no failed job; no red comment'); return; }
  const named = [];
  for (const j of red) {
    let tests = [], rows = [];
    try { const log = await (await call(`/repos/${repo}/actions/jobs/${j.id}/logs`)).text(); tests = failedTests(log); rows = rowsIn(log); } catch (e) { console.log(`nightly-report: ${j.name}: no log (${e.message})`); }
    named.push({ name: j.name + (j.conclusion === 'failure' ? '' : CUT_OFF), url: j.html_url, tests, rows });
  }
  const q = encodeURIComponent(`repo:${repo} is:issue is:open in:title "${TITLE}"`);
  const found = (await (await call(`/search/issues?q=${q}&per_page=20`)).json()).items.find(i => i.title === TITLE);
  const month = new Date(Date.now() - 30 * 86_400_000).toISOString();
  const last = found && lastRed(await (await call(`/repos/${repo}/issues/${found.number}/comments?per_page=100&since=${month}`)).json());
  const text = body({ last, runUrl: `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${repo}/actions/runs/${run}`, sha: process.env.GITHUB_SHA, ref: process.env.GITHUB_REF_NAME, event: process.env.GITHUB_EVENT_NAME, jobs: named });
  const post = (path, data) => call(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(data) });
  if (found) {
    const c = await (await post(`/repos/${repo}/issues/${found.number}/comments`, { body: text })).json();
    console.log(`nightly-report: ${red.length} failed job(s) posted: ${c.html_url}`);
  } else {
    const i = await (await post(`/repos/${repo}/issues`, { title: TITLE, body: `Each red full run of \`ci\` (the daily run on main, a manual run with no \`pr\`) comments here, naming its failed jobs and tests (.github/scripts/nightly-report.mjs, #5536).\n\n${text}` })).json();
    console.log(`nightly-report: ${red.length} failed job(s); opened ${i.html_url}`);
  }
}

async function keepNights({ call, repo, run, jobs }) {
  const said = [];
  for (const j of jobs.filter(j => BUILDS[j.name])) said.push({ name: j.name, rows: rowsIn(await (await call(`/repos/${repo}/actions/jobs/${j.id}/logs`)).text()) });
  const rows = builds(said), url = `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${repo}/actions/runs/${run}`;
  const q = encodeURIComponent(`repo:${repo} is:issue is:open in:title "${TITLE}"`);
  const found = (await (await call(`/search/issues?q=${q}&per_page=20`)).json()).items.find(i => i.title === TITLE);
  if (!found) { console.log('nightly-report: no issue to keep the bay nights on'); return; }
  const month = new Date(Date.now() - 30 * 86_400_000).toISOString();
  const comments = await (await call(`/repos/${repo}/issues/${found.number}/comments?per_page=100&since=${month}`)).json();
  const old = comments.filter(c => c.user?.login === 'github-actions[bot]' && NIGHTS.test(c.body)).at(-1);
  const now = night({ rows, run, url, sha: process.env.GITHUB_SHA, date: new Date().toISOString().slice(0, 10) });
  const c = await (await call(old ? `/repos/${repo}/issues/comments/${old.id}` : `/repos/${repo}/issues/${found.number}/comments`,
    { method: old ? 'PATCH' : 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ body: nightsBody({ old: old?.body, now, rows }) }) })).json();
  console.log(`nightly-report: the bay nights: ${c.html_url}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) await main();
