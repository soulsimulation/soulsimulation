#!/usr/bin/env node
// The joined build through real clients, several times over (#9120): four Soul clients with fake minds on a local world
// each send `look`, one `join`, wait, and one `leave` (site.mjs `rehearse`). Every run is a world of its own and writes
// one row, passed or not; any failed run fails the command. A plan is a name, so another plan's build joins by its name.
//
//   node tools/playtest/rack-bay/nightly.mjs --plan mars:deck_single [--plan mars:shade_site] [--runs 5] [--film <new folder>]
//
// It needs what arena/new-engine/old-page.mjs needs. `--film` records the first run's page, uncut and at real speed.
import { appendFileSync } from 'node:fs';
import { mkdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { rehearseLocal } from './site.mjs';

/** A run, from the first `look` to the last leave's answer, ends within this many seconds. */
export const MOST_SECONDS = 360;

/** Why a run did not pass, in words for the row: null when it did. */
export function why(r) {
  const errors = Object.values(r.clientErrors ?? {}).reduce((a, b) => a + b, 0);
  if (!r.ok) return `${r.failed ? `${r.failed.step}: ${r.failed.code}` : 'no result'}${r.failed?.place ? ` at ${r.failed.place}` : ''}${r.cleanup ? `; ${r.cleanup}` : ''}`;
  if (errors) return 'client errors';
  if (!(r.seconds <= MOST_SECONDS)) return `over ${MOST_SECONDS / 60} minutes`;
  return null;
}

const codes = by => Object.entries(by ?? {}).sort().map(([code, n]) => `${code} ${n}`).join(', ') || '0';
export const HEADING = ['| plan | run | places | joints | leaves | time | client errors | refusals | result |', '|---|---|---|---|---|---|---|---|---|'];
export function row(plan, run, r) {
  const reason = why(r);
  return `| ${[plan, run, r.placed ?? 0, r.joints ?? 0, r.left ?? 0, r.seconds === undefined ? 'not started' : `${Math.round(r.seconds)} s`,
    codes(r.clientErrors), codes(r.refusals), reason ? `FAIL: ${reason}` : 'pass'].join(' | ')} |`;
}

/** The same row to the job's log (`nightly row: `, which nightly-report.mjs reads) and to the run's summary. */
export function say(line, { log = console.log, summary = process.env.GITHUB_STEP_SUMMARY } = {}) {
  log(`nightly row: ${line}`);
  if (summary) appendFileSync(summary, `${line}\n`);
}

/** Every plan's runs, one after another. A run that throws is a failed run. → how many failed */
export async function nights({ plans, runs, rehearse = rehearseLocal, signal, onReady, tell = say }) {
  let failed = 0;
  HEADING.forEach(line => tell(line));
  for (const plan of plans) {
    for (let run = 1; run <= runs; run++) {
      if (signal?.aborted) return failed + 1;
      const first = plan === plans[0] && run === 1;
      const result = await rehearse({ plan, signal, onReady: first ? onReady : undefined })
        .catch(error => ({ ok: false, failed: { step: error.step ?? 'start', code: error.step ? error.code : 'did-not-start' } }));
      if (why(result)) failed++;
      tell(row(plan, run, result));
    }
  }
  return failed;
}

export function input(argv) {
  const usage = () => Error('nightly.mjs --plan <kind> [--plan <kind>] [--runs <n>] [--film <folder>]');
  const out = { plans: [], runs: 5, film: null };
  if (argv.length % 2) throw usage();
  for (let i = 0; i < argv.length; i += 2) {
    if (argv[i] === '--plan') out.plans.push(argv[i + 1]);
    else if (argv[i] === '--runs' && /^[1-9]\d?$/.test(argv[i + 1])) out.runs = Number(argv[i + 1]);
    else if (argv[i] === '--film') out.film = resolve(argv[i + 1]);
    else throw usage();
  }
  if (!out.plans.length) throw usage();
  return out;
}

/** The first run's page filmed by the take path, from a fixed camera south of the site, until stop(). */
async function filming(dir) {
  await mkdir(dir, { recursive: true });
  const { capture } = await import('../../film/launch-video/capture.mjs'), { cameraShot } = await import('../../film/launch-video/scene.mjs');
  let end, take;
  const until = new Promise(done => { end = done; });
  return {
    async onReady({ page }) {
      const shot = cameraShot({ fixed: { position: [16, 7, 24], target: [5, 1, 8], fov: 50 } }, 900, 16 / 9);
      await new Promise(play => {
        take = capture({ url: page, out: join(dir, 'take.mp4'), seconds: 900, size: '1280x720', hour: '12:00', shot, fps: 30, mbps: 8,
          preset: 'veryfast', until, log: () => {}, onPlay: play }).catch(error => { play(); return { failed: String(error.message ?? error) }; });
      });
    },
    async stop() { end(); return take; },
  };
}

if (isMain(import.meta.url)) {
  const controller = new AbortController();
  for (const s of ['SIGINT', 'SIGTERM']) process.once(s, () => controller.abort());
  const { plans, runs, film } = input(process.argv.slice(2));
  const camera = film && await filming(film);
  // The words of a failure go to the log beside its row, for whoever reads a red night.
  const onError = error => console.error(`${error.step ?? 'start'}: ${error.stack ?? error}`);
  const failed = await nights({ plans, runs, signal: controller.signal, onReady: camera?.onReady,
    rehearse: async o => { const r = await rehearseLocal({ ...o, onError }); if (o.onReady) console.error(JSON.stringify(await camera.stop())); return r; } });
  console.log(`${failed} of ${plans.length * runs} runs failed`);
  process.exitCode = failed ? 1 : 0;
}
