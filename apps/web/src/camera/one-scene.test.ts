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
  return { one, log: one.log.map(l => ({ id: l.id, s: (l.to ?? 100 + seconds) - l.from, why: l.why, rank: l.rank })), at };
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
test('a pause between two lines is no end; after 45 s an end is left after 5 s, and not in the middle of a line', () => {
  const talk: Say = (_, t) => ({ said: Math.floor(t / 7) * 7 }), quiet: Say = (id, t) => 'abc'.includes(id) ? { said: t < 38 ? Math.floor(t / 7) * 7 : 35 } : talk(id, t);
  const pause = run(44, () => [A, B], (id, t) => 'abc'.includes(id) ? { said: t < 15 ? 0 : t < 33 ? 15 : 33 } : talk(id, t));
  assert.deepEqual(pause.log.map(l => l.id), ['1']);
  const over = run(80, () => [A, B], quiet); assert.equal(over.log[0]!.why, 'over'); assert.ok(Math.abs(over.log[0]!.s - (35 + SCENE.said + SCENE.after)) < 1.1, JSON.stringify(over.log));
  const line = run(80, () => [A, B], quiet, t => t < 66); assert.ok(Math.abs(line.log[0]!.s - 66) < 1, JSON.stringify(line.log));
});
test('nobody does anything: a calm look at somebody awake, who walks first; with all asleep the director has the camera; one who begins something is gone to', () => {
  assert.equal(run(30, () => [A, B], () => ({ awake: false })).at.at(-1), null);
  assert.deepEqual(run(170, () => [C, B], () => ({})).log.map(l => [l.id, Math.round(l.s)]), [['2', SCENE.still], ['3', SCENE.still], ['2', 20]]);
  assert.deepEqual(run(60, () => [C, B], (id, t) => id === 'f' && t > 20 ? { did: t } : {}).log.map(l => [l.id, l.s]), [['2', 35.5], ['3', 24.5]], 'once one alone has been at it for 15 s');
  const talks = (from: number): Say => (id, t) => 'de'.includes(id) && t > from ? { said: t } : {};
  assert.deepEqual([3, 25].map(from => run(60, () => [A, B], talks(from)).log.map(l => [l.id, Math.round(l.s)])), [[['1', 10], ['2', 50]], [['1', 26], ['2', 35]]], 'who talks: at once, but never before 10 s');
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
test('a pause ends no scene before 45 s, whatever its length: a scene is its people and their place, not the last line', () => {
  const D = { id: '4', key: 'soul:h', members: ['h', 'i'] }, short = (log: { s: number; rank: number }[]) => log.slice(0, -1).filter(l => l.s < SCENE.least && l.rank >= 1);
  for (const gap of [26, 30, 60, 90]) for (const shift of [0, .25, .5, .75]) {
    const talk: Say = (id, t) => { const k = 'de'.includes(id) ? 0 : shift * gap, at = Math.floor((t + k) / gap) * gap - k; return at >= 0 ? { said: at } : {}; };
    const { log } = run(600, () => [B, D], talk); assert.ok(log.length > 2 && !short(log).length, `two pairs, ${gap} s between lines: ${JSON.stringify(log)}`);
  }
  for (const phase of [15, 7, 20]) {
    const all = ['a', 'b', 'c', 'd'], busy: Say = (id, t) => { const k = t + all.indexOf(id) * phase, on = k % 60; return { did: on < 20 ? t : t - (on - 20) }; };
    const { log } = run(600, () => all.map((m, i) => ({ id: String(i + 1), key: 'soul:' + m, members: [m] })), busy); assert.ok(log.length > 2 && !short(log).length, `four, each busy 20 s of a minute, ${phase} s apart: ${JSON.stringify(log)}`);
  }
  // asleep, or gone: that ends it
  assert.ok(run(40, () => [B, D], (id, t) => 'de'.includes(id) && t > 15 ? { awake: false } : lively(id, t)).log[0]!.s <= 21);
  assert.ok(run(40, t => t < 15 ? [B, D] : [D], lively).log[0]!.s <= 21);
  // another scene by name, of the same people at the same place: the same one
  const moved = run(44, t => [t < 15 ? { ...B, place: [0, 0, 0] } : { ...B, id: '9', place: [2, 0, 0] }, D], lively); assert.equal(moved.log.length, 1); assert.equal(moved.at.at(-1), '9');
});
test('one alone who is busy gives way after 30 s to some who do something together and talk, not to a talk', () => {
  const says = (id: string, t: number) => id === 'f' ? { did: t } : t > 8 ? { said: t } : {}, log = (key: string) => run(44, t => t < 8 ? [C] : [C, { ...B, key }], says).log.map(l => [l.id, Math.round(l.s)]);
  assert.deepEqual(log('activity:x'), [['3', 30], ['2', 14]]); assert.deepEqual(log('conversation:x'), [['3', 44]]);
});
test('a scene no picture is found of is given up, and not gone back to for a minute and a half, nor alone to one of its people', () => {
  const one = new OneScene(), scene = (id: string, members: string[], t: number) => ({ id, key: 'k' + id, members, born: 0, seen: t, place: [Number(id) * 100, 0, 0] }) as unknown as Scene;
  const part = (t: number) => (): Part => ({ awake: true, did: t, said: t, walks: false, p: [0, 0, 0] }), at = (t: number, ...s: Scene[]) => one.pick(s, part(t), t, () => false);
  assert.equal(at(100, scene('1', ['a', 'b', 'c'], 100), scene('2', ['d', 'e'], 100)), '1'); one.giveUp(['a', 'b', 'c'], 106); assert.equal(one.log[0]!.why, 'not to be filmed');
  assert.equal(at(107, scene('1', ['a', 'b', 'c'], 107), scene('2', ['d', 'e'], 107)), '2'); one.giveUp(['d', 'e'], 110);
  assert.equal(at(111, scene('5', ['a'], 111), scene('1', ['a', 'b', 'c'], 111)), null, 'nobody else: the director has the camera'); assert.equal(at(106 + SCENE.barred, scene('1', ['a', 'b', 'c'], 196)), '1');
});
test('one of a scene is left and the rest go on under another number: the picture that has just come stands first, the line is finished, and it takes 12 s at most', () => {
  const AP = 20, near = (id: string, members: string[]) => ({ id, key: 'soul:' + id, members, place: [0, 0, 0] });
  const on = (t: number) => t < AP ? [near('1', ['a', 'b', 'c'])] : [near('1', ['a']), near('2', ['b', 'c'])];
  const went = (talking: (t: number, since: number) => boolean) => { const r = run(40, on, lively, talking); return r.at.indexOf('2') / 2; };
  assert.deepEqual([went(() => false), went((t) => t < AP + 3), went(() => true)], [AP, AP + 3, AP + 12]);
});
