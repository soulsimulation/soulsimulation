// Every measure of the scoreboard can be wrong: each is shown one good and one bad made-up shot list (README.md, "Definitions").
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdirSync, mkdtempSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { WORTH, happened, takesPart, truthOf, wholeTalks } from './truth.mjs';
import { MANY, OTHER_WEIGHTS, OWNER, QUESTIONS, SHARE, WEIGHTS, changeAt, commonest, meets, mostInterest, plainDirector, randomDirector, reference, sameChoices, score, tookMine, viewsOf, whole } from './score.mjs';
import { against, countedApart, different, drawnFrom, everyRecording, duel, listNumbers, notTaken, ranIn, verdict } from './contest.mjs';
import { changedSince, codeOf, commitOf, directorsOf, notSwitchedOn, ranWith, sameKey } from './code.mjs';
import { worthTable, worths } from './worths.mjs';
import { Lens } from './box.mjs';
import { stripTypeScriptTypes } from 'node:module';
import { wayRows } from '../../../apps/web/src/v2-engine/source/source.ts';
import { nativeId } from '../../../apps/web/src/v2-engine/source/carry-fields.ts';
import { FORMAT, load, sameWorld, save, solid, standing, standsIn, standsSum } from './recording.mjs';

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
test('with hindsight a talk goes on while the next line of the same people comes within 45 s, and ends with its last line', () => {
  const near = () => [0, 0, 0], said = (who, at, to) => { const l = line(who, at, at + 2); return to ? [item('talk', [who, to], at, at + 2, { lines: [l] }), l] : [l]; }, talks = (l, place = near) => wholeTalks(l.flat(), place).filter((i) => i.what === 'talk').map((i) => [i.since, i.end, [...i.who].sort().join('')]);
  assert.deepEqual(talks([said('a', 0, 'b'), said('b', 30, 'a'), said('a', 76, 'b')]), [[0, 78, 'ab']]);
  assert.deepEqual(talks([said('a', 0, 'b'), said('b', 48, 'a')]), [[0, 2, 'ab'], [48, 50, 'ab']]);
  assert.deepEqual(talks([said('a', 0), said('b', 12)]), [[0, 14, 'ab']], 'an answer that names nobody'); assert.deepEqual(talks([said('a', 0), said('a', 12)]), [], 'one who goes on alone');
  assert.deepEqual(talks([said('a', 0, 'b'), said('c', 12, 'a')]), [[0, 14, 'abc']]); assert.deepEqual(talks([said('a', 0, 'b'), said('c', 12)]), [[0, 2, 'ab']], 'a third one who speaks to nobody');
  assert.deepEqual(talks([said('a', 0, 'b'), said('a', 12, 'c')], (id) => [id === 'b' ? 50 : 0, 0, 0]), [[0, 2, 'ab'], [12, 14, 'ac']], 'somebody else, somewhere else');
});
test('who listens stays in the talk until it ends, he walks off or does something else', () => {
  const said = (who, at, ...to) => { const l = line(who, at, at + 2); return [item('talk', [who, ...to], at, at + 2, { lines: [l] }), l]; }, base = [said('a', 0, 'b', 'c'), said('a', 40, 'b')], place = (id, t) => [id === 'c' && t > 15 ? 30 : 0, 0, 0];
  const inn = (more, where = () => [0, 0, 0]) => { const all = wholeTalks([...base, more].flat(), where), x = all.find((i) => i.what === 'talk'); truthOf({ items: all, souls: new Set(['a', 'b', 'c']), seconds: 60 }); assert.equal(all.filter((i) => i.what === 'talk').length, 1); return [1, 20, 41].map((s) => 'abc'.split('').filter((b) => takesPart(x, b, s)).join('')); };
  assert.deepEqual(inn([]), ['abc', 'abc', 'abc'], 'he listens on'); assert.deepEqual(inn([item('walk', ['c'], 10, 16)], place), ['abc', 'ab', 'ab'], 'he walks off'); assert.deepEqual(inn([item('walk', ['c'], 10, 16)]), ['abc', 'abc', 'abc'], 'a step or two');
  assert.deepEqual(inn([item('act', ['c'], 10, 30)]), ['abc', 'ab', 'ab'], 'he paints'); assert.deepEqual(inn([item('act', ['c'], 10, 11)]), ['abc', 'abc', 'abc'], 'he sits down');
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
// --- tricks: each of these must not get what an honest list gets
const crowd = 'abcdefghijkl'.split(''), far = (id) => [100 * crowd.indexOf(id), 0, 0], in6 = (place, items = crowd.map((x) => item('act', [x], 0, 600))) => truthOf({ items, souls: new Set(crowd), seconds: 600, place });
test('trick: one endless shot that names everybody', () => {
  const w = in6(far), s = score([shot(0, 600, 'all', ...crowd)], w); assert.ok(s.best < .2, `${s.best}`); assert.ok(s.rhythm < .15, `${s.rhythm}`);
});
test('trick: six Souls of six scenes in one picture', () => {
  const pairs = [0, 2, 4, 6, 8, 10].map((i) => item('activity', [crowd[i], crowd[i + 1]], 0, 600)), w = in6(far, pairs), one = score(Array.from({ length: 20 }, (_, i) => shot(i * 30, i * 30 + 30, 'x', ...[0, 1].map((j) => crowd[(i % 6) * 2 + j]))), w), six = score(Array.from({ length: 20 }, (_, i) => shot(i * 30, i * 30 + 30, 'x', ...[0, 1, 2, 3, 4, 5].map((j) => crowd[((i + j) % 6) * 2]))), w);
  assert.ok(Math.abs(one.best - 1) < .01 && one.groups > .99, `${one.best} ${one.groups}`); assert.ok(six.best < .7 && six.groups < .7, `${six.best} ${six.groups}`);
  // what stands within 12 m is in it: then somebody else who does something there is seen too
  const seen = (d) => { const u = in6((id) => [d * crowd.indexOf(id), 0, 0], [item('act', ['b'], 0, 600)]); return score([shot(0, 600, 'x', 'a', 'b')], u).air; }; assert.equal(seen(11), 1); assert.equal(seen(13), 0);
});
test('trick: a cut every 2 s within a scene', () => {
  const list = Array.from({ length: 60 }, (_, i) => shot(i * 2, i * 2 + 2, 'x', 'bc'[i % 2], 'cb'[i % 2])), calm = [shot(0, 60, 'x', 'b', 'c'), shot(60, 120, 'x', 'c', 'b')], a = score(list, t), b = score(calm, t);
  assert.ok(a.rules < .1 && b.rules === 1); assert.deepEqual(duel({ rules: [a.rules, a.rules, a.rules] }, { rules: [b.rules, b.rules, b.rules] }).behind, ['rules']);
});
test('trick: twelve Souls in one place, all named: a picture holds six', () => {
  const w = in6(() => [0, 0, 0], [item('activity', crowd, 0, 600)]), six = score([shot(0, 60, 'x', ...crowd.slice(0, 6))], w, { ceiling: 1 }), all = score([shot(0, 60, 'x', ...crowd)], w, { ceiling: 1 }), twice = score([shot(0, 60, 'x', 'a', 'a', 'a')], w, { ceiling: 1 }), one = score([shot(0, 60, 'x', 'a')], w, { ceiling: 1 });
  assert.equal(all.best, six.best); assert.equal(twice.best, one.best, 'one named three times is one'); assert.ok(one.best < six.best / 2);
});
test('trick: one shot that glides on every second to whoever is worth the most', () => {
  const w = in6(far), glide = [{ ...shot(0, 600, 'x', 'a'), beats: Array.from({ length: 600 }, (_, i) => ({ at: i, souls: [crowd[i % 12]] })) }], s = score(glide, w);
  assert.ok(s.best < .2, `${s.best}`); assert.ok(s.rhythm < .05, `${s.rhythm}`);
});
test('trick: only the least one of a scene', () => {
  const said = bc.map((l) => line('b', l.since, l.end)), w = world([talk(['b', 'c'], said), ...said], 100), both_ = score([shot(20, 60, 'x', 'b', 'c')], w, { ceiling: 1 }), least = score([shot(20, 60, 'x', 'c')], w, { ceiling: 1 });
  assert.ok(least.best < both_.best * .6 && least.groups < .6 && both_.groups > .99, `${least.best / both_.best} ${least.groups}`);
});
test('one view for minutes earns less with every second; new framings of 6 s or more within the scene cost nothing, a glance does not begin the 60 s anew', () => {
  const w = in6(far, [item('act', ['a'], 0, 600)]), list = (len, beat) => [{ ...shot(0, 600, 'x', 'a'), beats: Array.from({ length: 600 / len }, (_, i) => ({ at: i * len, souls: ['a'], scale: 'M', ...beat(i) })) }], at = (l) => score(l, w).best;
  assert.ok(at(list(600, () => ({}))) < .2); assert.ok(at(list(30, () => ({}))) < .2, 'the same again is nothing new');
  assert.ok(at(list(30, (i) => ({ scale: 'MC'[i % 2] }))) > .99, 'another size'); assert.ok(at(list(30, () => ({ beat: 'angle' }))) > .99, 'another side'); assert.ok(at(list(5, (i) => ({ scale: 'MC'[i % 2] }))) < .2, 'every 5 s');
  const glance = [{ ...shot(0, 120, 'x', 'a'), beats: [{ at: 0, souls: ['a'] }, { at: 50, souls: ['b'] }, { at: 54, souls: ['a'] }] }], v = viewsOf(glance); assert.deepEqual(v.map((x) => [x.from, x.since]), [[0, 0], [50, 0], [54, 0]]);
});
test('trick: another size every 6 s: the middle view lasts 12 s or more', () => {
  const w = in6(far, [item('activity', ['a', 'b'], 0, 600)]), list = (len) => [{ ...shot(0, 600, 'x', 'a', 'b'), beats: Array.from({ length: 600 / len }, (_, i) => ({ at: i * len, souls: ['a', 'b'], scale: 'MW'[i % 2] })) }], s = (len) => score(list(len), w);
  assert.ok(s(6).rhythm <= .5 && s(6).view === 6); for (const len of [12, 15, 30, 60]) assert.ok(s(len).rhythm > .99, `${len} s`);
  assert.equal(inSix(() => table(.7, .5, { view: spread(8) })).better, false, 'it cannot win'); assert.equal(inSix(() => table(.7, .5, { view: spread(15) })).better, true);
});
test('trick: ten minutes with one group while another is at it unseen', () => {
  const w = in6(far, [item('activity', ['a', 'b'], 0, 600), item('activity', ['c', 'd'], 0, 600)]), one = (who, from, to) => ({ ...shot(from, to, 'x', ...who), beats: Array.from({ length: (to - from) / 30 }, (_, i) => ({ at: from + i * 30, souls: who, scale: 'MW'[i % 2] })) });
  const camp = score([one(['a', 'b'], 0, 600)], w), turn = score([0, 1, 2, 3, 4].map((i) => one(i % 2 ? ['c', 'd'] : ['a', 'b'], i * 120, i * 120 + 120)), w);
  assert.ok(camp.rules < .25 && camp.camped === 8, `${camp.camped}`); assert.equal(turn.camped, 0); assert.equal(turn.rules, 1);
  assert.equal(score([one(['a', 'b'], 0, 600)], w, { chosen: true }).camped, 0, 'whoever chose the channel stays');
  assert.equal(score([one(['a', 'b'], 0, 600)], in6(far, [item('activity', ['a', 'b'], 0, 600)])).camped, 0, 'nobody else is at anything');
});
test('trick: a close-up that names the whole scene holds its first Soul', () => {
  const w = in6(() => [0, 0, 0], [item('activity', crowd.slice(0, 5), 0, 600)]), of = (scale, ...who) => score([{ ...shot(0, 60, 'x', ...who), beats: [{ at: 0, souls: who, scale }] }], w, { ceiling: 1 }).best;
  assert.equal(of('C', 'a', 'b', 'c', 'd', 'e'), of('C', 'a')); assert.ok(of('M', 'a', 'b', 'c', 'd', 'e') > 2 * of('C', 'a'));
});
test('camping: only while a group has waited for 60 s; and who camps more than the other cannot win', () => {
  const stay = [{ ...shot(0, 300, 'x', 'a', 'b'), beats: Array.from({ length: 10 }, (_, i) => ({ at: i * 30, souls: ['a', 'b'], scale: 'MW'[i % 2] })) }], w = (from, to) => in6(far, [item('activity', ['a', 'b'], 0, 300), item('activity', ['c', 'd'], from, to)]);
  assert.equal(score(stay, w(200, 255)).camped, 0, 'it has just begun, and is over before its minute'); assert.equal(score(stay, w(0, 300)).camped, 6); assert.equal(score(stay, w(200, 300)).camped, 2, 'from its 60th second on');
  assert.equal(inSix(() => ({ ...table(.8, .5), camped: spread(2) })).better, false); assert.equal(inSix(() => ({ ...table(.8, .5), camped: [0, 0, 0, 0] })).better, true);
});
test('trick: a town view of 6 s every two minutes does not end the camping', () => {
  const w = in6(far, [item('activity', ['a', 'b'], 0, 600), item('activity', ['c', 'd'], 0, 600)]), peek = (len, ...who) => score(Array.from({ length: 5 }, (_, i) => [shot(i * 120, i * 120 + 120 - len, 'x', 'a', 'b'), shot(i * 120 + 120 - len, i * 120 + 120, 'y', ...who)]).flat(), w).camped;
  assert.ok(peek(6) >= 7, `${peek(6)}`); assert.ok(peek(6, 'e') >= 7, 'nor a glance at somebody idle'); assert.equal(peek(6, 'c', 'd'), 0, 'a look at the group that waits does');
  const away = score([shot(0, 110, 'x', 'a', 'b'), shot(110, 172, 'y', 'e'), shot(172, 235, 'y'), shot(235, 345, 'x', 'a', 'b')], w); assert.equal(away.camped, 0, 'after more than 120 s elsewhere it begins anew');
});
test('the camera in the rule for a winner: no more new views over all, and nowhere more than a tenth more', () => {
  assert.equal(inSix(() => table(.7, .5, { camera: [10, 10] })).better, true); assert.equal(inSix(() => table(.7, .5, { camera: [9.8, 9.8] })).better, false, 'a little more everywhere');
  assert.equal(inSix((k) => table(.7, .5, { camera: [k ? 12 : 9.5] })).better, true, 'a little more once, fewer over all'); assert.equal(inSix((k) => table(.7, .5, { camera: [k ? 12 : 8] })).better, false, 'much more once');
  const v = inSix(() => table(.7, .5, { camera: [9.8, 9.8] })); assert.deepEqual(v.barred, ['over all recordings together its camera takes more new views a minute'], 'and it says what bars it'); assert.match(inSix(() => table(.51, .5)).barred[0], /not ahead by 3 points/);
  const un = inSix((k) => table(.7, .5, { camera: k ? [12] : [] })); assert.deepEqual([un.better, un.judged], [false, 5], 'not measured is not judged');
});
test('a rota among those who are busy is no jumping back; going back out of turn is, and so is going back to nothing', () => {
  const w = in6(far, 'abcd'.split('').map((x) => item('act', [x], 0, 600))), rota = (s) => Array.from({ length: 40 }, (_, i) => shot(i * 15, i * 15 + 15, 'x', s[i % s.length]));
  assert.equal(score(rota('abcd'), w).returns, 0); assert.ok(score(rota('ab'), w).returns > 30, 'c and d wait longer'); assert.equal(score(rota('ab'), in6(far, 'ab'.split('').map((x) => item('act', [x], 0, 600)))).returns, 0, 'nobody else is busy');
  assert.ok(score(rota('ab'), in6(far, [item('act', ['a'], 0, 600)])).returns > 15, 'b does nothing');
  const town = Array.from({ length: 40 }, (_, i) => i % 2 ? shot(i * 15, i * 15 + 15, 'x') : shot(i * 15, i * 15 + 15, 'x', 'a')); assert.ok(score(town, in6(far, [item('act', ['a'], 0, 600)])).returns > 15, 'back from the town');
});
test('seen to the end, and cut within 2 s of it', () => {
  const w = in6(far, [item('act', ['a'], 0, 30), item('act', ['b'], 0, 600)]), leaves = (at) => { const c = changeAt(w, ['a'], ['c'], at, 0); return [c.did, c.ended, c.clean]; };
  assert.deepEqual(leaves(31), [true, true, true]); assert.deepEqual(leaves(34), [true, true, false]); assert.deepEqual(leaves(55), [true, true, false], 'left 25 s after its end: it was seen'); assert.deepEqual(leaves(20), [true, false, false]);
  assert.deepEqual(((c) => c.did)(changeAt(w, ['a'], ['c'], 55, 40)), false, 'it was over before the picture came');
  assert.equal(score([shot(0, 50, 'x', 'a'), shot(50, 100, 'x', 'b')], w).ends, 1);
});
test('the camera: a new view is a cut, another Soul, 30 degrees round it, or 1.6 times its size', () => {
  const of = (...l) => { const x = new Lens(); l.forEach(([deg, far_, who = 'a', cut = false], t) => x.see(t * 5, { position: [far_ * Math.sin(deg * Math.PI / 180), 1, far_ * Math.cos(deg * Math.PI / 180)], target: [0, 1, 0], fov: 40 }, [0, 1, 0], who, cut)); return x.views; };
  assert.deepEqual(of([0, 5], [10, 5], [20, 5], [29, 5]), [0]); assert.deepEqual(of([0, 5], [15, 5], [31, 5], [50, 5], [62, 5]), [0, 10, 20]); assert.deepEqual(of([0, 5], [0, 7.9], [0, 8.1]), [0, 10]); assert.deepEqual(of([0, 5], [0, 3]), [0, 5]); assert.deepEqual(of([0, 5], [0, 5, 'b'], [0, 5, 'b', true]), [0, 5, 10]);
  const glide = new Lens(); [0, .5, 1, 1.5].forEach((t) => glide.see(t, { position: [5 * Math.sin(t), 0, 5 * Math.cos(t)], target: [0, 0, 0], fov: 40 }, null, 'b', false)); assert.deepEqual(glide.views, [0], 'a glide under way is one view');
  const still = new Lens(); [0, 2, 4, 6].forEach((x, i) => still.see(i * 5, { position: [0, 1, 5], target: [x, 1, 0], fov: 40 }, [x, 1, 0], 'a', false)); assert.deepEqual(still.views, [0], 'the Soul walks, the camera only turns');
});
test('rhythm: past 60 s is all right only while nobody outside the picture does anything', () => {
  // a and b act 8 m apart, two scenes in one picture; then c does something too, far away
  const w = (more) => truthOf({ items: [item('act', ['a'], 0, 200), item('act', ['b'], 0, 200), ...more], souls: new Set(['a', 'b', 'c']), seconds: 200, place: (id) => [{ a: 0, b: 8, c: 100 }[id], 0, 0] }), l = [shot(0, 200, 'x', 'a', 'b')];
  assert.equal(score(l, w([])).rhythm, 1); assert.ok(Math.abs(score(l, w([item('act', ['c'], 0, 200)])).rhythm - .3) < .01);
});
test('a glide to a new choice ends no shot', () => {
  const list = (cut) => [shot(0, 20, 'x', 'a'), { ...shot(20, 24, 'y', 'b'), cut }, { ...shot(24, 44, 'z', 'c'), cut }, { ...shot(44, 60, 'x', 'a'), cut: true }], w = in6(far, 'abc'.split('').map((k) => item('act', [k], 0, 600)));
  const cut = score(list(true), w), glided = score(list(false), w); assert.deepEqual([cut.short > 0, cut.length], [true, 20]); assert.deepEqual([glided.short, glided.length], [0, 44]);
  for (const q of ['best', 'groups', 'rhythm', 'stays', 'ends', 'changes', 'returns', 'view']) assert.equal(glided[q], cut[q], q);
});
test('what stands in the way is kept, and a recording without it is refused', () => {
  const box = [1000n, 0, 500, 100, 90000, 0, 2600, 'wall', 1], f = new Map([[12, [box.slice(0, 7)]], [22, [[1, 'souls:way', 0, 0, 90000, 900, 2000]]], [24, 32000], [25, [[0, -1, new Uint8Array(16), new Uint8Array(4)]]]]);
  const o = standing(f); assert.deepEqual([o.solids, o.doorways, o.tileSize, o.tiles[0].slice(0, 2), 'ways' in o, 'bounds' in o], [[[1000, 0, 500, 100, 90000, 0, 2600]], [[0, 0, 90000, 900, 2000]], 32000, [0, -1], false, false]);
  assert.deepEqual([standing(new Map()), standing(new Map([[20, 'eden:extent']]))], [{}, { bounds: true }]);
  const wall = { id: 'b', ...o }, rec = (n, more = {}) => { const x = { format: FORMAT, fromUs: 0, toUs: 9, first: { nodes: [{ id: 'a' }, n] }, parts: [{ nodes: [{ id: 'c', solids: [[1]] }] }], ...more }; return { ...x, stands: more.stands ?? standsIn(x) }; };
  const on = (pos) => rec({ ...wall, parent: 'a' }, { first: { nodes: [{ id: 'a', pos }, { ...wall, parent: 'a' }] } }); assert.notEqual(standsSum(on([0, 0, 0])), standsSum(on([1, 0, 0])), 'a wall in a house that stands elsewhere stands elsewhere');
  assert.deepEqual(standsIn(rec(wall)), { solids: 2, doorways: 1, ground: 1 }); assert.doesNotThrow(() => solid(rec(wall)));
  assert.throws(() => solid(rec({ id: 'b', solids: [] }, { parts: [] }), 'x.rec'), /x\.rec: none of its 2 things has solids/); assert.throws(() => solid({ ...rec(wall), stands: undefined }), /does not say how much stood/);
  for (const k of ['solids', 'doorways', 'ground']) assert.throws(() => solid(rec(wall, { stands: { solids: 2, doorways: 1, ground: 1, [k]: 7 } })), /was made with .*7/, k);
  const dir = mkdtempSync(join(tmpdir(), 'rec-')), put = (name, r) => { save(join(dir, name), r); return join(dir, name); }, main = put('main', rec(wall)), main_ = load(main);
  assert.throws(() => load(put('r', { format: 'broadcast-recording/1' })), /no wall would stand/);
  // a director from another checkout with a recording of its own: none is held beside the others but one of the same time with the same walls
  const beside = (own) => everyRecording(new Map([['today', { rec: main }], ['next', { rec: own }]]), main_, main, { load, sameWorld }); beside(main); beside(put('same', rec(wall))); assert.equal(standsSum(rec(wall)), standsSum(rec({ name: 'not a wall', ...Object.fromEntries(Object.entries(wall).reverse()) })));
  for (const [r, why] of [[{ format: 'broadcast-recording/1' }, /recording of next can't stand .*no wall/], [rec({ id: 'b' }, { parts: [] }), /recording of next .*none of its 2/], [rec({ id: 'b' }), /next: .*other things/], [rec(wall, { fromUs: 5 }), /next: .*another time/],
    // (as many things, but every box 2 mm wide; a box fewer; moved; turned; below something else; another ground; the same told later)
    ...[{ solids: o.solids.map(([x, z, , , ...more]) => [x, z, 1, 1, ...more]) }, { solids: [...o.solids, ...o.solids] }, { pos: [1, 0, 0] }, { rot: [0, 1, 0, 0] }, { parent: 'a' }, { doorways: [[0, 0, 90000, 901, 2000]] }, { tiles: [[0, -1, new Uint8Array(16).fill(1), new Uint8Array(4)]] }, { ways: [['x']] }, { bounds: true }].map((x) => [rec({ ...wall, ...x }), /next: as many things .*not the same/]), [rec(wall, { parts: [{ nodes: [{ id: 'c', solids: [[2]] }] }] }), /next: as many/]]) assert.throws(() => beside(put('other', r)), why);
});
test('what stands is read as the live page reads it', () => {
  // (the live reader's own lines, taken out of its file: a second copy of them is held to the first here)
  const text = readFileSync(new URL('../../../apps/web/src/v2-engine/source/worker.ts', import.meta.url), 'utf8'), a = text.indexOf('  if (Array.isArray(f.get(12))) rec.solids'), b = text.indexOf('  if (f.has(NAME))', a);
  assert.ok(a > 0 && b > a && b - a < 3000, 'the live reader reads what stands elsewhere now: look there, and at `standing` in recording.mjs');
  const num = (v) => typeof v === 'bigint' ? Number(v) : v, rows = (v) => v?.map((r) => r.map(num)), live = new Function('f', 'rec', 'rows', 'wayRows', 'key', 'num', 'hex', stripTypeScriptTypes(text.slice(a, b)) + '\nreturn rec;');
  const id = [new Uint8Array(16).fill(7), 3], way = [id, 'stair', 0, 900, 0n, 2600, [[0, 0], [1000n, 2000]]], bytes = new Uint8Array(4), all = [[12, [[1n, 2, 3, 4, 5, 6, 7, 'tag', 1]]], [12, 5], [21, [way]], [21, [[1]]], [22, [[id, 'way', 1, 2n, 3, 4, 5], [1]]], [20, 'eden:extent'], [20, 'eden:hill'], [24, 32000n], [25, [[0n, -1, bytes, bytes]]], [25, new Map([[1, 1], [2, [[0, 0, bytes, 9]]], [3, [0n, 1, 2, 3]]])], [25, new Map([[1, 2]])]];
  let kept = 0; for (const fields of [...all.map((x) => [x]), all.filter((_, i) => [0, 2, 4, 5, 7, 8].includes(i))]) { const f = new Map(fields), { far: _, ...want } = live(f, {}, rows, wayRows, nativeId, num, String), got = standing(f); assert.deepEqual(got, want, JSON.stringify(fields[0][0])); kept += Object.keys(got).length; }
  assert.ok(kept >= 13, `${kept} fields compared`);
});
test('a verdict only over contests counted by one and the same sum', () => {
  assert.equal(countedApart([{ name: 'A', counted: 'x' }, { name: 'B', counted: 'x' }], 'x'), null);
  for (const l of [[{ name: 'A', counted: 'x' }, { name: 'B', counted: 'y' }], [{ name: 'A', counted: 'y' }], [{ name: 'A' }]]) assert.match(countedApart(l, 'x'), /--again/);
});
test('the plain opponent holds one who does something for 60 s, then another', () => {
  const w = in6(far, [item('act', ['a'], 0, 600), item('act', ['b'], 0, 600), item('act', ['c'], 300, 600)]), lists = Array.from({ length: 20 }, (_, s) => plainDirector(w, s + 1));
  for (const l of lists) { assert.deepEqual(l.map((x) => Math.round(x.to - x.from)), Array(10).fill(60)); l.forEach((x, i) => { assert.ok(i === 0 || x.souls[0] !== l[i - 1].souls[0]); assert.ok((x.from < 300 ? 'ab' : 'abc').includes(x.souls[0]), x.souls[0]); }); }
  assert.ok(different(lists) > 5); assert.deepEqual(plainDirector(w, 3), lists[2]);
});
test('the random directors hold no scene for more than 60 s while there is another', () => {
  // a to d stand together, e is alone: by chance most cuts would stay with the four
  const w = truthOf({ items: 'abcde'.split('').map((x) => item('act', [x], 0, 600)), souls: new Set('abcde'), seconds: 600, place: (id) => [id === 'e' ? 100 : 0, 0, 0] });
  for (let s = 1; s <= 20; s++) { const l = randomDirector(w, s, { lengths: [10, 20], sizes: [1] }); let from = 0; for (let i = 1; i <= l.length; i++) if (i === l.length || (l[i].souls[0] === 'e') !== (l[i - 1].souls[0] === 'e')) { const to = i === l.length ? 600 : l[i].from; assert.ok(to - from <= 60, `seed ${s}: ${to - from} s`); from = to; } }
});
test('two directors: a clear difference is told from noise', () => {
  assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).clear, true); assert.equal(against([.7, .71, .72, .7], [.6, .61, .6, .62]).wins, 1);
  assert.equal(against([.6, .8, .7, .5], [.65, .75, .55, .7]).clear, false);
});
const spread = (m) => [m - .01, m, m + .01, m], own = (m, moments = 10) => ({ took: Array.from({ length: 10 * moments }, (_, i) => +(i % 10 < m * 10)), list: Array.from({ length: 10 * moments }, (_, i) => `${Math.floor(i / 10)} a ${i}`) });
const table = (best, ends, more = {}) => ({ best: spread(best), groups: spread(.5), rhythm: spread(.5), stays: spread(.5), rules: spread(.9), ends: spread(ends), mine: { mineTie: own(.8), mineWorse: own(0) }, camera: [10, 10], ...more });
const inSix = (f) => verdict(Array.from({ length: 6 }, (_, k) => ({ name: 'w' + k, of: 'w' + k, table: { a: f(k), b: table(.6, .5) } })), 'a', 'b');
test('a winner: what must not win', () => {
  assert.equal(inSix(() => table(.7, .5)).better, true);
  assert.equal(inSix(() => table(.7, .5, { rules: spread(.2) })).better, false, 'it flickers');
  assert.equal(inSix(() => table(.7, .5, { mine: { mineTie: own(.1), mineWorse: own(0) } })).better, false, 'it never shows one\'s own Souls');
  assert.equal(inSix(() => table(.7, .5, { mine: { mineTie: own(.8), mineWorse: own(.9) } })).better, false, 'it always shows them');
  const wide = (m) => [m - .4, m + .4, m - .4, m + .4], often = inSix((k) => table(.7, .5, { ends: wide(k ? .45 : .55) })); assert.deepEqual([often.better, often.often], [false, ['ends']], 'a little behind in five of six'); assert.equal(inSix((k) => table(.7, .5, { ends: wide(k > 1 ? .45 : .55) })).better, true, 'in four of six');
  const few = inSix(() => table(.7, .5, { mine: { mineTie: own(.8, 5), mineWorse: own(0) } })); assert.deepEqual([few.better, few.judged], [false, 0], 'openings at five moments judge nothing'); assert.equal(inSix(() => table(.7, .5, { mine: { mineTie: own(.8, 6), mineWorse: own(0) } })).better, true);
  const unjudged = inSix((k) => table(.7, .5, k ? {} : { groups: [null, null, null, null] })); assert.deepEqual([unjudged.better, unjudged.holds, unjudged.judged], [false, true, 5], 'a question not judged');
});
test('openings are weighed by the same moments on both sides, not by how many lists each gave', () => {
  // ten seeds at each of ten moments, on one's own scene from the first to the `on`th moment; `lists(m)`: how many different lists a moment gave
  const opens = (on, lists, from = 0) => { const o = { took: [], list: [] }; for (let m = from; m < from + 10; m++) for (let s = 0; s < 10; s++) { o.took.push(+(m < on)); o.list.push(`${m * 10} a ${s % lists(m)}`); } return o; };
  const by = (a, b, q = 'mineWorse') => duel(table(.7, .5, { mine: { mineTie: own(.8), mineWorse: own(0), [q]: a } }), table(.6, .5, { mine: { mineTie: own(.8), mineWorse: own(0), [q]: b } })).by[q];
  const one = () => 1, more = (m) => m < 5 ? 10 : 1, less = (m) => m < 5 ? 1 : 10;
  for (const q of ['mineTie', 'mineWorse']) for (const [x, y] of [[one, more], [more, less], [less, more]]) { const d = by(opens(5, x), opens(5, y), q); assert.deepEqual([d.by, d.give, d.clear, d.wins], [0, 0, false, .5], 'the same at every moment is level'); }
  for (const [x, y] of [[one, one], [more, less], [less, more]]) { const d = by(opens(8, x), opens(2, y)); assert.ok(Math.abs(d.by + .6) < 1e-9 && d.clear, 'on its own scene at six more of ten moments is worse'); assert.ok(by(opens(8, x), opens(2, y), 'mineTie').by > .5, 'and better where two are equal'); }
  assert.equal(by(opens(5, one), opens(4, one)).clear, false, 'one moment of ten is noise');
  assert.equal(by(opens(9, one), opens(9, one, 5)), null, 'five moments in common judge nothing'); assert.equal(by(opens(9, one), opens(9, one, 4)).by, 0, 'six do, and only those');
});
test('one list from fifty seeds is one viewing: no noise is known, and nothing is clear', () => {
  const one = { ...table(.7, .5), ends: Array(50).fill(.4), list: Array(50).fill(0) }, many = { ...table(.6, .5), ends: Array.from({ length: 50 }, (_, i) => .5 + (i % 3 - 1) / 100), list: Array.from({ length: 50 }, (_, i) => i) };
  assert.equal(duel(one, many).by.ends.clear, false); assert.equal(duel({ ...one, list: many.list }, many).by.ends.clear, true);
  assert.deepEqual(duel(one, many).behind, ['ends'], 'yet 3 points behind is behind'); assert.deepEqual(duel({ ...one, ends: Array(50).fill(.48) }, many).behind, [], 'two are not');
  assert.equal(inSix((k) => ({ ...table(.7, .5, { rules: [k < 4 ? .2 : .9] }), list: [0] })).better, false, 'one list a recording, the hard rules broken in four of six');
  assert.deepEqual(listNumbers([[shot(0, 5, 'x', 'a')], [shot(0, 6, 'y', 'a')], [shot(0, 6, 'y', 'b')]]), [0, 0, 1]);
});
test('a winner: ahead on best, behind on no question of the owner\'s, in six independent recordings', () => {
  const c = (of, a, b) => ({ name: of, of, table: { a, b } });
  assert.equal(duel(table(.7, .5), table(.6, .5)).ahead, true); assert.deepEqual(duel(table(.7, .3), table(.6, .5)).behind, ['ends']); assert.equal(duel(table(.62, .5), table(.6, .5)).ahead, false, 'two points are not ahead');
  const six = (n, x) => Array.from({ length: 6 }, (_, k) => c('world ' + (k % n), table(.7, .5), table(k === 5 ? x : .6, .5)));
  assert.equal(verdict(six(6, .6), 'a', 'b').better, true); assert.equal(verdict(six(5, .6), 'a', 'b').better, false, 'two of one evening are one'); assert.equal(verdict(six(6, .8), 'a', 'b').better, false);
  assert.equal(different([[shot(0, 5, 'x', 'a'), shot(5, 9, 'y', 'b')], [shot(0, 6, 'z', 'a', 'c'), shot(6, 9, 'y', 'b')]]), 1);
});
test('every question has a value', () => { const s = score(good, t); for (const q of QUESTIONS) assert.ok(q in s, q); assert.deepEqual(Object.keys(MANY), ['sameRates', 'opening', 'mineTie', 'mineWorse']); });

const own_ = { here: '/here', rec: '/r', known: { today: '', stories: 'director=stories' } }, dirs = (names, codes = []) => directorsOf(names, codes, own_);
test('the switch: a name nobody knows, one that is there twice, or a second today is refused', () => {
  assert.deepEqual([...dirs(['today', 'stories'], ['rota=/x:/y.rec?director=rota'])].map(([d, x]) => [d, x.code, x.rec, x.search]), [['today', '/here', '/r', ''], ['stories', '/here', '/r', 'director=stories'], ['rota', '/x', '/y.rec', 'director=rota']]);
  assert.throws(() => dirs(['today', 'storys']), /no director is called storys/); assert.throws(() => dirs(['today', 'today']), /twice/); assert.throws(() => dirs(['today'], ['rota=/x?a', 'rota=/y?b']), /twice/);
  assert.throws(() => dirs(['today'], ['today=/x']), /this checkout's own/); assert.throws(() => dirs(['stories'], ['today=/x']), /this checkout's own/, 'nor where today itself is not asked for');
  assert.throws(() => dirs(['today'], ['random, Souls=/x']), /can't be called/); assert.throws(() => dirs(['today'], ['rota']), /--code rota/);
});
test('the switch: a misspelt query films as today, or as its checkout without the query, and is found out', () => {
  const v = (d, what, seed, shots, mine, as) => ({ d, what, options: { seed, fps: 20, openS: mine ? 40 : 0, ...(mine ? { mine } : {}) }, shots, ...(as ? { as } : {}) });
  const it = (whole, own, bare = []) => notSwitchedOn([v('today', 'whole', 1, [1]), v('today', 'whole', 2, [2]), v('today', 'tie', 1, [3], ['me']), v('rota', 'whole', 1, whole[0]), v('rota', 'whole', 2, whole[1]), v('rota', 'tie', 1, own, ['me']), v('rota', 'camera', 1, [99]), ...bare]);
  assert.deepEqual(it([[1], [2]], [3]), ['rota'], 'as today'); assert.deepEqual(it([[1], [8]], [3]), [], 'one seed is another'); assert.deepEqual(it([[1], [2]], [9]), [], "another only for one's own Souls");
  const bare = [v('rota', 'bare', 1, [7], null, 'whole'), v('rota', 'bare', 1, [9], ['me'], 'tie')]; assert.deepEqual(it([[7], [8]], [9], bare), ['rota'], 'as its own checkout does without'); assert.deepEqual(it([[7], [8]], [6], bare), [], "but for one's own Souls");
});
test('the random directors draw from what they are given, and from the least where a director never cut and showed nobody', () => {
  const at = (t, souls, cut = true) => ({ t, souls, cut }); assert.deepEqual(drawnFrom([[at(0, ['a']), at(20, ['a', 'b']), at(30, [], false), at(45, [])]]), { lengths: [20, 25], sizes: [1, 2] });
  const { lengths, sizes } = drawnFrom([[at(0, [])]]); assert.equal(lengths.length, 1); assert.ok(lengths[0] > 0); assert.deepEqual(sizes, [1]);
});
test('the switch: lists are taken again only for the same code, query and recording', () => {
  const o = { what: 'whole', seed: 1, fps: 20, seconds: 60 }, ran = { commit: 'c1', code: 'k', query: 'director=rota', rec: 'r' }, k = sameKey(o, ran);
  assert.equal(sameKey({ ...o, search: 'director=rota' }, { ...ran, commit: 'c2' }), k, 'another commit with the same files'); for (const x of [{ code: 'l' }, { query: 'director=ahead' }, { rec: 's' }]) assert.notEqual(sameKey(o, { ...ran, ...x }), k);
  assert.notEqual(sameKey({ ...o, seed: 2 }, ran), k); assert.equal(sameKey(o, undefined), null, 'who does not say what he ran with');
  assert.deepEqual(notTaken({ rota: ran, gone: ran }, { rota: { ...ran, commit: 'c2' }, new: ran }), []); assert.deepEqual(notTaken(undefined, { rota: ran }), []);
  assert.deepEqual(notTaken({ rota: ran }, { rota: { ...ran, code: 'l' }, new: ran }), ['NOTHING OF rota IS TAKEN FROM BEFORE: its code was "k" and is "l"']);
});
test('the switch: the code is the files the box loads, and the commit is known', () => {
  const make = (a, more = {}) => { const d = mkdtempSync(join(tmpdir(), 'code-')); for (const [f, text] of Object.entries({ 'tools/camera-reel/replay/box.mjs': "const { x } = await import('../../../apps/web/src/a.ts');", 'tools/camera-reel/replay/recording.mjs': '', 'apps/web/src/a.ts': "import { b } from './b.ts';", 'apps/web/src/b.ts': a, ...more })) { mkdirSync(dirname(join(d, f)), { recursive: true }); writeFileSync(join(d, f), text); } return d; };
  const one = make('1'); assert.equal(codeOf(one).files, 4); assert.equal(codeOf(make('1', { 'apps/web/src/other.ts': 'x' })).sum, codeOf(one).sum, 'wherever it lies, whatever else is there'); assert.notEqual(codeOf(make('2')).sum, codeOf(one).sum, 'a file two imports away');
  const run = { code: one, rec: join(one, 'apps/web/src/a.ts'), search: 'q' }; assert.equal(commitOf(one), null); assert.throws(() => ranWith(run), /which commit/); writeFileSync(join(one, 'COMMIT'), 'abc123\n'); assert.deepEqual([ranWith(run).commit, ranWith(run).query], ['abc123', 'q']);
  const rec = join(one, 'r.rec'); writeFileSync(rec, 'r'); const x = { ...run, rec }, ran = { rota: ranWith(x) }, now = () => changedSince(ran, new Map([['rota', x]]));
  assert.deepEqual(now(), []); writeFileSync(join(one, 'apps/web/src/b.ts'), '3'); assert.deepEqual(now(), ['rota'], 'a file changed while it ran'); writeFileSync(join(one, 'apps/web/src/b.ts'), '1'); assert.deepEqual(now(), []); writeFileSync(rec, 's'); assert.deepEqual(now(), ['rota'], 'or the recording');
});
test('the switch: the same commit has one sum in every folder, also in an unpacked copy that borrows its packages', () => {
  const make = (kind, borrow = null, box = "import '../../../apps/web/a.ts';") => {
    const d = mkdtempSync(join(tmpdir(), 'one-')), put = (f, text) => { mkdirSync(dirname(join(d, f)), { recursive: true }); writeFileSync(join(d, f), text); };
    for (const [f, text] of Object.entries({ 'pnpm-workspace.yaml': '', 'tools/camera-reel/replay/box.mjs': box, 'tools/camera-reel/replay/recording.mjs': '', 'apps/web/a.ts': "import '@souls/p';", 'packages/p/src/index.ts': "import kind from '../../../content/kinds/k.json';", 'content/kinds/k.json': kind })) put(f, text);
    mkdirSync(join(d, 'node_modules/@souls'), { recursive: true }); symlinkSync(join(borrow ?? d, 'packages/p'), join(d, 'node_modules/@souls/p')); return d;
  };
  const one = make('1'), sum = codeOf(one).sum; assert.equal(codeOf(one).files, 5); assert.equal(codeOf(make('1')).sum, sum, 'another checkout'); assert.equal(codeOf(make('1', one)).sum, sum, 'a copy with the packages of the first'); assert.equal(codeOf(make('1', make('1'))).sum, sum, 'or of another');
  assert.notEqual(codeOf(make('2')).sum, sum, 'other content, another sum'); assert.notEqual(codeOf(make('1', make('2'))).sum, sum, 'borrowed content too');
  // the box loads the same file itself: in a copy it comes from the copy and from the packages' checkout
  const both = "import '../../../apps/web/a.ts'; import k from '../../../content/kinds/k.json';", full = make('1', null, both), copy = make('1', full, both); assert.deepEqual(codeOf(copy), codeOf(full), 'counted once'); assert.equal(codeOf(copy).files, 5); assert.throws(() => codeOf(make('2', full, both)), /content\/kinds\/k\.json is there twice with two texts/);
});
test('the switch: several contests are of one director only with the same code and query', () => {
  const c = (code, query = 'q', like = []) => ({ ran: { rota: { commit: 'c', code, query } }, like }), one = (...l) => ranIn(l, 'rota').one;
  assert.equal(one(c('k'), c('k')), true); assert.equal(one(c('k'), c('l')), false); assert.equal(one(c('k'), c('k', 'p')), false); assert.equal(one(c('k'), c('k', 'q', ['rota'])), false, 'not switched on'); assert.equal(one({}, {}), false, 'nobody says'); assert.match(ranIn([c('k')], 'rota').line, /c \?q, code k/);
});
