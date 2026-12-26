// Every measure of the scoreboard can be wrong: each is shown one good and one bad made-up shot list (README.md, "Definitions").
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { truthOf } from './truth.mjs';
import { MANY, QUESTIONS, SHARE, WEIGHTS, OTHER_WEIGHTS, commonest, meets, mostInterest, randomDirector, reference, sameChoices, score, tookMine, whole } from './score.mjs';
import { against } from './contest.mjs';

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
const jumping = [shot(0, 40, 'a', 'a'), shot(40, 60, 'bc', 'b', 'c'), shot(60, 120, 'a', 'a')], flicker = [shot(0, 5, 'a', 'a'), shot(5, 60, 'bc', 'b')], frozen = [shot(0, 70, 'a', 'a'), shot(70, 120, 'bc', 'b')];

both('best', mostInterest(t).shots, still);
both('air', good, still);
both('first15', [shot(0, 24, 'a', 'a'), shot(24, 74, 'bc', 'b', 'c'), shot(74, 120, 'd', 'd')], [shot(0, 50, 'view'), shot(50, 120, 'a', 'a')]);
both('first8', good, [shot(0, 24, 'view'), shot(24, 34, 'a', 'a'), shot(34, 74, 'bc', 'b', 'c'), shot(74, 120, 'd', 'd')]);
both('stays', [shot(0, 30, 'a', 'a'), shot(30, 100.5, 'bc', 'b', 'c'), shot(100.5, 120, 'd', 'd')], [shot(0, 41, 'bc', 'b', 'c'), shot(41, 120, 'a', 'a')]);
both('reason', [shot(0, 30.5, 'a', 'a'), shot(30.5, 60.5, 'bc', 'b', 'c'), shot(60.5, 120, 'd', 'd')], [shot(0, 45, 'a', 'a'), shot(45, 110, 'd', 'd'), shot(110, 120, 'a', 'a')], world([item('act', ['a'], 10, 30), item('act', ['d'], 60, 80)]));
both('ends', [shot(0, 31, 'a', 'a'), shot(31, 81, 'd', 'd'), shot(81, 120, 'bc', 'b', 'c')], [shot(0, 20, 'a', 'a'), shot(20, 70, 'd', 'd'), shot(70, 120, 'bc', 'b', 'c')]);
both('groups', [...good.slice(0, -1), shot(80.5, 200, 'bc', 'b', 'c')], [shot(0, 200, 'a', 'a')], world([talk(['b', 'c'], bc)], 200));
both('main', [shot(0, 60, 'bc', 'b', 'c')], [shot(0, 60, 'bc', 'c', 'b')], world([talk(['b', 'c'], [line('b', 0, 60)]), line('b', 0, 60)], 60));
both('rhythm', [shot(0, 20, 'a', 'a'), shot(20, 38, 'bc', 'b'), shot(38, 60, 'd', 'd')], [shot(0, 7, 'a', 'a'), shot(7, 15, 'bc', 'b'), shot(15, 60, 'd', 'd')]);
for (const [what, bad] of Object.entries({ 'jumping back': jumping, flicker, 'a frozen shot': frozen })) both('rules', good, bad);
number('returns', good, jumping); number('short', good, flicker); number('long', good, frozen);
number('nobody', good, [shot(0, 60, 'x', 'someone else'), shot(60, 120, 'bc', 'b', 'c')]);
number('views', good, [shot(0, 60, 'view'), shot(60, 120, 'bc', 'b', 'c')]);

test('a cut of 3 s is allowed only when the speaker changes inside one talk', () => {
  assert.equal(score([shot(20, 24, 'b', 'b'), shot(24, 40, 'c', 'c')], t).short, 0);
  assert.ok(score([shot(20, 24, 'b', 'b'), shot(24, 40, 'a', 'a')], t).short > 0);
  assert.ok(score([shot(20, 22, 'b', 'b'), shot(22, 40, 'c', 'c')], t).short > 0);
});
test('another angle of the same choice is counted alone, and is no choice', () => {
  const s = score([shot(20, 40, 'bc', 'b', 'c'), shot(40, 60, 'bc', 'c')], t);
  assert.equal(s.reason, null); assert.ok(s.angles > 0);
});
test('sameRates', () => {
  const a = [shot(0, 10, 'a', 'a'), shot(10, 20, 'b', 'b')], late = [shot(0, 10.2, 'a', 'a'), shot(10.2, 20, 'b', 'b')], other = [shot(0, 10, 'a', 'a'), shot(10, 20, 'd', 'd')];
  assert.equal(meets('sameRates', sameChoices([a, late, a, a], 20)), true); assert.equal(meets('sameRates', sameChoices([a, a, a, other], 20)), false);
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

/** Whether a list keeps the hard rules, worked out here on its own (its last shot may be short). */
const keeps = (shots) => shots.every((x, k) => x.to - x.from <= 60 && (x.to - x.from >= 6 || k === shots.length - 1) && (!k || (x.from === shots[k - 1].to && x.key !== shots[k - 1].key))) && score(shots, t).returns === 0;
test('no path shows more than the path of most interest', () => {
  const most = mostInterest(t);
  assert.ok(Math.abs(score(most.shots, t).best - 1) < 1e-6);
  for (const l of [good, still, jumping, ...Array.from({ length: 20 }, (_, s) => randomDirector(t, s + 1, { lengths: [6, 9, 20, 31] }))]) assert.ok(score(l, t).best <= 1 + 1e-6);
});
test('the reference keeps the hard rules and is at least as good on the whole as every list here', () => {
  const ref = reference(t, { tries: 6000 });
  assert.ok(keeps(ref.shots)); assert.ok(Math.abs(whole(score(ref.shots, t)) - ref.whole) < 1e-9);
  for (const l of [good, still, jumping, ...Array.from({ length: 50 }, (_, s) => randomDirector(t, s + 1, { lengths: [6, 9, 20, 31] }))]) assert.ok(whole(score(l, t)) <= ref.whole + 1e-9);
});
test('the reference is the true best where every path can be tried', () => {
  const w = world([item('act', ['a'], 2, 9), item('act', ['d'], 8, 17), talk(['b', 'c'], [line('b', 14, 16), line('c', 17, 20)]), line('b', 14, 16), line('c', 17, 20)], 24), ids = [0, 1, 3], step = 4; let best = -1;
  // (cuts on whole 2 s here, the search has every half second: it must do at least as well)
  const go = (path) => { const a = path.at(-1)?.b ?? 0; for (const k of ids) if (k !== path.at(-1)?.k) for (let b = a + 12; b <= w.n; b += step) { const p = [...path, { a, b, k }]; if (b === w.n) { const s = score(p.map((x) => shot(x.a / 2, x.b / 2, 'abcd'[x.k], ...(x.k === 1 ? ['b', 'c'] : ['abcd'[x.k]]))), w); if (!s.returns) best = Math.max(best, whole(s)); } else go(p); } };
  go([]);
  assert.ok(reference(w, { tries: 6000 }).whole >= best - 1e-9);
});
test('the random directors keep the hard rules, draw from the lengths given, and film an empty body only when asked to', () => {
  for (let s = 1; s <= 40; s++) {
    const l = randomDirector(t, s, { lengths: [6, 9, 20] }); assert.ok(keeps(l), `seed ${s}`); assert.equal(l.at(-1).to, 120); assert.equal(score(l, t).nobody, 0);
    for (const x of l.slice(0, -1)) assert.ok([6, 9, 20].includes(x.to - x.from) || x.to - x.from > 9);
  }
  assert.ok(Array.from({ length: 10 }, (_, s) => score(randomDirector(t, s + 1, { lengths: [6, 9, 20], bodies: ['a', 'b', 'c', 'd', 'nobody'] }), t).nobody).some((x) => x > 0));
});
test('the whole is the weighted mean of the questions that have something to judge', () => {
  const s = { ...Object.fromEntries(QUESTIONS.map((q) => [q, 1])), best: 0, groups: null }, of = Object.values(WEIGHTS).reduce((a, b) => a + b) - WEIGHTS.groups;
  assert.ok(Math.abs(whole(s) - (of - WEIGHTS.best) / of) < 1e-9);
  for (const w of Object.values(OTHER_WEIGHTS)) assert.deepEqual(Object.keys(w).sort(), [...QUESTIONS].sort());
});
test('two directors: a clear difference is told from noise', () => {
  assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).clear, true); assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).wins, 1);
  assert.equal(against([.6, .8, .7, .5], [.65, .75, .55, .7]).clear, false);
});
test('interest: more Souls are worth more, and it fades while nothing new happens', () => {
  const w = world([talk(['b', 'c'], [line('b', 20, 22)]), item('act', ['a'], 20, 100)]), q = (s) => s * 2;
  w.items; const at = (id, s) => w.worth[w.index.get(id)][q(s)];
  assert.ok(at('a', 21) > at('a', 60)); assert.ok(at('a', 99) >= 2 * .3 - 1e-6);
  const two = world([item('activity', ['b', 'c'], 0, 60)]), one = world([item('act', ['b'], 0, 60)]);
  assert.ok(two.worth[1][10] > one.worth[1][10]);
});
test('every question has a value', () => { const s = score(good, t); for (const q of QUESTIONS) assert.ok(q in s, q); assert.deepEqual(Object.keys(MANY), ['sameRates', 'opening', 'mineTie', 'mineWorse']); });
