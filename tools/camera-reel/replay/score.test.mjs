// Every measure of the scoreboard can be wrong: each is shown one good and one bad made-up shot list (README.md, "Definitions").
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { truthOf } from './truth.mjs';
import { AIMS, bestPath, met, randomDirector, sameChoices, commonest, score, tookMine } from './score.mjs';

const item = (what, who, since, end, more = {}) => ({ what, name: null, who: new Set(who), target: null, since, begun: what === 'walk' ? null : since, end, ended: true, lines: [], ...more });
const line = (who, at, end) => item('line', [who], at, end);
const talk = (who, lines) => item('talk', who, lines[0].since, lines.at(-1).end, { lines });
const shot = (from, to, key, ...souls) => ({ from, to, key, souls, beats: [{ at: from, souls }] });
/** Souls a to f, each at its own far place; b and c talk from 20 to 100, a does an act from 10 to 30, d from 60 to 80. */
const bc = Array.from({ length: 16 }, (_, i) => line(i % 2 ? 'c' : 'b', 20 + 5 * i, 24 + 5 * i));
const world = (items = [item('act', ['a'], 10, 30), talk(['b', 'c'], bc), ...bc, item('act', ['d'], 60, 80)], seconds = 120) =>
  truthOf({ items, souls: new Set(['a', 'b', 'c', 'd']), seconds, place: (id) => [100 * 'abcd'.indexOf(id), 0, 0] });
const t = world();
const both = (name, good, bad, truth = t) => test(name, () => {
  const g = score(good, truth), b = score(bad, truth);
  assert.equal(met(name, g[name]), true, `the good list has ${g[name]}`); assert.equal(met(name, b[name]), false, `the bad list has ${b[name]}`);
});
const good = [shot(0, 14, 'a', 'a'), shot(14, 20, 'a2', 'a'), shot(20, 61, 'bc', 'b', 'c'), shot(61, 80.5, 'd', 'd'), shot(80.5, 120, 'bc', 'b', 'c')];
const still = [shot(0, 120, 'none', 'd')];

both('air', good, still);
both('nobody', good, [shot(0, 60, 'x', 'someone else'), shot(60, 120, 'bc', 'b', 'c')]);
both('first50', good, [shot(0, 50, 'view'), shot(50, 120, 'a', 'a')]);
both('first90', good, still);
both('developing', [shot(0, 30, 'a', 'a'), shot(30, 100.5, 'bc', 'b', 'c'), shot(100.5, 120, 'd', 'd')], [shot(0, 41, 'bc', 'b', 'c'), shot(41, 120, 'a', 'a')]);
both('reason', [shot(0, 30.5, 'a', 'a'), shot(30.5, 60.5, 'bc', 'b', 'c'), shot(60.5, 120, 'd', 'd')], [shot(0, 45, 'a', 'a'), shot(45, 110, 'd', 'd'), shot(110, 120, 'a', 'a')], world([item('act', ['a'], 10, 30), item('act', ['d'], 60, 80)]));
both('ends', [shot(0, 31, 'a', 'a'), shot(31, 81, 'd', 'd'), shot(81, 120, 'bc', 'b', 'c')], [shot(0, 20, 'a', 'a'), shot(20, 70, 'd', 'd'), shot(70, 120, 'bc', 'b', 'c')]);
both('groups', [...good.slice(0, -1), shot(80.5, 200, 'bc', 'b', 'c')], [shot(0, 200, 'a', 'a')], world([talk(['b', 'c'], bc)], 200));
both('returns', good, [shot(0, 40, 'a', 'a'), shot(40, 60, 'bc', 'b', 'c'), shot(60, 120, 'a', 'a')]);
both('main', [shot(0, 60, 'bc', 'b', 'c')], [shot(0, 60, 'bc', 'c', 'b')], world([talk(['b', 'c'], [line('b', 0, 60)]), line('b', 0, 60)], 60));
both('length', [shot(0, 20, 'a', 'a'), shot(20, 38, 'bc', 'b'), shot(38, 60, 'd', 'd')], [shot(0, 7, 'a', 'a'), shot(7, 15, 'bc', 'b'), shot(15, 60, 'd', 'd')]);
both('short', good, [shot(0, 5, 'a', 'a'), shot(5, 60, 'bc', 'b')]);
both('long', good, [shot(0, 70, 'a', 'a'), shot(70, 120, 'bc', 'b')]);
both('best', bestPath(t).shots, still);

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
  assert.equal(met('sameRates', sameChoices([a, late, a, a], 20)), true); assert.equal(met('sameRates', sameChoices([a, a, a, other], 20)), false);
});
test('opening', () => { assert.equal(met('opening', commonest(['a', 'b', 'c', 'a', 'd'])), true); assert.equal(met('opening', commonest(['a', 'a', 'a', 'b'])), false); });
test('mineTie and mineWorse', () => {
  // b and c talk, d acts: as good as each other at first; the viewer's is d
  const w = world([talk(['b', 'c'], [line('b', 0, 2)]), item('act', ['a'], 0, 60), item('act', ['d'], 0, 60)], 60);
  const mine = [shot(0, 3, 'view'), shot(3, 20, 'd', 'd')], theirs = [shot(0, 3, 'view'), shot(3, 20, 'bc', 'b', 'c')], rate = (l) => l.filter((x) => tookMine(x, w, 0, 'd')).length / l.length;
  assert.equal(met('mineTie', rate([mine, mine, mine, theirs])), true); assert.equal(met('mineTie', rate([mine, theirs])), false);
  assert.equal(met('mineWorse', rate([theirs, theirs])), true); assert.equal(met('mineWorse', rate([mine, theirs])), false);
  assert.equal(tookMine([shot(0, 20, 'view')], w, 0, 'd'), null, 'no choice of Souls: nothing to judge');
});

test('the best path beats every other list, keeps its rules, and a random director is worse', () => {
  const best = bestPath(t), top = best.interest;
  for (let k = 0; k < best.shots.length; k++) { const s = best.shots[k]; assert.ok(s.to - s.from <= 60 && (s.to - s.from >= 6 || k === best.shots.length - 1)); if (k) assert.equal(s.from, best.shots[k - 1].to); }
  assert.ok(Math.abs(score(best.shots, t).best - 1) < 1e-6);
  assert.ok(score(good, t, { ceiling: top }).best < 1);
  const r = Array.from({ length: 20 }, (_, s) => score(randomDirector(t, s + 1), t, { ceiling: top }).best);
  assert.ok(Math.max(...r) <= 1 && r.reduce((a, b) => a + b) / 20 < score(good, t, { ceiling: top }).best);
});
test('interest: more Souls are worth more, and it fades while nothing new happens', () => {
  const w = world([talk(['b', 'c'], [line('b', 20, 22)]), item('act', ['a'], 20, 100)]), q = (s) => s * 2;
  w.items; const at = (id, s) => w.worth[w.index.get(id)][q(s)];
  assert.ok(at('a', 21) > at('a', 60)); assert.ok(at('a', 99) >= 2 * .3 - 1e-6);
  const two = world([item('activity', ['b', 'c'], 0, 60)]), one = world([item('act', ['b'], 0, 60)]);
  assert.ok(two.worth[1][10] > one.worth[1][10]);
});
test('every measure has an aim or says it has none', () => { for (const k of Object.keys(score(good, t))) assert.ok(k in AIMS, k); });
