import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EVERY_MS, LEAST_MS, lookClock, type LookTimers } from './look-clock.ts';

/** A clock that goes only when it is told, with timers in their order. */
function clock() {
  let now = 0, n = 0;
  const due = new Map<number, { at: number; f: () => void }>();
  const timers: LookTimers = { now: () => now, set: (f, ms) => { due.set(++n, { at: now + ms, f }); return n; }, clear: (t) => { due.delete(t as number); } };
  const to = (end: number) => {
    for (;;) {
      const first = [...due].filter(([, d]) => d.at <= end).sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
      if (!first) break;
      due.delete(first[0]); now = first[1].at; first[1].f();
    }
    now = end;
  };
  return { timers, to, waiting: () => due.size };
}

test('what a part brings is looked at as soon as it has come, not at the clock\'s next turn', () => {
  const c = clock(), at: number[] = [], l = lookClock(() => at.push(c.timers.now()), c.timers);
  c.to(510);
  assert.deepEqual(at, [200, 400]);
  l.part();
  c.to(511);
  assert.deepEqual(at, [200, 400, 510]);
  c.to(520); l.part(); c.to(620);
  assert.deepEqual(at, [200, 400, 510, 610], 'one that comes right after a look waits a little, not for the clock');
});

test('a page looks no more often than by the clock alone, also with parts that come early and late', () => {
  for (const swing of [0, 30, 60, 90]) {
    const c = clock(); let n = 0;
    const l = lookClock(() => { n++; }, c.timers);
    for (let i = 1; i <= 120; i++) { c.to(i * 500 + (i % 2 ? swing : -swing)); l.part(); }
    c.to(60_500);
    assert.ok(n <= 60_500 / EVERY_MS, `${n} looks in 60.5 s, parts ${swing} ms early and late`);
    assert.ok(n >= 240, `${n} looks: the clock goes on between parts`);
  }
});

test('a page that catches up takes in many parts and looks at them together', () => {
  const c = clock(), at: number[] = [], l = lookClock(() => at.push(c.timers.now()), c.timers);
  for (let i = 1; i <= 100; i++) { c.to(i * 5); l.part(); }
  c.to(700);
  assert.ok(at.length <= 700 / LEAST_MS, `${at.length} looks for 100 parts in half a second`);
  assert.ok(at.some((t) => t >= 500), 'the last one is looked at too');
});

test('a still world is looked at every 200 ms again', () => {
  const c = clock(), at: number[] = [], l = lookClock(() => at.push(c.timers.now()), c.timers);
  c.to(100); l.part(); c.to(3000);
  assert.deepEqual(at.slice(0, 5), [100, 400, 700, 1000, 1200]);
  assert.ok(at.at(-1)! > 2800);
});

test('a look that throws does not end the looking; none comes after the stop', () => {
  const c = clock(); let n = 0;
  const l = lookClock(() => { n++; if (n === 1) throw new Error('once'); }, c.timers);
  assert.throws(() => c.to(200), /once/);
  c.to(1000);
  assert.ok(n > 3);
  const had = n; l.stop(); l.part(); c.to(5000);
  assert.equal(n, had);
  assert.equal(c.waiting(), 0);
});
