// What an edit of this page's own creator changed, drawn before its part (early-rows.ts). The world, its parts and the
// file beside the pointer are made up here; the page is what its messages leave drawn.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AGAIN, asQueried, EarlyRows, earlyIn, HELD_MS, readTold, type Change, type Told } from './early-rows.ts';
import type { NodeRec } from './source.ts';

type Row = Map<number, unknown>;
const row = (x: number, parent: string | null = 'land'): Row => new Map<number, unknown>([[1, 'thing@1'], [2, parent], [6, x]]);
const rec = (id: string, r: Row): NodeRec => ({ id, kind: r.get(1), parent: r.get(2) ?? null, slot: null, pos: [r.get(6), 0, 0], rot: [1 << 30, 0, 0, 0], at: null }) as NodeRec;

/** A page on the stream: `parts` as played, `sees` as drawn, `moves` every place a thing was drawn at, in order. */
class Page {
  parts = new Map<string, Row>([['land', new Map<number, unknown>([[1, 'land@1'], [6, 0]])]]);
  sees = new Map<string, number>([['land', 0]]);
  moves: [string, number | null][] = [];
  file: Told | null = null;
  reads = 0;
  gen = 'g1'; next = 10; version = 100;
  rows = new EarlyRows({
    read: async () => { this.reads++; return this.file; },
    here: () => ({ generation: this.gen, next: this.next, version: this.version }),
    record: (id, r) => (String(r.get(1)).startsWith('body') ? null : rec(id, r)),
    drawn: (id) => this.parts.has(id),
    stands: (ids) => ({ nodes: ids.filter((i) => this.parts.has(i)).map((i) => rec(i, this.parts.get(i)!)), removed: ids.filter((i) => !this.parts.has(i)) }),
    post: (e) => this.draw(e),
  });
  draw(c: Change | undefined) {
    for (const id of c?.removed ?? []) if (this.sees.delete(id)) this.moves.push([id, null]);
    for (const n of c?.nodes ?? []) if (this.sees.get(n.id) !== n.pos[0]) { this.sees.set(n.id, n.pos[0]); this.moves.push([n.id, n.pos[0]]); }
  }
  tell(rows: [string, Row | null][], version: number, part = this.next, generation = this.gen) { this.file = { generation, part, version, rows }; return this.rows.told(version - 1); }
  play(rows: [string, Row | null][], version: number) {
    for (const [id, r] of rows) if (r) this.parts.set(id, r); else this.parts.delete(id);
    const n = this.next++; this.version = version;
    const said = { nodes: rows.flatMap(([id, r]) => (r ? [rec(id, r)] : [])), removed: rows.flatMap(([id, r]) => (r ? [] : [id])) };
    const over = this.rows.after(n, new Set(rows.map(([id]) => id)));
    // as those who draw do: what the part says, then what is over it, before the next picture
    const at = new Map<string, number | null>([...said.nodes.map((x) => [x.id, x.pos[0]] as [string, number]), ...said.removed.map((x) => [x, null] as [string, null])]);
    for (const x of over?.nodes ?? []) at.set(x.id, x.pos[0]);
    for (const x of over?.removed ?? []) at.set(x, null);
    this.draw({ nodes: [...at].filter(([, x]) => x !== null).map(([id, x]) => rec(id, row(x!))), removed: [...at].filter(([, x]) => x === null).map(([id]) => id) });
  }
}

test('an edit is drawn before its part, and the part that holds it moves nothing', async () => {
  const p = new Page();
  await p.tell([['a', row(5)]], 101);
  assert.equal(p.sees.get('a'), 5); assert.equal(p.reads, 1);
  p.play([['a', row(5)]], 101);
  assert.deepEqual(p.moves, [['a', 5]]);
});

test('a part from before the edit does not put the thing back meanwhile', async () => {
  const p = new Page(); p.parts.set('a', row(1)); p.sees.set('a', 1);
  await p.tell([['a', row(5)]], 102, 11);
  p.play([['a', row(2)]], 101); // part 10: somebody moved it just before
  assert.equal(p.sees.get('a'), 5);
  p.play([['a', row(5)]], 102);
  assert.deepEqual(p.moves, [['a', 5]]);
});

test('where the part says something else the part wins', async () => {
  const p = new Page();
  await p.tell([['a', row(5)]], 101);
  const settled: string[][] = [], draw = p.draw.bind(p), after = p.rows.after.bind(p.rows);
  p.rows.after = (n, said) => { const c = after(n, said); if (c?.settled) settled.push(c.settled); return c; }; p.draw = (c) => { if (c?.settled) settled.push(c.settled); draw(c); };
  p.play([['a', row(6)]], 102);
  assert.equal(p.sees.get('a'), 6);
  assert.deepEqual(settled, [['a']], 'and it is named, so that it goes there without a jump');
});

test('undone right after: the newer file has nothing of it, and so has the page; without that file the part puts it back', async () => {
  const p = new Page(); p.parts.set('b', row(1)); p.sees.set('b', 1);
  await p.tell([['a', row(5)], ['b', null]], 101);
  assert.equal(p.sees.has('b'), false);
  await p.tell([], 102);
  assert.deepEqual([p.sees.get('a'), p.sees.get('b')], [undefined, 1]);
  const q = new Page(); q.parts.set('b', row(1)); q.sees.set('b', 1);
  await q.tell([['a', row(5)], ['b', row(9)]], 101);
  q.play([], 102);
  assert.deepEqual([q.sees.get('a'), q.sees.get('b')], [undefined, 1]);
});

test('two edits within one half second: the second file holds both, and neither thing moves twice', async () => {
  const p = new Page();
  await p.tell([['a', row(5)]], 101);
  await p.tell([['a', row(5)], ['b', row(7)]], 102);
  p.play([['a', row(5)], ['b', row(7)]], 102);
  assert.deepEqual(p.moves, [['a', 5], ['b', 7]]);
});

test('two edits on both sides of a cut whose part the page has not played: each stays drawn until its own part', async () => {
  const p = new Page();
  for (const [id, x] of [['m', 1], ['r', 3]] as const) { p.parts.set(id, row(x)); p.sees.set(id, x); }
  await p.tell([['a', row(5)], ['m', row(2)], ['r', null]], 101); // placed, moved, taken away: part 10 will hold them
  await p.tell([['b', row(7)], ['on-a', row(6, 'a')]], 102, 11); // the world has cut part 10; its next file says nothing of them
  p.play([['a', row(5)], ['m', row(2)], ['r', null]], 101);
  p.play([['b', row(7)], ['on-a', row(6, 'a')]], 102);
  assert.deepEqual(p.moves, [['r', null], ['a', 5], ['m', 2], ['b', 7], ['on-a', 6]]);
});

test('one thing moved on both sides of the cut goes on from the later place, whichever part comes; taken back in the later file it is as the earlier has it', async () => {
  const p = new Page(); p.parts.set('a', row(1)); p.sees.set('a', 1);
  await p.tell([['a', row(5)]], 101);
  await p.tell([['a', row(8)]], 102, 11);
  await p.tell([], 103, 11);
  await p.tell([['a', row(9)]], 104, 11);
  p.play([['a', row(5)]], 101); p.play([['a', row(9)]], 104);
  assert.deepEqual(p.moves, [['a', 5], ['a', 8], ['a', 5], ['a', 9]]);
});

test('each part\'s rows have 3 s of their own, and what stands on a thing that is given up goes with it', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const p = new Page();
  await p.tell([['a', row(5)]], 101); t.mock.timers.tick(2000);
  await p.tell([['b', row(7)], ['on-a', row(6, 'a')]], 102, 11); t.mock.timers.tick(HELD_MS - 2001);
  assert.deepEqual([...p.sees.keys()], ['land', 'a', 'b', 'on-a']);
  t.mock.timers.tick(1); assert.deepEqual([...p.sees.keys()], ['land', 'b']);
  t.mock.timers.tick(2000); assert.deepEqual([...p.sees.keys()], ['land']);
});

test('told of both before the file holds the second: the page reads on until it does', async () => {
  const p = new Page();
  p.file = { generation: 'g1', part: 10, version: 101, rows: [['a', row(5)]] };
  const first = p.rows.told(100), second = p.rows.told(101);
  setTimeout(() => { p.file = { generation: 'g1', part: 10, version: 102, rows: [['a', row(5)], ['b', row(7)]] }; }, 30);
  await Promise.all([first, second]);
  assert.deepEqual([p.sees.get('a'), p.sees.get('b')], [5, 7]);
});

test('two creators at the same time: the file has both edits, and the last of the two on one thing stands', async () => {
  const p = new Page(), q = new Page();
  await p.tell([['a', row(5)]], 101);
  // the other's page is told of its own edit; the file is the open part's, so it holds the first one's too
  await q.tell([['a', row(8)], ['c', row(3)]], 102);
  assert.deepEqual([q.sees.get('a'), q.sees.get('c')], [8, 3]);
  for (const x of [p, q]) x.play([['a', row(8)], ['c', row(3)]], 102);
  assert.deepEqual([...p.sees], [...q.sees]);
  assert.deepEqual(q.moves, [['a', 8], ['c', 3]]);
});

test('no part confirms it: all of it is as the parts have it again after HELD_MS', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const p = new Page(); p.parts.set('b', row(1)); p.sees.set('b', 1);
  await p.tell([['a', row(5)], ['b', row(9)]], 101, 12);
  p.play([], 100); // the world goes on, without it
  t.mock.timers.tick(HELD_MS - 1); assert.equal(p.sees.get('a'), 5);
  t.mock.timers.tick(1);
  assert.deepEqual([p.sees.get('a'), p.sees.get('b')], [undefined, 1]);
});

test('a file of another generation, of a part already played, or far ahead of this page is not drawn', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  for (const [part, gen] of [[10, 'g0'], [9, 'g1'], [40, 'g1']] as const) {
    const p = new Page(); void p.tell([['a', row(5)]], 101, part, gen);
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); t.mock.timers.tick(200); }
    assert.equal(p.sees.has('a'), false, `${part} ${gen}`);
  }
});

test('the world begins a new generation: its first part is the one that holds the edit', async () => {
  const p = new Page();
  await p.tell([['a', row(5)], ['b', row(6)]], 101);
  p.gen = 'g2'; p.next = 0;
  p.play([['a', row(5)]], 101);
  assert.deepEqual([p.sees.get('a'), p.sees.get('b')], [5, undefined]);
});

test('a world that writes no such file is asked a few times and no more', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const p = new Page(); const done = p.rows.told(100);
  for (let i = 0; i < 20; i++) { await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); t.mock.timers.tick(200); }
  await done;
  assert.equal(p.reads, AGAIN.length + 1); assert.deepEqual(p.moves, []);
});

test('a body, and what stands in a frame the page does not draw, wait for the part', async () => {
  const p = new Page();
  await p.tell([['soul', new Map<number, unknown>([[1, 'body@1'], [2, 'land'], [6, 1]])], ['x', row(1, 'far')], ['y', row(1, 'x')], ['a', row(2)], ['on-a', row(3, 'a')]], 101);
  assert.deepEqual([...p.sees.keys()], ['land', 'a', 'on-a']);
});

test('the file as the world writes it, and a row as the replica answers it', () => {
  const id: [Uint8Array, number] = [new Uint8Array(16).fill(1), 7], gen = new Uint8Array(32).fill(0xab);
  const file = new Map<number, unknown>([[1, 1], [2, gen], [3, 12], [4, new Map<number, unknown>([[1, 101], [2, [[id, row(5)], [id]]]])]]);
  const t = readTold(file, (i) => `${i[1]}`)!;
  assert.deepEqual([t.generation, t.part, t.version, t.rows.map(([i, r]) => [i, !!r])], ['ab'.repeat(32), 12, 101, [['7', true], ['7', false]]]);
  assert.equal(readTold(new Map([[1, 2]]), String), null); // one this page cannot read
  assert.deepEqual([...asQueried(id, row(5)).keys()], [1, 2, 3, 7]);
});

test('those who draw find it by itself, over a part and over a whole copy', () => {
  const e: Change = { nodes: [], removed: ['a'] };
  assert.equal(earlyIn({ t: 'early', e } as never), e); assert.equal(earlyIn({ t: 'part', p: { early: e } } as never), e);
  assert.equal(earlyIn({ t: 'snapshot', s: { early: e } } as never), e); assert.equal(earlyIn({ t: 'pointer' }), undefined);
});
