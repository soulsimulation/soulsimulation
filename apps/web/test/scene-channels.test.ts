// #10946: a scene stays the same scene while people join, leave and part; the order holds still; an end is counted back.
import test from 'node:test';
import assert from 'node:assert/strict';
import { BACK_AFTER_MS, Channels, groupScenes, SceneBook, SCENE_GRACE, SCENE_KEPT, type SceneGroup, type SceneRow } from '../src/scene-channels.ts';
import { candidates } from '../src/WorldDirector.ts';
import { RING_FRESH_MS } from '../src/touch/soul-swipe.ts';

const group = (members: string[], key = `soul:${members[0]}`, rank: 0 | 1 | 2 = members.length > 1 ? 0 : 1, label = 'x'): SceneGroup => ({ key, members, lead: members[0]!, rank, choice: { label } as never });
const read = (members: readonly string[]) => ({ facts: { people: members.map((id) => ({ id, name: id })) }, name: { name: members.join('+'), detail: '', by: [], sig: members.length > 1 ? 'several' : 'one' } });
const at = () => [0, 0, 0];
const book = () => { const b = new SceneBook(); return { b, go: (now: number, groups: SceneGroup[], stay: string | null = null) => b.update(groups, now, at, read, stay) }; };
/** `n` updates half a second apart. */
const hold = (f: (t: number) => void, from: number, seconds: number) => { for (let t = from; t <= from + seconds; t += .5) f(t); };

test('a third joins the supper, one of the first leaves: the same scene', () => {
  const { go } = book(); let id = '';
  hold((t) => { id = go(t, [group(['bo', 'cass'], 'group:bo')])[0]!.id; }, 0, 10);
  assert.equal(go(11, [group(['cass', 'mira', 'bo'], 'conversation:t9')])[0]!.id, id, 'joined, under another key of the director\'s');
  const s = go(12, [group(['mira', 'cass'], 'group:mira')]); assert.equal(s.length, 1); assert.equal(s[0]!.id, id, 'left');
});
test('four split in two: the watched scene is the one with more of its first people', () => {
  const { go } = book(), first = go(0, [group(['a', 'b', 'c'])])[0]!.id;
  hold((t) => go(t, [group(['a', 'b', 'c', 'd', 'e'])]), .5, 8);
  // (the other half has the director's old key and more of the last people)
  const s = go(9, [group(['c', 'd', 'e'], 'soul:a'), group(['a', 'b'], 'group:a')], first);
  assert.deepEqual(s.find((x) => x.id === first)?.members, ['a', 'b']); assert.equal(s.length, 2);
});
test('two scenes never swap identity, however the director orders or names them', () => {
  const { go } = book(), ids = new Map<string, string>();
  for (let t = 0; t < 30; t++) {
    const g = [group(['a', 'b'], t % 2 ? 'group:a' : 'conversation:1'), group(['c', 'd'], t % 3 ? 'group:c' : 'pair:x')];
    for (const s of go(t, t % 2 ? g : g.reverse())) { const k = [...s.members].sort().join(''); assert.equal(s.id, ids.get(k) ?? s.id); ids.set(k, s.id); }
  }
  assert.equal(new Set(ids.values()).size, 2);
});
test('a moment missing is no end; longer is; one alone is not the pair that parted', () => {
  const { go } = book(), id = go(0, [group(['a', 'b'])])[0]!.id;
  assert.equal(go(SCENE_GRACE - 1, [])[0]?.id, id); assert.equal(go(SCENE_GRACE + 1, []).length, 0);
  assert.equal(go(SCENE_GRACE + 3, [group(['a', 'b'])])[0]!.id, id, 'the same again soon after: the same scene');
  const parted = go(SCENE_GRACE + 4, [group(['a'], 'soul:a', 2), group(['b'], 'soul:b', 2)]);
  assert.deepEqual(parted.map((s) => s.id), [id], 'while it may still go on, nobody stands in the list twice');
  assert.deepEqual(go(2 * SCENE_GRACE + 5, [group(['a'], 'soul:a', 2), group(['b'], 'soul:b', 2)]).map((s) => s.members.join()), ['a', 'b']);
});
test('a high five in passing does not end the scene of one alone', () => {
  const { go } = book(), id = go(0, [group(['a']), group(['b'])]).find((s) => s.members[0] === 'a')!.id;
  hold((t) => go(t, [group(['a', 'b'], 'pair:high-five')], id), .5, 2);
  hold((t) => assert.ok(go(t, [group(['a'], 'soul:a', 2), group(['b'], 'soul:b', 2)], id).some((s) => s.id === id && s.members.join() === 'a')), 3, 10);
});
test('a name changes once the new facts have held for a moment, and at once when it names somebody who left', () => {
  const b = new SceneBook(), told = (name: string, sig: string, by: string[] = []) => () => ({ facts: { people: [{ id: 'a', name: 'a' }] }, name: { name, detail: '', by, sig } });
  b.update([group(['a', 'b'])], 0, at, told('a and b talking', 'talk', ['a', 'b']));
  assert.equal(b.update([group(['a', 'b'])], 1, at, told('Dance', 'dance'))[0]!.name.name, 'a and b talking');
  assert.equal(b.update([group(['a', 'b'])], 1.5, at, told('a and b talking', 'talk', ['a', 'b']))[0]!.name.name, 'a and b talking');
  b.update([group(['a', 'b'])], 2, at, told('Dance', 'dance')); assert.equal(b.update([group(['a', 'b'])], 4.1, at, told('Dance', 'dance'))[0]!.name.name, 'Dance');
});
test('the director\'s own grouping: a talk is one scene, whoever does something near another belongs to them, the idle stand alone', () => {
  const body = (id: string, x: number, activity = 'idle') => ({ id, p: [x, 0, 0], activity });
  const bodies = [body('a', 0, 'sit'), body('b', 1.5, 'sit'), body('p', 40, 'paint'), body('q', 41, 'paint'), body('i', 80), body('j', 81)];
  const speaking = new Map([['a', { thread: 't', at: 9 }], ['b', { thread: 't', at: 8 }]]);
  const g = groupScenes(candidates({ bodies, speaking, now: 10, landmarks: [] }), bodies), sets = g.map((x) => [...x.members].sort().join(''));
  assert.ok(sets.includes('ab')); assert.ok(sets.includes('pq'), sets.join()); assert.ok(sets.includes('i') && sets.includes('j'), sets.join());
  assert.equal(sets.join('').length, 6, 'every Soul in one scene'); assert.deepEqual(g.filter((x) => x.rank === 2).map((x) => x.lead).sort(), ['i', 'j']);
});

const row = (id: string, more: Partial<SceneRow> = {}): SceneRow => ({ id, name: `scene ${id}`, detail: '', mine: false, idle: false, ended: false, ...more });
const line = (ids: string[], lit: string | null = ids[0] ?? null) => { let now = 1000; const c = new Channels(() => now), live = { ids }; const hear = () => c.hear(live.ids.map((i) => row(i)), lit); c.subscribe(() => {}); hear();
  return { c, live, hear, wait: (ms: number) => { for (let t = 0; t < ms; t += 250) { now += 250; hear(); } }, on: () => c.read().on?.id ?? null, order: () => c.read().rows.map((r) => r.id).join('') }; };
test('right goes on from the scene in the picture and stays; it goes round; automatic is a way back', () => {
  const l = line(['a', 'b', 'c'], 'b'); assert.equal(l.on(), null); assert.equal(l.c.read().count, 3);
  l.c.step(1); assert.equal(l.on(), 'c'); assert.equal(l.c.read().at, 3); l.wait(120_000); assert.equal(l.on(), 'c', 'and nothing takes it away');
  l.c.step(1); assert.equal(l.on(), 'a'); l.c.step(-1); assert.equal(l.on(), 'c'); l.c.automatic(); assert.equal(l.on(), null); assert.equal(l.c.read().lit, 'b');
});
test('the order holds from the first press until a while after the last; what is new joins at the end', () => {
  const l = line(['a', 'b', 'c']); l.c.step(1); l.live.ids = ['n', 'c', 'b', 'a']; l.wait(RING_FRESH_MS - 500); assert.equal(l.order(), 'abcn');
  l.c.step(1); assert.equal(l.on(), 'c'); l.wait(RING_FRESH_MS + 500); assert.equal(l.order(), 'ncba');
});
test('it ends: 8 s back to automatic; begun again meanwhile, one stays; an arrow goes on from its place', () => {
  const l = line(['a', 'b', 'c', 'd']); l.c.step(1); l.live.ids = ['a', 'c', 'd']; l.wait(1000);
  assert.equal(l.c.read().on?.ended, true); assert.equal(l.c.read().ended, Math.ceil((BACK_AFTER_MS - 750) / 1000)); assert.equal(l.order(), 'abcd', 'it keeps its place, dimmed');
  l.live.ids = ['a', 'b', 'c', 'd']; l.wait(500); assert.equal(l.c.read().ended, null); assert.equal(l.on(), 'b');
  l.live.ids = ['a', 'c', 'd']; l.wait(2000); l.c.step(1); assert.equal(l.on(), 'c'); l.c.step(-1); assert.equal(l.on(), 'a', 'what has ended is stepped over');
  l.live.ids = ['c', 'd']; l.wait(BACK_AFTER_MS + 500); assert.equal(l.on(), null, 'automatic again');
});
test('an ended scene leaves the list after a while, however often the arrows are pressed', () => {
  const l = line(['a', 'b', 'c', 'd']); l.c.step(1); l.c.step(1); l.live.ids = ['a', 'c', 'd'];
  for (let i = 0; i < 6; i++) { l.wait(5000); l.c.step(i % 2 ? 1 : -1); } assert.equal(l.order(), 'acd'); assert.ok(SCENE_KEPT < 30);
});
test('all its people joined another scene: one stays with them there', () => {
  const l = line(['a', 'b', 'c']); l.c.step(1); l.c.hear([row('a'), row('c')], 'a', 'c'); assert.equal(l.on(), 'c'); assert.equal(l.c.read().ended, null);
});
test('one scene; nobody', () => {
  const l = line(['a']); l.c.step(1); assert.equal(l.on(), 'a'); l.c.step(1); assert.equal(l.on(), 'a');
  const n = line([]); n.c.step(1); assert.equal(n.on(), null); assert.equal(n.c.read().nobody, true); n.live.ids = ['a']; n.hear(); assert.equal(n.c.read().nobody, false);
});
test('no line on the page: nothing is worked out, and nothing is stayed on', () => {
  const c = new Channels(() => 0); assert.equal(c.wanted, false); const off = c.subscribe(() => {}); assert.equal(c.wanted, true); c.hear([row('a'), row('b')], 'a'); c.step(1); off(); assert.equal(c.wanted, false); assert.equal(c.on, null);
});
