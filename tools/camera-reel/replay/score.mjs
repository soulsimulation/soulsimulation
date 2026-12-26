// camera-reel/replay/score.mjs: a shot list against what truly happened (truth.mjs). Every measure is defined in README.md; the
// definitions and aims were fixed before the first score. A shot: `{ from, to, key, souls, beats: [{ at, souls }] }`, seconds.
import { rng } from '../../../apps/web/src/WorldTour.ts';
import { GRID } from './truth.mjs';

export const RULES = { least: 6, talkLeast: 3, most: 60 };
/** Each measure's aim: `[at least | at most, number]`. */
export const AIMS = { air: ['>=', .85], nobody: ['<=', 0], first50: ['<=', 8], first90: ['<=', 15], developing: ['<', .1], reason: ['>=', .8], ends: ['>=', .8], groups: ['>=', .9], returns: ['<=', 0], main: ['>=', .95], length: ['in', 12, 25], short: ['<=', 0], long: ['<=', 0], angles: null, sameRates: ['>=', .95], opening: ['<=', .4], mineTie: ['>=', .7], mineWorse: ['<', .1], best: ['>=', .75] };
export const met = (k, v) => { const a = AIMS[k]; return !a || v === null ? null : a[0] === '>=' ? v >= a[1] : a[0] === '<=' ? v <= a[1] : a[0] === '<' ? v < a[1] : v >= a[1] && v <= a[2]; };

export const quantile = (v, p) => { const s = [...v].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(p * s.length))] : null; };
const share = (n, of) => of ? n / of : null;
/** The Souls the framing shows at `t`. */
export const soulsAt = (shot, t) => { let s = shot.beats?.[0]?.souls ?? shot.souls; for (const b of shot.beats ?? []) if (b.at <= t + 1e-6 && b.souls) s = b.souls; return s; };

/** Who is on screen each half second, from `openS` into the recording. */
function screen(shots, truth, openS) {
  const out = new Array(truth.n).fill(null);
  for (const s of shots) for (let q = Math.ceil((s.from + openS) / GRID - 1e-6); q < Math.min(truth.n, (s.to + openS) / GRID - 1e-6); q++) if (q >= 0) out[q] = { shot: s, souls: soulsAt(s, q * GRID - openS) };
  return out;
}
const worthOf = (truth, souls, q) => { let m = 0; for (const id of souls) { const k = truth.index.get(id); if (k !== undefined) m = Math.max(m, truth.worth[k][q] ?? 0); } return m; };

export function score(shots, truth, { openS = 0, ceiling = null } = {}) {
  const view = screen(shots, truth, openS), qs = view.map((v, q) => [v, q]).filter(([v]) => v), span = qs.length * GRID, per10 = 600 / span;
  const known = (souls) => souls.filter((id) => truth.index.has(id));
  let live = 0, shown = 0, nobody = 0, interest = 0, airOn = 0, main = 0;
  for (const [v, q] of qs) {
    const on = known(v.souls), anyone = truth.raw.some((r) => r[q] > 0);
    if (anyone) { live++; if (on.some((id) => truth.raw[truth.index.get(id)][q] > 0)) shown++; }
    if (v.souls.length && !on.length) nobody++;
    interest += worthOf(truth, on, q) * GRID;
    if (on.length) { airOn++; const k = truth.index.get(on[0]), r = truth.scene[q][k]; let top = 0; truth.scene[q].forEach((x, j) => { if (x === r) top = Math.max(top, truth.own[j][q]); }); if (truth.own[k][q] >= top - 1e-6) main++; }
  }
  const from = qs[0]?.[1] * GRID, to = from + span, seen = (who, a, b) => { for (let q = Math.max(0, Math.floor(a / GRID)); q < Math.min(truth.n, b / GRID); q++) if (view[q]?.souls.some((id) => who.includes(id))) return Math.max(0, q * GRID - a); return Infinity; };
  const firsts = truth.events.filter((e) => e.at >= from && e.at < to - 20).map((e) => seen(e.who, e.at, e.end + 10));
  const groups = truth.items.filter((i) => (i.what === 'talk' || i.what === 'activity') && i.souls.length > 1 && Math.min(i.end, to) - Math.max(i.since, from) >= 60).map((i) => { const a = Math.max(i.since, from); return a + 120 > to ? null : seen(i.souls, a, a + 120) < Infinity; }).filter((x) => x !== null);
  // the cuts
  const cuts = []; let angles = 0;
  for (let k = 1; k < shots.length; k++) shots[k].key === shots[k - 1].key ? angles++ : cuts.push({ at: shots[k].from + openS, was: shots[k - 1], now: shots[k] });
  const sceneAt = (souls, t) => { const q = Math.max(0, Math.min(truth.n - 1, Math.floor(t / GRID))), r = new Set(known(souls).map((id) => truth.scene[q][truth.index.get(id)])); return truth.ids.filter((_, j) => r.has(truth.scene[q][j])); };
  const marks = (who, a, b, only = () => true) => truth.marks.filter((m) => m.at > a && m.at <= b && only(m) && m.who.some((id) => who.includes(id)));
  const mean = (souls, a, s) => { let sum = 0, n = 0; for (let q = Math.ceil(a / GRID); q < Math.min(truth.n, (a + s) / GRID); q++) { sum += worthOf(truth, known(souls), q); n++; } return n ? sum / n : 0; };
  let reason = 0, away = 0, developing = 0, did = 0, onEnd = 0, returns = 0;
  const left = [];
  for (const c of cuts) {
    const old = soulsAt(c.was, c.at - openS - .01), next = soulsAt(c.now, c.at - openS + .01), a = sceneAt(old, c.at - .01), b = sceneAt(next, c.at);
    if (marks([...a, ...b], c.at - 2, c.at + 1.1).length) reason++;
    if (a.length) {
      away++;
      if (marks(a, c.at, c.at + 5).length && mean(next, c.at, 6) < 1.25 * mean(old, c.at, 6)) developing++;
      const first = known(old)[0], k = truth.index.get(first);
      let busy = false; for (let q = Math.max(0, Math.ceil((c.at - 10) / GRID)); q < c.at / GRID; q++) if (truth.raw[k][q] >= 2) busy = true;
      if (busy) { did++; const q = Math.min(truth.n - 1, Math.ceil(c.at / GRID)); if (truth.raw[k][q] < 2 && marks([first], c.at - 2.01, c.at, (m) => !m.begins).length) onEnd++; }
    }
    const back = left.findLast((l) => c.at - l.at < 120 && l.who.some((id) => b.includes(id)));
    if (b.length && back && !a.some((id) => b.includes(id)) && !marks(b, back.at, c.at + 1.1, (m) => m.begins).length) returns++;
    if (a.length) left.push({ at: c.at, who: a });
  }
  // lengths (the last shot is cut off by the end of the time)
  const done = shots.slice(0, -1), lengths = done.map((s) => s.to - s.from);
  const turns = (s, n) => s.to - s.from >= RULES.talkLeast && !!n && truth.items.some((i) => i.what === 'talk' && i.since <= s.to + openS && i.end >= s.to + openS && soulsAt(n, n.from)[0] !== soulsAt(s, s.from)[0] && i.souls.includes(soulsAt(n, n.from)[0]) && i.souls.includes(soulsAt(s, s.from)[0]));
  const short = done.filter((s, k) => s.to - s.from < RULES.least - .06 && !turns(s, shots[k + 1])).length;
  const top = ceiling ?? bestPath(truth, { from, to }).interest;
  return { air: share(shown, live), nobody: share(nobody, qs.length), first50: quantile(firsts, .5), first90: quantile(firsts, .9), developing: share(developing, away), reason: share(reason, cuts.length), ends: share(onEnd, did), groups: share(groups.filter(Boolean).length, groups.length), returns: returns * per10, main: share(main, airOn), length: quantile(lengths, .5), short: short * per10, long: lengths.filter((l) => l > RULES.most + .06).length * per10, angles: angles * per10, best: top ? interest / top : null };
}

/** `lead`: the one drawn stays the first of the framing; else the one worth the most then is. */
const listOf = (truth, picks, lead = false) => picks.map(({ a, b, k }) => { const beats = []; for (let q = a; q < b; q++) { const r = truth.scene[q][k], first = (id) => lead && id === truth.ids[k] ? Infinity : truth.own[truth.index.get(id)][q], souls = truth.ids.filter((_, j) => truth.scene[q][j] === r).sort((x, y) => first(y) > first(x) ? 1 : first(y) < first(x) ? -1 : 0).slice(0, 6); if (beats.at(-1)?.souls.join() !== souls.join()) beats.push({ at: q * GRID, souls }); } return { from: a * GRID, to: b * GRID, key: 'soul:' + truth.ids[k], souls: beats[0].souls, beats }; });

/** The path of shots that shows the most, knowing everything: 6 to 60 s each, the next on another Soul. */
const CUT = 1e-3; // (only so that of equal paths the one with the fewest cuts is taken)
export function bestPath(truth, { from = 0, to = truth.seconds } = {}) {
  const a = Math.ceil(from / GRID - 1e-6), b = Math.min(truth.n, Math.round(to / GRID)), n = b - a, lo = RULES.least / GRID, hi = RULES.most / GRID, m = truth.ids.length;
  const sum = truth.worth.map((w) => { const s = new Float64Array(n + 1); for (let q = 0; q < n; q++) s[q + 1] = s[q] + w[a + q] * GRID; return s; });
  // the two best ways to have a shot end at each time, on two different Souls
  const best = Array.from({ length: n + 1 }, () => []); best[0] = [{ v: 0, k: -1, at: 0, prev: null }];
  for (let t = 1; t <= n; t++) {
    const c = [];
    for (let k = 0; k < m; k++) {
      let top = null;
      for (let len = t === n ? 1 : lo; len <= Math.min(hi, t); len++) { const p = best[t - len].find((x) => x.k !== k); if (!p) continue; const v = p.v + sum[k][t] - sum[k][t - len] - CUT; if (!top || v > top.v) top = { v, k, at: t, prev: p }; }
      if (top) c.push(top);
    }
    best[t] = c.sort((x, y) => y.v - x.v).slice(0, 2);
  }
  const picks = []; let x = best[n][0] ?? null;
  for (; x?.prev; x = x.prev) picks.unshift({ a: a + x.prev.at, b: a + x.at, k: x.k });
  return { interest: picks.reduce((s, p) => s + sum[p.k][p.b - a] - sum[p.k][p.a - a], 0), shots: listOf(truth, picks) };
}

/** The floor: shots of 6 to 24 s on Souls drawn at random. */
export function randomDirector(truth, seed) {
  const next = rng(seed), picks = []; let q = 0, last = -1;
  while (q < truth.n) { const len = Math.round((6 + 18 * next()) / GRID); let k = Math.floor(next() * truth.ids.length); if (k === last && truth.ids.length > 1) k = (k + 1) % truth.ids.length; picks.push({ a: q, b: Math.min(truth.n, q + len), k }); q += len; last = k; }
  return listOf(truth, picks, true);
}

const keyAt = (shots, t) => shots.find((s) => t >= s.from - 1e-6 && t < s.to - 1e-6)?.key ?? null;
/** The share of half seconds in which all these lists film the same choice. */
export function sameChoices(lists, seconds) {
  let same = 0, n = 0;
  for (let t = 0; t < seconds - 1e-6; t += GRID, n++) if (new Set(lists.map((l) => keyAt(l, t))).size === 1) same++;
  return share(same, n);
}
/** The share of the commonest among first choices. */
export function commonest(firsts) { const n = new Map(); for (const f of firsts) n.set(f, (n.get(f) ?? 0) + 1); return share(Math.max(0, ...n.values()), firsts.length); }
/** The first choice of Souls a Soul has (a town view, or a body nobody plays, is none). */
export const firstChoice = (shots, truth) => shots.find((s) => s.souls.some((id) => truth.index.has(id))) ?? null;
/** Whether the first choice after opening at `openS` is the scene of the viewer's Soul `mine`; null when no Souls were chosen. */
export function tookMine(shots, truth, openS, mine) {
  const f = firstChoice(shots, truth);
  if (!f) return null;
  const r = truth.scene[Math.min(truth.n - 1, Math.round((openS + f.from) / GRID))];
  return f.souls.some((id) => truth.index.has(id) && r[truth.index.get(id)] === r[truth.index.get(mine)]);
}
