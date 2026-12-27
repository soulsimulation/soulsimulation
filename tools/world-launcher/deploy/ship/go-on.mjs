#!/usr/bin/env node
// Whether a release whose page is live, but whose run ended red, may be checked again and published (#11394): release.yml's
// input go_on_from. A second start of that run can't pass, since ship refuses a commit that is live already.
//
//   node go-on.mjs <run id> --version <release> --origin <https origin> --repo <owner/name>
//     reads that run, its jobs and the result files its ship and eyes jobs left, and what the site serves now. Prints
//     `sha=` and `date=` for the release to go on with, or exits 1 with every reason against it. Needs gh, reads only.
//
// Going on repeats the browser checks, the header controls and the look against the live build. What it can't repeat must have
// passed in that run: the engine's move, ship's own steps, and the probe, which watches edits while the page switches.
import { isMain } from '../../../lib/is-main.mjs';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** What eyes.mjs --checks-only does again, by the names it gives them in eyes-result.json's `failed`. */
export const REPEATED = ['walk-desktop', 'walk-phone', 'walks-verdict', 'poster-capture', 'poster-classify', 'poster-verdict', 'stall-capture', 'stall-verdict'];

/** Every reason against going on from `run` (GitHub's run, its newest attempt's `jobs`, ship-result.json, eyes-result.json,
 *  and the site's healthz `build`) as release `version`; none when it may. */
export function against({ run, jobs, ship, eyes, build }, version) {
  const out = [], sha = ship?.sha ?? '', candidate = `we-${sha.slice(0, 12)}`;
  if (run.path?.split('@')[0] !== '.github/workflows/release.yml' || run.head_branch !== 'main') out.push('it is not a run of release.yml on main');
  if (run.status !== 'completed' || run.conclusion !== 'failure') out.push(`it ended ${run.conclusion || run.status}, not red`);
  if (!ship) return [...out, `its ship job left no ship-result.json for release ${version}: nothing went live in its newest attempt`];
  if (!/^[0-9a-f]{40}$/.test(sha) || run.display_title !== `release ${version} at ${sha}` && !(run.display_title === `release ${version}` && run.head_sha === sha)) out.push(`it is "${run.display_title}", not release ${version} at ${sha || 'a commit'}`);
  // a step of ship's own after the switch (healthz, the CDN walk) is not among the checks that are repeated
  if (ship.status !== 'live') out.push(`ship says ${ship.status} (${ship.detail}): only a page that went live with every step of ship passed goes on`);
  if (build !== candidate) out.push(`the site serves ${build}, not ${candidate}`);
  const engine = jobs.filter((j) => /^v2(-move)?( \/|$)/.test(j.name) && j.conclusion !== 'skipped');
  const bad = engine.filter((j) => j.conclusion !== 'success');
  if (bad.length) out.push(`the engine's part did not pass: ${bad.map((j) => `${j.name} ${j.conclusion}`).join(', ')}`);
  else if (engine.length && !engine.some((j) => j.name === 'v2-move / release')) out.push('the engine was staged and not moved');
  if (!eyes || eyes.sha !== sha || eyes.mode !== 'ship') out.push('its eyes job left no result for this release: nobody knows what the probe saw while the page switched');
  else {
    const not = eyes.failed.filter((f) => !REPEATED.includes(f));
    if (not.length) out.push(`failed, and can't be checked again once the page is live: ${not.join(', ')}`);
  }
  return out;
}

async function main([id, ...rest]) {
  const flag = (k) => { const i = rest.indexOf(`--${k}`); return i >= 0 ? rest[i + 1] : undefined; };
  const version = flag('version'), origin = flag('origin'), repo = flag('repo');
  if (!/^\d+$/.test(id ?? '') || !version || !origin || !repo) { console.error('usage: go-on.mjs <run id> --version <release> --origin <https origin> --repo <owner/name>'); process.exit(2); }
  const gh = (...a) => execFileSync('gh', a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 64 << 20 });
  const run = JSON.parse(gh('api', `repos/${repo}/actions/runs/${id}`));
  const jobs = gh('api', '--paginate', `repos/${repo}/actions/runs/${id}/jobs?per_page=100`, '-q', '.jobs[]|{name,conclusion}|tojson').split('\n').filter(Boolean).map((l) => JSON.parse(l));
  const dir = mkdtempSync(join(tmpdir(), 'go-on-'));
  const left = (job, file) => {
    const at = join(dir, job);
    try { gh('run', 'download', id, '-R', repo, '-n', `${job}-${version}`, '-D', at); return JSON.parse(readFileSync(join(at, file), 'utf8')); } catch { return null; }
  };
  const ship = left('ship', 'ship-result.json'), eyes = left('eyes', 'eyes-result.json');
  rmSync(dir, { recursive: true, force: true });
  const health = await fetch(`${origin}/__sim/healthz`, { signal: AbortSignal.timeout(30_000) }).then((r) => r.json()).catch(() => ({}));
  const why = against({ run, jobs, ship, eyes, build: health.build ?? 'no build that answers' }, version);
  if (why.length) { for (const w of why) console.error(w); process.exit(1); }
  console.log(`sha=${ship.sha}\ndate=${run.created_at.slice(0, 10)}`);
}

if (isMain(import.meta.url)) await main(process.argv.slice(2));
