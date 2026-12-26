// camera-reel/replay/score.mjs: a shot list against what truly happened (truth.mjs): the questions, their weights, the reference path
// the aims are taken from, and the random directors. Everything here is defined in README.md, "Definitions"; the rule for the
// aims and the weights were fixed there first. A shot: `{ from, to, key, souls, beats: [{ at, souls }] }`, seconds.
import { rng } from '../../../apps/web/src/WorldTour.ts';
import { GRID } from './truth.mjs';

export const RULES = { least: 6, talkLeast: 3, most: 60, back: 120 };
export const WEIGHTS = { best: 4, air: 2, first15: 2, first8: 1, stays: 2, reason: 2, ends: 1, groups: 1, main: 1, rhythm: 1, rules: 3 };
export const QUESTIONS = Object.keys(WEIGHTS);
export const OTHER_WEIGHTS = {
  equal: Object.fromEntries(QUESTIONS.map((q) => [q, 1])),
  craft: { best: 2, air: 1, first15: 1, first8: 1, stays: 3, reason: 3, ends: 3, groups: 1, main: 1, rhythm: 2, rules: 3 },
  events: { best: 4, air: 2, first15: 3, first8: 2, stays: 0, reason: 0, ends: 0, groups: 2, main: 1, rhythm: 0, rules: 1 },
};
/** An aim is this share of what the reference reaches: for one question, and for the whole. */
export const SHARE = .85, WHOLE_SHARE = .9;
/** The aims about many viewings, which no single path can answer. */
export const MANY = { sameRates: ['>=', .95], opening: ['<=', .4], mineTie: ['>=', .7], mineWorse: ['<', .1] };
export const meets = (k, v) => { const [how, x] = MANY[k]; return how === '>=' ? v >= x : how === '<=' ? v <= x : v < x; };

export const quantile = (v, p) => { const s = [...v].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(p * s.length))] : null; };
const share = (n, of) => of ? n / of : null;
/** The weighted mean of the questions that have something to judge. */
export function whole(s, weights = WEIGHTS) { let sum = 0, of = 0; for (const q of QUESTIONS) if (s[q] !== null && s[q] !== undefined && weights[q]) { sum += weights[q] * s[q]; of += weights[q]; } return of ? sum / of : null; }
/** The Souls the framing shows at `t`. */
export const soulsAt = (shot, t) => { let s = shot.beats?.[0]?.souls ?? shot.souls; for (const b of shot.beats ?? []) if (b.at <= t + 1e-6 && b.souls) s = b.souls; return s; };

// --- what is asked of the truth again and again, worked out once
const kept = new WeakMap();
function facts(truth) {
  let f = kept.get(truth);
  if (f) return f;
  const { n, ids, raw, own, scene, marks } = truth, live = new Uint8Array(n), top = ids.map(() => new Uint8Array(n)), framing = ids.map(() => new Array(n));
  for (let q = 0; q < n; q++) {
    const by = new Map();
    for (let k = 0; k < ids.length; k++) { if (raw[k][q] > 0) live[q] = 1; const l = by.get(scene[q][k]); if (l) l.push(k); else by.set(scene[q][k], [k]); }
    for (const l of by.values()) {
      l.sort((a, b) => own[b][q] - own[a][q] || a - b);
      const all = l.slice(0, 6).map((k) => ids[k]); let same = framing[l[0]][q - 1]; if (!same || same.length !== all.length || same.some((x, i) => x !== all[i])) same = all;
      for (const k of l) { framing[k][q] = same; top[k][q] = own[k][q] >= own[l[0]][q] - 1e-6 ? 1 : 0; }
    }
  }
  kept.set(truth, f = { live, top, framing, at: marks.map((m) => m.at) });
  return f;
}
const firstAfter = (at, t) => { let a = 0, b = at.length; while (a < b) { const m = (a + b) >> 1; if (at[m] > t) b = m; else a = m + 1; } return a; };
/** Whether something of worth 2 or 3 begins or ends for one of `who` after `a`, up to `b`. */
function marked(truth, who, a, b, begins = null) {
  const { at } = facts(truth);
  for (let i = firstAfter(at, a); i < at.length && at[i] <= b; i++) { const m = truth.marks[i]; if ((begins === null || !!m.begins === begins) && m.who.some((id) => who.includes(id))) return true; }
  return false;
}
const known = (truth, souls) => souls.filter((id) => truth.index.has(id));
const worthOf = (truth, souls, q) => { let m = 0; for (const id of souls) { const k = truth.index.get(id); if (k !== undefined && truth.worth[k][q] > m) m = truth.worth[k][q]; } return m; };
const sceneOf = (truth, souls, t) => { const q = Math.max(0, Math.min(truth.n - 1, Math.floor(t / GRID))), r = new Set(known(truth, souls).map((id) => truth.scene[q][truth.index.get(id)])); return r.size ? truth.ids.filter((_, j) => r.has(truth.scene[q][j])) : []; };
const mean = (truth, souls, a, s) => { let sum = 0, n = 0; for (let q = Math.ceil(a / GRID); q < Math.min(truth.n, (a + s) / GRID); q++) { sum += worthOf(truth, souls, q); n++; } return n ? sum / n : 0; };
/** One choice at `t`, from a framing of `old` to one of `next`: what the questions about cuts ask of it. */
export function choiceAt(truth, old, next, t) {
  const was = sceneOf(truth, old, t - .01), now = sceneOf(truth, next, t), out = { was, now, reason: marked(truth, [...was, ...now], t - 2, t + 1.1), away: was.length > 0, leaves: false, did: false, onEnd: false };
  if (!was.length) return out;
  out.leaves = marked(truth, was, t, t + 5) && mean(truth, next, t, 6) < 1.25 * mean(truth, old, t, 6);
  const first = known(truth, old)[0], r = truth.raw[truth.index.get(first)];
  for (let q = Math.max(0, Math.ceil((t - 10) / GRID)); q < t / GRID; q++) if (r[q] >= 2) out.did = true;
  out.onEnd = out.did && r[Math.min(truth.n - 1, Math.ceil(t / GRID))] < 2 && marked(truth, [first], t - 2.01, t, false);
  return out;
}
/** Whether a choice of the scene `now` at `t` jumps back: `left`: the scenes left before, `{ at, who }`; nothing has begun there since. */
export function jumpsBack(truth, left, was, now, t) {
  if (!now.length || was.some((id) => now.includes(id))) return false;
  for (let i = left.length - 1; i >= 0 && t - left[i].at < RULES.back; i--) if (left[i].who.some((id) => now.includes(id))) return !marked(truth, now, left[i].at, t + 1.1, true);
  return false;
}

/** Every question and number of README.md. `ceiling`: the most interest any path shows (`mostInterest`). `openS`: when the list begins. */
export function score(shots, truth, { openS = 0, ceiling = null } = {}) {
  const { live, top } = facts(truth), q0 = Math.max(0, Math.ceil((shots[0].from + openS) / GRID - 1e-6)), view = new Array(truth.n).fill(null);
  let anyone = 0, shown = 0, nobody = 0, views = 0, interest = 0, airOn = 0, main = 0, span = 0;
  for (const s of shots) {
    const a = Math.max(0, Math.ceil((s.from + openS) / GRID - 1e-6)), b = Math.min(truth.n, Math.ceil((s.to + openS) / GRID - 1e-6)), beats = s.beats?.length ? s.beats : [{ at: s.from, souls: s.souls }]; let i = 0;
    for (let q = a; q < b; q++) {
      while (i + 1 < beats.length && beats[i + 1].at <= q * GRID - openS + 1e-6) i++;
      const souls = view[q] = beats[i].souls; span++; let first = -1, does = false, w = 0;
      for (const id of souls) { const k = truth.index.get(id); if (k === undefined) continue; if (first < 0) first = k; if (truth.raw[k][q] > 0) does = true; if (truth.worth[k][q] > w) w = truth.worth[k][q]; }
      if (live[q]) { anyone++; if (does) shown++; }
      if (!souls.length) views++; else if (first < 0) nobody++;
      interest += w * GRID;
      if (first >= 0) { airOn++; main += top[first][q]; }
    }
  }
  const from = q0 * GRID, to = from + span * GRID, per10 = 600 / (span * GRID);
  const seen = (who, a, b) => { for (let q = Math.max(0, Math.floor(a / GRID)); q < Math.min(truth.n, b / GRID); q++) if (view[q]?.some((id) => who.includes(id))) return Math.max(0, q * GRID - a); return Infinity; };
  const firsts = []; for (const e of truth.events) if (e.at >= from && e.at < to - 20) firsts.push(seen(e.who, e.at, Math.max(e.end + 10, e.at + 15.5)));
  let groups = 0, groupsSeen = 0;
  for (const i of truth.items) { if ((i.what !== 'talk' && i.what !== 'activity') || i.souls.length < 2) continue; const a = Math.max(i.since, from); if (Math.min(i.end, to) - a < 60 || a + 120 > to) continue; groups++; if (seen(i.souls, a, a + 120) < Infinity) groupsSeen++; }
  // the cuts
  let choices = 0, angles = 0, reason = 0, away = 0, stays = 0, did = 0, onEnd = 0, returns = 0, short = 0, long = 0, broken = 0; const left = [], lengths = [];
  for (let k = 0; k < shots.length; k++) {
    const s = shots[k], was = shots[k - 1], length = s.to - s.from; let ok = true;
    if (was && was.key === s.key) angles++;
    else if (was) {
      const t = s.from + openS, c = choiceAt(truth, soulsAt(was, s.from - .01), soulsAt(s, s.from + .01), t);
      choices++; if (c.reason) reason++; if (c.away) { away++; if (!c.leaves) stays++; } if (c.did) { did++; if (c.onEnd) onEnd++; }
      if (jumpsBack(truth, left, c.was, c.now, t)) { returns++; ok = false; }
      if (c.was.length) left.push({ at: t, who: c.was });
    }
    if (k < shots.length - 1) { // (the last shot is cut off by the end of the time)
      lengths.push(length);
      if (length < RULES.least - .06 && !turns(truth, s, shots[k + 1], openS)) { short++; ok = false; }
      if (length > RULES.most + .06) { long++; ok = false; }
    }
    if (!ok) broken++;
  }
  const length = quantile(lengths, .5), most = ceiling ?? mostInterest(truth, { from, to }).interest;
  return { best: most ? interest / most : null, air: share(shown, anyone), first15: share(firsts.filter((x) => x <= 15).length, firsts.length), first8: share(firsts.filter((x) => x <= 8).length, firsts.length), stays: share(stays, away), reason: share(reason, choices), ends: share(onEnd, did),
    groups: share(groupsSeen, groups), main: share(main, airOn), rhythm: length === null ? null : length < 12 ? length / 12 : length > 25 ? 25 / length : 1, rules: share(shots.length - broken, shots.length),
    nobody: share(nobody, span), views: share(views, span), first50: quantile(firsts, .5), length, returns: returns * per10, short: short * per10, long: long * per10, angles: angles * per10 };
}
/** A shot of 3 s or more that ends because the speaker changes inside one talk. */
function turns(truth, s, next, openS) {
  if (s.to - s.from < RULES.talkLeast) return false;
  const a = soulsAt(s, s.from)[0], b = soulsAt(next, next.from)[0], t = s.to + openS;
  return a !== b && truth.items.some((i) => i.what === 'talk' && i.since <= t && i.end >= t && i.souls.includes(a) && i.souls.includes(b));
}

// --- paths. A path is a list of `{ a, b, k }`: Soul k from half second a to b.
/** A path as a shot list: its framings show the Soul's scene, the one worth the most first. */
export function listOf(truth, path) {
  const { framing } = facts(truth);
  return path.map(({ a, b, k }) => { const beats = []; for (let q = a; q < b; q++) if (!beats.length || framing[k][q] !== beats.at(-1).souls) beats.push({ at: q * GRID, souls: framing[k][q] }); return { from: a * GRID, to: b * GRID, key: 'soul:' + truth.ids[k], souls: beats[0].souls, beats }; });
}
/** The path with the highest sum of `gain[k]` (per half second) and `cut(from k, to k, at q)`, shots of 6 to 60 s, the next on
 *  another Soul: exact, for sums. */
function exactPath(truth, a, b, gain, cut) {
  const n = b - a, lo = RULES.least / GRID, hi = RULES.most / GRID, m = truth.ids.length, V = [], P = [], into = [], from = [];
  const sum = gain.map((w) => { const s = new Float64Array(n + 1); for (let q = 0; q < n; q++) s[q + 1] = s[q] + w[a + q]; return s; });
  for (let t = 0; t <= n; t++) {
    V.push(new Float64Array(m).fill(-Infinity)); P.push(new Int32Array(m)); into.push(new Float64Array(m).fill(t ? -Infinity : 0)); from.push(new Int32Array(m).fill(-1));
    for (let k = 0; k < m; k++) for (let len = t === n ? 1 : lo; len <= Math.min(hi, t); len++) { const v = into[t - len][k] + sum[k][t] - sum[k][t - len]; if (v > V[t][k]) { V[t][k] = v; P[t][k] = t - len; } }
    if (t && t < n) for (let j = 0; j < m; j++) if (V[t][j] > -Infinity) for (let k = 0; k < m; k++) if (k !== j) { const v = V[t][j] + cut(j, k, a + t); if (v > into[t][k]) { into[t][k] = v; from[t][k] = j; } }
  }
  const path = []; let t = n, k = 0; for (let j = 1; j < m; j++) if (V[n][j] > V[n][k]) k = j;
  while (t > 0) { const s = P[t][k]; path.unshift({ a: a + s, b: a + t, k }); k = from[s][k]; t = s; }
  return path;
}
const spanOf = (truth, from, to) => [Math.ceil(from / GRID - 1e-6), Math.min(truth.n, Math.round(to / GRID))];
/** The most interest any path of shots of 6 to 60 s shows, and that path. */
export function mostInterest(truth, { from = 0, to = truth.seconds } = {}) {
  const [a, b] = spanOf(truth, from, to), path = exactPath(truth, a, b, truth.worth, () => -.002); // (of equal paths the one with the fewest cuts)
  let interest = 0; for (const p of path) for (let q = p.a; q < p.b; q++) interest += truth.worth[p.k][q] * GRID;
  return { interest, path, shots: listOf(truth, path) };
}

/** The reference: the path with the highest whole under the hard rules that this search finds. Starts: exact paths for a sum that
 *  stands for the whole, at several prices of a cut; then changes at random (a cut moved, a shot given to another Soul, two joined, one
 *  split), each judged by `whole` itself, worse ones taken less and less often. */
export function reference(truth, { from = 0, to = truth.seconds, weights = WEIGHTS, tries = 12_000, rounds = 2, seed = 1, starts = [], ceiling = null } = {}) {
  const [a, b] = spanOf(truth, from, to), most = ceiling ?? mostInterest(truth, { from, to }).interest, next = rng(seed), m = truth.ids.length, lo = RULES.least / GRID, hi = RULES.most / GRID, { framing, live } = facts(truth);
  const judge = (path) => { const s = score(listOf(truth, path), truth, { ceiling: most }), broken = s.returns + s.short + s.long; return { path, s, v: whole(s, weights) - (broken ? .05 + .02 * broken * (b - a) * GRID / 600 : 0), ok: !broken }; };
  const seen = new Map(), cut = (j, k, q) => { const key = (q * m + j) * m + k; let c = seen.get(key); if (!c) { const x = choiceAt(truth, framing[j][q - 1], framing[k][q], q * GRID); seen.set(key, c = [x.reason ? 1 : 0, x.away ? (x.leaves ? -1 : 1) : 0, x.did ? (x.onEnd ? 1 : -1) : 0]); } return c; };
  const lives = live.subarray(a, b).reduce((x, y) => x + y, 0) || 1, pool = starts.map(judge), scale = (b - a) * GRID / 15; // (about so many cuts: what one is worth in the whole)
  for (const price of [0, .2, .5, 1, 2]) {
    const gain = truth.worth.map((w, k) => Array.from(w, (x, q) => weights.best * x * GRID / (most || 1) + weights.air * (truth.raw[k][q] > 0 ? 1 : 0) / lives));
    pool.push(judge(exactPath(truth, a, b, gain, (j, k, q) => { const [r, s, e] = cut(j, k, q); return (weights.reason * (r - .5) + weights.stays * s / 2 + weights.ends * e / 2 - price) / scale; })));
  }
  let best = null; const keep = (x) => { if (x.ok && (!best || x.v > best.v)) best = x; };
  pool.sort((x, y) => y.v - x.v).forEach(keep);
  const pick = (n) => Math.floor(next() * n), fits = (p) => p.every((s, i) => s.b - s.a <= hi && (s.b - s.a >= lo || i === p.length - 1) && s.b > s.a && (!i || p[i - 1].k !== s.k));
  for (let round = 0; round < rounds; round++) {
    let cur = pool[Math.min(round, pool.length - 1)];
    for (let i = 0; i < tries; i++) {
      const heat = .006 * (1 - i / tries) ** 2 + 1e-6, p = cur.path.map((x) => ({ ...x })), j = pick(p.length), what = next();
      if (what < .45 && j) { const d = (1 + pick(next() < .5 ? 3 : 20)) * (next() < .5 ? -1 : 1); p[j - 1].b += d; p[j].a += d; }
      else if (what < .65) p[j].k = pick(m);
      else if (what < .8 && j) { p[j - 1].b = p[j].b; p.splice(j, 1); }
      else { const s = p[j], at = s.a + lo + pick(Math.max(1, s.b - s.a - 2 * lo)); if (at >= s.b) continue; p.splice(j, 1, { a: s.a, b: at, k: next() < .5 ? s.k : pick(m) }, { a: at, b: s.b, k: pick(m) }); }
      if (!fits(p)) continue;
      const x = judge(p); if (x.v >= cur.v || next() < Math.exp((x.v - cur.v) / heat)) cur = x; keep(x);
    }
  }
  return best && { ...best, whole: whole(best.s, weights), shots: listOf(truth, best.path) };
}

/** A director by chance that keeps the hard rules: `lengths` (s) are drawn from (a director's own); `bodies`: whom it may film, by id. */
export function randomDirector(truth, seed, { lengths, bodies = truth.ids, seconds = truth.seconds }) {
  const next = rng(seed), n = Math.min(truth.n, Math.round(seconds / GRID)), { framing } = facts(truth), left = [], out = []; let q = 0, last = null;
  const shows = (id, x) => { const k = truth.index.get(id); return k === undefined ? [id] : [id, ...framing[k][x].filter((o) => o !== id)].slice(0, 6); };
  while (q < n) {
    const can = bodies.filter((id) => { if (id === last) return false; const now = sceneOf(truth, [id], q * GRID), was = last === null ? [] : sceneOf(truth, [last], q * GRID - .01); return !jumpsBack(truth, left, was, now, q * GRID); });
    const s = out.at(-1), len = Math.max(RULES.least / GRID, Math.round(lengths[Math.floor(next() * lengths.length)] / GRID));
    const more = s && !can.length ? Math.min(len, RULES.most / GRID - Math.round((s.to - s.from) / GRID)) : 0; // (nobody to go to: it goes on, 60 s at most)
    const from = can.length ? can : bodies.filter((x) => x !== last || bodies.length === 1), id = more > 0 ? last : from[Math.floor(next() * from.length)], end = Math.min(n, q + (more > 0 ? more : len));
    const beats = []; for (let x = q; x < end; x++) { const souls = shows(id, x); if (beats.at(-1)?.souls.join() !== souls.join()) beats.push({ at: x * GRID, souls }); }
    if (more > 0) { s.to = end * GRID; s.beats.push(...beats); }
    else { if (last !== null) { const was = sceneOf(truth, [last], q * GRID - .01); if (was.length) left.push({ at: q * GRID, who: was }); } out.push({ from: q * GRID, to: end * GRID, key: 'soul:' + id, souls: beats[0].souls, beats }); last = id; }
    q = end;
  }
  return out;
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
