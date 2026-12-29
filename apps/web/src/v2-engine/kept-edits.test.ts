// #8862: the creator's own edits the world still keeps for undo, read from its answer, put into God Mode's public list in
// their place and named by an undo and a redo.
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { closedWords, emptyWords, keptWords, lineKey, readKept, toldWords, turnedBy, turnedNote, undoOf, whoWords, withKept, type KeptEdit } from './kept-edits.ts';
import type { Edit } from './edit-log.ts';
import type { BuildNode } from './creator-build.ts';

const scope = new Uint8Array(16).fill(0x1a), S = '1a'.repeat(16), ME = `${'c0'.repeat(16)}-1`, OTHER = `${'c1'.repeat(16)}-1`;
const id = (n: number) => [scope, n];
const thing = (did: number, n: number, kind: string, parent?: [number, string], closed = false) => new Map<number, unknown>([
  [1, did], [2, id(n)], [3, kind], ...(parent ? [[4, id(parent[0])], [5, parent[1]]] as [number, unknown][] : []), ...(closed ? [[6, 1]] as [number, unknown][] : [])]);
const edit = (first: number, at: number, state: number, things: unknown[], rest: [number, unknown][] = []) => new Map<number, unknown>([[1, first], [2, at], [3, state], [5, things], [9, [new Uint8Array(16).fill(0xc0), 1]], ...rest]);
const CHEST: [number, string] = [4, 'eden:chest'];

test('an answer\'s edits read as the world wrote them; one of a later world is left out, never the whole list', () => {
  const [a, b, ...rest] = readKept([
    edit(90, 1_000, 1, [thing(1, 7, 'eden:coffee_mug', CHEST, true)], [[4, 2_000], [6, 3], [10, [new Uint8Array(16).fill(0xc1), 1]]]),
    edit(80, 900, 0, [thing(3, 1, 'souls:place')]), edit(70, 800, 9, []), 'no edit']);
  assert.deepEqual(a, { first: 90, at: 1_000, state: 'undone', turned: 2_000, by: ME, turnedBy: OTHER, more: 3, things: [{ did: 'placed', node: `${S}.7`, kind: 'eden:coffee_mug', parent: `${S}.4`, parentKind: 'eden:chest', closed: true }] });
  assert.deepEqual([b!.state, b!.turned, b!.more, b!.things[0]!.parent, b!.things[0]!.closed], ['made', null, 0, null, false]);
  assert.deepEqual([rest, readKept(undefined)], [[], []]);
});

test('a thing the page\'s stream does not hold is named by its kind, one it holds as the stream shows it', () => {
  const nodes = new Map<string, BuildNode>([[`${S}.3`, { id: `${S}.3`, kind: 'souls:place', parent: `${S}.1`, placeName: 'the pond' }]]);
  const words = (things: unknown[], more = 0) => keptWords(readKept([edit(1, 1, 0, things, more ? [[6, more]] : [])])[0]!, nodes);
  assert.equal(words([thing(1, 7, 'eden:coffee_mug', CHEST, true)]), 'placed the coffee mug in the chest');
  assert.equal(words([thing(2, 7, 'eden:coffee_mug', CHEST, true)]), 'moved the coffee mug to the chest');
  assert.equal(words([thing(4, 7, 'eden:coffee_mug', CHEST, true)]), 'removed the coffee mug from the chest');
  assert.equal(words([thing(1, 8, 'eden:park_bench', [3, 'souls:place'])]), 'placed the park bench in the pond');
  assert.equal(words([thing(1, 8, 'eden:wall', [2, 'eden:ground']), thing(1, 9, 'eden:wall', [2, 'eden:ground']), thing(3, 3, 'souls:place')]),
    'placed the wall (2) on the ground; changed the pond');
  const five = ['a', 'b', 'c', 'd', 'e'].map((k, n) => thing(1, 10 + n, `eden:${k}`, [2, 'eden:ground']));
  assert.equal(words(five, 4), 'placed the a, the b, the c and 6 more on the ground');
});

const kept = (first: number, at: number, state: KeptEdit['state'], turned: number | null, closed: boolean, by = ME, turnedBy = turned === null ? null : ME): KeptEdit =>
  ({ first, at, state, turned, by, turnedBy, more: 0, things: [{ did: 'placed', node: `${S}.7`, kind: 'eden:coffee_mug', parent: `${S}.4`, parentKind: 'eden:chest', closed }] });

test('the list holds each edit once, in order: hidden ones by their time, public ones by name, an earlier page\'s in its turn', () => {
  const pub = (at: number, creator: string, kind: Edit['rows'][number]['kind']): Edit => ({ at, creator, rows: [{ kind, node: `${S}.2` }] });
  const list = [pub(500, ME, 'souls:undone'), pub(400, OTHER, 'souls:placed'), pub(300, ME, 'souls:placed')];
  const own = [kept(50, 350, 'undone', 500, false), kept(40, 450, 'redone', 480, true), kept(30, 400, 'made', null, true), kept(20, 300, 'made', null, false), kept(10, 100, 'made', null, true)];
  const shown = withKept(list, own, null).map((e) => [e.at, e.creator === ME, e.told ? toldWords(e.told, null) : null]);
  const placed = 'laced the coffee mug in the chest';
  assert.deepEqual(shown, [
    [500, true, `Undid: p${placed}`], [480, true, `Redid: p${placed}`], [450, true, `P${placed}`],
    [400, true, `P${placed}`], [400, false, null], [350, true, `P${placed}`], [300, true, `P${placed}`], [100, true, `P${placed}`],
  ]);
  assert.deepEqual(withKept(list, own, 300).map((e) => e.at), [500, 480, 450, 400, 400, 350, 300], 'the one of 100 waits for the earlier page');
  assert.deepEqual(withKept(list, [], null), list, 'a world that keeps nothing (a restart) leaves the public list');
});

test('#8881: two edits by one creator in one tick are a line each, newest first, whether the public list has them or not', () => {
  const pub = (at: number, kind: Edit['rows'][number]['kind']): Edit => ({ at, creator: ME, rows: [{ kind, node: `${S}.2` }, { kind, node: `${S}.3` }] });
  const thing = (k: KeptEdit, kind: string): KeptEdit => ({ ...k, things: [{ ...k.things[0]!, kind }] });
  const shown = (edits: Edit[], own: KeptEdit[]) => {
    const lines = withKept(edits, own, null);
    assert.equal(new Set(lines.map(lineKey)).size, lines.length, 'no two lines share a key');
    return lines.map((e) => [e.at, toldWords(e.told!, null)]);
  };
  const mug = 'laced the coffee mug in the chest', bowl = 'laced the bowl in the chest';
  // both as made: the one of the higher number is the newer
  const made = [thing(kept(12, 300, 'made', null, true), 'eden:bowl'), kept(11, 300, 'made', null, true)];
  for (const list of [[], [pub(300, 'souls:placed')]]) assert.deepEqual(shown(list, made), [[300, `P${bowl}`], [300, `P${mug}`]]);
  // both undone in one later tick, the newest (the bowl) first: the world tells the mug first, the next to redo
  const undone = [kept(22, 300, 'undone', 400, true), thing(kept(21, 300, 'undone', 400, true), 'eden:bowl')];
  for (const list of [[], [pub(400, 'souls:undone'), pub(300, 'souls:placed')]]) {
    assert.deepEqual(shown(list, undone), [[400, `Undid: p${mug}`], [400, `Undid: p${bowl}`], [300, `P${bowl}`], [300, `P${mug}`]]);
  }
  // the mug redone, the bowl not
  assert.deepEqual(shown([], [undone[1]!, kept(31, 300, 'redone', 500, true)]), [[500, `Redid: p${mug}`], [400, `Undid: p${bowl}`], [300, `P${bowl}`], [300, `P${mug}`]]);
  // an edit undone in the tick it was made in
  assert.deepEqual(shown([], [kept(12, 300, 'undone', 300, true)]), [[300, `Undid: p${mug}`], [300, `P${mug}`]]);
});

test('after a hand-over each edit shows once, as its maker\'s: the creator before\'s are never yours, an undo is of who undid it', () => {
  const pub = (at: number, creator: string, kind: Edit['rows'][number]['kind']): Edit => ({ at, creator, rows: [{ kind, node: `${S}.2` }] });
  const list = [pub(500, ME, 'souls:undone'), pub(300, OTHER, 'souls:placed')];
  const own = [kept(50, 300, 'undone', 500, false, OTHER, ME), kept(40, 200, 'made', null, true, OTHER)];
  assert.deepEqual(withKept(list, own, null).map((e) => [e.at, e.creator, e.told!.as]), [[500, ME, 'undone'], [300, OTHER, 'made'], [200, OTHER, 'made']]);
});

test('an undo is named by its receipt\'s own entries alone: another turned by the creator\'s agent meanwhile is never named for it', () => {
  // B undone (61), A undone (71, 72), then A redone (81) by the agent before this undo of A is named: B is not what it took back.
  const b = kept(61, 2, 'undone', 6, false), a = kept(81, 1, 'redone', 8, true);
  assert.equal(turnedBy([a, b], 'undo', [71, 72]), null);
  assert.equal(turnedBy([a, b], 'redo', [81, 82])!.at, 1);
  // The other way: B redone (61), A redone (71), A undone again (81).
  assert.equal(turnedBy([kept(81, 1, 'undone', 8, true), kept(61, 2, 'redone', 6, false)], 'redo', [71]), null);
  assert.equal(turnedBy([a, b], 'undo', [61])!.at, 2);
  assert.equal(turnedBy([a, b], 'undo', []), null, 'a world before this lists none: the general words');
  const own = [kept(90, 1, 'undone', 9, false), kept(70, 2, 'undone', 7, true), kept(60, 3, 'redone', 6, false)];
  assert.equal(turnedNote(own[1]!, 'undo', null), 'Undid: placed the coffee mug in the chest (inside a closed container).');
  assert.equal(turnedNote(own[2]!, 'redo', null), 'Redid: placed the coffee mug in the chest.');
});

test('a world that does not tell its kept edits: the list never claims to show every edit, and says Undo may take back another', () => {
  for (const words of [emptyWords(false), closedWords(false)]) {
    assert.match(words, /closed container/);
    assert.match(words, /Undo may take back one/);
  }
  assert.doesNotMatch(emptyWords(true), /not those/);
  assert.match(closedWords(true), /listed only to you/);
});

test('an operator of the site is named as one, by an id no creator has, and its edits that stand can be undone one by one', () => {
  const at = (counter: number) => `${'c0'.repeat(16)}-${counter}`, operator = at(2 ** 45 + 1);
  assert.deepEqual([ME, operator, at(2 ** 45 + 2 ** 44 - 1), OTHER, at(2 ** 45 - 1), at(2 ** 44 + 5), at(2 ** 45 + 2 ** 44), 'x', ''].map((c) => whoWords(c, ME)),
    ['You', 'An operator of this site', 'An operator of this site', ...Array(6).fill('Another creator')]);
  // Such an id is read as any other: from the world's own answer, and in the public list beside the creator's.
  const [read] = readKept([edit(90, 700, 1, [thing(1, 7, 'eden:coffee_mug', CHEST)], [[4, 800], [9, [new Uint8Array(16).fill(0xc0), 2 ** 45 + 1]], [10, [new Uint8Array(16).fill(0xc0), 1]]])]);
  assert.deepEqual([read!.by, read!.turnedBy], [operator, ME]);
  const own = [read!, kept(60, 600, 'redone', 650, false, operator, ME), kept(50, 500, 'made', null, false, operator), kept(40, 400, 'made', null, false)];
  const lines = withKept([{ at: 500, creator: operator, rows: [{ kind: 'souls:placed', node: `${S}.7` }] }, { at: 300, creator: operator, rows: [] }], own, null);
  assert.deepEqual(lines.map((l) => [l.at, whoWords(l.creator, ME), undoOf(l)]), [
    [800, 'You', null], [700, 'An operator of this site', null], [650, 'You', null], [600, 'An operator of this site', 60],
    [500, 'An operator of this site', 50], [400, 'You', null], [300, 'An operator of this site', null]]);
});
