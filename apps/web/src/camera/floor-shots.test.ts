// #10938: written-down minutes of a talk, a panel, a game with turns and a dance, and the pictures chosen for them. No kind is named to the code under test.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { FLOOR, FloorShots, type FloorFacts, type FloorShot } from './floor-shots.ts';

type Line = [who: string, from: number, to: number];
type Minute = { members: string[]; holders?: (t: number) => string[]; all?: (t: number) => string[]; page?: (t: number) => string; lines?: Line[]; gestures?: [string, number][]; over?: number; until: number };
function film(m: Minute): FloorShot[] {
  const shots = new FloorShots(), out: FloorShot[] = [];
  for (let k = 0; k <= m.until * 10; k++) {
    const t = k / 10, facts: FloorFacts = { members: m.members, holders: m.holders?.(t) ?? [], all: m.all?.(t) ?? [], pages: m.page ? [m.page(t)] : [], over: m.over !== undefined && t >= m.over };
    const speaking = new Map((m.lines ?? []).filter(([, a, b]) => t >= a && t < b).map(([id, a]) => [id, a])), acting = new Map((m.gestures ?? []).filter(([, a]) => t >= a));
    const s = shots.next(t, facts, { speaking, acting });
    if (!s) break;
    if (s !== out.at(-1)) out.push(s);
  }
  return out;
}
const says = (s: FloorShot) => `${s.at} ${s.why} ${s.lead ?? '-'} ${s.scale}`;
const shownAt = (list: FloorShot[], t: number) => list.filter((s) => s.at <= t).at(-1)!;
const gaps = (list: FloorShot[]) => { for (let i = 1; i < list.length; i++) assert.ok(list[i].at - list[i - 1].at >= FLOOR.cut - 1e-9, list.map(says).join('\n')); };

test('a talk: the whole, the speaker, each new slide soon after it comes, a listener who claps, the whole at the end', () => {
  const list = film({ members: ['s', 'a', 'b'], holders: () => ['s'], page: (t) => (t < 20 ? '1' : t < 50 ? '2' : '3'), until: 100, over: 85,
    lines: [['s', 8, 13], ['s', 15, 24], ['s', 30, 36], ['s', 40, 46], ['s', 52, 60], ['s', 62, 66]], gestures: [['b', 67]] });
  gaps(list);
  assert.equal(says(list[0]), '0 open - W');
  assert.equal(list[1].lead, 's'); assert.equal(list[1].scale, 'C'); assert.ok(list[1].at <= 8);
  const slides = list.filter((s) => s.why === 'sign');
  assert.equal(slides.length, 2); assert.ok(slides[0].at - 20 <= 4.5 && slides[1].at - 50 <= 4.5, list.map(says).join('\n'));
  for (const s of slides) assert.equal(shownAt(list, s.at + FLOOR.sign.lasts + .2).lead, 's');
  assert.deepEqual(list.filter((s) => s.why === 'reaction').map((s) => s.lead), ['b']);
  assert.equal(list.at(-1)!.why, 'end'); assert.ok(list.at(-1)!.at <= 91);
});

test('a panel: the camera goes with the floor, waits for the end of a line, and to a listener who asks while nobody else speaks', () => {
  const list = film({ members: ['a', 'b', 'c', 'q'], holders: (t) => [t < 25 ? 'a' : t < 55 ? 'b' : 'c'], until: 80, lines: [['a', 8, 14], ['a', 18, 27], ['b', 28, 34], ['b', 36, 42], ['q', 44, 48], ['b', 49, 54], ['c', 56, 62]] });
  gaps(list);
  assert.equal(shownAt(list, 20).lead, 'a');
  assert.equal(shownAt(list, 26).lead, 'a', 'not in the middle of the line');
  assert.equal(shownAt(list, 28.5).lead, 'b');
  assert.equal(shownAt(list, 45).lead, 'q');
  assert.equal(shownAt(list, 58).lead, 'c');
});

test('a slow game is followed turn by turn; a quick one is seen whole, with a player near now and then', () => {
  const slow = film({ members: ['w', 'b'], holders: (t) => [Math.floor(t / 15) % 2 ? 'b' : 'w'], until: 75 });
  gaps(slow); for (const t of [12, 17, 32, 47, 62]) assert.equal(shownAt(slow, t).lead, Math.floor(t / 15) % 2 ? 'b' : 'w', slow.map(says).join('\n'));
  const quick = film({ members: ['w', 'b'], holders: (t) => [Math.floor(t / 2) % 2 ? 'b' : 'w'], until: 90 });
  gaps(quick);
  const whole = quick.reduce((n, s, i) => n + (s.on === 'group' ? (quick[i + 1]?.at ?? 90) - s.at : 0), 0);
  assert.ok(whole > 50 && quick.some((s) => s.on === 'member') && quick.length <= 10, quick.map(says).join('\n'));
});

test('a dance: the whole first, then one dancer after the other, all of them before one comes again', () => {
  const list = film({ members: ['d', 'x', 'y', 'z'], all: () => ['d', 'x', 'y', 'z'], until: 80, over: 75 });
  gaps(list);
  const near = list.filter((s) => s.why === 'perform').map((s) => s.lead);
  assert.equal(new Set(near.slice(0, 4)).size, 4, list.map(says).join('\n'));
  assert.ok(list.some((s) => s.why === 'whole')); assert.equal(list.at(-1)!.why, 'end');
});

test('through a pause it stays with who had it last; who leaves is left at once', () => {
  const s = new FloorShots(), none = new Map<string, number>(), all = { holders: [] as string[], all: [], pages: [] };
  for (let t = 0; t < 10; t += .1) s.next(t, { ...all, members: ['a', 'b'] }, { speaking: t > 7 ? new Map([['a', 7]]) : none, acting: none });
  for (let t = 10; t < 20; t += .1) assert.equal(s.next(t, { ...all, members: ['a', 'b'] }, { speaking: none, acting: none })!.lead, 'a');
  assert.equal(s.next(20.1, { ...all, members: ['b'] }, { speaking: none, acting: none })!.on, 'group');
});
