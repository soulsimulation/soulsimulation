import assert from 'node:assert/strict';
import { test } from 'node:test';
import { timeLines } from '../subtitles.ts';
import { asBeat, decent, sideOfWay, SPEAKER, speakerShot, speakerShots, standsNow, START, type Body, type Said, type Shot, type Way } from './speaker-shots.ts';

const TICK = 50;
/** `letters` long: said in letters / 15 s, standing 1 s longer (3 to 8 s). */
const line = (soulId: string, at: number, letters = 45, to: string | null = null): Said => ({ key: `${soulId}@${at}`, tick: Math.round(at * 1000 / TICK), soulId, name: soulId, text: 'word '.repeat(Math.ceil(letters / 5)).slice(0, letters - 1) + '.', to });
const body = (x: number, z: number, front: number | null = null, more: Partial<Body> = {}): Body => ({ p: [x, 0, z], front, ...more });
/** A ring of `ids`, each facing its middle. */
const ring = (ids: string[], r = 1, more: Partial<Body> = {}) => new Map(ids.map((id, i) => { const a = i * 2 * Math.PI / ids.length; return [id, body(Math.cos(a) * r, Math.sin(a) * r, a + Math.PI, more)] as const; }));
const run = (said: Said[], bodies: ReadonlyMap<string, Body> | ((t: number) => ReadonlyMap<string, Body>), until: number, acting?: (t: number) => ReadonlySet<string>, way?: Way) =>
  speakerShots(said, (t) => ({ bodies: typeof bodies === 'function' ? bodies(t) : bodies, acting: acting?.(t) }), { from: 0, until, tickMs: TICK, way });
const brief = (shots: Shot[]) => shots.map((s) => `${s.kind}:${s.kind === 'together' ? s.must.join('') : s.lead}@${s.at}`);
/** What holds for every conversation: no picture under 3 s, the lead in it, and no cut over the line between two leads. */
function sound(shots: Shot[], bodies: (t: number) => ReadonlyMap<string, Body>) {
  shots.forEach((s, i) => {
    assert.ok(s.must.includes(s.lead)); const next = shots[i + 1]; if (!next) return;
    assert.ok(next.at - s.at >= SPEAKER.hold - 1e-9, `${s.kind} of ${next.at - s.at} s`);
    if (next.lead === s.lead) return;
    const at = bodies(next.at), a = at.get(s.lead), b = at.get(next.lead); if (!a || !b || a.ride || b.ride) return;
    const x = sideOfWay(a.p, b.p, standsNow(s, a)), y = sideOfWay(a.p, b.p, standsNow(next, b));
    assert.ok(x * y >= 0, `the cut at ${next.at} goes over the line ${s.lead}-${next.lead}`);
  });
}

test('two who talk: the speaker while the line stands, both in between, the next speaker', () => {
  const two = ring(['a', 'b']), { shots, timed } = run([line('a', 1), line('b', 10), line('a', 19)], two, 23.5);
  assert.deepEqual(brief(shots), ['speaker:b@10', 'together:ab@15', 'speaker:a@19'], 'the first line is one alone: nothing before the second');
  assert.equal(shots[0].until - shots[0].at, (timed[1].until - timed[1].from) / 1000 + SPEAKER.linger);
  sound(shots, () => two);
  assert.equal(new Set(shots.map((s) => sideOfWay([-1, 0, 0], [1, 0, 0], standsNow(s, two.get(s.lead)!)))).size, 1, 'one side of the two');
});

test('the times are the subtitles\'', () => {
  const said = [line('a', 1), line('b', 3, 120), line('a', 5), line('c', 6), line('b', 7)];
  assert.deepEqual(run(said, ring(['a', 'b', 'c']), 40).timed.map((t) => [t.line.key, t.until]).slice(0, 2), timeLines(said, TICK).map((t) => [t.line.key, t.until]).slice(0, 2));
});

test('an answer that comes at once is cut to without a picture of both', () => {
  assert.deepEqual(brief(run([line('a', 1), line('b', 6), line('a', 10.5), line('b', 15)], ring(['a', 'b']), 18).shots), ['speaker:b@6', 'speaker:a@10.5', 'speaker:b@15']);
});

test('lines at the same time, and lines faster than 3 s: all of them, held', () => {
  const three = ring(['a', 'b', 'c']);
  const once = run([line('c', 1), line('a', 8), line('b', 8.5)], three, 12).shots;
  assert.equal(once.at(-1)!.kind, 'together'); assert.deepEqual(once.at(-1)!.must, ['a', 'b', 'c']); sound(once, () => three);
  const fast = run([0, 2, 4, 6, 8, 10, 12].map((t, i) => line('abc'[i % 3], 1 + t, 20)), three, 14).shots; sound(fast, () => three);
  assert.equal(fast.at(-1)!.kind, 'together'); assert.ok(fast.length <= 2, brief(fast).join(' '));
});

test('two to five speakers: never under 3 s, never over the line, and always somebody who speaks', () => {
  for (const n of [2, 3, 4, 5]) for (const seed of [1, 2, 3, 4, 5, 6]) {
    const ids = 'abcde'.slice(0, n).split(''), at = ring(ids, 0.6 + n * 0.25); let r = seed * 7919, t = 1; const next = () => (r = r * 48271 % 2147483647) / 2147483647, said: Said[] = [];
    for (let i = 0; i < 30; i++) { said.push(line(ids[Math.floor(next() * n)], Math.round(t * 20) / 20, 15 + Math.floor(next() * 100))); t += 0.3 + next() * 12; }
    const { shots } = run(said, at, t + 5); sound(shots, () => at); assert.ok(shots.length > 5);
  }
});

test('what is said later changes nothing before', () => {
  const at = ring(['a', 'b', 'c']), said = [line('a', 1), line('b', 5), line('c', 7), line('a', 14, 100), line('b', 15), line('c', 30), line('a', 36)];
  const whole = run(said, at, 40).shots;
  for (const t of [6, 8, 14.5, 20, 31]) assert.deepEqual(run(said.filter((l) => l.tick * TICK <= t * 1000), at, t).shots.map((s) => [s.kind, s.lead, s.at]), whole.filter((s) => s.at <= t).map((s) => [s.kind, s.lead, s.at]));
});

test('nothing: one line in 30 s, a long silence, nobody in the scene', () => {
  const two = ring(['a', 'b']);
  assert.deepEqual(run([line('a', 1), line('b', 35), line('a', 70)], two, 80).shots, []);
  const over = run([line('a', 1), line('b', 6)], two, 60); assert.equal(over.shots.at(-1)!.until, 36.25, '30 s after the last line began'); assert.equal(over.rests.at(-1)!.why, 'over');
  const gone = run([line('a', 1), line('b', 6)], new Map(), 12); assert.deepEqual(gone.shots, []); assert.equal(gone.rests.at(-1)!.why, 'nobody');
});

test('nothing while somebody is in the middle of an action: the picture stays, and the talk is taken up after it', () => {
  const said = [line('a', 1), line('b', 8), line('a', 13), line('b', 18)], { shots, rests } = run(said, ring(['a', 'b']), 21, (t) => new Set(t >= 7 && t < 16 ? ['z'] : []));
  assert.deepEqual(rests.filter((r) => r.why === 'action').map((r) => [r.from, r.until]), [[8, 16]], 'before the second line there is nothing anyway');
  assert.ok(shots.every((s) => s.at < 7 || s.at >= 16), brief(shots).join(' ')); assert.ok(shots.some((s) => s.at === 16));
});

test('somebody else\'s cut counts: no picture of ours within 3 s of it', () => {
  const lines = [{ key: '1', soulId: 'a', from: 1, until: 5 }, { key: '2', soulId: 'b', from: 8, until: 12 }], bodies = ring(['a', 'b']);
  assert.equal(speakerShot(START, { t: 8, lines, bodies, cutAt: 6 }).nothing, 'held'); assert.equal(speakerShot(START, { t: 9, lines, bodies, cutAt: 6 }).picture?.lead, 'b');
  const ours = speakerShot(START, { t: 8, lines, bodies }), gone = speakerShot(ours.state, { t: 9, lines, bodies, cutAt: 8.5 });
  assert.equal(gone.nothing, 'held', 'what was cut away from is not on screen any more'); assert.equal(speakerShot(gone.state, { t: 11.5, lines, bodies, cutAt: 8.5 }).cut, true);
});

test('a moving car: one picture of all aboard, however they talk; one who stands beside the road is not in it', () => {
  const car = (t: number) => new Map<string, Body>([...['a', 'b', 'c'].map((id, i) => [id, body(t * 8 + i % 2, i, 0, { ride: 'car' })] as const), ['d', body(2, 5, 0)]]);
  const { shots } = run([line('a', 1), line('b', 5), line('c', 9), line('a', 13), line('b', 22), line('c', 26)], car, 30);
  assert.deepEqual(brief(shots), ['together:abc@5'], 'a third who speaks up is no cut'); assert.ok(shots.every((s) => s.line === null && s.scale === 'M'));
});

test('one walks while talking: it stays in the picture; out of reach the two are no longer shown together', () => {
  const at = (t: number) => new Map([['a', body(0, 0, 0)], ['b', body(1 + Math.max(0, t - 6) * 1.4, 0, 0)]]);
  const { shots } = run([line('a', 1), line('b', 6), line('b', 12), line('a', 24), line('b', 30)], at, 36); sound(shots, at);
  assert.ok(shots.filter((s) => s.at > 12).every((s) => s.must.length === 1), brief(shots).join(' '));
});

test('two who call to one another from far apart: still one side', () => {
  const far = new Map([['a', body(0, 0, Math.PI / 2)], ['b', body(30, 0, -Math.PI / 2)]]), { shots } = run([line('a', 1), line('b', 6), line('a', 11), line('b', 16), line('a', 21)], far, 24);
  assert.ok(shots.length >= 4); sound(shots, () => far); assert.equal(new Set(shots.map((s) => sideOfWay([0, 0, 0], [30, 0, 0], standsNow(s, far.get(s.lead)!)))).size, 1);
  assert.ok(shots.every((s) => sideOfWay([0, 0, 0], [30, 0, 0], standsNow(s, far.get(s.lead)!)) === s.side * (s.lead === 'a' ? 1 : -1)), 'and each stands on the side it names');
});

test('indoors: a tiny room is one picture; who is in another room is not in the picture of all', () => {
  const said = [line('a', 1), line('b', 6), line('a', 15), line('b', 24)], tiny = { room: { id: 1, size: 'tiny' } } as const, room = { room: { id: 1, size: 'room' } } as const;
  assert.deepEqual(brief(run(said, ring(['a', 'b'], 0.6, tiny), 28).shots), ['together:ab@6']);
  assert.deepEqual(brief(run(said, ring(['a', 'b'], 0.8, room), 28).shots).slice(0, 3), ['speaker:b@6', 'together:ab@11', 'speaker:a@15']);
  const apart = new Map([['a', body(0, 0, 0, room)], ['b', body(1, 0, 0, { room: { id: 2, size: 'room' } })]]);
  assert.ok(run(said, apart, 28).shots.every((s) => s.kind === 'speaker'));
});

test('the listener: in a longer silence, the one spoken to, once in a while; when it answers there is no cut', () => {
  const three = ring(['a', 'b', 'c']), { shots } = run([line('a', 1), line('b', 8, 45, 'c'), line('c', 21, 45, 'b'), line('b', 38, 45, 'a')], three, 50);
  assert.deepEqual(brief(shots).slice(0, 3), ['speaker:b@8', 'together:abc@13', 'listener:c@18']); assert.equal(shots[2].until, 26, 'from the silence through its answer');
  assert.equal(shots.slice(3).filter((s) => s.kind === 'listener').length, 0, 'once in a conversation'); sound(shots, () => three);
});

const past = (said: Said[], bodies: Parameters<typeof run>[1], until: number, acting?: (t: number) => ReadonlySet<string>) => run(said, bodies, until, acting, 'shoulder');
const pairs = (shots: Shot[]) => shots.map((s) => `${s.kind === 'together' ? 'all:' : ''}${s.kind === 'shoulder' ? s.must.join('>') : s.must.join('')}@${s.at}`);

test('over the shoulder: one picture until somebody else speaks, one cut for each change of speaker, from one side', () => {
  const two = ring(['a', 'b']), { shots } = past([line('a', 1), line('b', 10), line('b', 28), line('a', 45), line('b', 62)], two, 80); sound(shots, () => two);
  assert.deepEqual(pairs(shots), ['b>a@10', 'a>b@45', 'b>a@62']); assert.equal(shots[0].until, 45, 'the silences and its second line too');
  assert.equal(new Set(shots.map((s) => sideOfWay([-1, 0, 0], [1, 0, 0], standsNow(s, two.get(s.lead)!)))).size, 1);
  for (const s of shots) {
    const [lead, other] = s.must.map((id) => two.get(id)!), eye = standsNow(s, lead), to = (b: Body) => Math.atan2(b.p[2] - eye[1], b.p[0] - eye[0]), off = (a: number) => Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) / Math.PI * 180;
    assert.ok(off(Math.atan2(eye[1] - lead.p[2], eye[0] - lead.p[0]) - lead.front!) <= 45, 'the face'); assert.ok(off(Math.atan2(eye[1] - other.p[2], eye[0] - other.p[0]) - other.front!) >= 90, 'the back or the profile');
    const apart = off(to(lead) - to(other)); assert.ok(apart > 10 && apart < 45, `both in one picture, neither before the other: ${apart}`);
  }
});

test('over the shoulder, three to five: whom it speaks to, else the nearest; all after 20 s of silence', () => {
  const three = new Map([['a', body(0, 0)], ['b', body(1, 0)], ['c', body(0, 2)]]);
  const { shots } = past([line('b', 1), line('a', 6, 45, 'c'), line('b', 20), line('a', 60)], three, 62); sound(shots, () => three);
  assert.deepEqual(pairs(shots), ['a>c@6', 'b>a@20', 'all:abc@44'], 'silent since 24');
  for (const n of [3, 4, 5]) for (const seed of [1, 2, 3, 4]) {
    const ids = 'abcde'.slice(0, n).split(''), at = ring(ids, 0.6 + n * 0.25); let r = seed * 7919, t = 1; const next = () => (r = r * 48271 % 2147483647) / 2147483647, said: Said[] = [];
    for (let i = 0; i < 30; i++) { said.push(line(ids[Math.floor(next() * n)], Math.round(t * 20) / 20, 15 + Math.floor(next() * 100))); t += 3 + next() * 12; }
    const changes = said.slice(2).filter((l, i) => l.soulId !== said[i + 1].soulId).length, s = past(said, at, t).shots; sound(s, () => at);
    assert.ok(s.every((x) => x.kind !== 'together') && s.length <= changes + 1, `${s.length} pictures, ${changes} changes of speaker`);
  }
});

test('over the shoulder: all when one comes or goes, not when one who stood by speaks', () => {
  const said = [line('a', 1), line('b', 6), line('c', 14), line('a', 22), line('b', 30)], by = ring(['a', 'b', 'c']);
  assert.deepEqual(pairs(past(said, by, 34).shots).map((x) => x[0]), ['b', 'c', 'a', 'b']);
  const at = (t: number) => new Map([['a', body(0, 0)], ['b', body(1, 0)], ['c', body(0, t < 18 ? 1 : 1 + (t - 18) * 4)]]), gone = past(said, at, 34).shots; sound(gone, at);
  assert.deepEqual(pairs(gone), ['b>a@6', 'c>a@14', 'all:ab@20.25', 'a>b@23.25', 'b>a@30']);
});

test('over the shoulder: at once or faster than 3 s the picture stays; a moving car and a tiny room are one picture; far apart, each alone', () => {
  const two = ring(['a', 'b']);
  assert.deepEqual(pairs(past([line('a', 1), line('b', 6), line('a', 6.5)], two, 9).shots), ['b>a@6']);
  assert.ok(past([1, 3, 5, 7, 9, 11, 13].map((t, i) => line('ab'[i % 2], t, 20)), two, 14).shots.length <= 2);
  const said = [line('a', 1), line('b', 6), line('a', 15), line('b', 24)];
  for (const more of [{ ride: 'car' }, { room: { id: 1, size: 'tiny' } }] as const) assert.deepEqual(pairs(past(said, ring(['a', 'b'], 0.6, more), 50).shots), ['all:ab@6']);
  const far = new Map([['a', body(0, 0)], ['b', body(30, 0)]]); assert.deepEqual(pairs(past(said, far, 28).shots), ['b@6', 'a@15', 'b@24']);
});

test('in the words of the stage and the planner', () => {
  const [a, b] = run([line('a', 1), line('b', 8)], ring(['a', 'b']), 14).shots, near = asBeat(a, 'talk:1'), all = asBeat(b, 'talk:1');
  assert.deepEqual([near.beat.kind, near.beat.lead, near.beat.scale, near.beat.on], ['member', 'b', 'C', 'speaker']); assert.deepEqual([all.beat.kind, all.beat.lead, all.beat.scale, all.beat.on], ['scene', 'talk:1', 'M', 'group']);
  assert.equal(near.scene.id, all.scene.id); assert.ok(Math.abs(Math.sin(near.scene.line! - all.scene.line!)) < 1e-9, 'one line for the two');
});

test('a pose that is too near, or has a face where the words stand, is not decent', () => {
  const heads = new Map([['a', { feet: [0, 0, 0] as [number, number, number], head: 1.75 }], ['b', { feet: [0, 0, 1] as [number, number, number], head: 1.75 }]]), p = { lead: 'a', must: ['a'] };
  const from = (d: number, look = 1.3) => ({ eye: [d, 1.5, 0] as [number, number, number], look: [0, look, 0] as [number, number, number], fov: 40 });
  assert.equal(decent(p, from(2.2), heads), true); assert.equal(decent(p, from(0.9), heads), false, 'less than half a body'); assert.equal(decent(p, from(2.2, 2.6), heads), false, 'the face is under the words');
  assert.equal(decent({ lead: 'a', must: ['a', 'c'] }, from(3), heads), false, 'one who must be shown is not there');
});
