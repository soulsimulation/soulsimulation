// #10938: what Broadcast makes of an activity that one has the floor of: what the director is offered, and which picture is taken when.
import assert from 'node:assert/strict';
import test from 'node:test';
import { FLOOR, FloorPage, type FloorActivity } from './floor-page.ts';
import { candidates, WorldDirector, type DirectorInput } from './WorldDirector.ts';

type Body = { p: number[]; yaw: number; activity: string };
const talk = (holders: string[], members = ['ann', 'bob', 'cat']): FloorActivity => ({ id: 'n1', floor: { holders, started: true, members: members.map((body) => ({ body, role: null })) } });
const body = (x: number, z: number, activity = 'sit'): Body => ({ p: [x, 0, z], yaw: 0, activity });
const CLOSE = { ann: body(0, 0), bob: body(1, 0), cat: body(0, 1) }, HALL = { ...CLOSE, cat: body(0, 12) };
const none = new Map<string, { at: number }>();
/** The pictures of `seconds`: who, the whole or not, when. */
function film(seconds: number, at: (t: number) => { holders: string[]; says?: string; bodies?: Record<string, Body> }, refuse: (whole: boolean) => boolean = () => false) {
  const p = new FloorPage(), out: [number, string][] = []; let was: unknown = null, cut = -Infinity;
  for (let t = 0; t < seconds; t += .25) {
    const { holders, says, bodies = CLOSE } = at(t), on = p.on([talk(holders)], bodies, none, t)[0];
    let b = on ? p.beat(on.id, new Map(says ? [[says, t - 1]] : []), bodies, t, cut) : null;
    if (!on) p.leave();
    while (b && b.beat !== was && refuse(!!b.beat.wide)) b = p.unread(t) ? p.beat('n1', new Map(), bodies, t, cut) : null;
    if ((b?.beat ?? null) !== was || !out.length) { was = b?.beat ?? null; cut = t; out.push([t, b ? b.beat.wide ? 'whole' : b.lead : '-']); }
  }
  return out;
}

test('it is offered while one alone has the floor, with others, and a moment longer; else what goes on there is filmed as ever', () => {
  const p = new FloorPage(), on = (a: FloorActivity, t: number, bodies: Record<string, Body> = CLOSE) => p.on([a], bodies, none, t).map((x) => x.members.join());
  assert.deepEqual(on(talk(['bob']), 0), ['bob,ann,cat']);
  assert.deepEqual(on(talk([]), FLOOR.gap), ['bob,ann,cat'], 'the floor passes on');
  assert.deepEqual(on(talk([]), FLOOR.gap + .1), []);
  for (const a of [talk(['ann', 'bob']), talk([]), talk(['bob'], ['bob']), { ...talk(['bob']), floor: null }, { id: 'n1', floor: { ...talk(['bob']).floor!, started: false } }]) assert.deepEqual(new FloorPage().on([a], CLOSE, none, 0), []);
  for (const act of ['walk', 'dance', 'play-tennis']) assert.deepEqual(new FloorPage().on([talk(['bob'])], { ...CLOSE, bob: body(1, 0, act) }, none, 0), [], act);
});

test('one speaks on: the face, the few together now and then, no picture shorter than its time; in a hall the face alone', () => {
  const near = film(120, () => ({ holders: ['bob'], says: 'bob' }));
  assert.deepEqual(near.slice(0, 4).map((c) => c[1]), ['bob', 'whole', 'bob', 'bob']);
  for (const c of [near, film(120, () => ({ holders: ['bob'], bodies: HALL }))]) for (let i = 1; i < c.length; i++) assert.ok(c[i]![0] - c[i - 1]![0] >= FLOOR.cut, c.join(' '));
  assert.ok(film(120, () => ({ holders: ['bob'], bodies: HALL })).every((c) => c[1] === 'bob'));
});

test('the floor stood empty for longer than its moment: it goes on with the face of who has it next, not with the whole', () => {
  const c = film(60, (t) => ({ holders: t < 10 ? ['bob'] : t < 30 ? [] : ['cat'] }));
  assert.deepEqual(c.slice(0, 3).map((x) => x[1]), ['bob', '-', 'cat']); assert.ok(c[2]![0] <= 30.25, c.join(' '));
});

test('another has it, or speaks while who has it is silent: that face next', () => {
  const faces = (c: [number, string][]) => c.map((x) => x[1]).filter((x) => x !== 'whole');
  assert.deepEqual(faces(film(30, (t) => ({ holders: [t < 12 ? 'bob' : 'ann'], bodies: HALL }))).slice(0, 2), ['bob', 'ann']);
  assert.deepEqual(faces(film(20, (t) => ({ holders: ['bob'], says: t < 12 ? 'bob' : 'cat', bodies: HALL }))), ['bob', 'cat']);
});

test('with no near place the whole becomes the face, and the face is left to the page for a while; so is one who walks off', () => {
  assert.ok(film(60, () => ({ holders: ['bob'] }), (whole) => whole).every((c) => c[1] === 'bob'));
  assert.ok(film(60, () => ({ holders: ['bob'] }), () => true).every((c) => c[1] === '-'));
  const c = film(20, (t) => ({ holders: ['bob'], bodies: { ...HALL, bob: body(1 + Math.max(0, t - 9), 0, t < 9 ? 'talk' : 'walk') } }));
  assert.deepEqual(c.map((x) => x[1]), ['bob', '-']); assert.ok(c[1]![0] <= 11, c.join(' '));
});

const at = (id: string, x: number, activity: string) => ({ id, p: [x, 0, 0], activity });
const input = (now: number, more: Partial<DirectorInput> = {}): DirectorInput => ({ bodies: [at('ann', 0, 'sit'), at('bob', 2, 'present'), at('cat', 3, 'listen'), at('dan', 60, 'talk'), at('eve', 61, 'talk')], speaking: new Map([['dan', { thread: 't', at: now - 2 }], ['eve', { thread: 't', at: now - 4 }]]), now, landmarks: [], daylight: 1, ...more }) as DirectorInput;
const floors = [{ id: 'n1', focus: 'bob', members: ['bob', 'ann', 'cat'], last: -Infinity }];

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
