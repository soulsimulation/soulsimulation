// #10179: which rows the reader's worker reads of a thing the world itself moves, and when it reads them again.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AHEAD_US, CHANGE, MOST, Moving, ROW, roamOf, STEP_US, WALK, type RoamAt } from './moving.ts';

const bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v instanceof Map ? [...v].map(String) : v));
/** A walk whose rows say when they are for, and whether a change was given. */
const asked: [number, number, number][] = [];
const roamAt: RoamAt = (_walk, change, from, step, count) => {
  asked.push([Number(from), Number(step), count]);
  return Array.from({ length: count * ROW }, (_, i) => (i % ROW === 0 ? from + step * BigInt(Math.floor(i / ROW)) : i % ROW === 1 ? BigInt(change.length) : 0n));
};
const walk = (seed: number) => new Map<number, unknown>([[WALK, new Map([[5, seed]])]]);
const node = (id: string, f: Map<number, unknown>) => ({ id, ...roamOf(f, bytes) });
const all = { has: () => true };

test('a record with no walk, or an emptied one, is no such thing', () => {
  assert.deepEqual(roamOf(new Map(), bytes), {});
  assert.deepEqual(roamOf(new Map([[WALK, new Map()]]), bytes), {});
  assert.equal(roamOf(new Map<number, unknown>([[WALK, new Map([[5, 1]])], [CHANGE, new Map([[1, 7_000_000n]])]]), bytes).roam?.since, 7_000_000);
});

test('rows go on from where they were read, a little ahead of the world; a new thing has none from before it was there', () => {
  const m = new Moving();
  m.know([node('a', walk(1))], [], 10_000_000);
  const first = m.rows(roamAt, all, 10_500_000)!.a;
  assert.equal(first.from, 10_000_000);
  assert.equal(first.rows.length / ROW, (500_000 + AHEAD_US) / STEP_US + 1);
  const next = m.rows(roamAt, all, 11_000_000)!.a;
  assert.equal(next.from, 10_500_000 + AHEAD_US + STEP_US);
  assert.equal(m.rows(roamAt, all, 11_000_000), undefined, 'nothing new to say');
  assert.equal(m.rows(undefined, all, 12_000_000), undefined, 'an older world has no such reading');
});

test('a world that has run a long time gives the newest only', () => {
  const m = new Moving();
  m.know([node('a', walk(1))]);
  assert.equal(m.rows(roamAt, all, 86_400_000_000)!.a.rows.length / ROW, MOST);
});

test('a change is said again from when it holds, not from before', () => {
  const m = new Moving();
  m.know([node('a', walk(1))], [], 0);
  m.rows(roamAt, all, 10_000_000);
  m.know([node('a', walk(1))]);
  assert.equal(m.rows(roamAt, all, 10_000_000), undefined, 'the same words change nothing');
  m.know([node('a', new Map([...walk(1), [CHANGE, new Map([[1, 9_250_000n]])]]))]);
  const again = m.rows(roamAt, all, 10_000_000)!.a;
  assert.equal(again.from, 9_300_000);
  assert.ok(again.rows[1] > 0);
});

test('one hidden has no rows; one gone or no longer moved is said to end, once; one shown again has the newest', () => {
  const m = new Moving();
  m.know([node('a', walk(1)), node('b', walk(2))], [], 0);
  assert.deepEqual(Object.keys(m.rows(roamAt, { has: (id) => id === 'b' }, 1_000_000)!), ['b']);
  assert.ok(m.rows(roamAt, all, 2_000_000)!.a);
  m.know([node('b', new Map())], ['a', 'c'], 2_050_000);
  assert.equal(m.size, 0);
  const ends = m.rows(roamAt, all, 3_000_000)!;
  assert.deepEqual(Object.entries(ends).map(([id, e]) => [id, e.from, e.rows.length / ROW, e.rows.every(Number.isNaN)]), [['a', 2_100_000, 1, true], ['b', 2_100_000, 1, true]]);
  assert.equal(m.rows(roamAt, all, 3_000_000), undefined);
});

test('a walk the reading refuses leaves the others as they are', () => {
  const m = new Moving();
  m.know([node('bad', walk(1)), node('good', walk(2))], [], 0);
  let first = true;
  const picky: RoamAt = (...a) => { if (first) { first = false; throw Error('roam.malformed'); } return roamAt(...a); };
  assert.deepEqual(Object.keys(m.rows(picky, all, 1_000_000)!), ['good']);
  assert.equal(m.size, 1);
});
