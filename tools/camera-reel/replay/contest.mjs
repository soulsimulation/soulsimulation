// camera-reel/replay/contest.mjs: directors × seeds over one recording, a few processes at a time, and the table (README.md).
//
//   node tools/camera-reel/replay/contest.mjs --rec <file> --name "<world, day, how many Souls>" --out <folder>
//        [--directors today,stories] [--seeds 50] [--jobs 2] [--fps 20] [--openings 200] [--no-rates] [--no-openings]
//        [--code <name>=<checkout>[:<its recording>]]   a director whose page code is in another checkout (it needs this folder too)
import { fork } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { AIMS, bestPath, commonest, firstChoice, met, quantile, randomDirector, sameChoices, score, tookMine } from './score.mjs';
import { GRID } from './truth.mjs';

const HERE = fileURLToPath(import.meta.url), RATES = [10, 20, 30, 60];

/** One process: a queue of viewings with one checkout's code. */
async function child() {
  const at = (code, f) => import(pathToFileURL(join(code, 'tools/camera-reel/replay', f)).href);
  let box, shown;
  process.on('message', async (m) => {
    try {
      if (m.open) { const { load } = await at(m.open.code, 'recording.mjs'); box = await at(m.open.code, 'box.mjs'); shown = new box.Shown(load(m.open.rec)); process.send({ ready: true }); return; }
      const { shots, ms, spoken } = await box.run(shown, m.job.options); process.send({ id: m.job.id, shots, ms, spoken });
    } catch (e) { process.send({ id: m.job?.id, error: String(e?.stack ?? e) }); }
  });
}

/** All `jobs` ({ code, rec, options }) in at most `n` processes at a time. */
async function runAll(jobs, n, say) {
  const out = new Array(jobs.length), groups = new Map(); let done = 0;
  jobs.forEach((j, id) => { const k = j.code + '\0' + j.rec; groups.set(k, [...groups.get(k) ?? [], { ...j, id }]); });
  for (const list of groups.values()) await Promise.all(Array.from({ length: Math.min(n, list.length) }, () => new Promise((ok, no) => {
    const p = fork(HERE, ['--child'], { stdio: ['ignore', 'ignore', 'inherit', 'ipc'] }), next = () => { const j = list.shift(); if (j) p.send({ job: { id: j.id, options: j.options } }); else { p.disconnect(); ok(); } };
    p.on('message', (m) => { if (m.error) { p.kill(); no(new Error(m.error)); return; } if (!m.ready) { out[m.id] = m; if (++done % 50 === 0) say(`${done} of ${jobs.length} viewings`); } next(); });
    p.on('error', no); p.send({ open: { code: list[0].code, rec: list[0].rec } });
  })));
  return out;
}

/** Moments to open at: with the most scenes going on; where two scenes are as good as each other; where one is clearly better. */
export function moments(truth, count = 10) {
  const mean = (k, q) => { let s = 0; for (let x = q; x < q + 20; x++) s += truth.worth[k][x]; return s / 20; }, all = [];
  for (let q = 40; q + 120 < truth.n; q += 10) {
    const scenes = new Map(); truth.scene[q].forEach((r, k) => { if (!scenes.has(r)) scenes.set(r, k); if (truth.own[k][q] > truth.own[scenes.get(r)][q]) scenes.set(r, k); });
    const v = [...scenes.values()].map((k) => ({ k, v: mean(k, q) })).filter((x) => x.v > 0).sort((a, b) => b.v - a.v);
    all.push({ at: q * GRID, scenes: v.length, first: v[0], second: v[1] });
  }
  const spread = (l) => l.length <= count ? l : Array.from({ length: count }, (_, i) => l[Math.floor(i * l.length / count)]), two = all.filter((m) => m.second);
  return { most: all.reduce((a, b) => b.scenes > (a?.scenes ?? 0) ? b : a, null), tie: spread(two.filter((m) => m.second.v >= .9 * m.first.v)), worse: spread(two.filter((m) => m.first.v >= 2 * m.second.v)) };
}

const PCT = new Set(['air', 'nobody', 'developing', 'reason', 'ends', 'groups', 'main', 'sameRates', 'opening', 'mineTie', 'mineWorse', 'best']);
const show = (k, v) => v === null || v === undefined ? 'none' : v === Infinity ? 'never' : PCT.has(k) ? Math.round(v * 100) + ' %' : v.toFixed(1);
const aim = (k) => { const a = AIMS[k]; return !a ? '' : a[0] === 'in' ? `${a[1]} to ${a[2]}` : `${a[0]} ${show(k, a[1])}`; };
/** The middle of the seeds, their 10th to 90th in a hundred, and whether the middle meets the aim. */
export function cell(k, values) {
  const v = values.filter((x) => x !== null && x !== undefined);
  if (!v.length) return 'nothing to judge';
  const mid = quantile(v, .5), a = quantile(v, .1), b = quantile(v, .9), ok = met(k, mid);
  return `${show(k, mid)}${v.length > 1 && show(k, a) !== show(k, b) ? ` (${show(k, a)} to ${show(k, b)})` : ''}${ok === null ? '' : ok ? ', yes' : ', no'}`;
}

async function main() {
  const args = process.argv.slice(2), opt = (k, d) => { const i = args.indexOf('--' + k); return i >= 0 ? args[i + 1] : d; }, has = (k) => args.includes('--' + k);
  const rec = resolve(opt('rec', '')), out = resolve(opt('out', '')), name = opt('name'), here = resolve(HERE, '../../../..');
  if (!opt('rec') || !opt('out') || !name) { console.error('usage: contest.mjs --rec <file> --name "<world, day, how many Souls>" --out <folder> [--directors today,stories] [--seeds 50] [--jobs 2] [--code <name>=<checkout>[:<recording>]]'); process.exit(2); }
  const { load } = await import('./recording.mjs'), { Shown, DIRECTORS } = await import('./box.mjs'), { truthFor } = await import('./truth.mjs');
  const shown = new Shown(load(rec)), truth = truthFor(shown), seconds = Math.min(Number(opt('seconds', 1e9)), truth.seconds - 1), seeds = Number(opt('seeds', 50)), fps = Number(opt('fps', 20)), n = Number(opt('jobs', 2));
  const code = new Map(args.flatMap((a, i) => a === '--code' ? [args[i + 1]] : []).map((s) => { const [d, rest] = s.split('='), [dir, r] = rest.split(':'); return [d, { code: resolve(dir), rec: r ? resolve(r) : rec, search: '' }]; }));
  const names = [...opt('directors', 'today,stories').split(',').filter(Boolean), ...code.keys()], of = (d) => code.get(d) ?? { code: here, rec, search: DIRECTORS[d] ?? '' };
  const at = moments(truth), soulOf = new Map([...shown.entityOf].map(([s, e]) => [e, s])), jobs = [], add = (d, what, options) => jobs.push({ ...of(d), d, what, options: { search: of(d).search, fps, ...options } });
  const rateSeeds = has('no-rates') ? 0 : Math.min(10, seeds), openings = has('no-openings') ? 0 : Number(opt('openings', 200));
  for (const d of names) {
    for (let s = 1; s <= seeds; s++) add(d, 'whole', { seed: s, seconds });
    for (let s = 1; s <= rateSeeds; s++) for (const r of RATES) if (r !== fps) add(d, 'rate', { seed: s, seconds, fps: r });
    if (at.most) for (let s = 1; s <= openings; s++) add(d, 'opening', { seed: s, openS: at.most.at, seconds: 40 });
    if (openings) for (const [what, list] of [['tie', at.tie], ['worse', at.worse]]) for (const m of list) for (let s = 1; s <= 10; s++) { const k = what === 'tie' ? (s % 2 ? m.first.k : m.second.k) : m.second.k; add(d, what, { seed: s, openS: m.at, seconds: 40, mine: [soulOf.get(truth.ids[k])], owns: truth.ids[k] }); }
  }
  const done = await runAll(jobs, n, (s) => console.error(s)); jobs.forEach((j, i) => { j.shots = done[i].shots; });
  const ceiling = bestPath(truth, { from: 0, to: seconds }), keys = Object.keys(AIMS).filter((k) => k !== 'best').concat('best'), table = {};
  table['best path'] = Object.fromEntries(Object.entries(score(ceiling.shots, truth, { ceiling: ceiling.interest })).map(([k, v]) => [k, [v]]));
  const many = (lists) => { const all = lists.map((l) => score(l, truth, { ceiling: ceiling.interest })), o = {}; for (const a of all) for (const [k, v] of Object.entries(a)) (o[k] ??= []).push(v); return o; };
  table.random = many(Array.from({ length: seeds }, (_, s) => randomDirector(truth, s + 1).filter((x) => x.from < seconds).map((x) => ({ ...x, to: Math.min(x.to, seconds) }))));
  for (const d of names) {
    const mine = jobs.filter((j) => j.d === d), whole = mine.filter((j) => j.what === 'whole'), took = (w) => { const l = mine.filter((j) => j.what === w).map((j) => tookMine(j.shots, truth, j.options.openS, j.options.owns)).filter((x) => x !== null); return l.length ? l.filter(Boolean).length / l.length : null; };
    table[d] = { ...many(whole.map((j) => j.shots)), sameRates: Array.from({ length: rateSeeds }, (_, i) => sameChoices([whole[i].shots, ...mine.filter((j) => j.what === 'rate' && j.options.seed === i + 1).map((j) => j.shots)], seconds)),
      opening: openings ? [commonest(mine.filter((j) => j.what === 'opening').map((j) => { const f = firstChoice(j.shots, truth); return f ? f.key.startsWith('conversation') ? [...f.souls].sort().join() : f.souls[0] : 'none'; }))] : [], mineTie: [took('tie')], mineWorse: [took('worse')] };
  }
  const cols = ['random', ...names, 'best path'], text = [`**${name}**: ${truth.ids.length} Souls, ${truth.events.length} events, ${Math.round(seconds)} s, ${seeds} seeds a director, ${fps} frames a second. The middle of the seeds (10th to 90th in a hundred), and whether the middle meets the aim.`,
    `Openings at ${at.most ? `${at.most.at} s, ${at.most.scenes} scenes` : 'no moment'}; ${at.tie.length} moments with two equal scenes, ${at.worse.length} with one clearly better.`, '', `| Measure | Aim | ${cols.join(' | ')} |`, `|---|---|${cols.map(() => '---').join('|')}|`, ...keys.map((k) => `| ${k} | ${aim(k)} | ${cols.map((c) => cell(k, table[c][k] ?? [])).join(' | ')} |`)].join('\n');
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'table.md'), text + '\n'); writeFileSync(join(out, 'scores.json'), JSON.stringify({ name, seconds, seeds, fps, table }));
  writeFileSync(join(out, 'shots.json'), JSON.stringify({ name, best: ceiling.shots, lists: jobs.map((j) => ({ director: j.d, what: j.what, ...j.options, shots: j.shots })) }));
  console.log(text);
}
if (process.argv.includes('--child')) await child();
else if (process.argv[1] && resolve(process.argv[1]) === HERE) { await main(); process.exit(0); }
