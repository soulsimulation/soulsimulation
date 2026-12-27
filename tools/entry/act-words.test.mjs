// The words of an act are the same here and in the engine (#11180): what this check takes in an act, its function, each
// argument, need and step, in a slot, a link, a field and an audience is asked of it and compared with
// packages/form-rules/cases/words/acts.json, which the engine's own lists are tested against too
// (i11180_the_words_are_the_entry_checks in v2/crates/replica/src/kinds/newer.rs). The words of an effect are
// effect-words.test.mjs's.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const words = JSON.parse(readFileSync(new URL('../../packages/form-rules/cases/words/acts.json', import.meta.url), 'utf8'));
// Read by the engine and not taken here: an act in stages, which no entry of the library has.
const THE_ENGINES = ['stage', 'stages'];

const NOBODYS = 'nobodys_word', odd = {[NOBODYS]: 1};
const AUDIENCE = {rule: 'everyone'};
const entry = (act, more = {}) => ({
  format: 'souls-entry/1', kind: 'test:words', owner: 'thing',
  state: {flag: {n: 28, type: 'bool', default: false, audience: AUDIENCE}},
  links: {side: {n: 1, from: 'body', most: 4, audience: AUDIENCE}},
  points: {here: {role: 'contact', at_mm: [0, 0, 0]}},
  forms: {act: {who: 'anyone', starts: 'act', needs: [], steps: [], effects: [], ...act}}, ...more,
});
const errors = (e) => F.validateEntry(e);
/** The words the check names as the right ones when it meets one that nobody knows, at `at` of `e`. */
const expected = (e, at) => errors(e).filter((x) => x.path === `${at}.${NOBODYS}`)
  .flatMap((x) => x.reason.replace(/^unknown key; expected /, '').split(', ')).filter(Boolean);
const same = (a, b, of) => assert.deepEqual([...new Set(a)].sort(), [...b].sort(), of);
const top = (list) => list.filter((w) => !/[.[]/.test(w));
const under = (list, w) => list.filter((x) => x.startsWith(`${w}.`)).map((x) => x.slice(w.length + 1)).filter((x) => !/[.[]/.test(x));

test('#11180: the words this check takes in an act are the engine\'s', () => {
  same([...expected(entry(odd), 'forms.act'), ...THE_ENGINES], words.act);
  same(expected(entry({who: odd}), 'forms.act.who'), ['link']);
  same(expected(entry({hatch: odd}), 'forms.act.hatch'), top(words.hatch));
});

test('#11180: the words this check takes in each argument are the engine\'s', () => {
  same(F.ARG_TYPES, Object.keys(words.take));
  for (const type of F.ARG_TYPES) {
    const a = (more) => entry({takes: {a: {type, ...more}}});
    same(expected(a(odd), 'forms.act.takes.a').filter((w) => w !== 'type'), words.take[type], type);
    if (words.take[type].includes('select')) same(expected(a({select: odd}), 'forms.act.takes.a.select'), under(words.select, 'select'), type);
  }
});

test('#11180: the words this check takes in each need are the engine\'s', () => {
  same(F.NEEDS, Object.keys(words.need));
  for (const need of F.NEEDS) {
    // a need of the state of another thing has `link` or `of` besides
    const tried = need === 'state' ? [{need}, {need, link: 'side'}] : [{need}];
    same(tried.flatMap((n) => expected(entry({needs: [{...n, ...odd}]}), 'forms.act.needs.0')).filter((w) => w !== 'need'), top(words.need[need]), need);
  }
});

test('#11180: the words this check takes in each step are the engine\'s', () => {
  same(F.STEPS, Object.keys(words.step));
  for (const step of F.STEPS) same(expected(entry({steps: [{step, ...odd}]}), 'forms.act.steps.0').filter((w) => w !== 'step'), top(words.step[step]), step);
  same(expected(entry({steps: [{step: 'put', place: odd}]}), 'forms.act.steps.0.place'), under(words.step.put, 'place'));
  same(expected(entry({takes: {a: {type: 'count'}}, steps: [{step: 'move', move: 'wave', for_s: {arg: 'a', ...odd}}]}), 'forms.act.steps.0.for_s'), under(words.step.move, 'for_s'));
});

/** Whether this check takes `{"arg": "a"}` for word `word` of a need or a step (`of`), for an argument of any type. */
const byArgument = (of, name, word) => F.ARG_TYPES.some((type) => {
  const at = `forms.act.${of}s.0.${word}`;
  // each choice of a field argument names a state field and, where a place is asked, a point
  const e = entry({takes: {a: {type, ...(F.CHOICE_TYPES.includes(type) ? {of: type === 'field' ? ['flag', 'other'] : ['one', 'two']} : {})}},
    [`${of}s`]: [{[of]: name, ...(word === 'is' || word === 'not' ? {field: 'plain'} : {}), [word]: {arg: 'a'}}]});
  for (const [n, x] of [[29, 'other'], [30, 'plain']]) e.state[x] = {n, type: x === 'plain' ? 'enum' : 'bool', ...(x === 'plain' ? {values: ['one', 'two']} : {}), default: x === 'plain' ? 'one' : false, audience: AUDIENCE};
  return !errors(e).some((x) => x.path === at || x.path.startsWith(`${at}.`));
});
test('#11180: a word of a need or a step stands for an argument where it does for the engine', () => {
  for (const of of ['need', 'step']) for (const [name, list] of Object.entries(words[of])) for (const w of top(list)) {
    if (w === 'place' || (name === 'state' && w === 'link')) continue;
    assert.equal(byArgument(of, name, w), list.includes(`${w}.arg`), `${name}.${w}`);
  }
});

test('#11180: the values a word takes are the engine\'s', () => {
  const {act, take, need, step} = words.values;
  same(F.STARTS, act.starts); same(F.WHO, act.who); same(F.SIDES, need.side); same(F.MOVED_BY, need.by); same(F.POSTURES, step.posture);
  for (const [word, values] of Object.entries(F.SELECT)) same(values, take[`select.${word}`], word);
  const taken = (e, at) => !errors(e).some((x) => x.path === at);
  for (const [v, is] of [[need.end[0], true], [NOBODYS, false]]) assert.equal(taken(entry({needs: [{need: 'linked', link: 'side', end: v}]}), 'forms.act.needs.0.end'), is);
  for (const [v, is] of [[step.from[0], true], [NOBODYS, false]]) assert.equal(taken(entry({steps: [{step: 'move', move: 'wave', from: v}]}), 'forms.act.steps.0.from'), is);
  for (const [v, is] of [[take['select.rank'][0], true], [NOBODYS, false]]) assert.equal(taken(entry({takes: {a: {type: 'thing', select: {rank: v}}}}), 'forms.act.takes.a.select.rank'), is);
  for (const [v, is] of [[words.values.hatch.answers[0], true], [NOBODYS, false]]) assert.equal(taken(entry({hatch: {answers: v}}), 'forms.act.hatch.answers'), is);
});

test('#11180: the words this check takes in a slot, a link, a field and an audience are the engine\'s', () => {
  same(expected(entry({}, {slots: {s: odd}}), 'slots.s'), words.slot);
  same(expected(entry({}, {links: {l: odd}}), 'links.l'), words.link);
  same(F.FIELD_TYPES.flatMap((type) => expected(entry({}, {state: {f: {n: 28, type, audience: AUDIENCE, ...odd}}}), 'state.f')), words.field);
  same(expected(entry({}, {links: {l: {n: 1, from: 'body', most: 1, audience: {rule: 'linked', link: 'l', ...odd}}}}), 'links.l.audience'), words.audience);
});
