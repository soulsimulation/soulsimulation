#!/usr/bin/env node
// A red full run of ci.yml (the daily run on main, or a manual run with no `pr`) posts one comment on the issue titled
// "Nightly battery", creating it the first time: the run, its head, and each failed job with the tests that failed in
// it (cargo's `test … FAILED`, node's `not ok` and `✖`), read from the job's log. A green run posts nothing (#5536).
// What main's last red comment did not name comes first, then what it named too, one line each (#5540).
// GitHub ends a job at its time limit as `cancelled`, so a cancelled job is named too (#9136).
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
  const red = redJobs(jobs);
  if (!red.length) { console.log('nightly-report: no failed job; nothing posted'); return; }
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

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) await main();
