// camera-reel/replay/score.mjs: a shot list against what truly happened (truth.mjs): the questions, their weights, the reference path
// the aims are taken from, and the random directors. Everything here is defined in README.md, "Definitions"; the rule for the
// aims and the weights were fixed there first. A shot: `{ from, to, key, souls, beats: [{ at, souls }] }`, seconds.
import { rng } from '../../../../apps/web/src/camera/WorldTour.ts';
import { DOES, GRID, takesPart } from './truth.mjs';

export const RULES = { least: 6, talkLeast: 3, most: 60, back: 120 }, NEAR_M = 8;
/** What a picture holds: Souls of one scene, or within FRAME_M of one another, PICTURE_MOST at most. One view for more than RULES.most earns half
 *  as much every further FADE_S. */
export const FRAME_M = 12, PICTURE_MOST = 6, FADE_S = 30;
/** The middle view lasts this long or more. A scene is stayed with for CAMP_S at most while another group that has
 *  been at it for WAITS_S was not in the picture for CAMP_S; coming back to the scene within CAMP_S goes on with its clock. */
export const VIEW_S = 12, CAMP_S = 120, WAITS_S = 60;
const fade = (age) => age <= RULES.most ? 1 : .5 ** ((age - RULES.most) / FADE_S);
export const WEIGHTS = { best: 4, air: 2, first15: 2, first8: 1, stays: 2, reason: 2, ends: 1, groups: 1, main: 1, rhythm: 1, rules: 3 };
export const QUESTIONS = Object.keys(WEIGHTS);
/** Named by the owner: never out because chance gets as far. */
export const OWNER = ['best', 'groups', 'rhythm', 'stays', 'ends'];
/** What the rule for a winner looks at; ahead on `best` means by this much. */
export const WINNER = [...OWNER, 'rules', 'mineTie', 'mineWorse'], AHEAD = .03;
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
/** The weighted mean of the questions that are not `out` and have something to judge. */
export function whole(s, weights = WEIGHTS, out = null) { let sum = 0, of = 0; for (const q of QUESTIONS) if (s[q] !== null && s[q] !== undefined && weights[q] && !out?.has(q)) { sum += weights[q] * s[q]; of += weights[q]; } return of ? sum / of : null; }
/** The Souls the framing shows at `t`. */
export const soulsAt = (shot, t) => { let s = shot.beats?.[0]?.souls ?? shot.souls; for (const b of shot.beats ?? []) if (b.at <= t + 1e-6 && b.souls) s = b.souls; return s; };

// --- what is asked of the truth again and again, worked out once
const kept = new WeakMap(), DEAD = 5 / GRID, summed = (v) => v.sort((a, b) => b - a).reduce((a, x, i) => a + x / (i + 1), 0);
function facts(truth) {
  let f = kept.get(truth);
  if (f) return f;
  const { n, ids, raw, own, scene, marks } = truth, bytes = () => ids.map(() => new Uint8Array(n)), live = new Uint8Array(n), groupOn = new Uint8Array(n), groups = new Array(n);
  const top = bytes(), recent = bytes(), group = bytes(), elsewhere = bytes(), framing = ids.map(() => new Array(n)), framed = ids.map(() => new Array(n)), shown = ids.map(() => new Float32Array(n)), places = ids.map(() => []), busyFor = ids.map(() => new Int32Array(n)), groupFor = ids.map(() => new Int32Array(n)), members = ids.map(() => new Array(n)), last = ids.map(() => -Infinity);
  for (let q = 0; q < n; q++) {
    const by = new Map(); let doing = 0; for (let k = 0; k < ids.length; k++) if (raw[k][q] >= 2) busyFor[k][q] = (q ? busyFor[k][q - 1] : 0) + 1;
    for (let k = 0; k < ids.length; k++) { if (raw[k][q] >= DOES) { live[q] = 1; last[k] = q; doing++; } const l = by.get(scene[q][k]); if (l) l.push(k); else by.set(scene[q][k], [k]); }
    for (const l of by.values()) {
      const who = l.map((k) => ids[k]), was = members[l[0]][q - 1], all = was && was.length === who.length && was.every((x, i) => x === who[i]) ? was : who;
      const inn = l.filter((k) => raw[k][q] >= DOES).length, two = l.filter((k) => raw[k][q] >= 2).length >= 2, near = l.some((k) => q - last[k] <= DEAD);
      if (two) { groupOn[q] = 1; (groups[q] ??= []).push(l.slice()); }
      l.sort((a, b) => own[b][q] - own[a][q] || a - b);
      for (const k of l) {
        // (the framing of a Soul: itself first, then those of its scene who are worth the most)
        const rest = l.filter((x) => x !== k).slice(0, PICTURE_MOST - 1).sort((a, b) => a - b), ks = [k, ...rest], old = framed[k][q - 1];
        if (old && old.length === ks.length && old.every((x, i) => x === ks[i])) { framed[k][q] = old; framing[k][q] = framing[k][q - 1]; } else { framed[k][q] = ks; framing[k][q] = ks.map((x) => ids[x]); }
        shown[k][q] = summed(ks.map((x) => own[x][q])); members[k][q] = all; top[k][q] = own[k][q] >= own[l[0]][q] - 1e-6 ? 1 : 0; recent[k][q] = near ? 1 : 0; group[k][q] = two ? 1 : 0; groupFor[k][q] = two ? (q ? groupFor[k][q - 1] : 0) + 1 : 0; elsewhere[k][q] = doing > inn ? 1 : 0;
      }
    }
  }
  kept.set(truth, f = { live, top, framing, framed, shown, places, members, recent, group, groupOn, groups, busyFor, groupFor, elsewhere, at: marks.map((m) => m.at) });
  return f;
}
const firstAfter = (at, t) => { let a = 0, b = at.length; while (a < b) { const m = (a + b) >> 1; if (at[m] > t) b = m; else a = m + 1; } return a; };
/** Whether there is news for one of `who` after `a`, up to `b`. */
function marked(truth, who, a, b, begins = null) {
  const { at } = facts(truth);
  for (let i = firstAfter(at, a); i < at.length && at[i] <= b; i++) { const m = truth.marks[i]; if ((begins === null || !!m.begins === begins) && m.who.some((id) => who.includes(id))) return true; }
  return false;
}
const slot = (truth, t) => Math.max(0, Math.min(truth.n - 1, Math.floor(t / GRID)));
/** The Souls a picture that names `souls` can hold at half second `q`, as places in `truth.ids`: the first, and of the others those of its scene and
 *  those within FRAME_M of everybody in it already, PICTURE_MOST at most. Whoever else is named is not in it. */
export function inPicture(truth, souls, q) {
  const f = facts(truth), out = [], scene = truth.scene[q], at = (k) => f.places[k][q] === undefined ? f.places[k][q] = truth.place(truth.ids[k], q * GRID) : f.places[k][q];
  if (souls.length) { const k = truth.index.get(souls[0]); if (k !== undefined && f.framing[k][q] === souls) return f.framed[k][q]; }
  for (const id of souls) {
    const k = truth.index.get(id); if (k === undefined || out.includes(k)) continue;
    const p = out.length && scene[k] !== scene[out[0]] ? at(k) : null;
    if (!out.length || scene[k] === scene[out[0]] || (p && out.every((o) => { const x = at(o); return x && Math.hypot(x[0] - p[0], x[1] - p[1], x[2] - p[2]) <= FRAME_M; }))) out.push(k);
    if (out.length === PICTURE_MOST) break;
  }
  return out;
}
const worthOf = (truth, souls, q) => { let m = 0; for (const k of inPicture(truth, souls, q)) if (truth.worth[k][q] > m) m = truth.worth[k][q]; return m; };
/** All the Souls of the scenes in a picture of `souls` at `t`; none for a town view or a body nobody plays. */
export function sceneOf(truth, souls, t) {
  const { members } = facts(truth), q = slot(truth, t); let out = null, more = null;
  for (const k of inPicture(truth, souls, q)) { if ((more ?? out)?.includes(truth.ids[k])) continue; if (!out) out = members[k][q]; else more = [...more ?? out, ...members[k][q]]; }
  return more ?? out ?? [];
}
const mean = (truth, souls, a, s) => { let sum = 0, n = 0; for (let q = Math.ceil(a / GRID); q < Math.min(truth.n, (a + s) / GRID); q++) { sum += worthOf(truth, souls, q); n++; } return n ? sum / n : 0; };
/** Whether two pictures show a common scene (or the same body nobody plays, or a view each). */
const sameSeen = (was, now, old, next) => was.length || now.length ? was.some((id) => now.includes(id)) : (!old.length && !next.length) || old.some((id) => next.includes(id));
/** From a picture of `old` to one of `next` at `t`: whether the scene changes, and what the questions ask of that. `since`: when the scene left came into the picture.
 *  `did`: something worth 2 or more went on in it meanwhile; `ended`: nothing does any more; `clean`: that ended within the last 2 s. */
export function changeAt(truth, old, next, t, since = t - 10) {
  const was = sceneOf(truth, old, t - .01), now = sceneOf(truth, next, t), out = { was, now, same: sameSeen(was, now, old, next), reason: false, away: false, leaves: false, did: false, ended: false, clean: false };
  if (out.same) return out;
  out.reason = marked(truth, [...was, ...now], t - 2, t + 1.1);
  if (!was.length) return out;
  out.away = true;
  const then = mean(truth, next, t, 6), better = then > 0 && then >= 1.25 * mean(truth, old, t, 6), end = Math.min(truth.n - 1, Math.ceil(t / GRID));
  out.leaves = !better && marked(truth, was, t, t + 5);
  let last = -Infinity; for (const id of was) { const r = truth.raw[truth.index.get(id)]; for (let q = Math.max(0, Math.ceil(since / GRID - 1e-6)); q < t / GRID; q++) if (r[q] >= 2) { out.did = true; if (q > last) last = q; } }
  out.ended = out.did && !was.some((id) => truth.raw[truth.index.get(id)][end] >= 2);
  out.clean = out.ended && t - (last + 1) * GRID <= 2 + 1e-6;
  if (better && !out.ended) out.did = false;
  return out;
}
/** Whether a change to the scene `now` at `t` jumps back: `left`: the scenes left before, `{ at, who }`; nothing has begun there since, and it is not the turn of `now`:
 *  something goes on there, something went on in the scene `was` that is left for it (in the picture since `since`), and nobody busy outside the picture has waited longer. */
export function jumpsBack(truth, left, now, t, was = [], since = t - 10) {
  if (!now.length) return false;
  for (let i = left.length - 1; i >= 0 && t - left[i].at < RULES.back; i--) if (left[i].who.some((id) => now.includes(id))) return !marked(truth, now, left[i].at, t + 1.1, true) && !itsTurn(truth, left, now, t, was, since);
  return false;
}
function itsTurn(truth, left, now, t, was, since) {
  if (!was.some((id) => { const r = truth.raw[truth.index.get(id)]; for (let q = Math.max(0, Math.ceil(since / GRID - 1e-6)); q < t / GRID; q++) if (r[q] >= 2) return true; return false; })) return false;
  const { busyFor } = facts(truth), q = slot(truth, t), wait = (id) => { const busy = busyFor[truth.index.get(id)][q] * GRID; if (!busy) return 0; const seen = left.findLast((l) => l.who.includes(id)); return seen ? Math.min(busy, t - seen.at) : busy; };
  const mine = Math.max(...now.map(wait));
  return mine > 0 && !truth.ids.some((id) => !now.includes(id) && !was.includes(id) && wait(id) > mine + GRID);
}
/** The pictures of a list, one after the other: `{ t, souls, cut }`; the director's own names are not read. A close-up (size C) holds its first Soul only. */
export function pictures(shots) {
  const out = [], put = (t, souls, cut) => { const l = out.at(-1); if (cut || !l || l.souls.length !== souls.length || l.souls.some((x, i) => x !== souls[i])) out.push({ t, souls, cut }); };
  const held = (souls, scale) => scale === 'C' && souls.length > 1 ? souls.slice(0, 1) : souls;
  for (const s of shots) { const at0 = (s.beats ?? []).findLast((b) => b.at <= s.from + 1e-6 && b.souls); put(s.from, held(soulsAt(s, s.from), at0?.scale ?? s.beats?.[0]?.scale ?? s.scale), s.cut !== false); /* (glided to: no cut, though the list begins a new entry with each new choice) */ for (const b of s.beats ?? []) if (b.souls && b.at > s.from + 1e-6 && b.at < s.to - 1e-6) put(b.at, held(b.souls, b.scale ?? s.scale), false); }
  return out;
}

/** The views of a list, `[{ from, to, since }]`: each has another Soul in front, another size (`scale`), or another side (a beat the shot list
 *  calls `angle`) than the one before. `since`: when its 60 s began; a view of under 6 s does not begin them anew, nor does what is seen again after it. */
export function viewsOf(shots, openS = 0) {
  const end = shots.at(-1).to + openS, out = [];
  const put = (t, souls, scale, side) => { const l = out.at(-1), first = souls[0] ?? null; if (l && l.first === first && l.scale === scale && !side) return; if (l) l.to = t; out.push({ from: t, to: end, since: t, first, scale, side }); };
  for (const s of shots) { let first = true; for (const b of s.beats?.length ? s.beats : [s]) { const at = first ? s.from : b.at; if (!first && (at <= s.from + 1e-6 || at >= s.to - 1e-6)) continue; put(at + openS, b.souls ?? s.souls, b.scale ?? s.scale ?? null, b.beat === 'angle'); first = false; } }
  let before = null; out.forEach((v, i) => { if (before && ((v.to - v.from < RULES.least - .06 && i < out.length - 1) || (v.first === before.first && v.scale === before.scale && !v.side))) v.since = before.since; else before = v; });
  return out;
}

/** Every question and number of README.md. `ceiling`: the most interest any path shows (`mostInterest`). `openS`: when the list begins.
 *  `chosen`: the viewer chose to stay with this scene (a channel), so nobody camps. */
export function score(shots, truth, { openS = 0, ceiling = null, chosen = false } = {}) {
  const f = facts(truth), { live, top, group, groupOn } = f, pics = pictures(shots), q0 = Math.max(0, Math.ceil((shots[0].from + openS) / GRID - 1e-6)), end = shots.at(-1).to + openS, view = new Array(truth.n).fill(null);
  let anyone = 0, shown = 0, nobody = 0, views = 0, interest = 0, airOn = 0, main = 0, span = 0, together = 0, togetherOn = 0;
  // the changes of scene, and the holds between them
  let changes = 0, angles = 0, reason = 0, away = 0, leaves = 0, did = 0, ended = 0, clean = 0, returns = 0; const left = [], holds = [{ from: pics[0].t + openS }];
  for (let i = 1; i < pics.length; i++) {
    const p = pics[i], t = p.t + openS, c = changeAt(truth, pics[i - 1].souls, p.souls, t, holds.at(-1).from);
    if (c.same) { if (p.cut) angles++; continue; }
    changes++; if (c.reason) reason++; if (c.away) away++; if (c.leaves) leaves++; if (c.did) { did++; if (c.ended) ended++; if (c.clean) clean++; }
    if (jumpsBack(truth, left, c.now, t, c.was, holds.at(-1).from)) returns++;
    if (c.was.length) left.push({ at: t, who: c.was });
    holds.at(-1).to = t; holds.push({ from: t });
  }
  holds.at(-1).to = end;
  const looks = viewsOf(shots, openS), middle = quantile(looks.slice(0, -1).map((v) => v.to - v.from), .5) ?? end - looks[0].from; let look = 0;
  const campQ = CAMP_S / GRID, onAir = new Int32Array(truth.ids.length), airedAt = new Int32Array(truth.ids.length).fill(-1e9), inAt = new Int32Array(truth.ids.length).fill(q0); let camped = 0, over = 0, campAt = -1e9; // (of each Soul: how long its scene has been on air, when it last was, when the Soul itself was in the picture)
  let h = 0, good = 0, past = 0, over60 = 0; for (const x of holds) if (x.to - x.from > RULES.most + .06) over60 += x.to - x.from;
  for (let i = 0; i < pics.length; i++) {
    const { souls } = pics[i], a = Math.max(0, Math.ceil((pics[i].t + openS) / GRID - 1e-6)), b = Math.min(truth.n, Math.ceil((i + 1 < pics.length ? pics[i + 1].t + openS : end) / GRID - 1e-6)); for (let q = a; q < b; q++) {
      const t = q * GRID; while (h + 1 < holds.length && holds[h].to <= t + 1e-6) h++;
      while (look + 1 < looks.length && looks[look].to <= t + 1e-6) look++;
      const ks = inPicture(truth, souls, q), framed = ks.length > 0 && f.framed[ks[0]][q] === ks, age = t - looks[look].since; view[q] = framed ? souls : ks.map((k) => truth.ids[k]); span++; let does = false, w = 0, two = false, near = false, other = ks.length > 0;
      for (const k of ks) { if (truth.raw[k][q] >= DOES) does = true; if (group[k][q]) two = true; if (f.recent[k][q]) near = true; if (!f.elsewhere[k][q]) other = false; }
      if (!ks.length) { if (souls.length) nobody++; else views++; other = !!live[q]; } else { airOn++; main += top[ks[0]][q]; }
      // of a scene the picture earns what the Souls it holds are worth together; of several near one another, the best one
      let part = 0; for (const k of framed ? ks.slice(0, 1) : ks) { const x = framed ? f.shown[k][q] : summed(ks.filter((o) => truth.scene[q][o] === truth.scene[q][k]).map((o) => truth.own[o][q])); if (x > w) w = x; if (group[k][q]) part = Math.max(part, Math.min(1, x / truth.worth[k][q])); }
      interest += w * fade(age) * GRID;
      let stay = 0; for (let k = 0; k < onAir.length; k++) if (ks.some((o) => truth.scene[q][o] === truth.scene[q][k])) { if (q - airedAt[k] > campQ) onAir[k] = 0; onAir[k]++; airedAt[k] = q; if (onAir[k] > stay) stay = onAir[k]; }
      for (const k of ks) inAt[k] = q;
      if (!chosen && stay > campQ && groupOn[q] && f.groups[q].some((g) => g.every((k) => q - inAt[k] >= campQ) && g.some((k) => f.groupFor[k][q] * GRID >= WAITS_S))) { if (q - campAt > campQ) over = 0; campAt = q; if (over++ % (60 / GRID) === 0) camped++; }
      if (groupOn[q]) { together++; if (two) togetherOn += part; }
      if (live[q]) {
        anyone++; if (does) shown++;
        const x = holds[h], old = age > RULES.most + .06, late = old && other && (ks.length < 2 || outside(truth, souls, q)); if (late) past++;
        if (near && !late && (h === holds.length - 1 || x.to - x.from >= RULES.least - .06)) good++;
      }
    }
  }
  const from = q0 * GRID, to = from + span * GRID, per10 = 600 / (span * GRID);
  const seen = (who, a, b) => { for (let q = Math.max(0, Math.floor(a / GRID)); q < Math.min(truth.n, b / GRID); q++) if (view[q]?.some((id) => who.includes(id))) return Math.max(0, q * GRID - a); return Infinity; };
  const firsts = []; for (const e of truth.events) if (e.at >= from && e.at < to - 20) firsts.push(seen(e.who, e.at, Math.max(e.end + 10, e.at + 15.5)));
  let lines = 0, linesSeen = 0;
  for (const i of truth.items) { if ((i.what !== 'talk' && i.what !== 'activity') || i.souls.length < 2) continue; const a = Math.max(i.since, from); if (Math.min(i.end, to) - a < 60 || a + 120 > to) continue; lines++; if (seen(i.souls, a, a + 120) < Infinity) linesSeen++; }
  // the shots, from cut to cut
  let short = 0; const cuts = pics.filter((p) => p.cut), lengths = cuts.slice(1).map((c, k) => c.t - cuts[k].t);
  lengths.forEach((l, k) => { if (l < RULES.least - .06 && !turns(truth, cuts[k].souls, cuts[k + 1].souls, l, cuts[k + 1].t + openS)) short++; });
  const most = ceiling ?? mostInterest(truth, { from, to }).interest, tenth = (n) => Math.max(0, 1 - n * per10 / 10);
  return { best: most ? interest / most : null, air: share(shown, anyone), first15: share(firsts.filter((x) => x <= 15).length, firsts.length), first8: share(firsts.filter((x) => x <= 8).length, firsts.length), stays: tenth(leaves), reason: share(reason, changes), ends: share(ended, did),
    groups: share(togetherOn, together), main: share(main, airOn), rhythm: anyone ? good / anyone * Math.min(1, middle / VIEW_S) : null, rules: tenth(returns + short + camped),
    left: leaves * per10, changes: changes * per10, hold: quantile(holds.slice(0, -1).map((x) => x.to - x.from), .5) ?? end - holds[0].from, over60: over60 / (end - holds[0].from), length: quantile(lengths, .5), angles: angles * per10, returns: returns * per10, short: short * per10, camped: camped * per10, view: middle, clean: share(clean, did), nobody: share(nobody, span), views: share(views, span), first50: quantile(firsts, .5), storylines: share(linesSeen, lines), past };
}
/** Whether somebody does something outside all scenes of a picture. */
const outside = (truth, souls, q) => { const s = sceneOf(truth, souls, q * GRID); return truth.ids.some((id, k) => truth.raw[k][q] >= DOES && !s.includes(id)); };
/** A shot of 3 s or more that ends because the speaker changes inside one talk. */
function turns(truth, a, b, length, t) {
  if (length < RULES.talkLeast) return false;
  return a[0] !== b[0] && truth.items.some((i) => i.what === 'talk' && i.since <= t && i.end >= t && takesPart(i, a[0], t - .01) && takesPart(i, b[0], t - .01));
}

// --- paths. A path is a list of `{ a, b, k }`: Soul k from half second a to b.
/** A path as a shot list: its framings show the Soul, and with it those of its scene who are worth the most; each shot has another size than the last. */
export function listOf(truth, path) {
  const { framing } = facts(truth);
  return path.map(({ a, b, k }, i) => { const beats = [], scale = i % 2 ? 'W' : 'M'; for (let q = a; q < b; q++) if (!beats.length || framing[k][q] !== beats.at(-1).souls) beats.push({ at: q * GRID, scale, souls: framing[k][q] }); return { from: a * GRID, to: b * GRID, key: 'soul:' + truth.ids[k], souls: beats[0].souls, beats }; });
}
/** The path with the highest sum of `gain[k]` (per half second) and `cut(from k, to k, at q)`, shots of 6 to 60 s, the next on
 *  another Soul or on the same in a new framing: exact, for sums. */
function exactPath(truth, a, b, gain, cut) {
  const n = b - a, lo = RULES.least / GRID, hi = RULES.most / GRID, m = truth.ids.length, V = [], P = [], into = [], from = [];
  const sum = gain.map((w) => { const s = new Float64Array(n + 1); for (let q = 0; q < n; q++) s[q + 1] = s[q] + w[a + q]; return s; });
  for (let t = 0; t <= n; t++) {
    V.push(new Float64Array(m).fill(-Infinity)); P.push(new Int32Array(m)); into.push(new Float64Array(m).fill(t ? -Infinity : 0)); from.push(new Int32Array(m).fill(-1));
    for (let k = 0; k < m; k++) for (let len = t === n ? 1 : lo; len <= Math.min(hi, t); len++) { const v = into[t - len][k] + sum[k][t] - sum[k][t - len]; if (v > V[t][k]) { V[t][k] = v; P[t][k] = t - len; } }
    if (t && t < n) for (let j = 0; j < m; j++) if (V[t][j] > -Infinity) for (let k = 0; k < m; k++) { const v = V[t][j] + cut(j, k, a + t); if (v > into[t][k]) { into[t][k] = v; from[t][k] = j; } }
  }
  const path = []; let t = n, k = 0; for (let j = 1; j < m; j++) if (V[n][j] > V[n][k]) k = j;
  while (t > 0) { const s = P[t][k]; path.unshift({ a: a + s, b: a + t, k }); k = from[s][k]; t = s; }
  return path;
}
const spanOf = (truth, from, to) => [Math.ceil(from / GRID - 1e-6), Math.min(truth.n, Math.round(to / GRID))];
/** The most interest any path of shots of 6 to 60 s shows, and that path. */
export function mostInterest(truth, { from = 0, to = truth.seconds } = {}) {
  const [a, b] = spanOf(truth, from, to), { shown } = facts(truth), path = exactPath(truth, a, b, shown, () => -.002); // (of equal paths the one with the fewest cuts)
  let interest = 0; for (const p of path) for (let q = p.a; q < p.b; q++) interest += shown[p.k][q] * GRID;
  return { interest, path, shots: listOf(truth, path) };
}

/** The reference: the path with the highest whole (without the questions that are `out`) under the hard rules, no hold past 60 s among
 *  them, that this search finds. Starts: exact paths for a sum that stands for the whole, at several prices of a cut; then changes at random (a
 *  cut moved, a shot given to another Soul, two joined, one split), each judged by `whole` itself, worse ones taken less and less often. */
export function reference(truth, { from = 0, to = truth.seconds, weights = WEIGHTS, out = null, tries = 12_000, rounds = 2, seed = 1, ceiling = null } = {}) {
  const [a, b] = spanOf(truth, from, to), most = ceiling ?? mostInterest(truth, { from, to }).interest, next = rng(seed), m = truth.ids.length, lo = RULES.least / GRID, hi = RULES.most / GRID, { framing, live } = facts(truth), S = (b - a) * GRID;
  const judge = (path) => { const s = score(listOf(truth, path), truth, { ceiling: most }), broken = (s.returns + s.short + s.camped) * S / 600 + s.past / 10; return { path, s, v: (whole(s, weights, out) ?? 0) - (broken ? .05 + .02 * broken : 0), ok: !broken }; };
  const seen = new Map(), cut = (j, k, q) => { const key = (q * m + j) * m + k; let c = seen.get(key); if (!c) { const x = changeAt(truth, framing[j][q - 1], framing[k][q], q * GRID); seen.set(key, c = x.same ? [.5, 0, 0] : [x.reason ? 1 : 0, x.leaves ? 1 : 0, x.did ? (x.ended ? 1 : -1) : 0]); } return c; };
  const lives = live.subarray(a, b).reduce((x, y) => x + y, 0) || 1, pool = [], scale = S / 15, w = (q) => out?.has(q) ? 0 : weights[q]; // (scale: about so many cuts)
  for (const price of [0, .2, .5, 1, 2]) {
    const gain = facts(truth).shown.map((r, k) => Array.from(r, (x, q) => w('best') * x * GRID / (most || 1) + w('air') * (truth.raw[k][q] >= DOES ? 1 : 0) / lives));
    pool.push(judge(exactPath(truth, a, b, gain, (j, k, q) => { const [r, l, e] = cut(j, k, q); return (w('reason') * (r - .5) + w('ends') * e / 2 - price) / scale - w('stays') * l * 60 / S; })));
  }
  let best = null; const keep = (x) => { if (x.ok && (!best || x.v > best.v)) best = x; };
  pool.sort((x, y) => y.v - x.v).forEach(keep);
  const pick = (n) => Math.floor(next() * n), fits = (p) => p.every((s, i) => s.b - s.a <= hi && (s.b - s.a >= lo || i === p.length - 1) && s.b > s.a);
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
  return best && { ...best, whole: whole(best.s, weights, out), shots: listOf(truth, best.path) };
}

/** The plain opponent: a Soul that does something at that moment, by chance, held for 60 s; then another. It knows who is busy then, and nothing else. */
export function plainDirector(truth, seed, { seconds = truth.seconds } = {}) {
  let s = seed * 7919 + 13; const next = () => { s = (s * 48271) % 2147483647; return s / 2147483647; }, n = Math.floor(seconds / GRID), step = RULES.most / GRID, path = []; next(); next();
  for (let a = 0; a < n; a += step) { const all = truth.ids.map((_, k) => k).filter((k) => k !== path.at(-1)?.k || truth.ids.length === 1), busy = all.filter((k) => truth.raw[k][a] >= DOES), from = busy.length ? busy : all; path.push({ a, b: Math.min(n, a + step), k: from[Math.floor(next() * from.length)] }); }
  return listOf(truth, path);
}

/** A director by chance that keeps the hard rules: `lengths` (s) and `sizes` (Souls in a framing) are drawn from (a director's own); `bodies`:
 *  whom it may film, by id. It knows where the bodies are, and no scene. */
export function randomDirector(truth, seed, { lengths, sizes = [1], bodies = truth.ids, seconds = truth.seconds }) {
  const next = rng(seed), n = Math.min(truth.n, Math.round(seconds / GRID)), left = [], out = []; let q = 0, last = null, held = 0;
  const frame = (id, t, size) => { const p = truth.place(id, t); return !p || size < 2 ? [id] : [id, ...bodies.filter((o) => o !== id).map((o) => { const x = truth.place(o, t); return [o, x ? Math.hypot(x[0] - p[0], x[1] - p[1], x[2] - p[2]) : Infinity]; }).filter(([, d]) => d <= NEAR_M).sort((x, y) => x[1] - y[1]).slice(0, size - 1).map(([o]) => o)]; };
  while (q < n) {
    const t = q * GRID, s = out.at(-1), len = Math.max(RULES.least / GRID, Math.round(lengths[Math.floor(next() * lengths.length)] / GRID)), size = sizes[Math.floor(next() * sizes.length)];
    const was = s ? sceneOf(truth, s.souls, t - .01) : [], all = bodies.filter((id) => id !== last || bodies.length === 1).map((id) => { const souls = frame(id, t, size), now = sceneOf(truth, souls, t); return { id, souls, stays: !!s && sameSeen(was, now, s.souls, souls), back: jumpsBack(truth, left, now, t, was, held * GRID) }; });
    const past = (until) => (until - held) * GRID > RULES.most, can = all.filter((x) => x.stays ? !past(q + len) : !x.back);
    const more = s && !can.length ? Math.min(len, RULES.most / GRID - Math.max(q - held, Math.round((s.to - s.from) / GRID))) : 0; // (nobody to go to: it goes on, 60 s at most)
    if (more > 0) { q = Math.min(n, q + more); s.to = q * GRID; continue; }
    const others = all.filter((x) => !x.stays), from = can.length ? can : others.length ? others : all, x = from[Math.floor(next() * from.length)], end = Math.min(n, q + len);
    if (s && !x.stays) { if (was.length) left.push({ at: t, who: was }); held = q; }
    out.push({ from: t, to: end * GRID, key: 'soul:' + x.id, souls: x.souls, beats: [{ at: t, souls: x.souls }] }); last = x.id; q = end;
  }
  return out;
}

/** The share of half seconds in which all these lists show the same scene as the first of them. */
export function sameChoices(lists, truth, seconds) {
  const flat = lists.map(pictures), at = lists.map(() => 0); let same = 0, n = 0;
  for (let t = 0; t < seconds - 1e-6; t += GRID, n++) { const p = flat.map((l, i) => { while (at[i] + 1 < l.length && l[at[i] + 1].t <= t + 1e-6) at[i]++; return l[at[i]].souls; }), a = sceneOf(truth, p[0], t); if (p.every((x, i) => !i || sameSeen(a, sceneOf(truth, x, t), p[0], x))) same++; }
  return share(same, n);
}
/** The share of the commonest among first scenes. */
export function commonest(firsts) { const n = new Map(); for (const f of firsts) n.set(f, (n.get(f) ?? 0) + 1); return share(Math.max(0, ...n.values()), firsts.length); }
/** The Souls of the first scene shown after opening at `openS` (a town view, or a body nobody plays, is none); null for none. */
export function firstScene(shots, truth, openS) { for (const p of pictures(shots)) { const s = sceneOf(truth, p.souls, openS + p.t); if (s.length) return s; } return null; }
/** Whether that is the scene of the viewer's Soul `mine`; null when none was shown. */
export const tookMine = (shots, truth, openS, mine) => firstScene(shots, truth, openS)?.includes(mine) ?? null;
