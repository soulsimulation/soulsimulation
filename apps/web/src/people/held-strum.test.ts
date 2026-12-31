import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { HeldEntry, HeldSet } from './held-entry.ts';
import type { NativeHands } from './held-projection.ts';
import { strumAt } from './held-strum.ts';

const body: NativeHands = { body: 'p', kind: 'fixture:player@1', resources: [['souls:hand-left', 2, 7], ['souls:hand-right', 2, 4]] };
const item: HeldEntry = { id: 'i', kind: 'fixture:string@1', parent: 'p', slot: 7, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0] };
const observed = (music: string, extra?: Partial<HeldEntry>): HeldSet => ({
  observedAt: 1e6, entries: [{ ...item, state: { music }, ...extra }],
});
const unknown = () => undefined;

test('only the active state of the sole native occupant can start a solo', () => {
  const play = observed('calm');
  for (const mood of ['calm', 'happy', 'sad']) {
    assert.equal(strumAt(observed(mood), body, 'guitar', 2e6, unknown)?.hand, 'left');
    assert.equal(strumAt(observed(mood, { slot: 4 }), body, 'bass', 2e6, unknown)?.hand, 'right');
  }
  for (const prop of [undefined, 'thing', 'violin', 'flute', 'book']) assert.equal(strumAt(play, body, prop, 2e6, unknown), undefined);
  for (const set of [undefined, { ...play, entries: [] }, { ...play, entries: [item, { ...item, id: 'other', slot: 4 }] },
    observed('silent'), observed('other'), observed('calm', { state: undefined }), observed('calm', { parent: 'stand' }),
    observed('calm', { slot: 1 }), observed('calm', { pos: [1, 0, 0] }), observed('calm', { rot: [1, 0, 1, 0] })]) {
    assert.equal(strumAt(set, body, 'guitar', 2e6, unknown), undefined);
  }
  assert.equal(strumAt(play, undefined, 'guitar', 2e6, unknown), undefined);
  assert.equal(strumAt(play, body, 'guitar', .9e6, unknown), undefined, 'no future observation');
});

test('the stroke stops at the silent observation and only the same held thing eases back', () => {
  const play = observed('calm'), stop = { ...observed('silent'), observedAt: 3e6 };
  const was = () => play;
  assert.equal(strumAt(play, body, 'guitar', 1.2e6, () => ({ ...stop, observedAt: 0 }))?.weight, .5);
  const back = strumAt(stop, body, 'guitar', 3.2e6, was);
  assert.equal(back?.weight, .5);
  assert.equal(back?.seconds, 3);
  assert.equal(strumAt(stop, body, 'guitar', 3.4e6, was), undefined);
  assert.equal(strumAt(stop, body, 'guitar', 3.2e6, unknown), undefined);
  for (const old of [{ id: 'other' }, { kind: 'fixture:string@2' }, { slot: 4 }, { parent: 'other' }]) {
    assert.equal(strumAt(stop, body, 'guitar', 3.2e6, () => observed('happy', old)), undefined);
  }
});
