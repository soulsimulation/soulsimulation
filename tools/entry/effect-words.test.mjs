// The words of an effect are the same here and in the engine (#9535): what this check takes is asked of it, by change,
// and compared with packages/form-rules/cases/words/effects.json, which the engine's own list is tested against too
// (i9535_the_words_are_the_entry_checks in v2/crates/replica/src/kinds/defined.rs).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const {words} = JSON.parse(readFileSync(new URL('../../packages/form-rules/cases/words/effects.json', import.meta.url), 'utf8'));
// A change taken here and not read by the engine, which refuses a new kind that has it. No shipped entry has one. Once
// the engine learns it, it goes from here to the list.
const NOT_THE_ENGINES = [];
// Taken here and read by the engine, which refuses a new kind that has it all the same: an act that ties its thing to the
// one it names (#9211). A creator can't undo such a tie yet; the word goes to the list with the change that lets one.
const NOT_YET = {link: ['from.arg']};

const all = {rule: 'everyone'};
const entry = (effect) => ({
  format: 'souls-entry/1', kind: 'test:words', owner: 'thing',
  state: {
    flag: {n: 28, type: 'bool', default: false, audience: all}, other: {n: 29, type: 'bool', default: false, audience: all},
    a: {n: 30, type: 'int', unit: 'count', min: 0, max: 9, default: 0, audience: all}, b: {n: 31, type: 'int', unit: 'count', min: 0, max: 9, default: 0, audience: all},
    heat: {n: 32, type: 'timed', unit: 'mC', default: {value: 0, per_s: 0, set_us: 0}, min: 0, max: 9, audience: all},
  },
  links: {side: {n: 1, from: 'body', most: 4, audience: all}, turn: {n: 2, from: 'body', most: 1, audience: all}, tie: {n: 3, from: 'thing', most: 1, audience: all}},
  roles: {side: {need: 'required', places: {in: 'here'}}},
  slots: {top: {n: 1, at_mm: [0, 0, 0]}},
  forms: {
    later: {starts: 'timer', effects: []},
    act: {who: 'anyone', starts: 'act', needs: [{need: 'hand', holds: 'test:cup'}], effects: [effect],
      takes: {thing: {type: 'thing'}, slot: {type: 'slot'}, field: {type: 'field', of: ['flag', 'other']}, value: {type: 'value', of: ['x', 'y']}, count: {type: 'count'}, duration: {type: 'duration'}}},
  },
});
const AT = 'forms.act.effects.0';
const errors = (effect) => F.validateEntry(entry(effect)).filter((e) => e.path === AT || e.path.startsWith(`${AT}.`));
// The words it names as the right ones when it meets one that nobody knows.
const NOBODYS = 'nobodys_word';
const expected = (effect, at) => errors(effect).filter((e) => e.path === `${AT}${at}.${NOBODYS}`)
  .flatMap((e) => e.reason.replace(/^unknown key; expected /, '').split(', '));

// One right effect or more of each change: together they have every word.
const RIGHT = {
  set: [{field: 'flag', to: true}, {field: 'a', by: 1}, {field: 'heat', to: null, rate: 1}],
  add: [{field: 'a', by: 1}],
  draw: [{outcomes: [{name: 'won', weight: 1, event: 'won', set: [{field: 'flag', to: true}]}]}],
  reparent: [{what: 'this', into: 'actor_hand'}],
  link: [{link: 'turn', from: 'actor'}, {link: 'tie', from: {arg: 'thing'}}],
  unlink: [{link: 'turn', from: 'actor', to: {next: 'side'}}],
  create: [{kind: 'test:cup', into: 'here', set: [{field: 'full', to: true}]}],
  remove: [{what: 'this'}],
  timer: [{form: 'later', after_us: 1, keep_pending: true}],
  offer: [{what: {held: 'test:cup'}, to: {link: 'side'}}],
  transfer: [{field: 'a', from: 'this', into: 'this', into_field: 'b', amount: 1}],
};
// What an object in the place of a plain value may hold: each word with a value that is right somewhere.
const HELD = [...['thing', 'slot', 'field', 'value', 'count', 'duration'].map((arg) => ({arg})), {next: 'side'}, {held: 'test:cup'}, {field: 'a'}];

function taken(change) {
  const out = new Set();
  for (const right of RIGHT[change]) {
    const effect = {change, ...right, event: 'done'};
    for (const w of expected({...effect, [NOBODYS]: 1}, '')) out.add(w);
  }
  for (const w of [...out]) {
    for (const right of RIGHT[change]) {
      const effect = {change, ...right, event: 'done'};
      for (const held of HELD) {
        const [inner] = Object.keys(held);
        const asked = {...effect, [w]: held};
        if (w === 'from' && inner === 'held') delete asked.into_field;
        if (!errors(asked).some((e) => e.path === `${AT}.${w}` || e.path.startsWith(`${AT}.${w}.`))) out.add(`${w}.${inner}`);
        // An object this check opens says which words it has.
        for (const x of expected({...asked, [w]: {...held, [NOBODYS]: 1}}, `.${w}`)) out.add(`${w}.${x}`);
      }
      if (Array.isArray(right[w])) {
        const list = (item) => ({...effect, [w]: [item]});
        for (const x of expected(list({...right[w][0], [NOBODYS]: 1}), `.${w}.0`)) out.add(`${w}[].${x}`);
        for (const x of Object.keys(right[w][0])) for (const held of HELD) {
          if (!errors(list({...right[w][0], [x]: held})).some((e) => e.path !== `${AT}.event`)) out.add(`${w}[].${x}.${Object.keys(held)[0]}`);
        }
        // A list in a list: what each outcome of a draw sets.
        for (const [x, inner] of Object.entries(right[w][0])) if (Array.isArray(inner)) {
          const deep = (item) => list({...right[w][0], [x]: [item]});
          for (const y of expected(deep({...inner[0], [NOBODYS]: 1}), `.${w}.0.${x}.0`)) out.add(`${w}[].${x}[].${y}`);
          for (const y of Object.keys(inner[0])) for (const held of HELD) {
            if (!errors(deep({...inner[0], [y]: held})).some((e) => e.path !== `${AT}.event`)) out.add(`${w}[].${x}[].${y}.${Object.keys(held)[0]}`);
          }
        }
      }
    }
  }
  // (each outcome of a draw has an event of its own)
  for (const w of change === 'draw' ? ['change'] : ['change', 'event']) assert.ok(out.delete(w), `${change} takes ${w}`);
  return out;
}

test('#9535: the effects this check takes are the engine\'s, change by change and word by word', () => {
  assert.deepEqual(F.CHANGES.filter((c) => !NOT_THE_ENGINES.includes(c)).sort(), Object.keys(words).sort());
  for (const change of Object.keys(words)) assert.deepEqual([...taken(change)].sort(), [...words[change], ...(NOT_YET[change] ?? [])].sort(), change);
});

test('#9535: a thing is not made at a place the act names, and the refusal says what to write instead', () => {
  const make = (into) => errors({change: 'create', kind: 'test:cup', into, event: 'made'});
  for (const into of ['actor_hand', 'here', 'top']) assert.deepEqual(make(into), [], into);
  for (const into of [{arg: 'slot'}, 'nowhere', undefined]) {
    const [e, ...more] = make(into);
    assert.deepEqual([e.path, more], [`${AT}.into`, []]);
    assert.match(e.reason, /^actor_hand, here, or a slot of this kind by its name, never an argument: .* make it in the hand/);
  }
});
