// Broadcast's one scene: which, for how long, and why it leaves (camera/one-scene.ts).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { eventOf, lengthOf, OneScene, SCENE, type Part } from './one-scene.ts';
import type { Scene } from './scene-channels.ts';

type Say = (id: string, t: number) => Partial<Part> | null;
/** Scenes by key and people, run once a half second; each scene's people do what `say` tells. `on(t)`: the scenes there then. */
function run(seconds: number, on: (t: number) => { id: string; key: string; members: string[]; born?: number; place?: number[] }[], say: Say, talking: (t: number, since: number) => boolean = () => false) {
  const one = new OneScene(), at: (string | null)[] = [], seen = new Map<string, Scene>();
  for (let t = 100; t <= 100 + seconds; t += .5) {
    const live = on(t - 100).map(s => { const was = seen.get(s.id) ?? { born: 90 + (s.born ?? 0), place: [Number(s.id) * 100, 0, 0] } as unknown as Scene; Object.assign(was, s, { born: was.born, seen: t, place: s.place ?? was.place }); seen.set(s.id, was); return was; });
    at.push(one.pick(live, id => { const p = say(id, t - 100); return p && { awake: true, walks: false, p: [0, 0, 0], ...p, did: (p.did ?? -Infinity) + 100, said: (p.said ?? -Infinity) + 100 }; }, t, since => talking(t - 100, since - 100)));
  }
  return { one, log: one.log.map(l => ({ id: l.id, s: (l.to ?? 100 + seconds) - l.from, why: l.why })), at };
}
const A = { id: '1', key: 'soul:a', members: ['a', 'b', 'c'] }, B = { id: '2', key: 'soul:d', members: ['d', 'e'] }, C = { id: '3', key: 'soul:f', members: ['f'] };
/** Everybody does and says something all the time. */
const lively: Say = (_, t) => ({ did: t, said: Math.floor(t / 7) * 7 });

test('what is eventful: together and talking, together, talking, one busy, one who walks, some awake, nobody', () => {
  const now = 100, who = (p: Record<string, Partial<Part>>) => (id: string): Part | null => p[id] ? { awake: true, did: -Infinity, said: -Infinity, walks: false, p: [0, 0, 0], ...p[id] } : null;
  const rank = (key: string, p: Record<string, Partial<Part>>) => eventOf({ key, members: Object.keys(p) }, who(p), now).rank;
  assert.equal(rank('activity:x', { a: {}, b: { said: 95 } }), 4);
  assert.equal(rank('soul:a', { a: { did: 99 }, b: { did: 98 } }), 3);
  assert.equal(rank('conversation:x', { a: { said: 99 }, b: {} }), 2);
  assert.equal(rank('soul:a', { a: { did: 99 } }), 1);
  assert.equal(rank('soul:a', { a: { walks: true } }), .5);
  assert.equal(rank('soul:a', { a: {}, b: {} }), .3); assert.equal(rank('soul:a', { a: {} }), .2);
  assert.equal(rank('activity:x', { a: { awake: false }, b: { awake: false } }), 0);
});
test('45 to 120 s, the longer the more take part and talk', () => {
  const e = (n: number, talks: boolean) => ({ rank: 1, of: Array.from({ length: n }, String), talks, heat: 0 });
  assert.equal(lengthOf(e(1, false), 0), SCENE.least);
  assert.ok(lengthOf(e(2, true), 2) > lengthOf(e(2, false), 0) && lengthOf(e(3, true), 4) > lengthOf(e(2, true), 4));
  assert.equal(lengthOf(e(8, true), 30), SCENE.most);
});
test('another talk elsewhere takes nobody away; after its time it goes to people not shown', () => {
  const { log } = run(400, () => [A, B, C], lively);
  assert.ok(log.length >= 3 && log.slice(0, -1).every(l => l.s >= SCENE.least && l.s <= SCENE.most + 1 && l.why === 'time'), JSON.stringify(log));
  assert.deepEqual(log.slice(0, 2).map(l => l.id), ['1', '2']);
  assert.ok(log.every((l, i) => !i || l.id !== log[i - 1]!.id));
});
test('with nothing else going on the same scene goes on', () => {
  assert.deepEqual(run(300, () => [A, { ...C, members: ['z'] }], (id, t) => id === 'z' ? {} : lively(id, t)).log.map(l => l.id), ['1']);
});
test('a pause between two lines is no end; an end is left after 5 s, and not in the middle of a line', () => {
  const talk: Say = (_, t) => ({ said: Math.floor(t / 7) * 7 }), quiet: Say = (id, t) => 'abc'.includes(id) ? { said: t < 18 ? Math.floor(t / 7) * 7 : 14 } : talk(id, t);
  const pause = run(44, () => [A, B], (id, t) => 'abc'.includes(id) ? { said: t < 15 ? 0 : t < 33 ? 15 : 33 } : talk(id, t));
  assert.deepEqual(pause.log.map(l => l.id), ['1']);
  const over = run(60, () => [A, B], quiet); assert.equal(over.log[0]!.why, 'over'); assert.ok(Math.abs(over.log[0]!.s - (14 + SCENE.said + SCENE.after)) < 1.1, JSON.stringify(over.log));
  const line = run(60, () => [A, B], quiet, t => t < 46); assert.ok(Math.abs(line.log[0]!.s - 46) < 1, JSON.stringify(line.log));
});
test('nobody does anything: a calm look at somebody awake, who walks first; with all asleep the director has the camera; one who begins something is gone to', () => {
  assert.equal(run(30, () => [A, B], () => ({ awake: false })).at.at(-1), null);
  assert.deepEqual(run(170, () => [C, B], () => ({})).log.map(l => [l.id, Math.round(l.s)]), [['2', SCENE.still], ['3', SCENE.still], ['2', 20]]);
  assert.deepEqual(run(40, () => [C, B], (id, t) => id === 'f' && t > 20 ? { did: t } : {}).log.map(l => l.id), ['2', '3']);
  assert.equal(run(30, () => [C], () => ({ walks: true })).at.at(-1), '3');
  assert.equal(run(30, () => [C, B], (id, t) => id === 'f' ? { walks: true } : lively(id, t)).at.at(-1), '2');
});
test('five who begin something together are worth leaving two for, a talk of five is not', () => {
  const five = { id: '9', members: ['p', 'q', 'r', 's', 't'], born: 40 };
  const big = run(60, t => t < 30 ? [B] : [B, { ...five, key: 'activity:x' }], lively); assert.equal(big.log[0]!.why, 'big'); assert.ok(big.log[0]!.s < SCENE.least);
  const talk = run(60, t => t < 30 ? [B] : [B, { ...five, key: 'conversation:x' }], (id, t) => ({ said: Math.floor(t / 7) * 7 })); assert.equal(talk.log[0]!.s, 60);
});
test('a place shown a while ago counts for less: others elsewhere come before new people at the same table', () => {
  const table = (id: string, members: string[]) => ({ id, key: 'activity:' + id, members, place: [0, 0, 0] });
  const { log } = run(330, t => [t < 130 ? table('1', ['a', 'b', 'c']) : table('7', ['x', 'y', 'z']), B, { ...C, members: ['f', 'g'] }], (id, t) => 'fg'.includes(id) ? { said: Math.floor(t / 7) * 7 } : lively(id, t));
  assert.deepEqual(log.slice(0, 4).map(l => l.id), ['1', '2', '3', '7'], JSON.stringify(log));
});
test('who only walks by, or has just begun, is no reason to leave those who talk together', () => {
  const walker = (id: string, t: number) => id === 'd' ? { did: t, walks: true } : lively(id, t), A3 = { id: '1', key: 'k', members: ['a', 'b', 'c'] }, one = { id: '4', key: 'soul:d', members: ['d'] };
  assert.equal(run(180, () => [A3, one], walker).log.length, 1, 'a walker');
  const busy = (id: string, t: number) => id === 'd' ? { did: t } : lively(id, t); assert.equal(run(180, () => [A3, one], busy).log[1]!.id, '4', 'one who has been at it');
});
test('they part for a moment, still beside each other, and go on together: the same scene; far apart it is over', () => {
  const two = (apart: number) => (t: number) => t < 15 || t > 35 ? [{ id: '1', key: 'k', members: ['a', 'b'], place: [0, 0, 0] }, B]
    : [{ id: '1', key: 'k', members: ['a'], place: [0, 0, 0] }, { id: '8', key: 'soul:b', members: ['b'], place: [apart, 0, 0] }, B];
  const says = (id: string, t: number) => 'ab'.includes(id) && t > 15 && t < 35 ? {} : lively(id, t);
  assert.ok(run(60, two(5), says).log[0]!.s >= 45, 'rackets'); assert.equal(run(60, two(40), says).log[0]!.why, 'gone');
});
