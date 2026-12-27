// K4 (0.135): the places a worker posts for a node on a course, and the page's reading of them (course-samples.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { COURSE_MAX_PLACES, courseLeaves, coursePlaces, coursesOver, keepPlaces, placeAt, type CourseAt, coursesOn, seatKey } from './course-samples.ts';

test('first day, round 4: a still thing on a course says when it moves on (a balloon at its stop takes off); a moving one says nothing', () => {
  // at its stop for the first 60 s of each 180 s lap, then away
  const lap: CourseAt = (_f, t) => (Number(t) % 180_000_000 < 60_000_000 ? [0n, 0n, 0n, 0n, 0n, 0n] : [0n, 1n, 0n, 0n, 3_000_000n, 0n]);
  const nodes = [{ id: 'balloon', course: new Uint8Array([1]) }, { id: 'bench' }];
  assert.deepEqual(courseLeaves(lap, nodes, 18_000_000), { balloon: 60_000_000 });
  assert.deepEqual(courseLeaves(lap, nodes, 100_000_000), {});
  assert.deepEqual(courseLeaves(() => { throw new Error('course-bad'); }, nodes, 0), {});
});

// #11010: a ride that waits. Its course says when it starts (second byte: s after 5,000 s) and stands for 60 s of each lap after that.
const S = 1_000_000, STOP = 5_000 * S, LAP = 180 * S;
const ride = () => {
  const asked = { n: 0 }, course = (late: number) => new Uint8Array([1, late]);
  const courseAt: CourseAt = (f, t) => { asked.n++; const on = Number(t) - STOP - f[1] * S; return on < 0 || on % LAP >= 120 * S ? [0n, 0n, 0n, 0n, 0n, 0n] : [0n, 1n, 0n, 0n, 3_000_000n, 0n]; };
  const at = (t: number, c: Uint8Array | null = course(0)) => courseLeaves(courseAt, c ? [{ id: 'bus', course: c }] : [], t).bus;
  // the same as a page that has just come is told, which remembers nothing
  const same = (t: number, c: Uint8Array, why: string) => {
    const a = at(t, c), b = courseLeaves((f, x) => courseAt(f, x), [{ id: 'bus', course: c }], t).bus;
    assert.ok(a === undefined || b === undefined ? a === b : Math.abs(a - b) <= 100_000, `${why}, at ${t / S} s: ${a}, not ${b}`);
    return a;
  };
  return { asked, course, at, same };
};

test('#11010: a ride that waits is not looked ahead for anew at each part', () => {
  const { asked, at } = ride();
  assert.equal(at(0), undefined, 'not within ten minutes');
  const first = asked.n;
  for (let t = S / 2; t <= 100 * S; t += S / 2) assert.equal(at(t), undefined);
  assert.ok(asked.n - first <= 100, `${asked.n - first} questions for 200 parts, not ${200 * first}`);
  // the same course read anew from a part is the same course
  asked.n = 0; at(100 * S + 1, new Uint8Array([1, 0]));
  assert.ok(asked.n <= 1, `${asked.n} questions`);
});

test('#11010: what is remembered of a waiting ride is what a page that has just come is told', () => {
  const { course, at, same } = ride();
  for (let t = STOP - 700 * S; t <= STOP + 2 * LAP; t += S / 2) same(t, course(0), 'part after part, over two stops');
  assert.ok(same(STOP - 60 * S, course(9), 'its timetable is changed to a later start')! > STOP + 8 * S);
  assert.ok(same(STOP - 60 * S, course(0), 'and changed back')! <= STOP + 100_000);
  const other = ride();
  assert.ok(other.same(STOP - 60 * S, other.course(30), 'it waits')! > STOP);
  assert.equal(other.same(STOP + S, other.course(0), 'it sets out before it was to'), undefined);
  assert.equal(at(STOP - 50 * S, null), undefined, 'somebody holds it: it is on no course');
  same(STOP - 40 * S, course(0), 'and it is put down on its way again');
  same(STOP + 400 * S, course(0), 'the clock jumps ahead, over a start and a stop');
  assert.ok(same(STOP + 130 * S, course(0), 'it waits at its next stop')! > STOP);
  assert.equal(same(STOP + 10 * S, course(0), 'the time panel goes back to when it was on its way there'), undefined);
  same(STOP - 300 * S, course(0), 'and further, to before it set out');
  same(STOP - 299 * S, course(0), 'and plays on from there');
  same(STOP + LAP - 1, course(0), 'to the last moment of a stop');
});

const up: CourseAt = (_f, t) => [0n, t / 1000n, 0n, 0n, 0n, 0n];   // rises 1 µm each ms of world time

test('a worker posts a node\'s places a step apart, both ends included; a node with no course, or a refused one, is left out', () => {
  const nodes = [{ id: 'a', course: new Uint8Array([1]) }, { id: 'b' }, { id: 'c', course: new Uint8Array([2]) }];
  const read: CourseAt = (f, t) => { if (f[0] === 2) throw new Error('course-bad'); return up(f, t); };
  const p = coursePlaces(read, nodes, 1_050_000, 1_300_000, 100_000);
  assert.deepEqual(Object.keys(p), ['a']);
  assert.deepEqual(p.a.filter((_, i) => i % 4 === 0), [1_000_000, 1_100_000, 1_200_000, 1_300_000]);
});

test('a part from world time 0 to now (a generation\'s first) posts only the newest places, and returns at once', () => {
  const to = 1_795_509_648_850_000;   // live bench-eden's part 0, 24 Nov: from 0 to this
  const t0 = performance.now();
  const p = coursePlaces(up, [{ id: 'a', course: new Uint8Array([1]) }], 0, to);
  const times = p.a.filter((_, i) => i % 4 === 0);
  assert.ok(performance.now() - t0 < 2000);
  assert.equal(times.length, COURSE_MAX_PLACES + 1);
  assert.equal(times.at(-1), to);
  assert.equal(times[0], 1_795_506_048_900_000, 'an hour of steps before the end');
  assert.deepEqual(coursePlaces(up, [{ id: 'a', course: new Uint8Array([1]) }], -Infinity, to), {}, 'no end in time posts nothing');
});

test('the page reads a place between two posted ones, and the first or last outside them', () => {
  const flat = [0, 0, 0, 0, 100, 10, 20, 30];
  assert.deepEqual(placeAt(flat, 50), [5, 10, 15]);
  assert.deepEqual(placeAt(flat, -5), [0, 0, 0]);
  assert.deepEqual(placeAt(flat, 500), [10, 20, 30]);
  assert.equal(placeAt(undefined, 5), null);
});

test('places are kept in time order across parts and dropped before the cut, the last before it kept', () => {
  const held = new Map<string, number[]>();
  keepPlaces(held, { a: [0, 0, 0, 0, 100, 1, 1, 1] });
  keepPlaces(held, { a: [100, 2, 2, 2, 200, 3, 3, 3] });
  assert.deepEqual(held.get('a')!.filter((_, i) => i % 4 === 0), [0, 100, 200], 'the later part\'s place at 100 replaces the earlier one');
  assert.deepEqual(placeAt(held.get('a'), 100), [2, 2, 2]);
  keepPlaces(held, undefined, 150);
  assert.deepEqual(held.get('a')!.filter((_, i) => i % 4 === 0), [100, 200]);
});

test('#4932: over a stretch of the past a thing that sets out twice has both its ways, each from when it was written to when it was put down', () => {
  // two ways: at 10 m from 1 s on, at 20 m from 3 s on; before its own start a way has no place
  const ways: CourseAt = (f, t) => { if (Number(t) < f[0] * 1e6) throw new Error('before-track-start'); return [BigInt(f[1]) * 1_000_000n, t, 0n, 0n, 0n, 0n]; };
  const thing = (course?: Uint8Array) => ({ id: 'a', ...(course ? { course } : {}) }), change = (at: number, n: ReturnType<typeof thing> | null) => ({ at, nodes: n ? [n] : [], removed: n ? [] : ['a'] });
  const first = new Uint8Array([1, 10]), second = new Uint8Array([3, 20]);
  const flat = coursesOver(ways, [thing()], [change(1e6, thing(first)), change(2e6, thing()), change(3e6, thing(second))], 0, 4e6).a;
  const times = flat.filter((_, i) => i % 4 === 0);
  assert.deepEqual([times[0], times.at(-1)], [1e6, 4e6]);
  assert.ok(times.every((t, i) => !i || t > times[i - 1]) && !times.some((t) => t > 2e6 && t < 3e6), 'in time order, nothing between the two');
  assert.deepEqual([1.5, 2.5, 3.5].map((t) => placeAt(flat, t * 1e6)![0] / 1e6), [10, 15, 20]);
  assert.equal(coursesOver(ways, [thing(first)], [change(2e6, null)], 1e6, 4e6).a.at(-4), 2e6, 'none after it was taken out');
  assert.deepEqual(coursesOver(ways, [thing(first)], [], 1e6, 4e6), coursePlaces(ways, [thing(first)], 1e6, 4e6), 'with no change as before');
});

test('#11025: over the quiet after a bundle what is still on its way goes on, and what was put down or taken out does not', () => {
  const ways: CourseAt = (f, t) => [BigInt(f[0]) * t, 0n, 0n, BigInt(f[0]) * 1_000_000n, 0n, 0n];
  const course = (n: number) => new Uint8Array([n]), nodes = [{ id: 'a', course: course(1) }, { id: 'b', course: course(1) }, { id: 'c', course: course(1) }, { id: 'ring', seats: { 0: course(3) } }];
  const changes = [{ at: 1e6, nodes: [{ id: 'a', course: course(2) }, { id: 'b' }], removed: ['c'] }], over = coursesOver(ways, nodes, changes, 0, 2e6), was = JSON.stringify(over);
  const on = coursesOn(ways, over, nodes, changes, 2e6, 60e6), at = (key: string, s: number) => placeAt(on[key], s * 1e6)![0] / 1e6;
  assert.deepEqual([1.5, 2, 30, 60].map((s) => at('a', s)), [3, 4, 60, 120], 'by the way it was given last');
  assert.deepEqual([1, 30].map((s) => at(seatKey('ring', 0), s)), [3, 90], 'the seats of a ring as well');
  assert.deepEqual([at('b', 30), at('c', 30)], [1, 1], 'where they were put down and taken out');
  assert.equal(JSON.stringify(over), was, 'a bundle kept for the next look is as it was');
  assert.equal(coursesOn(ways, over, nodes, changes, 2e6, 2e6), over, 'with no quiet nothing is read');
});
