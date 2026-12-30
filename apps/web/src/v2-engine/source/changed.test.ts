// X1 (0.134): copied from v2/web/src/source/changed.test.ts, so the old page's stream reader needs nothing from v2/web.
// A part that changes a whole world's nodes is read from one snapshot, not one whole-state query per node (#3687:
// full Eden's first part changes about ten thousand nodes and the page never drew).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { BULK, everyNode, readChanged, WORLD_BATCH } from './changed.ts';

const world = (n: number) => new Map(Array.from({ length: n }, (_, i) => [`n${i}`, { id: `n${i}` }]));

function counted(live: Map<string, { id: string }>) {
  const calls = { one: 0, snapshot: 0 };
  const one = (id: string) => { calls.one++; const v = live.get(id); if (!v) throw new Error('gone'); return v; };
  const snapshot = () => { calls.snapshot++; return live; };
  return { calls, one, snapshot };
}

test('a part changing ten thousand nodes reads one snapshot and no node queries', () => {
  const live = world(10_000);
  const ids = [...live.keys(), 'gone1'];
  const { calls, one, snapshot } = counted(live);
  const r = readChanged(ids, (id) => id, one, snapshot, (v) => v.id);
  assert.deepEqual(calls, { one: 0, snapshot: 1 });
  assert.equal(r.nodes.length, 10_000);
  assert.deepEqual(r.removed, ['gone1']);
});

test('a small part queries each changed node and lists the ones no longer live as removed', () => {
  const live = world(5);
  const { calls, one, snapshot } = counted(live);
  const r = readChanged(['n1', 'n3', 'x'], (id) => id, one, snapshot, (v) => v.id);
  assert.deepEqual(calls, { one: 3, snapshot: 0 });
  assert.deepEqual(r, { nodes: ['n1', 'n3'], removed: ['x'] });
});

test('both paths give the same nodes and removals', () => {
  const live = world(BULK * 2);
  const ids = [...live.keys()].filter((_, i) => i % 2 === 0).concat(['a', 'b']);
  const big = readChanged(ids, (id) => id, counted(live).one, counted(live).snapshot, (v) => v.id);
  const small = { nodes: [] as string[], removed: [] as string[] };
  for (let i = 0; i < ids.length; i += BULK) {
    const r = readChanged(ids.slice(i, i + BULK), (id) => id, counted(live).one, counted(live).snapshot, (v) => v.id);
    small.nodes.push(...r.nodes); small.removed.push(...r.removed);
  }
  assert.ok(ids.length > BULK);
  assert.deepEqual(big, small);
});

test('#4684: a replica that reads several nodes at once is asked once, whatever the part, never for a snapshot', () => {
  const live = world(10_000);
  for (const ids of [['n1', 'n3', 'x'], [...live.keys()].slice(0, BULK * 4).concat(['x'])]) {
    const { calls, one, snapshot } = counted(live);
    let asked = 0;
    const many = (want: readonly string[]) => { asked++; return new Map(want.flatMap((id) => (live.has(id) ? [[id, live.get(id)!] as const] : []))); };
    const r = readChanged(ids, (id) => id, one, snapshot, (v) => v.id, many);
    assert.deepEqual({ ...calls, asked }, { one: 0, snapshot: 0, asked: 1 });
    assert.deepEqual(r, readChanged(ids, (id) => id, one, snapshot, (v) => v.id), 'the same nodes and removals as without it');
  }
  // a replica that cannot answer it (null) is read as before
  const { calls, one, snapshot } = counted(live);
  readChanged([...live.keys()], (id) => id, one, snapshot, (v) => v.id, () => null);
  assert.deepEqual(calls, { one: 0, snapshot: 1 });
});

test('#8120: a whole world is read a batch at a time, in id order, and never as one snapshot where the replica answers', () => {
  const N = WORLD_BATCH * 2 + 3, node = (n: number) => new Map<number, unknown>([[1, [new Uint8Array([0]), n]], [2, `k${n}`]]);
  const asked: number[] = [];
  const query = (which: number, arg: unknown) => which === 5
    ? [...Array(N).keys(), N].reverse().map((n) => [[new Uint8Array([0]), n], 1]) // N was removed: listed as changed, not there
    : (asked.push((arg as unknown[]).length), (arg as [Uint8Array, number][]).filter(([, n]) => n < N).map(([, n]) => node(n)));
  const all = everyNode(query, () => { throw new Error('a snapshot was taken'); }, (v) => v.get(2));
  assert.deepEqual(all, [...Array(N).keys()].map((n) => `k${n}`));
  assert.ok(Math.max(...asked) <= WORLD_BATCH);
});
test('#8120: an older replica, which refuses the queries, is read by its snapshot', () => {
  assert.deepEqual(everyNode(() => { throw new Error('unknown query'); }, () => [new Map([[2, 'a']]), new Map([[2, 'b']])], (v) => v.get(2)), ['a', 'b']);
});
