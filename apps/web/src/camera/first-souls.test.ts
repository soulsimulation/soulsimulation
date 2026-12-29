// #11377: where a page finds the Souls who could be its first scene, before anything is built (camera/first-souls.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { soulsAt } from './first-souls.ts';

const Q = 2 ** 30, quarter = Math.round(Math.SQRT1_2 * Q);
type Rec = { id: string; kind: string; parent: string | null; [k: string]: unknown };
const node = (id: string, kind: string, parent: string | null, pos: number[] = [0, 0, 0], more: object = {}): Rec => ({ id, kind, parent, slot: null, pos: pos.map((v) => v * 1e6), rot: [Q, 0, 0, 0], ...more });
const soul = (id: string, parent: string, pos: number[], more: object = {}) => node(id, 'souls:humanoid@1', parent, pos, { soul: `s_${id}`, ...more });
const at = (...list: Rec[]) => soulsAt(new Map([node('w', 'souls:place@1', null), node('g', 'eden:ground@1', 'w'), ...list].map((n) => [n.id, n])))?.map((p) => p.map((v) => Math.round(v * 100) / 100 + 0)) ?? null;

test('each Soul where the records have it: on the ground, and on a chair in a house that is turned', () => {
  const house = node('h', 'eden:hut@1', 'g', [100, 0, 50], { rot: [quarter, 0, quarter, 0] }), chair = node('c', 'eden:chair@1', 'h', [2, 0, 0], { slots: [[1, 0, 450, 1000, 0, 1]] });
  assert.deepEqual(at(soul('a', 'g', [3, 0, -4]), house, chair, soul('b', 'c', [0, 0, 0], { slot: 1 })), [[3, -4], [101, 48]]);
});
test('who sleeps or rides on something under way is no first scene; who has only slowed down is one', () => {
  const boat = node('b', 'eden:boat@1', 'g', [900, 0, 0], { course: new Uint8Array(1) }), seat = node('s', 'eden:bench@1', 'b');
  assert.deepEqual(at(soul('a', 'g', [900, 0, 0], { windDown: { at: 0, word: 'asleep' } }), soul('i', 'g', [1, 0, 1], { windDown: { at: 0, word: 'idle' } }), boat, seat, soul('r', 's', [0, 0, 0]), soul('gone', 'g', [0, 0, 0], { parent: null })), [[1, 1]]);
  assert.deepEqual(at(soul('a', 'g', [9, 0, 0], { windDown: { at: 0, word: 'asleep' } })), [], 'nobody awake is known, and is not the same as not knowing');
});
test('bodies that have no Soul count only where nobody has one', () => {
  const figure = node('f', 'eden:humanoid@1', 'g', [500, 0, 0]); assert.deepEqual(at(figure), [[500, 0]]); assert.deepEqual(at(figure, soul('a', 'g', [1, 0, 2])), [[1, 2]]);
});
test('no records yet, or a Soul on something they do not hold or in somebody\'s arms: not known', () => {
  assert.equal(soulsAt(null), null); assert.equal(soulsAt(new Map()), null); assert.equal(at(soul('a', 'nowhere', [0, 0, 0])), null); assert.equal(at(soul('a', 'g', [0, 0, 0]), soul('b', 'a', [0, 0, 0])), null);
});
