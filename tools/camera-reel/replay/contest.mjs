// camera-reel/replay/contest.mjs: directors × seeds over one recording, a few processes at a time, and the table (README.md).
//
//   node tools/camera-reel/replay/contest.mjs --rec <file> --name "<world, day, how many Souls>" --out <folder>
//        [--directors today,stories] [--seeds 50] [--jobs 2] [--fps 20] [--openings 200] [--no-rates] [--no-openings]
//        [--code <name>=<checkout>[:<its recording>]]   a director whose page code is in another checkout (it needs this folder too)
//        [--again <shots.json>]                         score the lists of a contest held before, without holding it again
import { fork } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { MANY, OTHER_WEIGHTS, QUESTIONS, RULES, SHARE, WEIGHTS, WHOLE_SHARE, commonest, firstChoice, meets, mostInterest, quantile, randomDirector, reference, sameChoices, score, tookMine, whole } from './score.mjs';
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

const PCT = new Set([...QUESTIONS, ...Object.keys(MANY), 'whole', 'nobody', 'views']), NUMBERS = ['nobody', 'views', 'first50', 'length', 'returns', 'short', 'long', 'angles'];
const show = (k, v) => v === null || v === undefined ? 'none' : v === Infinity ? 'never' : PCT.has(k) ? Math.round(v * 100) + ' %' : v.toFixed(1);
const real = (v) => (v ?? []).filter((x) => x !== null && x !== undefined);
/** The middle of the seeds, their 10th to 90th in a hundred, and (with `ok`) whether the middle meets the aim. */
export function cell(k, values, ok = null) {
  const v = real(values);
  if (!v.length) return 'nothing to judge';
  const mid = quantile(v, .5), a = quantile(v, .1), b = quantile(v, .9);
  return `${show(k, mid)}${v.length > 1 && show(k, a) !== show(k, b) ? ` (${show(k, a)} to ${show(k, b)})` : ''}${ok === null ? '' : ok(mid) ? ', yes' : ', no'}`;
}
/** How a lies to b: the difference of their means with its 95 % interval, and how often a seed of a beats one of b (a draw counts half). */
export function against(a, b) {
  const mean = (v) => v.reduce((x, y) => x + y, 0) / v.length, spread = (v) => { const m = mean(v); return v.length > 1 ? v.reduce((x, y) => x + (y - m) ** 2, 0) / (v.length - 1) / v.length : 0; }, by = mean(a) - mean(b), give = 1.96 * Math.sqrt(spread(a) + spread(b));
  let wins = 0; for (const x of a) for (const y of b) wins += x > y ? 1 : x === y ? .5 : 0;
  return { by, give, wins: wins / a.length / b.length, clear: Math.abs(by) > give };
}
const points = (d) => `${d.by >= 0 ? '+' : ''}${(d.by * 100).toFixed(1)} ± ${(d.give * 100).toFixed(1)} points, wins ${Math.round(d.wins * 100)} % of the pairs${d.clear ? '' : ' (within the noise)'}`;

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
  if (opt('again')) { const { lists } = JSON.parse(readFileSync(opt('again'), 'utf8')); if (lists.length !== jobs.length) throw new Error(`that contest had ${lists.length} viewings, this one ${jobs.length}: give the same --directors, --code, --seeds and --openings`); jobs.forEach((x, i) => { const l = lists[i]; if (l.director !== x.d || l.what !== x.what || l.seed !== x.options.seed) throw new Error(`viewing ${i} was another one`); x.shots = l.shots; }); }
  else { const done = await runAll(jobs, n, (s) => console.error(s)); jobs.forEach((j, i) => { j.shots = done[i].shots; }); }
  // the reference, the reach of each question, the aims
  const span = { from: 0, to: seconds }, ceiling = mostInterest(truth, span).interest, search = { ...span, ceiling, tries: 40_000, rounds: 8 }, ref = reference(truth, search);
  const others = Object.fromEntries(Object.entries(OTHER_WEIGHTS).map(([k, weights]) => [k, reference(truth, { ...search, weights })]));
  const many = (lists) => { const all = lists.map((l) => score(l, truth, { ceiling })), o = { whole: [] }; for (const k of Object.keys(OTHER_WEIGHTS)) o['whole ' + k] = []; for (const a of all) { for (const [k, v] of Object.entries(a)) (o[k] ??= []).push(v); o.whole.push(whole(a)); for (const [k, w] of Object.entries(OTHER_WEIGHTS)) o['whole ' + k].push(whole(a, w)); } return o; };
  const ownLengths = jobs.filter((j) => j.d === 'today' && j.what === 'whole').flatMap((j) => j.shots.slice(0, -1).map((s) => s.to - s.from)).filter((l) => l >= RULES.least - .06 && l <= RULES.most + .06); if (!ownLengths.length) throw new Error('the random directors take their shot lengths from today: have it among the directors');
  const bodies = Object.entries(shown.frame(shown.first).records).filter(([, r]) => r.kind === 'human').map(([id]) => id), table = {}, ALL = 'random, all bodies', SOULS = 'random, Souls';
  for (const [d, who] of [[ALL, [...new Set([...truth.ids, ...bodies])]], [SOULS, truth.ids]]) table[d] = many(Array.from({ length: seeds }, (_, s) => randomDirector(truth, s + 1, { lengths: ownLengths, bodies: who, seconds })));
  for (const d of names) {
    const mine = jobs.filter((j) => j.d === d), all = mine.filter((j) => j.what === 'whole'), took = (w) => { const l = mine.filter((j) => j.what === w).map((j) => tookMine(j.shots, truth, j.options.openS, j.options.owns)).filter((x) => x !== null); return l.length ? l.filter(Boolean).length / l.length : null; };
    table[d] = { ...many(all.map((j) => j.shots)), sameRates: Array.from({ length: rateSeeds }, (_, i) => sameChoices([all[i].shots, ...mine.filter((j) => j.what === 'rate' && j.options.seed === i + 1).map((j) => j.shots)], seconds)),
      opening: openings && at.most ? [commonest(mine.filter((j) => j.what === 'opening').map((j) => { const f = firstChoice(j.shots, truth); return f ? f.key.startsWith('conversation') ? [...f.souls].sort().join() : f.souls[0] : 'none'; }))] : [], mineTie: [took('tie')], mineWorse: [took('worse')] };
  }
  const cols = [ALL, SOULS, ...names], reach = {}, aims = {}, dropped = [];
  for (const q of QUESTIONS) {
    if (ref.s[q] === null) { reach[q] = null; dropped.push(`\`${q}\`: nothing to judge`); continue; }
    reach[q] = Math.max(ref.s[q], ...Object.values(others).map((o) => o.s[q] ?? 0), reference(truth, { ...search, tries: 15_000, rounds: 2, weights: { ...Object.fromEntries(QUESTIONS.map((x) => [x, 0])), [q]: 1 } })?.s[q] ?? 0);
    const chance = quantile(real(table[SOULS][q]), .9);
    if (q !== 'rules' && chance !== null && reach[q] <= chance + 1e-9) dropped.push(`\`${q}\`: the most any path found reaches is ${show(q, reach[q])}, chance gets as far (${show(q, chance)})`); else aims[q] = SHARE * ref.s[q];
  }
  const goal = WHOLE_SHARE * ref.whole, mean = (v) => v.reduce((a, b) => a + b, 0) / v.length, order = (k) => [...cols].sort((a, b) => mean(table[b][k]) - mean(table[a][k]));
  const beaten = cols.filter((c) => Math.max(...table[c].whole) > ref.whole + 1e-9), main_ = order('whole'), turns = Object.keys(OTHER_WEIGHTS).flatMap((w) => { const o = order('whole ' + w), pairs = []; for (let i = 0; i < main_.length; i++) for (let j = i + 1; j < main_.length; j++) if (o.indexOf(main_[i]) > o.indexOf(main_[j])) { const a = against(table[main_[i]].whole, table[main_[j]].whole), b = against(table[main_[j]]['whole ' + w], table[main_[i]]['whole ' + w]); pairs.push(`${main_[i]} against ${main_[j]}${a.clear && b.clear ? ' (CLEAR both ways)' : ' (within the noise in one of them)'}`); } return pairs.length ? [`- **THE ORDER TURNS** with \`${w}\`: ${pairs.join('; ')}`] : [`- \`${w}\`: the same order`]; });
  const row = (a) => `| ${a.join(' | ')} |`, vs = (k) => names.flatMap((d) => [ALL, SOULS].map((r) => `- ${d} against ${r}, \`${k}\`: ${points(against(real(table[d][k]), real(table[r][k])))}`));
  const text = [`**${name}**: ${truth.ids.length} Souls, ${bodies.length} bodies, ${truth.events.length} events, ${Math.round(seconds)} s, ${seeds} seeds a director, ${fps} frames a second. The middle of the seeds (10th to 90th in a hundred), and whether the middle meets the aim.`, '',
    row(['Question', 'Weight', 'Reference', 'Reach', 'Aim', ...cols]), row(['---', '---', '---', '---', '---', ...cols.map(() => '---')]),
    ...QUESTIONS.map((q) => row([q, WEIGHTS[q], show(q, ref.s[q]), show(q, reach[q]), aims[q] === undefined ? 'no aim' : show(q, aims[q]), ...cols.map((c) => cell(q, table[c][q], aims[q] === undefined ? null : (v) => v >= aims[q]))])),
    row(['**whole**', '', show('whole', ref.whole), '', show('whole', goal), ...cols.map((c) => cell('whole', table[c].whole, (v) => v >= goal))]),
    ...Object.entries(others).map(([k, o]) => row([`whole, \`${k}\``, '', show('whole', o.whole), '', '', ...cols.map((c) => cell('whole', table[c]['whole ' + k]))])),
    ...Object.keys(MANY).map((k) => row([k, '', '', '', `${MANY[k][0]} ${show(k, MANY[k][1])}`, ...cols.map((c) => table[c][k] ? cell(k, table[c][k], (v) => meets(k, v)) : '')])),
    ...NUMBERS.map((k) => row([k, '', show(k, ref.s[k]), '', '', ...cols.map((c) => cell(k, table[c][k]))])), '',
    `No aim here: ${dropped.length ? dropped.join('; ') : 'none dropped'}.`, `Best to worst on the whole: ${main_.map((c) => `${c} ${(mean(table[c].whole) * 100).toFixed(1)}`).join(', ')} (means). With other weights:`, ...turns,
    ...(beaten.length ? [`**The reference is not the best path**: a seed of ${beaten.join(' and ')} beats it.`] : []), '', ...vs('whole'), ...vs('best'), '',
    `Openings at ${at.most ? `${at.most.at} s, ${at.most.scenes} scenes` : 'no moment'}; ${at.tie.length} moments with two equal scenes, ${at.worse.length} with one clearly better. Random draws from ${ownLengths.length} shot lengths of today's.`].join('\n');
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'table.md'), text + '\n'); writeFileSync(join(out, 'scores.json'), JSON.stringify({ name, seconds, seeds, fps, reference: { whole: ref.whole, ...ref.s }, reach, aims, goal, table }));
  writeFileSync(join(out, 'shots.json'), JSON.stringify({ name, reference: ref.shots, lists: jobs.map((j) => ({ director: j.d, what: j.what, ...j.options, shots: j.shots })) }));
  console.log(text);
}
if (process.argv.includes('--child')) await child();
else if (process.argv[1] && resolve(process.argv[1]) === HERE) { await main(); process.exit(0); }
