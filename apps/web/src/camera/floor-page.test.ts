// #10938: what Broadcast makes of an activity somebody has the floor of: what the director is offered, which beat is filmed, where a screen is read from.
import assert from 'node:assert/strict';
import test from 'node:test';
import { FloorPage, gestures, ON, type FloorActivity } from './floor-page.ts';
import { bodiesBefore, signPlaces, signPoints } from './floor-sign.ts';
import { candidates, WorldDirector, type DirectorInput } from './WorldDirector.ts';

const sign = (page: string) => ({ at: [0, 2.4, -3] as [number, number, number], out: [0, 0, 1] as [number, number, number], w: 3.12, h: 1.755, page });
const talk = (holders: string[], page = '1', all: string[] = []): FloorActivity => ({ id: 'n1', started: true, members: ['ann', 'bob', 'cat'], floor: { holders, all, kept: true, members: [], started: true, signs: [sign(page)] } });
const yes = () => true, none = new Map<string, { at: number }>();

test('an activity somebody has the floor of is offered with who has it first; one nobody has is offered a moment longer, then its end, then no more', () => {
  const p = new FloorPage();
  for (let t = 0; t <= 30; t++) assert.deepEqual(p.on([talk(['bob'])], yes, none, t).map((x) => [x.focus, x.members, x.over]), [['bob', ['bob', 'ann', 'cat'], undefined]]);
  assert.equal(p.on([talk([])], yes, none, 30 + ON.gap)[0]!.over, undefined, 'the floor passes on');
  assert.equal(p.on([], yes, none, 31 + ON.gap)[0]!.over, true, 'its end');
  assert.deepEqual(p.on([], yes, none, 31 + ON.gap + ON.tail), []);
  const q = new FloorPage(); q.on([talk(['bob'])], yes, none, 0);
  assert.deepEqual(q.on([], yes, none, ON.gap + 1), [], 'one that hardly was has no end');
  assert.deepEqual(new FloorPage().on([{ ...talk(['bob']), started: false }, { ...talk([]), id: 'n2' }, { ...talk(['bob']), id: 'n3', floor: null }], yes, none, 0), [], 'not begun, nobody has it, no floor at all');
  assert.deepEqual(new FloorPage().on([talk(['bob'])], (id) => id === 'bob', none, 0), [], 'one alone is filmed as ever');
});

test('a talk: the whole, the speaker, the screen soon after a new slide, the speaker, the whole now and then and at the end; no picture shorter than 8 s', () => {
  const p = new FloorPage(), cuts: [number, string, string][] = []; let was: unknown = null, cut = -Infinity;
  for (let t = 0; t < 90; t += .25) {
    const on = p.on(t < 60 ? [talk(['bob'], t < 20 ? '1' : '2')] : [], yes, none, t), c = on[0]; if (!c) break;
    const b = p.beat({ key: 'floor:n1', focus: c.focus, members: c.members, tier: 1 }, { id: 'g', members: ['ann', 'bob', 'cat'] }, { speaking: new Map(t < 58 ? [['bob', t - 1]] : []), acting: new Map() }, t, cut);
    if (!b) break;
    if (b.beat !== was) { cuts.push([t, b.sign ? 'sign' : b.beat.kind, b.beat.lead]); was = b.beat; cut = t; }
  }
  assert.deepEqual(cuts.map((c) => c.slice(1)).filter((c, i, l) => i === 0 || c.join() !== l[i - 1]!.join()), [['scene', 'g'], ['member', 'bob'], ['sign', 'bob'], ['member', 'bob'], ['scene', 'g'], ['member', 'bob'], ['scene', 'g']]);
  const s = cuts.find((c) => c[1] === 'sign')![0]; assert.ok(s > 20 && s <= 24, `the screen at ${s}`);
  for (let i = 1; i < cuts.length; i++) assert.ok(cuts[i]![0] - cuts[i - 1]![0] >= 8, `${cuts[i - 1]} to ${cuts[i]}`);
});

test('a screen that can be read from nowhere is left out: whoever has the floor is filmed, and it is not asked for again until it changes', () => {
  const p = new FloorPage(); let refused = 0;
  for (let t = 0; t < 60; t += .25) {
    const c = p.on([talk(['bob'], t < 15 ? '1' : '2')], yes, none, t)[0]!, ask = () => p.beat({ key: 'floor:n1', focus: c.focus, members: c.members }, null, { speaking: new Map(), acting: new Map() }, t, -Infinity)!;
    let b = ask(); if (b.sign) { refused++; p.unread(); b = ask(); }
    assert.equal(b.sign, null);
  }
  assert.equal(refused, 1);
});

test('gestures: a listener who claps reacts, one who sits, talks or listens does not', () => {
  assert.deepEqual(['clap', 'mars:wave', 'nod', 'sit', 'listen', 'talk', 'idle', 'present', undefined].map(gestures), [true, true, true, false, false, false, false, false, false]);
});

test('the places a screen is read from: whole in the picture, filling most of it, square on first; a body before it counts', () => {
  for (const aspect of [16 / 9, 9 / 16]) for (const q of signPlaces(sign('1'), aspect)) {
    const t = Math.tan(q.fov * Math.PI / 360), d = Math.hypot(q.look[0] - q.eye[0], q.look[2] - q.eye[2]), fx = (q.look[0] - q.eye[0]) / d, fz = (q.look[2] - q.eye[2]) / d;
    for (const c of signPoints(sign('1')).slice(1)) { const x = c[0] - q.eye[0], z = c[2] - q.eye[2], deep = x * fx + z * fz; assert.ok(Math.abs(-x * fz + z * fx) / deep < t * aspect && Math.abs(c[1] - q.eye[1]) / deep < t); }
  }
  const q = signPlaces(sign('1'), 16 / 9)[0]!, pts = signPoints(sign('1')); assert.ok(Math.abs(q.eye[0]) < 1e-9 && q.eye[2] > 0);
  assert.equal(bodiesBefore(q.eye, pts, [[0, 0, 0]]), 0, 'heads on the floor are below the line');
  assert.ok(bodiesBefore(q.eye, pts, [[0, 1, 0]]) > 0, 'one on a stage is not');
});

const at = (id: string, x: number, activity: string) => ({ id, p: [x, 0, 0], activity });
const input = (now: number, more: Partial<DirectorInput> = {}): DirectorInput => ({ bodies: [at('ann', 0, 'sit'), at('bob', 2, 'present'), at('cat', 3, 'listen'), at('dan', 60, 'talk'), at('eve', 61, 'talk')], speaking: new Map([['dan', { thread: 't', at: now - 2 }], ['eve', { thread: 't', at: now - 4 }]]), now, landmarks: [], daylight: 1, ...more }) as DirectorInput;
const floors = [{ id: 'n1', focus: 'bob', members: ['bob', 'ann', 'cat'], performs: false, last: -Infinity }];

test('without a floor every choice is as it was; with one its members are in it and nowhere else, and everybody else is offered as before', () => {
  assert.deepEqual(candidates(input(0, { floors: [] })), candidates(input(0)));
  const run = (more: Partial<DirectorInput>) => { const d = new WorldDirector(7, { cast: true }); return Array.from({ length: 800 }, (_, i) => d.choose(input(i / 4, more))?.key); };
  assert.deepEqual(run({ floors: [] }), run({}));
  const c = candidates(input(0, { floors })), had = candidates(input(0));
  assert.deepEqual(c.filter((x) => x.members.includes('bob') || x.members.includes('ann')).map((x) => [x.key, x.focus]), [['floor:n1', 'bob']]);
  assert.deepEqual(c.filter((x) => x.key.startsWith('conversation:')), had.filter((x) => x.key.startsWith('conversation:')));
});

test('a talk that goes on is stayed with, and come back to', () => {
  const d = new WorldDirector(7, { cast: true }), runs: [string, number][] = [];
  for (let i = 0; i < 2400; i++) { const t = i / 4; if (t % 8 === 0) d.noteFresh(t); const k = d.choose(input(t, { floors: [{ ...floors[0]!, last: t - 1 }] }))?.key ?? ''; const last = runs.at(-1); if (last?.[0] === k) last[1] += .25; else runs.push([k, .25]); }
  const own = runs.filter((r) => r[0] === 'floor:n1');
  // (the first: what began at the same moment elsewhere is as fresh, and is visited)
  assert.ok(own.length >= 3 && own.slice(1, -1).every((r) => r[1] >= 60), JSON.stringify(runs));
});
