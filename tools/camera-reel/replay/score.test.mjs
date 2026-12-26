// Every measure of the scoreboard can be wrong: each is shown one good and one bad made-up shot list (README.md, "Definitions").
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { WORTH, happened, takesPart, truthOf, wholeTalks } from './truth.mjs';
import { MANY, OTHER_WEIGHTS, OWNER, QUESTIONS, SHARE, WEIGHTS, changeAt, commonest, meets, mostInterest, randomDirector, reference, sameChoices, score, tookMine, whole } from './score.mjs';
import { against, different, duel, verdict } from './contest.mjs';
import { worthTable, worths } from './worths.mjs';

const item = (what, who, since, end, more = {}) => ({ what, name: null, who: new Set(who), target: null, since, begun: what === 'walk' ? null : since, end, ended: true, lines: [], ...more });
const line = (who, at, end) => item('line', [who], at, end);
const talk = (who, lines) => item('talk', who, lines[0].since, lines.at(-1).end, { lines });
const shot = (from, to, key, ...souls) => ({ from, to, key, souls, beats: [{ at: from, souls }] });
/** Souls a to f, each at its own far place; b and c talk from 20 to 100, a does an act from 10 to 30, d from 60 to 80. */
const bc = Array.from({ length: 16 }, (_, i) => line(i % 2 ? 'c' : 'b', 20 + 5 * i, 24 + 5 * i));
const world = (items = [item('act', ['a'], 10, 30), talk(['b', 'c'], bc), ...bc, item('act', ['d'], 60, 80)], seconds = 120) =>
  truthOf({ items, souls: new Set(['a', 'b', 'c', 'd']), seconds, place: (id) => [100 * 'abcd'.indexOf(id), 0, 0] });
const t = world();
/** The good list reaches the aim (85 % of what the best path found for that question alone reaches), the bad one does not. */
const both = (name, good, bad, truth = t) => test(name, () => {
  const only = { ...Object.fromEntries(QUESTIONS.map((q) => [q, 0])), [name]: 1 }, aim = SHARE * reference(truth, { weights: only, tries: 2000 }).s[name], g = score(good, truth)[name], b = score(bad, truth)[name];
  assert.ok(g >= aim, `the good list has ${g}, the aim is ${aim}`); assert.ok(b < aim, `the bad list has ${b}, the aim is ${aim}`);
});
/** A number without an aim: 0 for the good list, more for the bad one. */
const number = (name, good, bad, truth = t) => test(name, () => { assert.equal(score(good, truth)[name], 0); assert.ok(score(bad, truth)[name] > 0); });
const good = [shot(0, 14, 'a', 'a'), shot(14, 20, 'a2', 'a'), shot(20, 61, 'bc', 'b', 'c'), shot(61, 80.5, 'd', 'd'), shot(80.5, 120, 'bc', 'b', 'c')];
const still = [shot(0, 120, 'none', 'd')];
const jumping = [shot(0, 40, 'a', 'a'), shot(40, 60, 'bc', 'b', 'c'), shot(60, 120, 'a', 'a')], flicker = [shot(0, 5, 'a', 'a'), shot(5, 60, 'bc', 'b')];

both('best', mostInterest(t).shots, still);
both('air', good, still);
both('first15', [shot(0, 24, 'a', 'a'), shot(24, 74, 'bc', 'b', 'c'), shot(74, 120, 'd', 'd')], [shot(0, 50, 'view'), shot(50, 120, 'a', 'a')]);
both('first8', good, [shot(0, 24, 'view'), shot(24, 34, 'a', 'a'), shot(34, 74, 'bc', 'b', 'c'), shot(74, 120, 'd', 'd')]);
both('stays', [shot(0, 30.5, 'a', 'a'), shot(30.5, 100.5, 'bc', 'b', 'c'), shot(100.5, 120, 'd', 'd')], [shot(0, 41, 'bc', 'b', 'c'), shot(41, 120, 'a', 'a')]);
both('reason', [shot(0, 30.5, 'a', 'a'), shot(30.5, 60.5, 'bc', 'b', 'c'), shot(60.5, 120, 'd', 'd')], [shot(0, 45, 'a', 'a'), shot(45, 110, 'd', 'd'), shot(110, 120, 'a', 'a')], world([item('act', ['a'], 10, 30), item('act', ['d'], 60, 80)]));
// (nobody else does anything then: no scene is clearly better)
const alone = world([item('act', ['a'], 10, 30), item('act', ['d'], 60, 80)]);
both('ends', [shot(0, 31, 'a', 'a'), shot(31, 86, 'd', 'd'), shot(86, 120, 'bc', 'b', 'c')], [shot(0, 20, 'a', 'a'), shot(20, 70, 'd', 'd'), shot(70, 120, 'bc', 'b', 'c')], alone);
both('groups', [shot(0, 20, 'a', 'a'), shot(20, 100, 'bc', 'b', 'c'), shot(100, 120, 'd', 'd')], [shot(0, 90, 'a', 'a'), shot(90, 120, 'bc', 'b', 'c')]);
const said = line('b', 0, 60);
both('main', [shot(0, 60, 'bc', 'b', 'c')], [shot(0, 60, 'bc', 'c', 'b')], world([talk(['b', 'c'], [said]), said], 60));
const lively = world(['a', 'b', 'c', 'd'].map((x) => item('act', [x], 0, 300)), 300), three = (s) => Array.from({ length: 300 / s }, (_, k) => shot(k * s, (k + 1) * s, 'k' + k, 'abcd'[k % 4]));
both('rhythm', three(30), [shot(0, 300, 'a', 'a')], lively);
test('rhythm: 15, 30 and 60 s are all right; flicker, minutes on one scene and dead air are not, whatever is cut or glided within', () => {
  for (const s of [15, 30, 60]) assert.equal(score(three(s), lively).rhythm, 1, `${s} s`);
  assert.ok(score(three(5), lively).rhythm < .1);
  const cut = Array.from({ length: 30 }, (_, k) => shot(k * 10, k * 10 + 10, 'k' + k, 'a')), glide = [{ ...shot(0, 300, 'a', 'a') }];
  assert.ok(Math.abs(score(cut, lively).rhythm - .2) < .01); assert.equal(score(cut, lively).rhythm, score(glide, lively).rhythm);
  assert.ok(score([shot(0, 30, 'a', 'a'), shot(30, 60, 'd', 'd')], world([item('act', ['a'], 0, 60)], 60)).rhythm <= .51, 'dead air');
  assert.equal(score([shot(0, 200, 'a', 'a')], world([item('act', ['a'], 0, 200)], 200)).rhythm, 1, 'nobody else does anything');
});
both('rules', good, Array.from({ length: 24 }, (_, k) => shot(k * 5, k * 5 + 5, 'k' + k, 'ad'[k % 2])));
number('returns', good, jumping); number('short', good, flicker); number('left', [shot(0, 30.5, 'a', 'a'), shot(30.5, 120, 'bc', 'b', 'c')], [shot(0, 41, 'bc', 'b', 'c'), shot(41, 120, 'a', 'a')]);
number('over60', good.slice(0, 2).concat(shot(20, 80, 'bc', 'b', 'c'), shot(80, 120, 'd', 'd')), still);
number('nobody', good, [shot(0, 60, 'x', 'someone else'), shot(60, 120, 'bc', 'b', 'c')]);
number('views', good, [shot(0, 60, 'view'), shot(60, 120, 'bc', 'b', 'c')]);

const four = Array.from({ length: 60 }, (_, i) => line('abcd'[i % 4], 5 * i, 5 * i + 4)), meeting = world([talk(['a', 'b', 'c', 'd'], four), ...four], 300);
test('what the director calls its choice changes nothing: the same pictures of a talk of four have the same score', () => {
  const list = (key) => Array.from({ length: 10 }, (_, i) => shot(i * 30, (i + 1) * 30, key(i), ...['abcd', 'bcda', 'cdab', 'dabc'][i % 4]));
  assert.deepEqual(score(list((i) => 'soul:' + 'abcd'[i % 4]), meeting), score(list(() => 'talk'), meeting));
});
test('ends: a thing let end counts though everything is better than what is over; one left in the middle for a better one is not counted', () => {
  assert.deepEqual(((c) => [c.did, c.ended])(changeAt(t, ['a'], ['b', 'c'], 32)), [true, true]);
  assert.deepEqual(((c) => [c.did, c.ended])(changeAt(t, ['a'], ['b', 'c'], 25)), [false, false]);
  assert.deepEqual(((c) => [c.did, c.ended])(changeAt(t, ['b', 'c'], ['d'], 70)), [true, false]);
});
test('turning to another Soul of the same scene is no departure; going away from it is', () => {
  const c = changeAt(meeting, ['a', 'b'], ['c', 'd'], 100); assert.equal(c.same, true); assert.equal(c.leaves, false);
  assert.equal(changeAt(t, ['b', 'c'], ['a'], 41).leaves, true);
  assert.equal(changeAt(t, ['a'], ['b', 'c'], 25).leaves, false, 'to a clearly better one');
});
test('a glide to another scene is a change of scene as a cut is', () => {
  const glide = [{ from: 0, to: 120, key: 'one', souls: ['b'], beats: [{ at: 0, souls: ['b', 'c'] }, { at: 41, souls: ['a'] }] }], cut = [shot(0, 41, 'bc', 'b', 'c'), shot(41, 120, 'a', 'a')];
  assert.equal(score(glide, t).left, score(cut, t).left); assert.ok(score(glide, t).left > 0);
});
test('who joins later counts from then, and who leaves no more', () => {
  const S = 1e6, node = (who) => ({ id: 'act1', kind: 'souls:dance@1', parent: null, crewMembers: who.map((body) => ({ body })), fields: { 2: 2 } }), parts = [];
  for (let k = 0; k < 240; k++) { const p = { from: k * .5 * S, to: (k + 1) * .5 * S, nodes: [], removed: [], samples: [], told: [] }; if (k === 20) { p.told = [{ t: 'started', activity: 'act1', at: 10.2 * S }]; p.nodes = [node(['a', 'b'])]; } if (k === 100) p.nodes = [node(['a', 'b', 'c'])]; if (k === 200) p.nodes = [node(['b', 'c'])]; parts.push(p); }
  const items = happened({ first: { nodes: [], removed: [] }, parts, fromUs: 0, toUs: 120 * S }), w = truthOf({ items, souls: new Set(['a', 'b', 'c']), seconds: 120 }), dance = items.find((i) => i.what === 'activity'), at = (s) => 'abc'.split('').filter((b) => takesPart(dance, b, s)).join('');
  assert.deepEqual([at(30), at(70), at(110)], ['ab', 'abc', 'bc']);
  assert.equal(w.raw[2][60], WORTH.idle); assert.ok(w.raw[2][140] >= 2); assert.equal(w.raw[0][220], WORTH.idle);
  assert.notEqual(w.scene[60][2], w.scene[60][0]); assert.equal(w.scene[140][2], w.scene[140][0]);
  assert.ok(w.marks.some((m) => m.begins && Math.abs(m.at - 50) <= .5 && m.who.includes('c')), 'joining is news'); assert.ok(w.marks.some((m) => !m.begins && Math.abs(m.at - 100) <= .5 && m.who.includes('a')), 'leaving is news');
});
test('worth: more Souls and more movement count more, and nothing brief outweighs a long thing done together', () => {
  const w = Object.fromEntries(worths().map((x) => [x.name, x])), of = (s) => Object.values(w).find((x) => x.name.startsWith(s));
  assert.ok(of('Five dance').later > of('Three dance').later && of('Three dance').later > of('Two carry').later && of('Two carry').later > of('Two sit').later && of('Two sit').later > of('One paints').first);
  for (const b of ['Two high-five', 'One glances', 'One walks']) assert.ok(of(b).first < of('Two sit').later, b);
  assert.ok(readFileSync(new URL('README.md', import.meta.url), 'utf8').includes(worthTable()), 'the table in README.md is another one: run worths.mjs');
});

test('an instrument is active, sitting is not; asleep is nothing; idle is not doing something', () => {
  const w = truthOf({ items: [item('play', ['a'], 0, 50), item('ride', ['b'], 0, 50), item('asleep', ['c'], 0, 50)], souls: new Set(['a', 'b', 'c', 'd']), seconds: 60, place: (id) => [100 * 'abcd'.indexOf(id), 0, 0] }), at = (k) => w.raw[k][20];
  assert.deepEqual([0, 1, 2, 3].map(at), [2.5, 2, 0, .5]); assert.equal(w.raw[2][110], .5);
  const still = truthOf({ items: [], souls: new Set(['a', 'b']), seconds: 60, place: () => [0, 0, 0] }), s = score([shot(0, 60, 'a', 'a')], still);
  assert.equal(s.best, 1, 'who only sits is not nobody'); assert.equal(s.air, null, 'and yet nothing is done'); assert.notEqual(still.scene[10][0], still.scene[10][1], 'two who only sit side by side are no scene');
});
test('who is held by a drum kit plays, by a balloon rides, by a chair sits', () => {
  const S = 1e6, thing = (id, kind, more = {}) => ({ id, kind: `eden:${kind}@1`, parent: null, slot: null, pos: [0, 0, 0], rot: [0, 0, 0, 0], at: null, ...more }), body = (id, parent = null) => ({ ...thing(id, 'x'), kind: 'souls:body@1', parent, slot: parent ? 1 : null, soul: id });
  const parts = Array.from({ length: 80 }, (_, k) => ({ from: k * .5 * S, to: (k + 1) * .5 * S, nodes: k === 20 ? [body('a', 'drum'), body('b', 'air'), body('c', 'seat')] : k === 60 ? [body('a'), body('b'), body('c')] : [], removed: [], samples: k === 20 ? [['b', 'floor', null, 10.4 * S, 0, 0, 0]] : [], told: [] })).filter((_, k) => k < 30 || k > 58); // (its last step in the half second it boards; and a quiet while)
  const items = happened({ first: { nodes: [thing('drum', 'drum_kit'), thing('air', 'launch_balloon', { course: { places: [] } }), thing('seat', 'chair'), body('a'), body('b'), body('c')], removed: [] }, parts, fromUs: 0, toUs: 40 * S }).filter((i) => ['play', 'ride'].includes(i.what));
  assert.deepEqual(items.map((i) => [i.what, [...i.who][0], i.since, i.end]), [['play', 'a', 10, 30], ['ride', 'b', 10, 30]]);
});
test('with hindsight a talk goes on while the next line of the same people comes within 20 s, and ends with its last line', () => {
  const near = () => [0, 0, 0], said = (who, at, to) => { const l = line(who, at, at + 2); return to ? [item('talk', [who, to], at, at + 2, { lines: [l] }), l] : [l]; }, talks = (l, place = near) => wholeTalks(l.flat(), place).filter((i) => i.what === 'talk').map((i) => [i.since, i.end, [...i.who].sort().join('')]);
  assert.deepEqual(talks([said('a', 0, 'b'), said('b', 20, 'a'), said('a', 41, 'b')]), [[0, 43, 'ab']]);
  assert.deepEqual(talks([said('a', 0, 'b'), said('b', 23, 'a')]), [[0, 2, 'ab'], [23, 25, 'ab']]);
  assert.deepEqual(talks([said('a', 0), said('b', 12)]), [[0, 14, 'ab']], 'an answer that names nobody'); assert.deepEqual(talks([said('a', 0), said('a', 12)]), [], 'one who goes on alone');
  assert.deepEqual(talks([said('a', 0, 'b'), said('c', 12, 'a')]), [[0, 14, 'abc']]); assert.deepEqual(talks([said('a', 0, 'b'), said('c', 12)]), [[0, 2, 'ab']], 'a third one who speaks to nobody');
  assert.deepEqual(talks([said('a', 0, 'b'), said('a', 12, 'c')], (id) => [id === 'b' ? 50 : 0, 0, 0]), [[0, 2, 'ab'], [12, 14, 'ac']], 'somebody else, somewhere else');
});
test('a shot of 3 s is allowed only when the speaker changes inside one talk', () => {
  assert.equal(score([shot(20, 24, 'b', 'b'), shot(24, 40, 'c', 'c')], t).short, 0);
  assert.ok(score([shot(20, 24, 'b', 'b'), shot(24, 40, 'a', 'a')], t).short > 0);
  assert.ok(score([shot(20, 22, 'b', 'b'), shot(22, 40, 'c', 'c')], t).short > 0);
});
test('another angle of the same choice is counted alone, and is no choice', () => {
  const s = score([shot(20, 40, 'bc', 'b', 'c'), shot(40, 60, 'bc', 'c')], t);
  assert.equal(s.reason, null); assert.ok(s.angles > 0);
});
test('sameRates: another Soul of the same scene is the same scene', () => {
  const a = [shot(20, 40, 'a', 'b'), shot(40, 60, 'b', 'a')], late = [shot(20, 40.2, 'x', 'c'), shot(40.2, 60, 'b', 'a')], other = [shot(20, 40, 'a', 'b'), shot(40, 60, 'd', 'd')], from0 = (l) => [shot(0, 20, 'v'), ...l], f = (l) => sameChoices(l.map(from0), t, 60);
  assert.equal(meets('sameRates', f([a, late, a, a])), true); assert.equal(meets('sameRates', f([a, a, a, other])), false);
});
test('opening', () => { assert.equal(meets('opening', commonest(['a', 'b', 'c', 'a', 'd'])), true); assert.equal(meets('opening', commonest(['a', 'a', 'a', 'b'])), false); });
test('mineTie and mineWorse', () => {
  // b and c talk, d acts: as good as each other at first; the viewer's is d
  const w = world([talk(['b', 'c'], [line('b', 0, 2)]), item('act', ['a'], 0, 60), item('act', ['d'], 0, 60)], 60);
  const mine = [shot(0, 3, 'view'), shot(3, 20, 'd', 'd')], theirs = [shot(0, 3, 'view'), shot(3, 20, 'bc', 'b', 'c')], rate = (l) => l.filter((x) => tookMine(x, w, 0, 'd')).length / l.length;
  assert.equal(meets('mineTie', rate([mine, mine, mine, theirs])), true); assert.equal(meets('mineTie', rate([mine, theirs])), false);
  assert.equal(meets('mineWorse', rate([theirs, theirs])), true); assert.equal(meets('mineWorse', rate([mine, theirs])), false);
  assert.equal(tookMine([shot(0, 20, 'view')], w, 0, 'd'), null, 'no choice of Souls: nothing to judge');
});

/** Whether a list keeps the hard rules (its last shot may be short). */
const keeps = (shots, w = t) => { const s = score(shots, w); return shots.every((x, k) => x.to - x.from <= 60 && (x.to - x.from >= 6 || k === shots.length - 1) && (!k || x.from === shots[k - 1].to)) && s.returns === 0 && s.short === 0 && s.past === 0; };
const chance = (n, more = {}) => Array.from({ length: n }, (_, s) => randomDirector(t, s + 1, { lengths: [6, 9, 20, 31], sizes: [1, 2, 3], ...more }));
test('no path of shots on one Soul after another shows more than the path of most interest', () => {
  assert.ok(Math.abs(score(mostInterest(t).shots, t).best - 1) < 1e-6);
  for (const l of [good, still, jumping, ...chance(20)]) assert.ok(score(l, t).best <= 1 + 1e-6);
});
test('the reference keeps the hard rules and is at least as good on the whole as every list here that keeps them', () => {
  const ref = reference(t, { tries: 6000 });
  assert.ok(keeps(ref.shots)); assert.ok(Math.abs(whole(score(ref.shots, t)) - ref.whole) < 1e-9);
  for (const l of [good, still, jumping, ...chance(50)]) if (keeps(l)) assert.ok(whole(score(l, t)) <= ref.whole + 1e-9);
});
test('the reference is the true best where every path can be tried', () => {
  const w = world([item('act', ['a'], 2, 9), item('act', ['d'], 8, 17), talk(['b', 'c'], [line('b', 14, 16), line('c', 17, 20)]), line('b', 14, 16), line('c', 17, 20)], 24), ids = [0, 1, 3], step = 4; let best = -1;
  // (cuts on whole 2 s here, the search has every half second: it must do at least as well)
  const go = (path) => { const a = path.at(-1)?.b ?? 0; for (const k of ids) if (k !== path.at(-1)?.k) for (let b = a + 12; b <= w.n; b += step) { const p = [...path, { a, b, k }]; if (b === w.n) { const s = score(p.map((x) => shot(x.a / 2, x.b / 2, 'abcd'[x.k], ...(x.k === 1 ? ['b', 'c'] : ['abcd'[x.k]]))), w); if (!s.returns) best = Math.max(best, whole(s)); } else go(p); } };
  go([]);
  assert.ok(reference(w, { tries: 6000 }).whole >= best - 1e-9);
});
test('the random directors keep the hard rules, draw from what they are given, see no scene, and film an empty body only when asked to', () => {
  chance(40).forEach((l, s) => { assert.ok(keeps(l), `seed ${s + 1}`); assert.equal(l.at(-1).to, 120); assert.equal(score(l, t).nobody, 0); for (const x of l) assert.equal(x.souls.length, 1, 'nobody stands near: b and c talk, and that is not told'); });
  assert.ok(chance(10, { bodies: ['a', 'b', 'c', 'd', 'nobody'] }).some((l) => score(l, t).nobody > 0));
  const close = truthOf({ items: [item('act', ['a'], 0, 120)], souls: new Set(['a', 'b', 'c']), seconds: 120, place: (id) => [3 * 'abc'.indexOf(id), 0, 0] }), l = randomDirector(close, 1, { lengths: [10], sizes: [2] });
  assert.deepEqual(l.find((x) => x.souls[0] === 'a').souls, ['a', 'b'], 'the nearest');
});
test('the whole is the weighted mean of the questions that have something to judge', () => {
  const s = { ...Object.fromEntries(QUESTIONS.map((q) => [q, 1])), best: 0, groups: null }, of = Object.values(WEIGHTS).reduce((a, b) => a + b) - WEIGHTS.groups;
  assert.ok(Math.abs(whole(s) - (of - WEIGHTS.best) / of) < 1e-9);
  assert.equal(whole(s, WEIGHTS, new Set(['best'])), 1, 'out is out');
  for (const w of Object.values(OTHER_WEIGHTS)) assert.deepEqual(Object.keys(w).sort(), [...QUESTIONS].sort());
});
test('two directors: a clear difference is told from noise', () => {
  assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).clear, true); assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).wins, 1);
  assert.equal(against([.6, .8, .7, .5], [.65, .75, .55, .7]).clear, false);
});
test('a winner: ahead on best, behind on no question of the owner\'s, in six independent recordings', () => {
  const v = (m) => [m - .01, m, m + .01, m], table = (best, ends) => ({ best: v(best), groups: v(.5), rhythm: v(.5), stays: v(.5), ends: v(ends) }), c = (of, a, b) => ({ name: of, of, table: { a, b } });
  assert.equal(duel(table(.7, .5), table(.6, .5)).ahead, true); assert.deepEqual(duel(table(.7, .3), table(.6, .5)).behind, ['ends']);
  const six = (n, x) => Array.from({ length: 6 }, (_, k) => c('world ' + (k % n), table(.7, .5), table(k === 5 ? x : .6, .5)));
  assert.equal(verdict(six(6, .6), 'a', 'b').better, true); assert.equal(verdict(six(5, .6), 'a', 'b').better, false, 'two of one evening are one'); assert.equal(verdict(six(6, .8), 'a', 'b').better, false);
  assert.equal(different([[shot(0, 5, 'x', 'a'), shot(5, 9, 'y', 'b')], [shot(0, 6, 'z', 'a', 'c'), shot(6, 9, 'y', 'b')]]), 1);
});
test('every question has a value', () => { const s = score(good, t); for (const q of QUESTIONS) assert.ok(q in s, q); assert.deepEqual(Object.keys(MANY), ['sameRates', 'opening', 'mineTie', 'mineWorse']); });
