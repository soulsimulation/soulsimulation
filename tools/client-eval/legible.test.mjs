// The pure parts of the legibility readings (#8122): what an answer names as its next step, what an entry says a done
// act leaves, and how rows are counted.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { differs, expects, follow, ledNowhere, markdown, outcome, readings, shows, stepOf, words } from './legible.mjs';

const ID = `${'ab'.repeat(16)}-7`;

test('the next step an answer names', () => {
  assert.deepEqual(stepOf({ code: 'stopped-locally', dropped: [{ fix: { form: 'stop' } }] }, ID), { kind: 'act', cli: ['act', `stop:${ID}`, '--wait'], key: `stop:${ID}` });
  assert.equal(stepOf({ try: { act: `take:${ID}` } }, ID).cli.join(' '), `act take:${ID} --wait`);
  assert.equal(stepOf({ try: { command: `join ${ID} secondo` } }, ID).cli.join(' '), `join ${ID} secondo --wait`);
  assert.equal(stepOf({ try: { command: 'find watering can' } }, ID).kind, 'find');
  assert.equal(stepOf({ try: "plan 'wait 9s' 'act board:x'" }, ID).kind, 'wait');
  assert.equal(stepOf({ try: { command: 'say --to Bo "Please walk 1,2"' } }, ID).kind, 'another');
  assert.equal(stepOf({ detail: 'its bowl is full; next: empty it' }, ID).kind, 'words');
  assert.equal(stepOf({ detail: 'who may: its player' }, ID), null);
  assert.equal(stepOf({ try: { act: `wave:${ID}`, other: true } }, ID).kind, 'other');
  assert.deepEqual(words('say --to "Bo Li" \'hi there\' x'), ['say', '--to', 'Bo Li', 'hi there', 'x']);
});

test('what a done act leaves, from its entry, and whether a read shows it', () => {
  const off = { effects: [{ change: 'set', field: 'level', to: 0, event: 'switched_off' }] };
  assert.deepEqual(expects(off, ID), [{ what: 'state.level', want: 0 }]);
  assert.deepEqual(expects({ effects: [{ change: 'reparent', what: 'this', into: 'actor_hand' }] }, ID), [{ what: 'holding', want: ID }]);
  assert.deepEqual(expects({ effects: [...off.effects, { change: 'timer' }] }, ID), []);
  assert.deepEqual(expects({ effects: [{ change: 'set', field: 'level', to: { arg: 'n' } }] }, ID), []);
  const read = { state: { level: 3, open: 1 }, parts: {}, parent: 'p', holding: [], seat: null };
  assert.equal(shows(read, { what: 'state.level', want: 0 }), false);
  assert.equal(shows(read, { what: 'state.open', want: true }), true);
  assert.equal(shows(read, { what: 'state.hidden', want: 1 }), null);
  assert.deepEqual(differs(read, { ...read, state: { level: 2, open: 1 }, holding: [ID] }), ['state.level', 'holding']);
});

test('a step named that was itself refused, or led nowhere, is listed', async () => {
  assert.equal(ledNowhere({ end: 'cured', steps: ['take:<id> → done'] }), null);
  assert.equal(ledNowhere({ end: 'cured', steps: ['pour:<id> into=<id> → refused not-permitted', 'take:<id> → done'] }), 'refused not-permitted');
  assert.equal(ledNowhere({ end: 'not-cured', steps: ['find bass guitar → done'] }), 'not-cured');
  assert.equal(ledNowhere({ end: 'words', steps: ['wait until it is free'] }), null);
  const probe = { result: 'refused', code: 'field_differs', sent: true, checked: true, accepted: false, reason: 'its water is 0', follow: { end: 'not-cured', commands: 2, steps: ['pour:<id> → refused not-permitted', 'take:<id> → done'] } };
  const r = readings([{ kind: 'eden:cup', act: 'sip', result: 'refused', probe }]);
  assert.deepEqual(r.nowhere.map((x) => [x.kind, x.act, x.how, x.end]), [['eden:cup', 'sip', 'refused not-permitted', 'not-cured']]);
  assert.match(markdown(r), /next step no way on: eden:cup sip: refused not-permitted \(then not-cured\): its water is 0/);
  // of a loaf eaten meanwhile the answer names another: that one taken, the act is done
  const other = `${'ab'.repeat(16)}-8`, sent = [];
  const seat = { cli: async (...w) => { sent.push(w.join(' ')); return { ok: true, phase: 'done' }; } };
  const gone = { code: 'thing-missing', detail: 'it is gone; next: find one like it, then ask again', try: { act: `take:${other}` } };
  assert.equal((await follow(seat, gone, ID, ['act', `take:${ID}`, '--wait'], 'thing-missing')).end, 'cured');
  assert.deepEqual(sent, [`act take:${other} --wait`]);
});

test('rows are counted by their first try', () => {
  const p = (x) => ({ kind: 'k', act: 'a', result: 'refused', probe: x });
  const rows = [
    { kind: 'k', act: 'on', result: 'done', probe: { result: 'done', sent: true, checked: true, accepted: true, effects: 1 } },
    { kind: 'k', act: 'off', result: 'done', retried: true, probe: { result: 'refused', code: 'field_differs', sent: false, checked: null, accepted: false, follow: { end: 'cured', commands: 2, steps: ['on:<id> → done'] } } },
    p({ result: 'refused', code: 'not-permitted', sent: true, checked: true, accepted: false, follow: { end: 'none', commands: 0, steps: [] }, changedUnasked: ['state.level'] }),
    p({ result: 'refused', code: 'out-of-reach', sent: true, checked: true, accepted: true, follow: { end: 'loop', commands: 1, steps: [] } }),
  ];
  const r = readings(rows);
  assert.deepEqual(r.outcome, { done: 1, 'stopped-by-client': 1, 'check-passed-refused': 1, 'taken-then-refused': 1 });
  assert.deepEqual(r.ends, { cured: 1, none: 1, loop: 1 });
  assert.equal(r.curedIn, 2);
  assert.equal(r.changedUnasked.length, 1);
  assert.equal(outcome({ result: 'not-set-up' }), 'not-set-up');
  assert.match(markdown(r, r), /\| check-passed-refused \| 1 \(25 %\) \| 1 \(25 %\) \|/);
});
