#!/usr/bin/env node
// The nightly a release stands on (#6397): main's newest completed full `ci` run. release-v2.yml's preflight pipes
// main's scheduled and hand-started `ci` runs into this as one JSON array (`gh run list --json` with FIELDS), and it
// prints one line: the run's result, its commit and its age. A scheduled run that stood down because the day's full run
// had already started (ci.yml, "One full run a day") says nothing about main: it is skipped, and the line says how many
// were (#8017). A full run started by hand that somebody cancelled by hand is passed over while a newer one is still going
// (stoppedByHand, #11358), and the line says that too. A run cancelled for any other reason is judged, as not green. A
// real run stops when the run judged is not `success` or is older than MAX_AGE_HOURS, unless NIGHTLY_RED_REASON says why
// it ships anyway; the reason is then the first line of the job's summary. A dry run prints the same line and what a real
// run would do, and goes on.
// A release reads it once (#11358): the run judged goes to GITHUB_OUTPUT as `nightly`, and the release's second part gets
// it back as NIGHTLY_READ and judges that one, its age anew, whatever ran on main in between.
//   gh run list ... | DRY_RUN=true|false NIGHTLY_RED_REASON=<why> node .github/scripts/release-nightly.mjs
// Reads NOW (ISO, for tests) and appends to GITHUB_STEP_SUMMARY when set. Exits 1 only when a real run stops.
// With the argument `stand-down` it is ci.yml's "One full run a day" instead (#5540): from the same JSON it prints why
// the scheduled run GITHUB_RUN_ID at GITHUB_SHA stands down, or nothing when it is to run.
import { appendFileSync, readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { atLimit, failedTests } from './nightly-report.mjs';

export const MAX_AGE_HOURS = 36;
/** ci.yml's own window: a scheduled run looks for full runs on main that started this many hours before it. */
export const STAND_DOWN_HOURS = 20;
/** The most full runs in that window: the day's, and one more after a red one. */
export const FULL_RUNS = 2;
/** A cancelled run that lasted this long was a full run whose leg met its time limit (GitHub calls both cancelled): red.
 *  One that stood down, or was stopped by hand early, is shorter. */
export const CUT_OFF_MINUTES = 40;

/** Why the scheduled run `id` at `sha` stands down at `now`, or '' when it runs. It stands down for an earlier full run
 *  that is green or still going, for a red one of the same commit, and once FULL_RUNS have started; after a red run it
 *  runs again if main has moved (#5540). A run cut off at a time limit left legs unread, so its commit may run again,
 *  as before. Only earlier runs count, so two made together never both stand down. */
export function standDown(runs, { id, sha, now = new Date() }) {
  const since = now.getTime() - STAND_DOWN_HOURS * 3_600_000;
  const cutOff = (r) => Date.parse(r.updatedAt) - Date.parse(r.createdAt) >= CUT_OFF_MINUTES * 60_000;
  const full = runs.filter((r) => r.databaseId < id && Date.parse(r.createdAt) >= since && (r.conclusion !== 'cancelled' || cutOff(r)))
    .sort((a, b) => b.databaseId - a.databaseId);
  const day = full.find((r) => r.status !== 'completed' || r.conclusion === 'success');
  if (day) return `run ${day.databaseId} on main is today's full run (${day.conclusion || 'still going'})`;
  if (full.length >= FULL_RUNS) return `main had ${full.length} full runs in ${STAND_DOWN_HOURS} hours, all red`;
  const same = full.find((r) => r.headSha === sha && r.conclusion !== 'cancelled');
  return same ? `run ${same.databaseId} was red at this same commit` : '';
}
/** What `gh run list --json` must give for each run. */
export const FIELDS = 'databaseId,event,status,conclusion,createdAt,updatedAt,headSha,url';

/** Whether `run` is a scheduled run that stood down, read from `runs`: it ended cancelled, and an earlier full run on
 *  main that was not cancelled started within STAND_DOWN_HOURS. After a red run this also skips a second one that was cut
 *  off ([standDown] let it run): the red one is then judged, so the answer is not green either way. The hours count back from the run's end, not
 *  its start: ci.yml's step ran before that end, so it saw every run counted here and could only stand down. */
export function stoodDown(run, runs) {
  if (run.event !== 'schedule' || run.conclusion !== 'cancelled') return false;
  const since = Date.parse(run.updatedAt) - STAND_DOWN_HOURS * 3_600_000;
  return runs.some((r) => r.databaseId < run.databaseId && r.conclusion !== 'cancelled' && Date.parse(r.createdAt) >= since);
}

/** ci.yml's job that sums up the others: it fails whenever one of them was cancelled, so its failure says nothing new. */
export const SUM_JOB = 'ci-ok';
/** Whether somebody cancelled a full run by hand and nothing in it was red (#11358): `jobs` are the jobs of all its
 *  attempts, each { name, conclusion }, a cancelled one with GitHub's own annotations (`notes`) and the failing tests its
 *  log names (`tests`). No job failed but SUM_JOB, no test had failed in a job before the cancel, no job met its time
 *  limit, and GitHub names who cancelled it. A leg cut off at its limit left its tests unread, so that run is judged. */
export function stoppedByHand(jobs) {
  const cut = jobs.filter((j) => j.conclusion === 'cancelled');
  const notes = cut.flatMap((j) => j.notes ?? []);
  return cut.length > 0
    && !jobs.some((j) => (j.conclusion === 'failure' && j.name !== SUM_JOB) || j.conclusion === 'timed_out')
    && !cut.some((j) => j.tests?.length)
    && !atLimit(notes)
    && notes.some((n) => /^The run was cancell?ed by /.test(n));
}

/** The newest completed full run in `runs` to judge, how many newer ones stood down, and the newer ones cancelled by
 *  hand: { run, skipped, byHand }. `handStopped(run)` is asked only of a cancelled hand-started run, and only while a
 *  newer run is still going: with none, nothing is on its way that would say more about main. */
export function fullRun(runs, handStopped = () => false) {
  const done = runs.filter((r) => r.status === 'completed').sort((a, b) => b.databaseId - a.databaseId);
  const byHand = [];
  let skipped = 0;
  for (const run of done) {
    if (stoodDown(run, runs)) skipped++;
    else if (run.event === 'workflow_dispatch' && run.conclusion === 'cancelled'
      && runs.some((r) => r.databaseId > run.databaseId && r.status !== 'completed') && handStopped(run)) byHand.push(run);
    else return { run, skipped, byHand };
  }
  return { run: undefined, skipped, byHand };
}

/** The verdict for the full run in `runs` (gh's JSON array) at `now`: { run, ok, stop, lines }. With `read` that run is
 *  judged and `runs` is not looked at. */
export function verdict(runs, { now = new Date(), dryRun = true, reason = '', handStopped, read = null } = {}) {
  const { run, skipped, byHand } = read ? { run: read, skipped: 0, byHand: [] } : fullRun(Array.isArray(runs) ? runs : [], handStopped);
  const hours = run ? (now.getTime() - Date.parse(run.createdAt)) / 3_600_000 : NaN;
  const green = run?.conclusion === 'success' && hours <= MAX_AGE_HOURS;
  const passed = (read ? ' (as this release read it at its start)' : '')
    + (skipped ? ` (${skipped} newer run${skipped === 1 ? '' : 's'} stood down, skipped)` : '')
    + (byHand.length ? ` (cancelled by hand, passed over while a newer run is going: ${byHand.map((r) => r.databaseId).join(', ')})` : '');
  const nightly = run
    ? `Nightly: ${run.conclusion || 'unfinished'} at ${String(run.headSha).slice(0, 9)}, ${hours.toFixed(1)} h old${passed}: ${run.url}`
    : `Nightly: no completed full ci run on main${passed}`;
  const why = run ? (run.conclusion !== 'success' ? `it is ${run.conclusion || 'unfinished'}` : `it is over ${MAX_AGE_HOURS} h old`) : 'there is none';
  const r = reason.trim().split('\n')[0];
  if (green) return { run, ok: true, stop: false, lines: [nightly, ...(r ? [`(nightly_red_reason given and not needed: ${r})`] : [])] };
  if (r) return { run, ok: false, stop: false, lines: [`Released on a nightly that is not green: ${r}`, nightly] };
  const real = `the nightly is not green (${why}) and no nightly_red_reason was given`;
  return dryRun
    ? { run, ok: false, stop: false, lines: [nightly, `A real run would stop here: ${real}.`] }
    : { run, ok: false, stop: true, lines: [nightly, `Stopped: ${real}. Give the reason with -f nightly_red_reason=<why> to release anyway.`] };
}

/** [stoppedByHand] of `run`, read from GitHub with `get(path)` (a fetch Response). A job that never started has no log and
 *  so names no test. What else can't be read is no answer: the run is judged. */
export async function handStoppedAt(run, get) {
  const read = async (path) => {
    const r = await get(path);
    if (!r.ok) throw new Error(`${path}: ${r.status}`);
    return r;
  };
  try {
    const jobs = [];
    // Every attempt: a red job that was started again is gone from the newest one.
    for (let page = 1, more = true; more; page++) {
      const got = (await (await read(`actions/runs/${run.databaseId}/jobs?filter=all&per_page=100&page=${page}`)).json()).jobs;
      jobs.push(...got);
      more = got.length === 100;
    }
    for (const j of jobs.filter((x) => x.conclusion === 'cancelled' && x.name !== SUM_JOB)) {
      j.notes = (await (await read(`check-runs/${j.id}/annotations`)).json()).map((n) => n.message ?? '');
      const log = await get(`actions/jobs/${j.id}/logs`);
      if (!log.ok && log.status !== 404) throw new Error(`the log of ${j.name}: ${log.status}`);
      j.tests = log.ok ? failedTests(await log.text()) : [];
    }
    return stoppedByHand(jobs);
  } catch (e) {
    console.log(`The jobs of the cancelled run ${run.databaseId} could not be read, so it is judged: ${String(e.message).split('\n')[0]}`);
    return false;
  }
}

async function main() {
  const get = (path) => fetch(`${process.env.GITHUB_API_URL || 'https://api.github.com'}/repos/${process.env.GITHUB_REPOSITORY}/${path}`, {
    headers: { authorization: `Bearer ${process.env.GH_TOKEN}`, accept: 'application/vnd.github+json' }, signal: AbortSignal.timeout(30_000) });
  const runs = JSON.parse(readFileSync(0, 'utf8') || '[]');
  const known = new Map();
  let v, ask;
  // A verdict that needs to know of a cancelled run gets it from GitHub and is made again.
  do {
    ask = undefined;
    v = verdict(runs, {
      now: process.env.NOW ? new Date(process.env.NOW) : new Date(),
      dryRun: process.env.DRY_RUN !== 'false',
      reason: process.env.NIGHTLY_RED_REASON || '',
      handStopped: (run) => known.get(run.databaseId) ?? ((ask = run), false),
      read: process.env.NIGHTLY_READ ? JSON.parse(process.env.NIGHTLY_READ) : null,
    });
    if (ask) known.set(ask.databaseId, await handStoppedAt(ask, get));
  } while (ask);
  for (const line of v.lines) console.log(line);
  if (v.stop) console.log(`::error title=Nightly not green::${v.lines[1]}`);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, v.lines.join('\n\n') + '\n\n');
  if (process.env.GITHUB_OUTPUT && v.run) appendFileSync(process.env.GITHUB_OUTPUT, `nightly=${JSON.stringify(v.run)}\n`);
  process.exitCode = v.stop ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) {
  if (process.argv[2] === 'stand-down') {
    const why = standDown(JSON.parse(readFileSync(0, 'utf8') || '[]'), { id: Number(process.env.GITHUB_RUN_ID), sha: process.env.GITHUB_SHA });
    if (why) console.log(why);
  } else await main();
}
