import assert from 'node:assert/strict';
import test from 'node:test';
import { split } from './split.mjs';

// Two parts of a planted run. The first waited 100 ms for the log, 20 ms more to be cut, 30 ms behind a still world's
// pointer, and took 80 ms of its own; it closed a generation, whose files took 200 ms. The second waited behind those.
// The world's start wrote part 238 as it cut it, with no step of the part writer's.
const world = `
stream-trace part 238 [9000, 9500] ms, 4 entries, whole: cut began 100 ms after its end, handed to its writer in 300 ms
stream-trace step pointer, 100 bytes: handed at 10100 ms, begun 0 ms later, done in 55 ms
stream-trace part 239 [9500, 10000] ms, 4 entries, by rows: cut began 120 ms after its end, handed to its writer in 5 ms
stream-trace step part, 900 bytes: handed at 10125 ms, begun 30 ms later, done in 80 ms
stream-trace step object, 9000 bytes: handed at 10126 ms, begun 109 ms later, done in 100 ms
stream-trace step pointer, 100 bytes: handed at 10130 ms, begun 205 ms later, done in 100 ms
stream-trace part 0 [10000, 10300] ms, 4 entries, by rows: cut began 10 ms after its end, handed to its writer in 5 ms
stream-trace step part, 900 bytes: handed at 10315 ms, begun 120 ms later, done in 200 ms
`;
const disk = `
9990000 110000 7 log-writer fdatasync w/log
10160000 5000 8 stream-files create w/a.tmp
10170000 50000 8 stream-files fsync w/a.tmp
10175000 50000 9 stream-files fsync w/b.tmp
10226000 4000 8 stream-files rename w/a
`;

test('what waits while a generation is made waits for that', () => {
  // The generation is handed over 400 ms after the part that closed it; the next part's cut waits for the thread that
  // makes it, not for the log, which syncs through half of that time.
  const late = world.replace('pointer, 100 bytes: handed at 10130 ms, begun 205 ms later', 'pointer, 100 bytes: handed at 10525 ms, begun 5 ms later')
    .replace('part 0 [10000, 10300] ms, 4 entries, by rows: cut began 10 ms', 'part 0 [10000, 10300] ms, 4 entries, by rows: cut began 230 ms').replace('handed at 10315 ms, begun 120 ms', 'handed at 10535 ms, begun 100 ms');
  const [a, b] = split({ world: late, disk: `${disk}10300000 100000 7 log-writer fdatasync w/log\n` }).rows;
  assert.equal(a.late, 630);
  assert.deepEqual([a.hops.making, a.hops.generation], [290, 105]);
  assert.deepEqual([b.hops.making, b.hops.log, b.hops.world, b.hops.cut], [225, 0, 5, 5]);
});

test('every millisecond of a late part is one hop\'s', () => {
  const s = split({ world, disk });
  const [a, b] = s.rows;
  assert.equal(a.late, 435);
  assert.deepEqual(a.hops, { making: 0, log: 100, world: 20, cut: 5, 'behind part': 0, 'behind pointer': 30, 'behind generation': 0, create: 5, sync: 55, name: 4, rest: 16, generation: 200 });
  assert.equal(b.hops['behind generation'], 120);
  for (const r of s.rows) assert.equal(Object.values(r.hops).reduce((x, y) => x + y, 0), r.late);
  assert.equal(s.over250, 2);
  assert.ok(Math.abs(Object.values(s.share).reduce((x, y) => x + y, 0) - 1) < 1e-9);
});
