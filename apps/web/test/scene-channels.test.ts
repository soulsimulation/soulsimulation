// #10946: a scene stays the same scene while people join, leave and part; the order holds still; an end is counted back.
import test from 'node:test';
import assert from 'node:assert/strict';
import { BACK_AFTER_MS, Channels, groupScenes as groupBy, SceneBook, SCENE_GRACE, SCENE_KEPT, type SceneGroup, type SceneRow } from '../src/camera/scene-channels.ts';
import { activityScore, candidates, type DirectorBody, type SubjectChoice } from '../src/camera/WorldDirector.ts';
import { RING_FRESH_MS } from '../src/hud/presses.ts';
const groupScenes = (offered: readonly SubjectChoice[], bodies: readonly DirectorBody[], ...rest: [activities?: readonly { id: string; members: readonly string[] }[], stayed?: readonly string[]]) => groupBy(activityScore, offered, bodies, ...rest);

const group = (members: string[], key = `soul:${members[0]}`, rank: 0 | 1 | 2 = members.length > 1 ? 0 : 1, label = 'x'): SceneGroup => ({ key, members, lead: members[0]!, core: members.length, rank, choice: { label } as never });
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
test('the order holds as long as one stays, minutes long; what is new joins at the end; only automatic lets go of it', () => {
  const l = line(['a', 'b', 'c']); l.c.step(1); l.live.ids = ['n', 'c', 'b', 'a']; l.wait(10 * RING_FRESH_MS); assert.equal(l.order(), 'abcn'); assert.equal(l.c.read().at, 2);
  l.c.step(1); assert.equal(l.on(), 'c'); l.wait(5 * RING_FRESH_MS); assert.equal(l.order(), 'abcn'); l.c.step(-1); assert.equal(l.on(), 'b');
  l.c.automatic(); assert.equal(l.order(), 'ncba');
});
test('only what goes on is counted: a scene that has ended stands in the list a while, and is no "4 of 4"', () => {
  const l = line(['a', 'b', 'c', 'd'], 'c'); l.c.step(1); assert.equal(l.on(), 'd'); assert.equal(l.c.read().at, 4); l.live.ids = ['b', 'c', 'd']; l.hear();
  assert.equal(l.order(), 'abcd'); assert.deepEqual(l.c.read().rows.filter((r) => r.ended).map((r) => r.id), ['a']); assert.equal(l.c.read().count, 3); assert.equal(l.c.read().at, 3);
});
test('a scene that ended just as it was chosen: what was on goes on, and the viewer is told so', () => {
  const l = line(['a', 'b', 'c']); l.c.step(1); l.live.ids = ['a', 'b']; l.hear(); const n = l.c.read().presses; l.c.go('c');
  assert.equal(l.on(), 'b'); assert.equal(l.c.read().gone, 'scene c'); assert.equal(l.c.read().presses, n + 1); l.c.step(1); assert.equal(l.on(), 'a'); assert.equal(l.c.read().gone, null);
  l.live.ids = ['b']; l.hear(); l.c.go('a'); l.c.automatic(); assert.equal(l.c.read().gone, null);
});
/** Souls who go about in a town: each stays `stays` to three times as many seconds more at one of nine places, does something there, talks with whoever is there. */
const town = (n: number, seed: number, stays = 20) => {
  let x = seed; const rnd = () => (x = (x * 48271) % 2147483647) / 2147483647, DO = ['sit', 'paint', 'idle', 'sit', 'dance'];
  const souls = Array.from({ length: n }, (_, i) => ({ id: 's' + String.fromCharCode(97 + i), to: 0, until: 0, p: [0, 0, 0], activity: 'idle' })), speaking = new Map<string, { thread: string; at: number }>();
  let now = 0, pick: ReturnType<typeof candidates> = []; const b = new SceneBook(), c = new Channels(() => now * 1000); c.subscribe(() => {});
  const tick = () => { now += .5;
    for (const s of souls) { if (now >= s.until) { s.to = Math.floor(rnd() * 9); s.until = now + stays * (1 + 3 * rnd()); s.activity = 'walk'; }
      const at = [(s.to % 3) * 30 + 1.8 * Math.cos(s.id.charCodeAt(1)), 0, Math.floor(s.to / 3) * 30 + 1.8 * Math.sin(s.id.charCodeAt(1))], d = Math.hypot(at[0]! - s.p[0]!, at[2]! - s.p[2]!);
      if (d > .1) { const k = Math.min(1, 1.5 / d); s.p = s.p.map((v, i) => v + (at[i]! - v) * k); } else if (s.activity === 'walk') s.activity = DO[Math.floor(rnd() * 5)]!;
      if (s.activity !== 'walk' && rnd() < .02) speaking.set(s.id, { thread: 'at' + s.to, at: now }); }
    const groups = groupScenes(pick, souls); pick = candidates({ bodies: souls, speaking, now, landmarks: [] });
    const live = b.update(groups, now, (id) => souls.find((s) => s.id === id)?.p, read, c.on), on = b.get(c.on);
    c.hear(live.map((s) => row(s.id)), null, on && !live.includes(on) ? b.joined(on, now)?.id ?? null : null); return groups; };
  return { b, c, souls, tick, play: (s: number, each?: () => void) => { for (let i = 0; i < 2 * s; i++) { tick(); each?.(); } } };
};
test('thirteen Souls: right, a minute, left comes back, 25 times of 25, unless that scene is over', () => {
  const w = town(13, 5, 60); w.play(60); let back = 0, over = 0, gone = 0; const all = (ids: readonly string[] = []) => [...ids].sort().join(), of = (id: string | null) => all(w.b.get(id)?.members);
  while (back < 25) {
    w.c.step(1); const from = w.c.on!; let were = all(w.b.get(from)?.first), missing = 0; w.c.step(1); const to = w.c.on; w.play(60, () => { if (w.c.read().rows.some((r) => r.id === from && !r.ended)) { were = all(w.b.get(from)?.first); missing = 0; } else missing += .5; });
    if (w.c.on !== to) { gone++; assert.ok(gone < 200); continue; } // (that one ended: the page went back by itself)
    if (!w.c.read().rows.some((r) => r.id === from && !r.ended)) { over++; assert.ok(missing > SCENE_KEPT || !w.c.read().rows.some((r) => !r.ended && of(r.id) === were), `${from} (${were}) goes on under another number`); continue; }
    w.c.step(-1); if (w.c.on === from) back++; else assert.fail(`${from}, ${to}, left: ${w.c.on} of ${w.c.read().rows.map((r) => r.id + (r.ended ? '!' : ''))}`);
  }
  if (process.env.TOLD) console.log({ back, over, gone });
});
test('a scene that had ended is chosen, then the one stayed on ends: told is the end of this one, not the other\'s name', () => {
  const l = line(['a', 'b', 'c']); l.c.go('b'); l.live.ids = ['a', 'b']; l.hear(); l.c.go('c'); assert.equal(l.c.read().gone, 'scene c');
  l.live.ids = ['a']; l.hear(); assert.ok(l.c.read().ended !== null); assert.equal(l.c.read().gone, null); assert.equal(l.c.read().on?.name, 'scene b');
  l.c.go('c'); assert.equal(l.c.read().gone, 'scene c', 'chosen again: told again'); l.hear(); assert.equal(l.c.read().gone, 'scene c');
});
test('ten minutes on one scene: its number changes only when one before it has gone', () => {
  const w = town(13, 11); w.play(60); w.c.step(1); let before = w.c.read(), odd = 0;
  w.play(600, () => { const s = w.c.read(); if (!s.on) { w.c.step(1); before = w.c.read(); return; }
    if (before.on?.id === s.on.id) { const a = before.rows.map((r) => r.id), n = s.rows.map((r) => r.id); if (n.filter((id) => a.includes(id)).join() !== a.filter((id) => n.includes(id)).join() || n.slice(0, s.at).some((id) => !a.includes(id))) odd++; } before = s; });
  assert.equal(odd, 0);
});
test('every Soul is in one scene and only one, whatever they do', () => {
  for (const seed of [1, 2, 3]) { const w = town(13, seed); for (let i = 0; i < 600; i++) assert.deepEqual(w.tick().flatMap((g) => g.members).sort(), w.souls.map((s) => s.id)); }
});
const sees = (bodies: { id: string; p: number[]; activity: string }[], speaking: [string, string][] = [], activities: { id: string; members: string[] }[] = []) =>
  groupScenes(candidates({ bodies, speaking: new Map(speaking.map(([id, thread]) => [id, { thread, at: 9 }])), now: 10, landmarks: [] }), bodies, activities);
const ring = (n: number, r: number, activity = 'sit') => Array.from({ length: n }, (_, i) => ({ id: 'r' + i, p: [r * Math.cos((2 * Math.PI * i) / n), 0, r * Math.sin((2 * Math.PI * i) / n)], activity }));
test('ten round one fire are one scene, also while two of them talk or one tells a story; those two make its core', () => {
  for (const does of ['sit', 'paint']) assert.deepEqual(sees(ring(10, 3, does)).map((g) => g.members.length), [10], does);
  const two = sees(ring(10, 3), [['r0', 't'], ['r1', 't']]); assert.deepEqual(two.map((g) => g.members.length), [10]); assert.equal(two[0]!.core, 2);
  assert.deepEqual(sees(ring(10, 3), [['r4', 't']]).map((g) => g.members.length), [10]);
});
test('somebody idle beside four at supper, first by name: one scene of five, and it does not end', () => {
  const four = [0, 1, 2, 3].map((i) => ({ id: 's' + i, p: [i % 2 ? 1.4 : 0, 0, i < 2 ? 0 : 1.4], activity: 'sit' })), { go } = book();
  const id = go(0, sees(four))[0]!.id; let last = go(1, sees(four));
  hold((t) => { last = go(t, sees([{ id: 'aaa', p: [-1.6, 0, 0], activity: 'idle' }, ...four]), id); }, 1.5, 20);
  assert.deepEqual(last.map((s) => s.id), [id]); assert.equal(last[0]!.members.length, 5); assert.ok(last[0]!.members.includes('aaa'));
});
test('who passes by, or does something of their own, is not of a dance beside them; who stands there is', () => {
  const g = sees([{ id: 'a', p: [0, 0, 0], activity: 'dance' }, { id: 'b', p: [1, 0, 0], activity: 'dance' }, { id: 'c', p: [2, 0, 0], activity: 'idle' }, { id: 'd', p: [0, 0, 2], activity: 'walk' }, { id: 'e', p: [0, 0, -2], activity: 'paint' }], [], [{ id: 'n', members: ['a', 'b'] }]);
  assert.deepEqual(g.map((x) => x.members.join('')), ['abc', 'e', 'd']); assert.equal(g[0]!.core, 2);
});
test('one stays on somebody alone: another paints beside them for a minute, or they sit down with others; when they go, the camera goes with them', () => {
  const { go } = book(), me = (x: number, activity = 'paint') => ({ id: 'me', p: [x, 0, 0], activity }), bo = { id: 'bo', p: [1, 0, 0], activity: 'paint' };
  let l = go(0, sees([me(0), { ...bo, p: [30, 0, 0] }])); const id = l.find((s) => s.members[0] === 'me')!.id, mine = () => l.find((s) => s.id === id)?.members;
  hold((t) => { l = go(t, sees([me(0), bo]), id); }, .5, 60); assert.deepEqual([...mine()!].sort(), ['bo', 'me']);
  hold((t) => { l = go(t, sees([me(20, 'walk'), bo]), id); assert.deepEqual(mine(), ['me']); }, 61, 10);
  const table = [0, 1, 2].map((i) => ({ id: 't' + i, p: [40 + i, 0, 1], activity: 'sit' }));
  hold((t) => { l = go(t, sees([me(80, 'walk'), ...table]), id); }, 72, 10);
  hold((t) => { l = go(t, sees([me(41, 'sit'), ...table]), id); assert.ok(mine()!.includes('me')); }, 83, 30); assert.equal(mine()!.length, 4);
  hold((t) => { l = go(t, sees([me(80, 'walk'), ...table]), id); assert.deepEqual(mine(), ['me']); }, 114, 10); assert.ok(l.some((s) => s.members.length === 3), 'and the table is a scene again');
});
test('those of a scene stayed on who are still near one another remain one scene: painters who stop, walk on side by side; four who rise', () => {
  const two = (activity: string, x = 0) => [{ id: 'a', p: [x, 0, 0], activity }, { id: 'b', p: [x + 1.5, 0, 0], activity }], { go } = book(); let l = go(0, sees(two('paint'))); const id = l[0]!.id;
  hold((t) => { l = go(t, groupScenes([], two('idle'), [], l[0]!.members), id); assert.deepEqual(l.map((s) => [s.id, s.members.length]), [[id, 2]]); }, .5, 20);
  hold((t) => { l = go(t, groupScenes([], two('walk', t), [], l[0]!.members), id); assert.deepEqual(l.map((s) => [s.id, s.members.length]), [[id, 2]]); }, 21, 20);
  const four = (activity: string) => [0, 1, 2, 3].map((i) => ({ id: 's' + i, p: [i * 1.4, 0, 0], activity })); assert.deepEqual(groupScenes([], four('idle'), [], ['s0', 's1', 's2', 's3']).map((g) => g.members.length), [4]);
  assert.equal(groupScenes([], four('idle')).length, 4, 'and to nobody who stays they are four who stand about');
  // (two of the four talk: the four are still one scene; asleep they are not)
  const talk = groupScenes(candidates({ bodies: four('idle'), speaking: new Map([['s0', { thread: 't', at: 9 }], ['s1', { thread: 't', at: 9 }]]), now: 10, landmarks: [] }), four('idle'), [], ['s0', 's1', 's2', 's3']); assert.deepEqual(talk.map((g) => g.members.length), [4]);
  assert.equal(groupScenes([], two('sleep'), [], ['a', 'b']).length, 2);
});
test('they part: the scene goes with the one the camera has shown most, whoever is with the other', () => {
  const b = new SceneBook(), at = (x: number, y: number) => [{ id: 'a', p: [x, 0, 0], activity: 'paint' }, { id: 'b', p: [y, 0, 0], activity: 'paint' }, { id: 'c', p: [101, 0, 0], activity: 'paint' }], go = (t: number, g: ReturnType<typeof groupScenes>, stay: string | null = null) => b.update(g, t, () => [0, 0, 0], read, stay, false, 'b');
  const id = go(0, sees(at(0, 1))).find((s) => s.members.includes('a'))!.id; go(1, sees(at(0, 40)), id); assert.deepEqual(b.get(id)!.members, ['b']); go(2, sees(at(0, 100)), id); assert.deepEqual([...b.get(id)!.members].sort(), ['b', 'c']);
});
test('one stays on somebody alone: two others join for two minutes and are filmed most; when that one leaves, the scene goes along', () => {
  const b = new SceneBook(), at = (x: number) => [{ id: 'me', p: [x, 0, 0], activity: 'paint' }, { id: 'bo', p: [1, 0, 0], activity: 'paint' }, { id: 'cy', p: [2, 0, 0], activity: 'paint' }], go = (t: number, x: number, most: string, stay: string | null) => b.update(sees(at(x)), t, () => [0, 0, 0], read, stay, false, most);
  const id = go(0, 60, 'me', null).find((s) => s.members[0] === 'me')!.id; hold((t) => { go(t, 0, 'cy', id); }, 1, 120); assert.equal(b.get(id)!.members.length, 3); go(122, 60, 'cy', id); assert.deepEqual(b.get(id)!.members, ['me']);
});
test('a name read minutes ago is not shown once more; a scene that ended while nobody looked has a name or no row', () => {
  const b = new SceneBook(), g = sees([{ id: 'a', p: [0, 0, 0], activity: 'paint' }]), as = (n: string) => ({ facts: { people: [{ id: 'a', name: 'Ada' }] }, name: { name: n, detail: '', by: ['a'], sig: n } });
  const s = b.update(g, 0, () => [0, 0, 0], () => as('Ada painting'))[0]!; for (let t = 1; t < 200; t++) b.update(g, t, () => [0, 0, 0], null); b.tell(s, as('Ada sleeping'), 200); assert.equal(s.name.name, 'Ada sleeping');
  let now = 0; const c = new Channels(() => now), names = (...ids: string[]) => () => ids.map((id) => row(id)); c.subscribe(() => {}); const bare = (...ids: string[]) => ids.map((id) => row(id, { name: '' }));
  c.hear(bare('a', 'b', 'x'), 'a', null, names('a', 'b', 'x')); c.hold(); now += 7000; c.hear(bare('a', 'y', 'b'), 'a', null, names('a', 'y', 'b')); now += 1000; c.hear(bare('a', 'b'), 'a', null, names('a', 'b')); c.hold();
  c.hear(bare('a', 'b'), 'a', null, names('a', 'b')); now += 2000; c.hear(bare('a'), 'a', null, names('a')); assert.ok(c.read().rows.some((r) => r.id === 'b' && r.ended && r.name === 'scene b'));
  assert.ok(c.read().rows.every((r) => r.name || !r.ended), JSON.stringify(c.read().rows)); assert.ok(c.read().rows.some((r) => r.id === 'x' && r.ended && r.name === 'scene x'));
});
test('while Broadcast chooses only the number is told; a press has the names at once', () => {
  let now = 0, asked = 0; const c = new Channels(() => now), bare = ['a', 'b', 'c'].map((id) => row(id, { name: '' })), names = () => { asked++; return ['a', 'b', 'c'].map((id) => row(id)); }; c.subscribe(() => {});
  for (; now < 60_000; now += 1000) c.hear(bare, 'a', null, names);
  assert.equal(asked, 0); assert.equal(c.detailed, false); assert.equal(c.read().count, 3); c.step(1); assert.equal(asked, 1); assert.equal(c.read().on?.name, 'scene b'); assert.equal(c.detailed, true);
  c.automatic(); c.hear(bare, 'a', null, names); assert.equal(c.detailed, false); c.hold(); assert.equal(c.detailed, true); assert.deepEqual(c.read().rows.map((r) => r.name), ['scene a', 'scene b', 'scene c']);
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
test('gone to by its people, from the log say: stayed on past its end, with no line on the page, until automatic', () => {
  let now = 0; const c = new Channels(() => now), row = (id: string, members: string[]): SceneRow => ({ id, name: id, detail: '', mine: false, idle: false, ended: false, members });
  const all = [row('1', ['a', 'b']), row('2', ['c', 'd', 'e']), row('3', ['f'])]; c.hear(all, '1');
  assert.equal(c.goTo(['z']), false); assert.equal(c.on, null); assert.equal(c.goTo(['d', 'e', 'a']), true); assert.equal(c.on, '2'); assert.equal(c.read().held, true);
  for (; now < 60_000; now += 500) c.hear([all[0]!, all[2]!], '2'); assert.equal(c.on, '2'); assert.equal(c.read().ended, null, 'no count back');
  const off = c.subscribe(() => {}); off(); assert.equal(c.on, '2'); c.automatic(); assert.equal(c.on, null); assert.equal(c.read().held, false);
  c.go('1'); c.hear([all[2]!], '1'); now += BACK_AFTER_MS + 500; c.hear([all[2]!], '1'); assert.equal(c.on, null, 'an arrow goes back by itself as before');
});
