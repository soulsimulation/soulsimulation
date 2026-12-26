// #10179: the rows of a thing the world moves, from the reader's worker (source/moving.ts) to where the page draws it.
import test from 'node:test';
import assert from 'node:assert/strict';
import { AHEAD_US, MOST, Moving, ROW, STEP_US, roamOf, type RoamAt } from './source/moving.ts';
import { MovedBodies, movedLook, onAFloor, seedOf, type Frame } from './moved-bodies.ts';
import { V2Bridge } from './bridge.ts';

const S = 1_000_000;
const encode = (v: unknown) => new TextEncoder().encode(JSON.stringify(v, (_, x) => (x instanceof Map ? [...x] : x)));
const flat: Frame = { p: [0, 0, 0], q: [1, 0, 0, 0] };
const look = { kind: 'yard:small', look: null, size_mm: [400, 250, 400] as [number, number, number] };

/** A made-up reading: along x at the walk's first byte in mm a second, facing +x; a change puts it at z = 1 m from then on. */
const asked: [number, number][] = [];
const roamAt: RoamAt = (walk, change, from, step, count) => {
  asked.push([Number(from), count]);
  const out: bigint[] = [];
  for (let i = 0; i < count; i++) {
    const t = Number(from) + i * Number(step), changed = change.length > 0 && t >= change[0] * S;
    out.push(...[Math.round((walk[0] * t) / 1000), 0, changed ? 1_000_000 : 0, 1_000_000, 0, walk[0] * 1000, Math.round((walk[0] * t) / 1000) % 1_000_000, changed ? 5 : 0, 0, changed ? 1_000_000 : 0].map(BigInt));
  }
  return out;
};
const all = { has: () => true };
const walk = Uint8Array.of(200);

test('a record says whether the world moves its thing', () => {
  const places = new Map<number, unknown>([[1, []], [2, 250]]);
  assert.deepEqual(roamOf(new Map(), encode), {});
  assert.deepEqual(roamOf(new Map([[112, new Map()]]), encode), {}, 'an emptied walk is none');
  assert.deepEqual(roamOf(new Map([[112, places]]), encode), { roam: { walk: encode(places) } });
  const change = new Map<number, unknown>([[1, 7n]]);
  const got = roamOf(new Map([[112, places], [113, change]]), (v) => (v === change ? Uint8Array.of(7) : encode(v)));
  assert.deepEqual(got, { roam: { walk: encode(places), change: Uint8Array.of(7), since: 7 } });
});

test('rows are read once, a little ahead, and at most half a minute of them at first', () => {
  const m = new Moving();
  m.know([{ id: 'a', roam: { walk } }]);
  const first = m.rows(roamAt, all, 100 * S)!.a;
  assert.equal(first.rows.length / ROW, MOST);
  assert.equal(first.from + (MOST - 1) * STEP_US, 100 * S + AHEAD_US);
  const next = m.rows(roamAt, all, 101 * S)!.a;
  assert.deepEqual([next.from, next.rows.length / ROW], [100 * S + AHEAD_US + STEP_US, 10], 'a second more');
  assert.equal(m.rows(roamAt, all, 101 * S), undefined, 'nothing new');
  assert.equal(m.rows(roamAt, { has: () => false }, 105 * S), undefined, 'not drawn: not read');
  m.know([], ['a']);
  assert.equal(m.size, 0);
});

test('a change is read from when it holds; what was before stays as it was', () => {
  const m = new Moving(), page = new MovedBodies(), of = () => ({ look, frame: flat });
  m.know([{ id: 'a', roam: { walk } }]);
  page.keep(m.rows(roamAt, all, 100 * S), of);
  m.know([{ id: 'a', roam: { walk, change: Uint8Array.of(101), since: 101 * S } }]);
  const again = m.rows(roamAt, all, 100.5 * S)!.a;
  assert.equal(again.from, 101 * S + STEP_US, 'read again from the change on');
  page.keep({ a: again }, of);
  const [b] = page.at(100_000);
  assert.equal(page.at(100_000).length, 1);
  assert.deepEqual([b.at(100_950).z, b.at(100_950).doing, b.at(100_950).sees], [0, 'walks', null]);
  assert.deepEqual([b.at(101_500).z, b.at(101_500).doing, b.at(101_500).sees], [1000, 'waits', 0]);
});

test('between two rows: straight, the shorter way round, and never through the start of a new way', () => {
  const rows = (...r: number[][]) => ({ a: { from: 0, rows: Float64Array.from(r.flat()) } });
  const page = new MovedBodies();
  const at = (deg: number) => [Math.sin((deg * Math.PI) / 180) * 1e6, Math.cos((deg * Math.PI) / 180) * 1e6];
  page.keep(rows([0, 0, 0, ...at(170), 200_000, 990_000, 0, 0, 0], [20_000, 2_000, 0, ...at(-170), 0, 0, 1, 0, 0]), () => ({ look, frame: flat }));
  const s = page.at(50)[0].at(50);
  assert.deepEqual([s.x, s.y, s.z, s.speed, s.went, s.doing], [10, 1, 0, 100, 990, 'walks']);
  assert.ok(Math.abs(Math.abs(s.heading) - 180_000) < 1e-6, `${s.heading}`);
  const past = page.at(50)[0].at(60_000);
  assert.deepEqual([past.x, past.went, past.doing], [20, 0, 'turns'], 'past the last row it is as at that row');
});

test('in the frame of what it is on, taken away when the picture is there, and begun anew after a gap', () => {
  const page = new MovedBodies(), half = Math.SQRT1_2;
  const row = (x: number) => [x, 0, 0, 0, 1_000_000, 0, 0, 2, 0, 0];
  const of = () => ({ look, frame: { p: [5_000_000, 100_000, 0], q: [half, 0, half, 0] } as Frame });
  page.keep({ a: { from: 0, rows: Float64Array.from([row(1_000_000), row(1_000_000)].flat()) } }, of);
  const s = page.at(50)[0].at(50);
  assert.deepEqual([s.x, s.y, s.z].map(Math.round), [5000, 100, -1000], 'a quarter turn about up');
  assert.equal(Math.round(s.heading), 90_000, 'what faced +z faces +x');
  page.keep({ a: { from: 50 * STEP_US, rows: Float64Array.from(row(0)) } }, of);
  assert.equal(page.at(50).length, 0, 'nothing is known of the time before the gap');
  page.remove(['a'], 6 * S);
  assert.equal(page.at(5_500).length, 1);
  assert.equal(page.at(6_000).length, 0);
});

test('whether it is on a floor of its own is as its newest rows came with, also when it is put elsewhere', () => {
  const nodes: Record<string, { kind: string; parent?: string | null }> = {
    world: { kind: 'souls:world@1' }, ground: { kind: 'souls:ground@1', parent: 'world' }, hall: { kind: 'yard:hall@2', parent: 'world' },
    storey: { kind: 'souls:floor@1', parent: 'hall' }, room: { kind: 'souls:room@1', parent: 'storey' }, floorboard: { kind: 'yard:floor-board@1', parent: 'ground' },
  };
  const on = (id: string | null) => onAFloor(id, (n) => nodes[n]);
  assert.deepEqual(['storey', 'room', 'ground', 'hall', 'floorboard', 'nowhere', null].map(on), [true, true, false, false, false, false, false]);
  const page = new MovedBodies(), row = [0, 0, 0, 0, 1_000_000, 0, 0, 2, 0, 0];
  const put = (from: number, parent: string) => page.keep({ a: { from, rows: Float64Array.from(row) } }, () => ({ look, frame: flat, floor: on(parent) }));
  put(0, 'room');
  assert.equal(page.at(50)[0].floor, true);
  put(STEP_US, 'ground');
  assert.equal(page.at(50)[0].floor, false);
});

test('one whose walk has just come is drawn at its first row until the picture is there; one taken away, until then', () => {
  const row = (x: number) => [x, 0, 0, 0, 1_000_000, 0, 0, 0, 0, 0], of = () => ({ look, frame: flat });
  const rows = { a: { from: 100 * S, rows: Float64Array.from([row(1_000_000), row(2_000_000)].flat()) } };
  const live = new MovedBodies(), past = new MovedBodies(Infinity);
  live.keep(rows, of); past.keep(rows, of);
  const x = (m: MovedBodies, t: number) => m.at(t).map((b) => b.at(t).x);
  assert.deepEqual([98_000, 99_950, 100_050].map((t) => x(live, t)), [[1000], [1000], [1500]]);
  assert.deepEqual(x(live, 96_000), [], 'not long before');
  assert.deepEqual([x(past, 98_000), x(past, 100_050)], [[], [1500]], 'a look back shows it from the moment it was there');
  // The world takes it away: said first, then the end of its rows.
  live.remove(['a'], 100 * S + 60_000);
  live.keep({ a: { from: 100 * S + STEP_US, rows: new Float64Array(ROW).fill(NaN) } }, of);
  assert.deepEqual([x(live, 100_050), x(live, 100_060)], [[1500], []]);
});

test('a kind says how it looks and how big it is; a body has its own number', () => {
  const entry = (o: object) => new TextEncoder().encode(JSON.stringify(o));
  assert.deepEqual(movedLook('yard:small@1220ab', entry({ geometry: { bounds_mm: [400, 250, 500] }, looks: { model: 'look:small_walker' } })),
    { kind: 'yard:small', look: 'look:small_walker', size_mm: [400, 250, 500] });
  assert.deepEqual(movedLook('yard:small', undefined).look, null);
  assert.equal(seedOf('a:1'), seedOf('a:1'));
  assert.notEqual(seedOf('a:1'), seedOf('a:2'));
});

/** A live page: the ground, a yard on it or a punt, one of them in it, 1 m from its middle, whose rows are read `ahead` s past each word. */
function live(on: string, extra: object = {}) {
  const T0 = 1_000_000 * S, bridge = new V2Bridge({ rulesVersion: 'test/1' }), turn = 2 ** 30;
  const node = (id: string, parent: string | null, pos: [number, number, number], more: object = {}) => ({ id, kind: 'yard:thing@1', parent, slot: null, pos, rot: [turn, 0, 0, 0] as [number, number, number, number], at: null, ...more });
  const rows = (s: number, count: number) => ({ 'a.1': { from: T0 + s * S, rows: Float64Array.from(Array(count).fill([1_000_000, 0, 0, 0, 1_000_000, 0, 0, 2, 0, 0]).flat()) } });
  const under = (pos: [number, number, number], more: object = {}) => node('y.1', 'w.0', pos, { kind: on, ...more });
  bridge.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, [0, 0, 0], { kind: 'souls:place@1' }), under([0, 0, 0], extra), node('a.1', 'y.1', [1_000_000, 0, 0], { roam: { walk } })], removed: [] } });
  const part = (from: number, to: number, more: object = {}) => bridge.receive({ t: 'part', p: { number: from, from: T0 + from * S, to: T0 + to * S, nodes: [], removed: [], samples: [], ...more } });
  /** How far east it is drawn at `s`, m, and whether the world's height is its own. */
  const at = (s: number) => { const b = bridge.movers.at(T0 / 1000 + s * 1000)[0]; return [Math.round(b.at(T0 / 1000 + s * 1000).x) / 1000, !!b.floor]; };
  return { T0, part, rows, under, at, node, there: (s: number) => bridge.movers.at(T0 / 1000 + s * 1000).length };
}

test('a yard that is moved has what walks in it with it from that moment on, though its rows were read before', () => {
  const { part, rows, under, at } = live('yard:plot@1');
  part(0, 0.5, { moved: rows(0, 36) });
  part(0.5, 1, { nodes: [under([20 * S, 0, 0])], moved: rows(3.6, 5) });
  part(1, 1.5, { moved: rows(4.1, 5) });
  assert.deepEqual([0.2, 0.9, 1, 1.2, 3, 4].map(at), [[1, false], [1, false], [21, false], [21, false], [21, false], [21, false]]);
});

test('what stands on a thing that sets out goes along with it, and is where that is put down', () => {
  const { T0, part, rows, under, at } = live('yard:punt@1');
  const way = (from: number, to: number) => ({ 'y.1': Array.from({ length: Math.round((to - from) * 10) + 1 }, (_, i) => from + i / 10).flatMap((s) => [T0 + s * S, (s - 0.7) * 2 * S, 0, 0]) });
  part(0, 0.5, { moved: rows(0, 36) });
  // under way from 0.7 s on, 2 m a second, and put down at 2 s
  part(0.5, 1, { nodes: [under([0, 0, 0], { course: Uint8Array.of(1) })], courses: way(0.7, 1), moved: rows(0.7, 34) });
  part(1, 1.5, { courses: way(1, 1.5), moved: rows(4.1, 5) });
  assert.deepEqual([0.5, 0.7, 0.8, 1, 1.45].map(at), [[1, true], [1, true], [1.2, true], [1.6, true], [2.5, true]]);
  part(1.5, 2, { nodes: [under([2.6 * S, 0, 0])], courses: way(1.5, 2), moved: rows(4.6, 5) });
  assert.deepEqual([1.45, 1.8, 2, 2.5].map(at), [[2.5, false], [3.2, false], [3.6, false], [3.6, false]]);
});

test('what it stands on is taken from the world under way: it is where it was drawn last until the picture is there', () => {
  const { T0, part, rows, under, at, there } = live('yard:punt@1');
  part(0, 0.5, { moved: rows(0, 36) });
  part(0.5, 1, { nodes: [under([0, 0, 0], { course: Uint8Array.of(1) })], courses: { 'y.1': Array.from({ length: 14 }, (_, i) => 0.7 + i / 10).flatMap((s) => [T0 + s * S, (s - 0.7) * 2 * S, 0, 0]) }, moved: rows(0.7, 34) });
  assert.deepEqual(at(1.45), [2.5, true]);
  part(1.5, 2, { removed: ['y.1', 'a.1'] });
  assert.deepEqual([1.5, 1.8, 1.95].map(at), [[2.5, true], [2.5, true], [2.5, true]]);
  assert.equal(there(2), 0);
});

test('put on another that was itself moved in the same moment, it is there from its own new rows on', () => {
  const { part, rows, at, node } = live('yard:plot@1'), other = (x: number) => node('y.2', 'w.0', [x, 0, 0]);
  part(0, 0.5, { nodes: [other(100 * S)], moved: rows(0, 36) });
  part(0.5, 1, { nodes: [other(103 * S), node('a.1', 'y.2', [1 * S, 0, 0], { roam: { walk } })], moved: rows(0.7, 34) });
  assert.deepEqual([0.6, 0.7, 0.9, 1, 2].map(at).map(([x]) => x), [1, 104, 104, 104, 104]);
});
