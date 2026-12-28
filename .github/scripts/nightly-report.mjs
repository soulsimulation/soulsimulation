#!/usr/bin/env node
// A red full run of ci.yml (the daily run on main, or a manual run with no `pr`) posts one comment on the issue titled
// "Nightly battery", creating it the first time: the run, its head, and each failed job with the tests that failed in
// it (cargo's `test … FAILED`, node's `not ok` and `✖`), read from the job's log. A green run posts nothing (#5536).
// What main's last red comment did not name comes first, then what it named too, one line each (#5540).
// GitHub ends a job at its time limit as `cancelled`, so such a job is named too (#9136); the job's annotation tells it
// from one a cancel stopped, which proves nothing: that one is under "No result", never a failure nor new (#5540). A run
// where nothing failed and some jobs were stopped says "No result" (posted for the daily run only); one that stood down says so on its own page.
// The daily run on main, red or green, also keeps one comment on that issue up to date (#6503): every bay build of the
// night in one table, whichever job ran it, and for how many nights in a row all of them passed.
// About 3 + one per failed job REST calls a night. Reads GH_TOKEN, GITHUB_REPOSITORY, GITHUB_RUN_ID, GITHUB_SHA,
// GITHUB_REF_NAME; uses fetch, not the gh CLI, as ci-scope.mjs does on the light runners.
import { appendFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export const TITLE = 'Nightly battery';
const MAX_TESTS = 20;
const TIME_LIMIT = ' (stopped at its time limit)';

/** The jobs to read: every one that failed, passed its time limit or was cut off, but ci-ok, which fails whenever another
 * does and names no test. */
export function redJobs(jobs) {
  return jobs.filter(j => j.name !== 'ci-ok' && ['failure', 'timed_out', 'cancelled'].includes(j.conclusion));
}

/** Whether GitHub stopped a job at its time limit, from the job's annotations (`messages`). */
export const atLimit = messages => messages.some(m => /exceeded the maximum execution time/.test(m));

/** Why a scheduled run stood down, as its scope job's log says (ci.yml, "One full run a day"), or ''. */
export const stoodDown = log => log.match(/^(?:\S+Z )?(.+); this scheduled run stands down\r?$/m)?.[1] ?? '';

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
export const rowsIn = (log, keepIncomplete = false) => log.split('\n').flatMap(line => {
  const match = line.match(/nightly row: (\|.*\|)\s*$/);
  if (match) return [match[1]];
  // A broken marker still invalidates the night. Don't copy arbitrary log text into the report.
  return keepIncomplete && line.includes('nightly row:') ? [''] : [];
});

const KEYS = /<!-- failed: (\[.*\]) -->/;

/** What failed, one row a failing test: { key, line }. A test is one failure whichever job ran it (the facts legs share
 * their tests out by position); a job with no test named is its own. */
export function failures(jobs) {
  return jobs.flatMap(j => j.tests.length
    ? j.tests.map(t => ({ key: t, job: j.name, line: `- [${j.name}](${j.url}): \`${t}\`` }))
    : [{ key: `job ${j.name.replace(TIME_LIMIT, '')}`, job: j.name, line: `- [${j.name}](${j.url}): no test named in the log (a step failed; open the job)` }]);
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

/** The comment for a red run: `jobs` is [{ name, url, tests, rows }], `last` is [lastRed]'s answer, `cut` is [{ name, url }],
 * the jobs a cancel stopped. With no job in `jobs` the run is no result: [lastRed] never reads that comment. */
export function body({ runUrl, sha, ref, event, jobs, cut = [], last = null }) {
  const stopped = cut.length ? [`**No result** (a cancel stopped ${cut.length === 1 ? 'this job' : `these ${cut.length} jobs`}): ${cut.map(j => `[${j.name}](${j.url})`).join(', ')}`] : [];
  if (!jobs.length) return [`**No result**: ${event} run of \`ci\` on \`${ref}\` at ${sha.slice(0, 9)} was cancelled: ${runUrl}`, '', ...stopped].join('\n');
  const rows = failures(jobs), fresh = rows.filter(r => !last?.keys.has(r.key)), old = rows.filter(r => last?.keys.has(r.key));
  const lines = [`**Red** ${event} run of \`ci\` on \`${ref}\` at ${sha.slice(0, 9)}: ${runUrl}`, ''];
  if (last) lines.push(`**New since [main's last red run](${last.url}):**${fresh.length ? '' : ' nothing'}`, '');
  lines.push(...listed(fresh));
  if (old.length) lines.push(...(fresh.length ? [''] : []), '**Failed in that run too:**', '', ...listed(old));
  if (stopped.length) lines.push('', ...stopped);
  for (const j of jobs) if (j.rows?.length) lines.push('', `${j.name}:`, '', ...j.rows);
  lines.push('', 'A red nightly run gets a fix the same day (AGENTS.md, Checks).');
  lines.push(`<!-- failed: ${JSON.stringify([...new Set(rows.map(r => r.key))]).replaceAll('>', '\\u003e')} -->`);
  return lines.join('\n');
}

// The nightly reporter checks out only .github/scripts. Keep this checklist in sync with
// member_variants.rs and ci.yml's client-builds. A skipped case uses its test name in gap_rows.
const ENGINE = 'v2-worldd-nightly', CLIENT = 'client-builds';
const BAY = 'mars:deck_single', SHADE = 'mars:shade_site';
const expected = {
  [ENGINE]: {
    [BAY]: ['join order', 'fourth a minute late', 'join from 15 m', 'stock from the plan', 'stock 0.3 m off',
      'one leaves, a fifth joins', 'bystander', 'a stranger by the way', 'stock 0.2 m off',
      'stock 0.2 m off, a quarter round', 'stock 0.2 m off, half round', 'stock 0.2 m off, three quarters round',
      'stock 0.3 m off, half round', 'bay turned by 37 degrees', 'somebody walks into the way', 'somebody just beyond the place',
      'onlookers', 'two inside', 'two at one end', 'two at the other end', 'two at the side'],
    [SHADE]: ['the shade', 'the shade, its cloth behind it', 'the shade, stock from the plan',
      'shade turned by 37 degrees', 'the shade, one leaves, a fifth joins', 'the shade, somebody in the way',
      'onlookers, the shade', 'two inside the shade'],
  },
  [CLIENT]: { [BAY]: ['1', '2', '3', '4', '5'], [SHADE]: ['1'] },
};
const gaps = new Map([
  ['variant 4 the stock is laid out from the plan', 'stock from the plan'],
  ['variant 11 somebody walks into a crews way for a minute', 'somebody walks into the way'],
  ['variant 12 somebody stands just beyond a crews place for a minute', 'somebody just beyond the place'],
  ['variant 12 two stand inside the plan for two minutes', 'two inside'],
  ['variant shade somebody walks into a rails way for a minute', 'the shade, somebody in the way'],
  ['variant 12 two stand by the other end of the plan for two minutes', 'two at the other end'],
  ['variant 12 two stand at the side of the plan for two minutes', 'two at the side'],
]);
const required = Object.values(expected).flatMap(plans => Object.values(plans).flat()).length;
const NIGHTS = /<!-- bay nights: (\[.*\]) -->/, KEPT = 14;
const jobCheck = 'job check';
const teardown = ([name, by]) => by === 'the engine alone' && /^gap 5453\b/.test(name);
// A result's own words may hold a bar: they stay one cell.
const cells = row => { const c = row.split(/(?<!\\)\|/).slice(1, -1).map(c => c.trim()); return [...c.slice(0, 8), c.slice(8).join(' \\| ')]; };

/** Show every build, including known gaps. A successful job must account for each expected case exactly once. */
export function builds(jobs) {
  return Object.entries(expected).flatMap(([name, plans]) => {
    const matching = jobs.filter(j => j.name === name);
    const [job] = matching;
    const rows = [], engine = name === ENGINE;
    const missing = new Set(Object.entries(plans).flatMap(([plan, cases]) => cases.map(c => engine ? c : plan + ' ' + c)));
    const fail = why => rows.push([name, jobCheck, '-', '-', '-', '-', '-', '-', 'FAIL: ' + why]);
    if (matching.length > 1) fail('duplicate job');
    let sawTeardown = false;
    for (const line of job?.rows ?? []) {
      const row = cells(line);
      const [first, second, places, joints, leaves, wait, ticks, time, result] = row;
      if (row.length === 9 && (row.every(c => /^-+$/.test(c)) ||
          (first === (engine ? 'build' : 'plan') && result === 'result'))) continue;
      if (row.length !== 9 || row.some(c => !c)) { fail('incomplete row'); continue; }
      const seconds = /^\d+(?:\.\d+)? s$/;
      // rack-bay/nightly.mjs emits zero or a list of code/count pairs. Pass requires zero client errors.
      const measured = engine ? /^\d+$/.test(ticks) && seconds.test(time) :
        ticks === '0' && (time === '0' || time.split(', ').every(pair => /^[\w.:-]+ \d+$/.test(pair)));
      if (result === 'pass' && (![places, joints, leaves].every(n => (engine ? /^\d+\/\d+$/ : /^\d+$/).test(n)) ||
          !seconds.test(wait) || !measured)) {
        fail('missing measurements for ' + first);
        continue;
      }
      const gap = engine && /NOT PROVED/.test(result);
      const plan = engine ? second : first, which = engine ? first : second;
      let key = gaps.get(first);
      if (!gap) {
        key = engine ? which : plan + ' ' + which;
        if (!Object.hasOwn(plans, plan) || !plans[plan].includes(which)) key = null;
      }
      if (engine && /^gap 5453\b/.test(first)) {
        if (sawTeardown) fail('duplicate take-down');
        sawTeardown = true;
      } else if (!key || !missing.delete(key)) {
        fail((key ? 'duplicate build ' + key : 'unexpected build ' + first + ', ' + second) + ' (' + result + ')');
        continue;
      }
      // Only engine logs have wait and stock counts. Client time occupies column six.
      rows.push(engine
        ? [first, 'the engine alone', places, joints, leaves, wait, ticks, time, result]
        : [`${plan.replace(/^mars:/, '')}, run ${second}`, 'four real clients', places, joints, leaves, '-', '-', row[5], result]);
    }
    if (job?.conclusion !== 'success') fail(job?.conclusion ?? 'no completed job');
    if (missing.size) fail('missing ' + [...missing].join(', '));
    return rows;
  });
}

/** Taking down a beam is tracked separately from building a bay. */
export function night({ rows, run, url, sha, date, attempt = 1, created }) {
  // A failed job can also have a truncated log. Keep both explanations and
  // name that job once, without inventing builds for either diagnostic.
  const problems = [...new Set(rows.filter(r => r[1] === jobCheck).map(r => r[0]))];
  const counted = rows.filter(r => r[1] !== jobCheck && !teardown(r));
  const passed = counted.filter(r => r.at(-1) === 'pass').length, gaps = counted.filter(r => /NOT PROVED/.test(r.at(-1))).length;
  return { run: String(run), attempt: Number(attempt), created, url, sha: sha.slice(0, 9), date, passed, gaps, problems, failed: counted.length - passed - gaps, checked: true };
}
const clean = n => n.checked && n.passed === required && !n.problems?.length && !n.failed && !n.gaps;
const order = (a, b) => b.date.localeCompare(a.date) ||
  (a.created && b.created && b.created.localeCompare(a.created)) ||
  Number(b.run) - Number(a.run) || (b.attempt ?? 1) - (a.attempt ?? 1);

function table(now, rows) {
  const lines = [`The builds of ${now.date} (run ${now.run}, attempt ${now.attempt}):`, '',
    '| build | by | places | joints | leaves | longest unexplained stop | ticks with a body over loose stock | world time | result |',
    '|---|---|---|---|---|---|---|---|---|'];
  for (const r of rows) {
    const line = `| ${r.map(c => c.length > 400 ? c.slice(0, 399) + '…' : c).join(' | ')} |`;
    if (lines.join('\n').length + line.length > 30000) { lines.push('', 'See the run for the remaining rows. All rows count above.'); break; }
    lines.push(line);
  }
  return lines.join('\n');
}

/** The run's creation time orders the scheduled runs of one UTC date, with run IDs for ties and old records. Keep at most four runs per date, latest retry of each.
 * Old counts have no job-completeness evidence. Keep them visible without extending a streak. */
export function nightsBody({ old, now, rows }) {
  const kept = NIGHTS.exec(old ?? '');
  const dates = new Map(), seen = new Set();
  for (const n of [now, ...(kept ? JSON.parse(kept[1]) : [])].sort(order)) {
    if (seen.has(n.run)) continue;
    seen.add(n.run);
    if (!dates.has(n.date)) {
      if (dates.size === KEPT) break;
      dates.set(n.date, []);
    }
    if (dates.get(n.date).length < 4) dates.get(n.date).push(n);
  }
  const nights = [...dates.values()], latest = nights[0][0];
  let streak = 0;
  for (const [n] of nights) {
    if (!clean(n) || Date.parse(latest.date) - Date.parse(n.date) !== streak * 86400000) break;
    streak++;
  }
  const link = n => `[${n.run}](${n.url})${n.attempt > 1 ? ' attempt ' + n.attempt : ''} at ${n.sha}`;
  const verdict = n => clean(n) ? 'yes' : (n.checked || n.failed || n.gaps ? 'no' : 'unverified');
  // Earlier reports mixed failing builds and job diagnostics in one total.
  const failed = n => (n.problems || !n.failed) ? n.failed : n.failed + ' combined';
  const issues = n => n.problems ? n.problems.join(', ') || '-' : 'not separated';
  const detail = latest === now ? table(now, rows) : old.match(/^The builds of [\s\S]*?(?=\n\n<!-- bay nights:)/m)?.[0] ?? 'See the latest run for details.';
  return [`**Bay builds, night by night.** Clean nights in a row: **${streak}${streak === KEPT ? ' or more' : ''}**.`,
    'The last scheduled run on main each UTC day counts. Both jobs must succeed and prove every build. Older combined counts can include job checks. Taking down a beam (#5453) is separate.', '',
    '| night | run and main commit | passed | failed | known gaps | clean | jobs with problems | earlier runs |', '|---|---|---|---|---|---|---|---|',
    ...nights.map(([n, ...earlier]) => `| ${n.date} | ${link(n)} | ${n.passed} | ${failed(n)} | ${n.gaps} | ${verdict(n)} | ${issues(n)} | ${earlier.map(link).join(', ') || '-'} |`),
    '', detail, '', `<!-- bay nights: ${JSON.stringify(nights.flat()).replaceAll('>', '\\u003e')} -->`].join('\n');
}

export const scheduled = (event, ref, jobs) => event === 'schedule' && ref === 'main' &&
  !jobs.some(j => j.name === 'scope' && j.conclusion === 'cancelled');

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
  if (scheduled(process.env.GITHUB_EVENT_NAME, process.env.GITHUB_REF_NAME, jobs)) {
    // The nights' comment never keeps the red run's comment from being posted.
    try { await keepNights({ call, repo, run, jobs }); } catch (e) { console.log(`nightly-report: the bay nights were not kept: ${e.message}`); process.exitCode = 1; }
  }
  const { down, named, cut } = await readJobs({ call, repo, jobs });
  if (down) {
    const say = `No result: this scheduled run stood down, ${down}.`;
    console.log(`::notice title=No result::${say}`);
    if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${say}\n`);
    return;
  }
  if (!named.length && !cut.length) { console.log('nightly-report: no failed job; no red comment'); return; }
  // Whoever cancels a run started by hand knows it; the daily run's missing result is posted.
  if (!named.length && process.env.GITHUB_EVENT_NAME !== 'schedule') { console.log(`::notice title=No result::a cancel stopped ${cut.length} job(s) and none failed`); return; }
  const q = encodeURIComponent(`repo:${repo} is:issue is:open in:title "${TITLE}"`);
  const found = (await (await call(`/search/issues?q=${q}&per_page=20`)).json()).items.find(i => i.title === TITLE);
  const month = new Date(Date.now() - 30 * 86_400_000).toISOString();
  const last = found && lastRed(await (await call(`/repos/${repo}/issues/${found.number}/comments?per_page=100&since=${month}`)).json());
  const text = body({ last, runUrl: `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${repo}/actions/runs/${run}`, sha: process.env.GITHUB_SHA, ref: process.env.GITHUB_REF_NAME, event: process.env.GITHUB_EVENT_NAME, jobs: named, cut });
  const post = (path, data) => call(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(data) });
  if (found) {
    const c = await (await post(`/repos/${repo}/issues/${found.number}/comments`, { body: text })).json();
    console.log(`nightly-report: ${named.length} failed job(s), ${cut.length} with no result posted: ${c.html_url}`);
  } else {
    const i = await (await post(`/repos/${repo}/issues`, { title: TITLE, body: `Each red full run of \`ci\` (the daily run on main, a manual run with no \`pr\`) comments here, naming its failed jobs and tests (.github/scripts/nightly-report.mjs, #5536).\n\n${text}` })).json();
    console.log(`nightly-report: ${named.length} failed job(s), ${cut.length} with no result; opened ${i.html_url}`);
  }
}

/** Reads a run's red jobs: { down: why it stood down, or '', named: the failed ones with their tests, cut: those a cancel
 * stopped before any test failed }. A cancelled job whose annotations can't be read is named, as a failure would be. */
export async function readJobs({ call, repo, jobs }) {
  const named = [], cut = [];
  for (const j of redJobs(jobs)) {
    let log = '', limit = j.conclusion === 'timed_out', unread = false;
    try { log = await (await call(`/repos/${repo}/actions/jobs/${j.id}/logs`)).text(); } catch (e) { console.log(`nightly-report: ${j.name}: no log (${e.message})`); }
    if (j.conclusion === 'cancelled') {
      const down = j.name === 'scope' && stoodDown(log);
      if (down) return { down, named: [], cut: [] };
      try { limit = atLimit((await (await call(`/repos/${repo}/check-runs/${j.id}/annotations`)).json()).map(a => a.message ?? '')); }
      catch (e) { unread = true; console.log(`nightly-report: ${j.name}: no annotations (${e.message})`); }
    }
    const tests = failedTests(log);
    if (j.conclusion === 'cancelled' && !limit && !unread && !tests.length) cut.push({ name: j.name, url: j.html_url });
    else named.push({ name: j.name + (limit ? TIME_LIMIT : ''), url: j.html_url, tests, rows: rowsIn(log) });
  }
  return { down: '', named, cut };
}

export async function keepNights({ call, repo, run, jobs }) {
  const info = await (await call(`/repos/${repo}/actions/runs/${run}`)).json();
  if (!scheduled(info.event, info.head_branch, jobs)) return;
  const said = [];
  for (const j of jobs.filter(j => Object.hasOwn(expected, j.name))) {
    let rows = [];
    if (j.run_id != null && String(j.run_id) !== String(run)) continue;
    if (j.run_attempt != null && Number(j.run_attempt) !== Number(info.run_attempt ?? 1)) continue;
    try { rows = rowsIn(await (await call(`/repos/${repo}/actions/jobs/${j.id}/logs`)).text(), true); }
    catch { console.log(`nightly-report: ${j.name}: no bay log`); }
    said.push({ name: j.name, conclusion: j.conclusion, rows });
  }
  const rows = builds(said), url = `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${repo}/actions/runs/${run}`;
  const q = encodeURIComponent(`repo:${repo} is:issue is:open in:title "${TITLE}"`);
  const found = (await (await call(`/search/issues?q=${q}&per_page=20`)).json()).items.find(i => i.title === TITLE);
  if (!found) { console.log('nightly-report: no issue to keep the bay nights on'); return; }
  const month = new Date(Date.now() - 30 * 86_400_000).toISOString();
  let old;
  for (let page = 1; ; page++) {
    const comments = await (await call(`/repos/${repo}/issues/${found.number}/comments?per_page=100&since=${month}&page=${page}`)).json();
    old = comments.filter(c => c.user?.login === 'github-actions[bot]' && NIGHTS.test(c.body)).at(-1) ?? old;
    if (comments.length < 100) break;
  }
  const now = night({ rows, run, url, sha: info.head_sha, date: info.created_at.slice(0, 10), created: info.created_at, attempt: info.run_attempt });
  const c = await (await call(old ? `/repos/${repo}/issues/comments/${old.id}` : `/repos/${repo}/issues/${found.number}/comments`,
    { method: old ? 'PATCH' : 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ body: nightsBody({ old: old?.body, now, rows }) }) })).json();
  console.log(`nightly-report: the bay nights: ${c.html_url}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) await main();
