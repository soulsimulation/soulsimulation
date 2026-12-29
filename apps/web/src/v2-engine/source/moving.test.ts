// #10179: which rows the reader's worker reads of a thing the world itself moves, and when it reads them again.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AHEAD_US, CHANGE, ifRead, MOST, Moving, ROW, roamOf, rowsOver, STEP_US, WALK, type RoamAt } from './moving.ts';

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
  const walks = new Map<number, unknown>([[WALK, new Map([[5, 1]])], [CHANGE, new Map([[1, 7_000_000n]])]]);
  assert.equal(roamOf(walks, bytes).roam?.since, 7_000_000);
  // it is one only when the world's replica can say where it is
  const one = () => ({ id: 'a', ...roamOf(walks, bytes) });
  assert.deepEqual(ifRead(one(), roamAt), one());
  const still = { id: 'b', roam: undefined };
  assert.equal(ifRead(still, undefined), still, 'any other thing is as it is');
  assert.deepEqual(ifRead(one(), undefined), { id: 'a' }, 'an older one has no such reading');
  assert.deepEqual(ifRead(one(), () => { throw Error('roam-malformed'); }), { id: 'a' }, 'it refuses the walk');
  assert.deepEqual(ifRead(one(), () => []), { id: 'a' }, 'it answers nothing');
});

test('one whose kind has a look of its own stands where it was placed while the replica cannot say where it walks (#10510)', () => {
  const Q = 2 ** 30, at = (deg: number) => [Math.cos(deg * Math.PI / 360) * Q, 0, Math.sin(deg * Math.PI / 360) * Q, 0].map(Math.round), looks = { 'yard:small': 'look:small' };
  const one = (x = 5_000_000, deg = 90, kind = 'yard:small@1220ab') => ({ id: 'a', kind, pos: [x, 40_000, -2_000_000], rot: at(deg), roam: { walk: Uint8Array.of(1), change: Uint8Array.of(2), since: 7_000_000 } });
  const refuses = [undefined, () => { throw Error('roam-malformed'); }, () => []] as (RoamAt | undefined)[];
  for (const [i, r] of refuses.entries()) {
    const m = new Moving(), rec = ifRead(one(), r, looks); assert.ok(rec.roam, `${i}`);
    m.know([rec], [], 10_000_000);
    const { a } = m.rows(r, all, 11_000_000)!, rows = Array.from({ length: a.rows.length / ROW }, (_, k) => [...a.rows.subarray(k * ROW, (k + 1) * ROW)].map(Math.round));
    assert.equal(a.from, 10_000_000); assert.equal(rows.length, (1_000_000 + AHEAD_US) / STEP_US + 1);
    for (const row of rows) { assert.deepEqual([row[0], row[1], row[2], row[5], row[6], row[7], row[8], row[9]], [5_000_000, 40_000, -2_000_000, 0, 0, 2, 0, 0]); assert.ok(Math.abs(row[3] - 1e6) < 5 && Math.abs(row[4]) < 5, `it faces as it was placed: ${row}`); }
    m.know([ifRead(one(), r, looks)], [], 11_000_000); assert.equal(m.rows(r, all, 11_000_000), undefined, 'the same said again');
    m.know([ifRead(one(6_000_000), r, looks)], [], 12_000_000); assert.equal(m.rows(r, all, 12_000_000)!.a.rows.at(-ROW), 6_000_000, 'moved by somebody: there');
    assert.deepEqual(rowsOver(r, [ifRead(one(), r, looks)], [{ at: 3_000_000, nodes: [ifRead(one(6_000_000), r, looks)], removed: [] }], 0, 5_000_000)!.a.rows.filter((_, k) => k % ROW === 0 && (k / ROW === 0 || k / ROW === 29 || k / ROW === 31)), Float64Array.of(5_000_000, 5_000_000, 6_000_000), 'and looking back, at every moment');
    assert.equal(ifRead(one(0, 0, 'yard:plain@1'), r, looks).roam, undefined, 'without a look: drawn as any other thing');
  }
  assert.deepEqual(ifRead(one(), roamAt, looks), one(), 'and as it walks where the replica can say it');
});

test('one whose kind has a look of its own and that has no walk, or none yet, stands where it was placed too (#10178)', () => {
  const looks = { 'yard:small': 'look:small' }, walks = new Map([[WALK, new Map([[2, 1]])]]), here = (row: ArrayLike<number>) => [row[0], row[1], row[2], row[5], row[7]];
  const one = (f: Map<number, unknown>, more: object = {}) => ifRead({ id: 'a', kind: 'yard:small@1220ab', slot: null, pos: [5_000_000, 40_000, -2_000_000], rot: [1, 0, 0, 0], ...roamOf(f, bytes), ...more } as { id: string; kind: string; slot: number | null; roam?: { walk: Uint8Array } }, roamAt, looks);
  const none = new Map<number, unknown>([[WALK, new Map()], [CHANGE, new Map([[8, 'souls:no-open-ground']])]]);
  for (const f of [none, new Map<number, unknown>()]) {
    const m = new Moving(); m.know([one(f)], [], 10_000_000);
    assert.deepEqual(here(m.rows(roamAt, all, 11_000_000)!.a.rows), [5_000_000, 40_000, -2_000_000, 0, 2]);
    // it is given a walk: from then on it goes, and what was read before stays
    m.know([one(walks)], [], 12_000_000); const { from, rows } = m.rows(roamAt, all, 13_000_000)!.a;
    assert.ok(from >= 12_000_000 && from <= 12_000_000 + STEP_US, `${from}`); assert.deepEqual([...rows.subarray(0, ROW)], Array.from(roamAt(bytes(walks.get(WALK)), new Uint8Array(), BigInt(from), BigInt(STEP_US), 1), Number));
    // and it is taken from it again
    m.know([one(f)], [], 20_000_000); assert.deepEqual(here(m.rows(roamAt, all, 20_000_000)!.a.rows), [5_000_000, 40_000, -2_000_000, 0, 2]);
    assert.equal(one(f, { slot: 0 }).roam, undefined, 'in a slot: as any other thing there');
    assert.equal(one(f, { kind: 'yard:plain@1' }).roam, undefined, 'without a look: as any other thing');
  }
  assert.ok(one(walks).roam && !('stands' in one(walks).roam!), 'with a walk it goes by that');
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

/** The replica's own limit: no more rows than this in one call. */
const limited: RoamAt = (w, c, from, step, count) => roamAt(w, c, from, step, Math.min(count, 4096));

test('a stretch longer than one call gives is read in pieces, each row at its time', () => {
  const m = new Moving(), hour = 3_600_000_000;
  m.know([node('a', walk(1))], [], 0);
  const { from, rows } = m.rows(limited, all, hour, 0, Infinity)!.a;
  assert.deepEqual([from, rows.length / ROW], [0, hour / STEP_US + 1]);
  for (const k of [0, 4095, 4096, 8192, hour / STEP_US]) assert.equal(rows[k * ROW], k * STEP_US);
});

test('a look back an hour after the last word of a thing reads the moments looked at, and none before them', () => {
  const hour = 3_600_000_000, from = hour, to = from + 60_000_000, changed = (at: number) => new Map([...walk(1), [CHANGE, new Map([[1, BigInt(at)]])]]);
  asked.length = 0;
  // said early in the bundle, the second just before the stretch and the third in it
  const changes = [{ at: 2_000_000, nodes: [node('a', changed(1_500_000)), node('c', walk(3))], removed: ['b'] }, { at: from - 1_000_000, nodes: [node('c', changed(from - 1_000_000))], removed: [] }, { at: from + 5_000_000, nodes: [node('a', changed(2_000_000))], removed: [] }];
  const out = rowsOver(limited, [node('a', walk(1)), node('b', walk(2))], changes, from, to)!;
  assert.deepEqual(Object.keys(out).filter((id) => !Number.isNaN(out[id].rows[0])).sort(), ['a', 'c'], 'one taken away before is not there');
  for (const id of ['a', 'c']) assert.deepEqual([out[id].from, out[id].rows.length / ROW], [from, 601], id);
  assert.ok(asked.every(([at]) => at >= from), 'nothing from before is asked for');
  assert.ok(asked.reduce((n, [, , count]) => n + count, 0) <= 4 * 601, 'and little is asked twice');
});

test('a walk the reading refuses leaves the others as they are', () => {
  const m = new Moving();
  m.know([node('bad', walk(1)), node('good', walk(2))], [], 0);
  let first = true;
  const picky: RoamAt = (...a) => { if (first) { first = false; throw Error('roam.malformed'); } return roamAt(...a); };
  assert.deepEqual(Object.keys(m.rows(picky, all, 1_000_000)!), ['good']);
  assert.equal(m.size, 1);
});
