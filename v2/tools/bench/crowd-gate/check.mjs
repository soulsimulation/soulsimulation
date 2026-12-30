#!/usr/bin/env node
// The nightly's reading of the crowd gate's report (#8114). The gate's own verdict is against its bars, which main does
// not all meet yet; this one asks whether the run is whole and whether main got worse than it was when the limits were
// recorded (limits.json). It prints one row (every bar of every scene), the bars missed, and one `not ok` line for each
// fault, which the nightly's report on the "Nightly battery" issue names.
//
//   node check.mjs <crowd-gate.json> [<part's crowd-gate.json> ...] [--limits <limits.json>] [--commit <sha>] [--summary <file>]
//   node check.mjs --record <limits.json> --commit <sha> <crowd-gate.json> <crowd-gate.json> ...
//
// Fails (exit 1) when the report is missing or unread, holds another number of seeds than the limits, lacks a scene or
// a bar, has a fault or a panic, or a figure is over its limit. A bar main missed already is listed as missed, never as
// passed, and fails nothing while its figure stays within its limit.
//
// A bar whose limit names its own `seeds` is a count over that many: the report's and its parts' together. Few seeds of a
// rare thing are a coin toss, however sound the engine.
//
// `--record`: such a bar's limit is set by hand, with its `why`, and kept. The reports are of one commit over different
// seeds, and of those with a scene the first is the one that holds the nightly's own seeds of it. The run is
// deterministic, so the same commit gives the same figures to the last digit and needs no margin; but a change to the
// engine that does no harm still sends every body another way, which is what another seed does. So a figure's limit is
// what the worst seeds of all those recorded give together, as many as a night runs: a night over it is worse than
// any choice of seeds could make the recorded commit. It is never under the bar itself: a stall of 6 s where the bar is
// 45 is no fault though main's longest was 5, and a bar main meets fails the leg only once it is missed.
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const FORMAT = 'souls-crowd-gate-limits/1';
export const BARS = [1, 2, 3, 4, 5, 6, 7, 8, 9];
/** Short names for the row's head; the report holds each bar's full text. */
const NAMES = ['no answer / late s / latest s / not away', 'stall s', 'stuck %', 'rest < 540 mm', 'walk < 300 mm', 'way p99 / max', 'off ground', 'same digest', 'stay < 540 mm'];

/** How a night's figure comes from its seeds': counts add up, a share is the mean, the rest is the worst seed's. Bar 1's
 * third is the latest walk alone. */
const OVER_SEEDS = { 1: ['sum', 'sum', 'worst', 'sum'], 2: 'worst', 3: 'mean', 4: 'sum', 5: 'sum', 6: 'worst', 7: 'sum', 8: 'sum', 9: 'sum' };

const how = (bar, i) => (Array.isArray(OVER_SEEDS[bar]) ? OVER_SEEDS[bar][i] ?? 'sum' : OVER_SEEDS[bar]);

const round = (n) => Math.round(n * 100) / 100;
const figures = (bar) => bar.figures.map(round);

/** The limits from reports of one commit, a scene's nightly seeds in the first that holds it. */
export function record(reports, commit) {
  const scenes = {};
  for (const s of reports.flatMap((r) => r.scenes)) {
    if (scenes[s.scene]) continue;
    const each = reports.flatMap((r) => r.scenes.find((x) => x.scene === s.scene)?.by_seed ?? []);
    if (new Set(each.map((e) => e.seed)).size !== each.length) throw new Error(`${s.scene}: a seed is in two reports`);
    const bars = {};
    for (const b of s.bars) {
      const main = figures(b);
      bars[b.bar] = { main, limit: main.map((_, i) => {
        const worst = each.map((e) => e.figures[b.bar - 1][i]).sort((x, y) => y - x).slice(0, s.seeds);
        const sum = worst.reduce((x, y) => x + y, 0), over = how(b.bar, i);
        const bar = Number(b.limit.split(' / ')[i]) || 0; // bar 8's is a word: no digest may differ
        return Math.max(bar, round(over === 'sum' ? sum : over === 'mean' ? sum / worst.length : worst[0]));
      }) };
    }
    scenes[s.scene] = { seeds: s.seeds, recorded: each.length, bars };
  }
  return { format: FORMAT, commit, scenes };
}

/** A bar's count over the seeds of the report and its parts; null when they are not `want` different seeds. */
function counted(reports, scene, n, want) {
  const each = reports.flatMap((r) => r?.scenes?.find((s) => s.scene === scene)?.by_seed ?? []);
  if (each.length !== want || new Set(each.map((e) => e.seed)).size !== want) return null;
  const first = each[0].figures[n - 1];
  return first.map((_, i) => round(each.reduce((all, e) => (how(n, i) === 'worst' ? Math.max(all, e.figures[n - 1][i]) : all + e.figures[n - 1][i]), 0)));
}

/** How long bar 4's pairs stood so, by scene: reported, judged by nothing yet. */
export function stood(reports) {
  const by = new Map();
  for (const s of reports.flatMap((r) => r?.scenes ?? [])) for (const e of s.by_seed) {
    const at = by.get(s.scene) ?? { seeds: 0, pairs: 0, s: 0 };
    by.set(s.scene, { seeds: at.seeds + 1, pairs: at.pairs + e.figures[3][0], s: round(at.s + (e.rest_s ?? 0)) });
  }
  return [...by].map(([scene, x]) => `${scene}: ${x.pairs} pairs at rest too near over ${x.seeds} seeds, ${x.s} s in all`);
}

/** What a report says against the limits: `faults` (each fails the leg), `missed` (bars not met, over a limit or not)
 * and `rows` (one cell a bar for each scene of the limits). A scene's bars are read in the first report that holds it. */
export function check(report, limits, parts = []) {
  const faults = [], missed = [], rows = [];
  for (const [scene, want] of Object.entries(limits.scenes)) {
    const got = [report, ...parts].map((r) => r?.scenes?.find((s) => s.scene === scene)).find(Boolean);
    if (!got) { faults.push(`${scene}: the scene is missing from the report`); rows.push([scene, ...BARS.map(() => 'missing')]); continue; }
    if (got.seeds !== want.seeds) faults.push(`${scene}: ${got.seeds} seeds run, the limits are for ${want.seeds}`);
    for (const [i, r] of [report, ...parts].entries()) {
      const s = r?.scenes?.find((x) => x.scene === scene);
      if (s && (s.faults !== 0 || s.panicked !== 0)) faults.push(`${scene}${i ? `, part ${i}` : ''}: ${s.faults} faults and ${s.panicked} panics in the world`);
    }
    rows.push([scene, ...BARS.map((n) => {
      const bar = got.bars.find((b) => b.bar === n), w = want.bars[n];
      if (!bar || !w || !Array.isArray(bar.figures) || bar.figures.length !== w.limit.length || !bar.figures.every(Number.isFinite)) {
        faults.push(`${scene} bar ${n}: no figure`); return 'missing';
      }
      const f = w.seeds ? counted([report, ...parts], scene, n, w.seeds) : figures(bar);
      if (!f) { faults.push(`${scene} bar ${n}: its limit is for ${w.seeds} seeds, and the report and its parts do not hold them`); return 'missing'; }
      const worse = f.some((x, i) => x > w.limit[i]);
      if (worse) faults.push(`${scene} bar ${n} (${bar.what}): ${f.join(' / ')}, over the limit ${w.limit.join(' / ')} (main was ${w.main.join(' / ')} at ${(w.commit ?? limits.commit).slice(0, 9)})`);
      const pass = w.seeds ? f.every((x) => x === 0) : bar.pass;
      if (!pass) missed.push(`${scene} bar ${n} (${bar.what}): ${w.seeds ? `${f.join(' / ')} over ${w.seeds} seeds` : bar.measured}, the bar is ${bar.limit}`);
      return `${n === 8 ? (pass ? 'same' : 'differs') : f.join(' / ')}${pass ? '' : ' ✗'}${worse ? ' worse' : ''}`;
    })]);
  }
  return { faults, missed, rows };
}

/** The table and the lists, as the run's summary shows them. */
export function page({ faults, missed, rows }, { commit = '', at = '', rest = [] } = {}) {
  const head = ['night', 'commit', 'scene', ...BARS.map((n, i) => `${n} ${NAMES[i]}`)];
  const line = (cells) => `| ${cells.join(' | ')} |`;
  return ['### Crowd gate', '', line(head), line(head.map(() => '---')), ...rows.map((r) => line([at, commit.slice(0, 9), ...r])), '',
    '✗: the bar is not met. "worse": over what main gave when the limits were recorded.', '',
    missed.length ? `Bars not met: ${missed.length}` : 'Every bar is met.', ...missed.map((m) => `- ${m}`), '',
    ...(rest.length ? ['How long they stood so (reported, no limit):', ...rest.map((x) => `- ${x}`), ''] : []),
    faults.length ? `Fails the leg: ${faults.length}` : 'Nothing is missing, and no figure is over its limit.', ...faults.map((f) => `- ${f}`), ''].join('\n');
}

function read(file) {
  try { return JSON.parse(readFileSync(file, 'utf8')); } catch { return null; }
}

function main(argv) {
  const opt = {}, files = [];
  for (let i = 0; i < argv.length; i++) {
    if (['--limits', '--commit', '--summary', '--record'].includes(argv[i])) opt[argv[i].slice(2)] = argv[++i];
    else files.push(argv[i]);
  }
  if (opt.record) {
    if (!files.length || !opt.commit) throw new Error('--record <limits.json> --commit <sha> <report> ...');
    const made = record(files.map((f) => JSON.parse(readFileSync(f, 'utf8'))), opt.commit);
    for (const [scene, old] of Object.entries(read(opt.record)?.scenes ?? {}))
      for (const [n, b] of Object.entries(old.bars)) if (b.seeds && made.scenes[scene]) made.scenes[scene].bars[n] = b;
    writeFileSync(opt.record, `${JSON.stringify(made, null, 1)}\n`);
    return 0;
  }
  const limits = JSON.parse(readFileSync(opt.limits ?? fileURLToPath(new URL('limits.json', import.meta.url)), 'utf8'));
  if (limits.format !== FORMAT) throw new Error(`the limits are ${limits.format}, not ${FORMAT}`);
  const [report, ...parts] = files.map(read);
  const result = check(report, limits, parts);
  if (!report) result.faults = ['the run left no report: it did not finish'];
  const text = page(result, { commit: opt.commit, at: new Date().toISOString().slice(0, 10), rest: stood([report, ...parts]) });
  console.log(text);
  if (opt.summary) appendFileSync(opt.summary, `${text}\n`);
  result.faults.forEach((f, i) => console.log(`not ok ${i + 1} - crowd-gate ${f}`));
  return result.faults.length ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) process.exitCode = main(process.argv.slice(2));
