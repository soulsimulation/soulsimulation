// camera-reel/replay/contest.mjs: directors × seeds over one recording, a few processes at a time, and the table (README.md).
//
//   node tools/film/camera-reel/replay/contest.mjs --rec <file> --name "<world, day, how many Souls>" --out <folder>
//        [--directors today,stories] [--seeds 50] [--jobs 2] [--fps 20] [--openings 200] [--no-rates] [--no-openings]
//        [--code <name>=<checkout>[:<its recording>][?<query>]]   a director whose page code is in another checkout (it needs this folder too), switched on by `query`
//        [--camera 10]                                  so many seeds more for the line `camera`: a new view every … s, measured on the camera
//        [--again <shots.json>]                         take the lists of a contest held before where they are the same viewings by the same code; hold the rest
//        [--like-today]                                 let a director through that films as if it were not switched on (else that is an error)
//        [--of "<world and evening, or cast>"]          recordings of one of these count as one for a winner
//   node tools/film/camera-reel/replay/contest.mjs --verdict <scores.json> <scores.json> …   the rule for a winner, over several contests
import { fork } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { AHEAD, MANY, OTHER_WEIGHTS, OWNER, QUESTIONS, RULES, WINNER, SHARE, VIEW_S, WEIGHTS, WHOLE_SHARE, commonest, firstScene, meets, mostInterest, pictures, plainDirector, quantile, randomDirector, reference, sameChoices, score, tookMine, whole } from './score.mjs';
import { GRID } from './truth.mjs';
import { COUNTS, changedSince, codeOf, directorsOf, notSwitchedOn, ranWith, sameKey } from './code.mjs';

const HERE = fileURLToPath(import.meta.url), RATES = [10, 20, 30, 60];

/** One process: a queue of viewings with one checkout's code. */
async function child() {
  const at = (code, f) => import(pathToFileURL(join(code, 'tools/film/camera-reel/replay', f)).href);
  let box, shown;
  process.on('message', async (m) => {
    try {
      if (m.open) { const { load } = await at(m.open.code, 'recording.mjs'); box = await at(m.open.code, 'box.mjs'); shown = new box.Shown(load(m.open.rec)); process.send({ ready: true }); return; }
      const { shots, ms, spoken, views } = await box.run(shown, m.job.options); process.send({ id: m.job.id, shots, ms, spoken, views });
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

const PCT = new Set([...QUESTIONS, ...Object.keys(MANY), 'whole', 'over60', 'clean', 'nobody', 'views', 'storylines']), NUMBERS = ['clean', 'left', 'changes', 'hold', 'over60', 'length', 'view', 'camera', 'angles', 'nobody', 'views', 'first50', 'storylines'];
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
  const mean = (v) => v.reduce((x, y) => x + y, 0) / v.length, spread = (v) => { const m = mean(v); return v.length > 1 ? v.reduce((x, y) => x + (y - m) ** 2, 0) / (v.length - 1) / v.length : Infinity; }, by = mean(a) - mean(b), give = 1.96 * Math.sqrt(spread(a) + spread(b));
  let wins = 0; for (const x of a) for (const y of b) wins += x > y ? 1 : x === y ? .5 : 0;
  return { by, give, wins: wins / a.length / b.length, clear: Math.abs(by) > give };
}
/** The first Soul of each entry of a list, cut or glided to: by this two lists are one. */
const firstOnes = (l) => JSON.stringify(l.map((s) => pictures([s])[0].souls[0] ?? null));
/** Which lists film the same first Souls in the same order: for each its number. Fifty seeds that give one list are one viewing. */
export const listNumbers = (lists) => { const seen = new Map(); return lists.map((l) => { const k = firstOnes(l); if (!seen.has(k)) seen.set(k, seen.size); return seen.get(k); }); };
/** One value a different list: the mean of its seeds. */
const viewings = (values, lists) => { const by = new Map(); (values ?? []).forEach((v, i) => { if (v === null || v === undefined) return; const k = lists?.[i] ?? 'seed ' + i; by.set(k, [...by.get(k) ?? [], v]); }); return [...by.values()].map((v) => v.reduce((a, b) => a + b, 0) / v.length); };
const middleOf = (v, none = 0) => v.length ? v.reduce((a, b) => a + b, 0) / v.length : none;
/** How many lists film other first Souls, or the same in another order. */
export const different = (lists) => new Set(lists.map((l) => firstOnes(l))).size;
const signed = (d) => `${d.by >= 0 ? '+' : ''}${(d.by * 100).toFixed(1)}${Number.isFinite(d.give) ? ` ± ${(d.give * 100).toFixed(1)}${d.clear ? '' : ' (within the noise)'}` : ' (one list: no noise known)'}`;
/** At how many different moments an opening on or off one's own scene was judged (its list says when it opened), and the fewest that judge anything. */
const MOMENTS = 6, momentsOf = (m) => new Set((m?.took ?? []).flatMap((x, i) => x === null ? [] : [String(m.list[i]).split(' ')[0]])).size;
/** Of openings (`list`: when, with whose Soul, which list): the share that took it, by moment and Soul. */
const openings = (m) => { const by = new Map(); (m?.took ?? []).forEach((x, i) => { if (x === null || x === undefined) return; const [at, whose] = String(m.list[i]).split(' '), k = `${at} ${whose}`; by.set(k, [...by.get(k) ?? [], x]); }); return new Map([...by].map(([k, v]) => [k, middleOf(v)])); };
/** How a's openings lie to b's: moment by moment, only where both were judged with the same Soul, each moment one value however many different lists it gave. */
export function openingsAgainst(a, b) {
  const x = openings(a), y = openings(b), at = new Map(); for (const [k, v] of x) if (y.has(k)) { const t = k.split(' ')[0]; at.set(t, [...at.get(t) ?? [], v - y.get(k)]); }
  const d = [...at.values()].map((v) => middleOf(v)); if (d.length < MOMENTS) return null;
  const { by, give, clear } = against(d, d.map(() => 0)); return { by, give, wins: middleOf(d.map((v) => v > 0 ? 1 : v === 0 ? .5 : 0)), clear };
}
/** The rule for a winner on one recording: a against b by the owner's questions. */
export function duel(a, b) {
  const by = Object.fromEntries(WINNER.map((q) => {
    if (q.startsWith('mine')) { const d = openingsAgainst(a.mine?.[q], b.mine?.[q]); return [q, d && q === 'mineWorse' ? { ...d, by: 0 - d.by, wins: 1 - d.wins } : d]; } // (of `mineWorse` less is better)
    const x = viewings(a[q], a.list), y = viewings(b[q], b.list); return [q, x.length && y.length ? against(x, y) : null];
  }));
  return { by, ahead: !!by.best && by.best.by >= AHEAD - 1e-9, // (behind: clearly; or by AHEAD where one of the two has one list only and no noise is known)
    behind: WINNER.filter((q) => q !== 'best' && by[q] && by[q].by < 0 && (by[q].clear || (!Number.isFinite(by[q].give) && by[q].by <= 1e-9 - AHEAD))), camera: a.camera?.length && b.camera?.length ? [a, b].map((x) => middleOf(x.camera.map((s) => 60 / s))) : null, camps: middleOf(viewings(a.camped, a.list)) > middleOf(viewings(b.camped, b.list)) + 1e-9, quick: middleOf(viewings(a.view, a.list), Infinity) < VIEW_S };
}
/** The same over several contests: `[{ name, of, table }]`. */
export function verdict(contests, a, b) {
  const each = contests.map((c) => ({ name: c.name, of: c.of ?? c.name, ...duel(c.table[a], c.table[b]) })), worlds = [...new Set(each.map((e) => e.of))];
  // behind in five of six, however little each time (two pieces of one evening are one recording here too: their mean)
  const by = (w, q) => { const l = each.filter((e) => e.of === w && e.by[q]); return l.length ? l.reduce((s, e) => s + e.by[q].by, 0) / l.length : null; };
  const often = WINNER.filter((q) => { const v = worlds.map((w) => by(w, q)).filter((x) => x !== null); return q !== 'best' && v.length >= 6 && v.filter((x) => x < -1e-9).length >= v.length * 5 / 6 - 1e-9; });
  // the camera itself: over all recordings together no more new views a minute than the other, and in none more than a tenth more
  const seen = each.map((e, i) => [e.camera, contests[i].seconds ?? 1]).filter(([c]) => c), rate = (k) => seen.reduce((s, [c, l]) => s + c[k] * l, 0), more = rate(0) > rate(1) * (1 + 1e-9), restless = more || seen.some(([[x, y]]) => x > 1.1 * y + 1e-9);
  const judged = worlds.filter((w) => WINNER.every((q) => by(w, q) !== null) && each.some((e) => e.of === w && e.camera)).length, holds = each.every((e) => e.ahead && !e.behind.length && !e.quick && !e.camps) && !often.length && !restless;
  return { each, apart: worlds.length, judged, often, restless, better: holds && judged >= 6, holds, barred: [...each.flatMap((e) => bars(e).map((x) => `${e.name}: ${x}`)), ...often.map((q) => `in five of six recordings, however little: ${WORSE[q]}`), ...(more ? ['over all recordings together its camera takes more new views a minute'] : [])] };
}
/** Which rules bar a director on one recording, in words. To be barred is not to be worse: that is for the other's own line to say. */
const WORSE = { groups: 'it shows less of what groups do', rhythm: 'its rhythm is worse', stays: 'it leaves developing scenes more often', ends: 'it sees fewer scenes to the end', rules: 'it breaks more hard rules', mineTie: "it opens less often with the viewer's own Souls where two scenes are equal", mineWorse: "it opens more often with the viewer's own Souls where another scene is clearly better" };
export const bars = (d) => [...(d.ahead ? [] : [`it is not ahead by 3 points in interest shown (${signed(d.by.best)})`]), ...d.behind.map((q) => `${WORSE[q]} (${signed(d.by[q])})`), ...(d.quick ? ['its middle view is under 12 s'] : []), ...(d.camps ? ['it camps more'] : []), ...(d.camera && d.camera[0] > 1.1 * d.camera[1] + 1e-9 ? [`its camera takes over a tenth more new views a minute (${d.camera[0].toFixed(1)} against ${d.camera[1].toFixed(1)})`] : [])];
const duelLine = (d) => `${WINNER.map((q) => `\`${q}\` ${d.by[q] ? signed(d.by[q]) : 'not judged'}`).join(', ')}: ${d.ahead ? 'ahead on `best`' : 'NOT ahead on `best` by 3 points'}, ${d.behind.length ? `BEHIND on ${d.behind.map((q) => '`' + q + '`').join(', ')}` : 'not behind on the others'}${d.quick ? '; its middle view is under 12 s, so it cannot win' : ''}${d.camps ? '; it camps more, so it cannot win' : ''}; ${d.camera ? `new views a minute by the camera ${d.camera[0].toFixed(1)} against ${d.camera[1].toFixed(1)}` : 'the camera not measured'}. ${bars(d).length ? `Barred here: ${bars(d).join('; ')}` : 'Nothing bars it here'}`;

const ranLine = (r) => r ? `${r.commit}${r.query ? ` ?${r.query}` : ', no query'}, code ${r.code}` : 'nobody knows with what code';
/** What a director ran with over several contests, and whether that is one director: the same code and query everywhere, switched on. */
export const ranIn = (contests, d) => ({ line: [...new Set(contests.map((c) => ranLine(c.ran?.[d])))].join(' / '), one: new Set(contests.map((c) => c.ran?.[d] ? `${c.ran[d].code} ${c.ran[d].query}` : 'unknown')).size === 1 && !!contests[0].ran?.[d] && !contests.some((c) => c.like?.includes(d)) });

/** What the random directors draw from: the shot lengths of these viewings within the hard rules, and how many bodies a framing has. Where they never cut or show nobody: the shortest length, one body. */
export function drawnFrom(viewings) {
  const lengths = viewings.flatMap((l) => { const c = l.filter((p) => p.cut); return c.slice(1).map((x, k) => x.t - c[k].t); }).filter((l) => l >= RULES.least - .06 && l <= RULES.most + .06), sizes = viewings.flatMap((l) => l.map((p) => p.souls.length)).filter(Boolean);
  return { lengths: lengths.length ? lengths : [RULES.least], sizes: sizes.length ? sizes : [1] };
}
/** What `--again` can't use: the directors of a stored contest whose code, query or recording is another one now, so that all their viewings are held anew. */
export const notTaken = (old, ran) => Object.keys(ran).flatMap((d) => { const apart = old?.[d] ? ['code', 'query', 'rec'].filter((q) => old[d][q] !== ran[d][q]) : []; return apart.length ? [`NOTHING OF ${d} IS TAKEN FROM BEFORE: ${apart.map((q) => `its ${q} was "${old[d][q]}" and is "${ran[d][q]}"`).join(', ')}`] : []; });
/** Why these contests can't be compared, or null: counted by other sums, or by an unknown one. `now`: this checkout's. */
export const countedApart = (contests, now) => contests.every((c) => c.counted === now) ? null : `not all of these were counted by this checkout's rules (${now}): ${contests.map((c) => `${c.name} by ${c.counted ?? 'nobody knows which'}`).join(', ')}. Count their lists anew with --again, then ask for the verdict`;

/** Before any viewing: a recording a director brings along is read by this checkout too, and refused unless the same walls stand in it as in the contest's. */
export function everyRecording(directors, contests, rec, { load, sameWorld }) {
  for (const [d, { rec: file }] of directors) if (file !== rec) { let r; try { r = load(file); } catch (e) { throw new Error(`the recording of ${d} can't stand beside the contest's: ${e.message}`); } sameWorld(contests, r, d); }
}

async function main() {
  const counted = codeOf(resolve(HERE, '../../../../..'), COUNTS).sum; // (now: what this process has loaded)
  if (process.argv.includes('--verdict')) {
    const files = process.argv.slice(process.argv.indexOf('--verdict') + 1), contests = files.map((x) => JSON.parse(readFileSync(x, 'utf8'))), names = Object.keys(contests[0].table).filter((d) => contests.every((c) => c.table[d]));
    const apart = countedApart(contests, counted); if (apart) throw new Error(apart);
    for (const a of names.filter((d) => !d.startsWith('random'))) for (const b of names) if (a !== b) { for (const d of [a, b]) if (!d.startsWith('random')) { const r = ranIn(contests, d); console.log(`${r.one ? '' : 'NOT THE SAME CODE IN ALL OF THESE, or not switched on: '}${d}: ${r.line}`); } const v = verdict(contests, a, b); console.log(`${a} against ${b}: ${v.better ? 'BETTER' : v.holds ? `ahead everywhere, but in ${v.apart} independent recordings, ${v.judged} of them with every question judged, not 6` : 'not better, which is not to say worse'}${v.barred.length ? `. What bars it:\n${v.barred.map((x) => `  - ${x}`).join('\n')}` : ''}\n${v.each.map((e) => `  ${e.name}: ${duelLine(e)}`).join('\n')}`); }
    return;
  }
  const args = process.argv.slice(2), opt = (k, d) => { const i = args.indexOf('--' + k); return i >= 0 ? args[i + 1] : d; }, has = (k) => args.includes('--' + k);
  const rec = resolve(opt('rec', '')), out_ = resolve(opt('out', '')), name = opt('name'), here = resolve(HERE, '../../../../..');
  if (!opt('rec') || !opt('out') || !name) { console.error('usage: contest.mjs --rec <file> --name "<world, day, how many Souls>" --out <folder> [--directors today,stories] [--seeds 50] [--jobs 2] [--code <name>=<checkout>[:<recording>]]'); process.exit(2); }
  const { load, sameWorld } = await import('./recording.mjs'), { Shown, DIRECTORS } = await import('./box.mjs'), { truthFor } = await import('./truth.mjs');
  const own = load(rec), shown = new Shown(own), truth = truthFor(shown), seconds = Math.min(Number(opt('seconds', 1e9)), truth.seconds - 1), seeds = Number(opt('seeds', 50)), fps = Number(opt('fps', 20)), n = Number(opt('jobs', 2));
  const directors = directorsOf(opt('directors', 'today,stories').split(',').filter(Boolean), args.flatMap((a, i) => a === '--code' ? [args[i + 1]] : []), { here, rec, known: DIRECTORS }), names = [...directors.keys()], of = (d) => directors.get(d);
  everyRecording(directors, own, rec, { load, sameWorld });
  const ran = Object.fromEntries(names.map((d) => [d, ranWith(of(d))])); for (const [d, r] of Object.entries(ran)) console.error(`${d}: ${ranLine(r)}`);
  const at = moments(truth), soulOf = new Map([...shown.entityOf].map(([s, e]) => [e, s])), jobs = [], add = (d, what, options) => jobs.push({ ...of(d), d, what, options: { search: of(d).search, fps, ...options } });
  const rateSeeds = has('no-rates') ? 0 : Math.min(10, seeds), openings = has('no-openings') ? 0 : Number(opt('openings', 200));
  for (const d of names) {
    for (let s = 1; s <= seeds; s++) add(d, 'whole', { seed: s, seconds });
    for (let s = 1; s <= Math.min(seeds, Number(opt('camera', 0))); s++) add(d, 'camera', { seed: s, seconds });
    for (let s = 1; s <= rateSeeds; s++) for (const r of RATES) if (r !== fps) add(d, 'rate', { seed: s, seconds, fps: r });
    if (at.most) for (let s = 1; s <= openings; s++) add(d, 'opening', { seed: s, openS: at.most.at, seconds: 40 });
    if (openings) for (const [what, list] of [['tie', at.tie], ['worse', at.worse]]) for (const m of list) for (let s = 1; s <= 10; s++) { const k = what === 'tie' ? (s % 2 ? m.first.k : m.second.k) : m.second.k; add(d, what, { seed: s, openS: m.at, seconds: 40, mine: [soulOf.get(truth.ids[k])], owns: truth.ids[k] }); }
    // (is it switched on? The same without its query: three whole ones, and a few openings with one's own Souls)
    if (of(d).search) for (const [what, n] of [['whole', 3], ['tie', 4], ['worse', 4]]) for (const j of jobs.filter((x) => x.d === d && x.what === what).slice(0, n)) jobs.push({ ...j, what: 'bare', as: what, options: { ...j.options, search: '' } });
  }
  const old = opt('again') ? JSON.parse(readFileSync(opt('again'), 'utf8')) : null, before = new Map((old?.lists ?? []).map((l) => [sameKey(l, old.ran?.[l.director]), l])); before.delete(null);
  for (const j of jobs) { const l = before.get(sameKey({ what: j.what, ...j.options }, ran[j.d])); if (l) { j.shots = l.shots; j.views = l.views; } }
  const todo = jobs.filter((j) => !j.shots); if (old) console.error(`${jobs.length - todo.length} viewings taken from before, ${todo.length} held now${old.ran ? '' : ': the lists of before do not say what code they ran with'}`);
  for (const line of notTaken(old?.ran, ran)) console.error(line);
  if (todo.length) { const done = await runAll(todo, n, (s) => console.error(s)); todo.forEach((j, i) => { j.shots = done[i].shots; j.views = done[i].views; }); }
  const changed = changedSince(ran, directors); if (changed.length) throw new Error(`the code or the recording of ${changed.join(' and ')} was changed while the contest ran: its lists are not kept`);
  const keep = (ref) => { mkdirSync(out_, { recursive: true }); writeFileSync(join(out_, 'shots.json'), JSON.stringify({ name, ran, reference: ref, lists: jobs.map((j) => ({ director: j.d, what: j.what, ...j.options, shots: j.shots, ...(j.what === 'camera' ? { views: j.views } : {}) })) })); };
  keep(null); const like = notSwitchedOn(jobs);
  if (like.length && !has('like-today')) throw new Error(`${like.join(' and ')} films exactly as today's, or as its checkout without the query: is the name in the query right, and the code? (--like-today lets it through)`);
  const span = { from: 0, to: seconds }, ceiling = mostInterest(truth, span).interest, search = { ...span, ceiling, tries: 30_000, rounds: 6 };
  const many = (lists) => { const all = lists.map((l) => score(l, truth, { ceiling })), o = {}; for (const a of all) for (const [k, v] of Object.entries(a)) (o[k] ??= []).push(v); return o; };
  const wholes = new Map(names.map((d) => [d, jobs.filter((j) => j.d === d && j.what === 'whole')])), todays = (wholes.get('today') ?? []).map((j) => pictures(j.shots)); if (!todays.length) throw new Error('the random directors take their shot lengths and framings from today: have it among the directors');
  const { lengths, sizes } = drawnFrom(todays);
  const bodies = Object.entries(shown.frame(shown.first).records).filter(([, r]) => r.kind === 'human').map(([id]) => id), table = {}, distinct = {}, ALL = 'random, all bodies', SOULS = 'random, Souls', PLAIN = 'random, held 60 s';
  for (const [d, who] of [[ALL, [...new Set([...truth.ids, ...bodies])]], [SOULS, truth.ids]]) { const l = Array.from({ length: seeds }, (_, s) => randomDirector(truth, s + 1, { lengths, sizes, bodies: who, seconds })); table[d] = { ...many(l), list: listNumbers(l) }; distinct[d] = different(l); }
  { const l = Array.from({ length: seeds }, (_, s) => plainDirector(truth, s + 1, { seconds })); table[PLAIN] = { ...many(l), list: listNumbers(l) }; distinct[PLAIN] = different(l); }
  for (const d of names) {
    const mine = jobs.filter((j) => j.d === d), all = wholes.get(d), took = (w) => { const l = mine.filter((j) => j.what === w).map((j) => tookMine(j.shots, truth, j.options.openS, j.options.owns)).filter((x) => x !== null); return l.length ? l.filter(Boolean).length / l.length : null; };
    const each = (w) => { const l = mine.filter((j) => j.what === w), of = listNumbers(l.map((j) => j.shots)); return { took: l.map((j) => { const x = tookMine(j.shots, truth, j.options.openS, j.options.owns); return x === null ? null : +x; }), list: l.map((j, i) => `${j.options.openS} ${j.options.owns} ${of[i]}`) }; };
    distinct[d] = different(all.map((j) => j.shots));
    table[d] = { ...many(all.map((j) => j.shots)), sameRates: Array.from({ length: rateSeeds }, (_, i) => sameChoices([all[i].shots, ...mine.filter((j) => j.what === 'rate' && j.options.seed === i + 1).map((j) => j.shots)], truth, seconds)),
      opening: openings && at.most ? [commonest(mine.filter((j) => j.what === 'opening').map((j) => firstScene(j.shots, truth, j.options.openS)?.join() ?? 'none'))] : [], mineTie: [took('tie')], mineWorse: [took('worse')], list: listNumbers(all.map((j) => j.shots)), camera: mine.filter((j) => j.what === 'camera').map((j) => seconds / j.views.length), mine: { mineTie: each('tie'), mineWorse: each('worse') } };
  }
  // the reach of each question, which are out, the reference, the aims
  const cols = [ALL, SOULS, PLAIN, ...names], reach = {}, aims = {}, out = new Set(), notes = [], single = {};
  for (const q of QUESTIONS) {
    single[q] = reference(truth, { ...search, tries: 15_000, rounds: 2, weights: { ...Object.fromEntries(QUESTIONS.map((x) => [x, 0])), [q]: 1 } })?.s ?? null; reach[q] = single[q]?.[q] ?? null;
    const chance = quantile(real(table[SOULS][q]), .9);
    if (reach[q] === null && !cols.some((c) => real(table[c][q]).length)) { out.add(q); notes.push(`\`${q}\` is out: nothing to judge`); }
    else if (chance !== null && reach[q] !== null && q !== 'rules' && reach[q] <= chance + 1e-9) { const kept_ = OWNER.includes(q); if (!kept_) out.add(q); notes.push(`\`${q}\` ${kept_ ? 'stays in, named by the owner, though chance gets as far as any path found' : 'is out: chance gets as far as any path found'} (${show(q, chance)})`); }
  }
  const ref = reference(truth, { ...search, out }), others = Object.fromEntries(Object.entries(OTHER_WEIGHTS).map(([k, weights]) => [k, reference(truth, { ...search, out, weights })]));
  if (!ref) throw new Error('no path found keeps the hard rules');
  for (const q of QUESTIONS) { reach[q] = Math.max(reach[q] ?? -1, ref.s[q] ?? -1, ...Object.values(others).map((o) => o?.s[q] ?? -1)); if (reach[q] < 0) reach[q] = null; if (!out.has(q) && ref.s[q] !== null) aims[q] = SHARE * ref.s[q]; }
  for (const c of cols) { const t = table[c], row = (i) => Object.fromEntries(QUESTIONS.map((q) => [q, t[q][i]])); t.whole = t.best.map((_, i) => whole(row(i), WEIGHTS, out)); for (const [k, w] of Object.entries(OTHER_WEIGHTS)) t['whole ' + k] = t.best.map((_, i) => whole(row(i), w, out)); }
  const goal = WHOLE_SHARE * ref.whole, mean = (v) => v.reduce((a, b) => a + b, 0) / v.length, order = (k) => [...cols].sort((a, b) => mean(table[b][k]) - mean(table[a][k]));
  const beaten = cols.filter((c) => table[c].whole.some((v, i) => v > ref.whole + 1e-9 && !table[c].returns[i] && !table[c].short[i] && !table[c].past[i])), main_ = order('whole'), turns = Object.keys(OTHER_WEIGHTS).flatMap((w) => { const o = order('whole ' + w), pairs = []; for (let i = 0; i < main_.length; i++) for (let j = i + 1; j < main_.length; j++) if (o.indexOf(main_[i]) > o.indexOf(main_[j])) { const a = against(table[main_[i]].whole, table[main_[j]].whole), b = against(table[main_[j]]['whole ' + w], table[main_[i]]['whole ' + w]); pairs.push(`${main_[i]} against ${main_[j]}${a.clear && b.clear ? ' (CLEAR both ways)' : ' (within the noise in one of them)'}`); } return pairs.length ? [`- **THE ORDER TURNS** with \`${w}\`: ${pairs.join('; ')}`] : [`- \`${w}\`: the same order`]; });
  const row = (a) => `| ${a.join(' | ')} |`, pairs = names.flatMap((a) => [...names.filter((b) => b !== a && names.indexOf(b) < names.indexOf(a)), ALL, SOULS, PLAIN].map((b) => `- ${a} against ${b}: ${duelLine(duel(table[a], table[b]))}`));
  const text = [`**${name}**: ${truth.ids.length} Souls, ${bodies.length} bodies, ${truth.events.length} events, ${Math.round(seconds)} s, ${seeds} seeds a director, ${fps} frames a second. The middle of the seeds (10th to 90th in a hundred), and whether the middle meets the aim.`,
    `Ran with: ${names.map((d) => `${d} ${ranLine(ran[d])}`).join('; ')}.${like.length ? ` **FILMS AS IF IT WERE NOT SWITCHED ON: ${like.join(', ')}.**` : ''}`,
    `Different lists among the seeds: ${cols.map((c) => `${c} ${distinct[c]}`).join(', ')}.${cols.some((c) => distinct[c] < seeds / 5) ? ` **${cols.filter((c) => distinct[c] < seeds / 5).map((c) => `The ranges and intervals of ${c} say nothing: its ${seeds} seeds are ${distinct[c]} list${distinct[c] > 1 ? 's' : ''}`).join('. ')}.**` : ''}`, '',
    row(['Question', 'Weight', 'Reference', 'Reach', 'Aim', ...cols]), row(['---', '---', '---', '---', '---', ...cols.map(() => '---')]),
    ...QUESTIONS.flatMap((q) => [row([OWNER.includes(q) ? `**${q}**` : q, out.has(q) ? 'out' : WEIGHTS[q], show(q, ref.s[q]), show(q, reach[q]), aims[q] === undefined ? 'no aim' : show(q, aims[q]), ...cols.map((c) => cell(q, table[c][q], aims[q] === undefined ? null : (v) => v >= aims[q]))]),
      ...(q === 'rules' ? [['returns', 'of these jumps back'], ['short', 'of these shots too short'], ['camped', 'of these too long on one scene']].map(([k, n]) => row([`${n}, in 10 minutes`, '', show(k, ref.s[k]), '', '', ...cols.map((c) => cell(k, table[c][k]))])) : [])]),
    ...Object.keys(MANY).map((k) => row([k, '', '', '', `${MANY[k][0]} ${show(k, MANY[k][1])}`, ...cols.map((c) => { const m = table[c].mine?.[k], n = m && momentsOf(m); return !table[c][k] ? '' : m && n < MOMENTS ? `not judged (${n} moments)` : cell(k, table[c][k], (v) => meets(k, v)) + (m ? ` (${m.took.filter((x) => x !== null).length} openings at ${n} moments)` : ''); })])),
    ...NUMBERS.map((k) => row([k, '', show(k, ref.s[k]), '', '', ...cols.map((c) => k === 'camera' && !real(table[c][k]).length ? '' : cell(k, table[c][k]))])),
    row(['whole (a hint)', '', show('whole', ref.whole), '', show('whole', goal), ...cols.map((c) => cell('whole', table[c].whole, (v) => v >= goal))]),
    ...Object.entries(others).map(([k, o]) => row([`whole, \`${k}\``, '', show('whole', o?.whole), '', '', ...cols.map((c) => cell('whole', table[c]['whole ' + k]))])), '',
    `${notes.length ? notes.join('; ') : 'No question is out'}.`, '', 'By the rule for a winner (this recording alone; six independent ones are needed), points of difference:', ...pairs, '',
    `The whole is a hint and decides nothing. Best to worst on it: ${main_.map((c) => `${c} ${(mean(table[c].whole) * 100).toFixed(1)}`).join(', ')} (means). With other weights:`, ...turns,
    ...(beaten.length ? [`**The reference is not the best path**: a seed of ${beaten.join(' and ')} keeps the hard rules and beats it.`] : []), '',
    `Openings at ${at.most ? `${at.most.at} s, ${at.most.scenes} scenes` : 'no moment'}; ${at.tie.length} moments with two equal scenes, ${at.worse.length} with one clearly better. Random draws from ${lengths.length} shot lengths of today's, and from its framings of ${mean(sizes).toFixed(1)} bodies on average.`].join('\n');
  writeFileSync(join(out_, 'table.md'), text + '\n'); writeFileSync(join(out_, 'scores.json'), JSON.stringify({ name, of: opt('of') ?? name, seconds, seeds, fps, counted, ran, like, reference: { whole: ref.whole, ...ref.s }, reach, aims, goal, out: [...out], distinct, table }));
  keep(ref.shots);
  console.log(text);
}
if (process.argv.includes('--child')) await child();
else if (process.argv[1] && resolve(process.argv[1]) === HERE) { await main(); process.exit(0); }
