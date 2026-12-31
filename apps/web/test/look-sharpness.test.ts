import test from 'node:test';
import assert from 'node:assert/strict';
import { LookSharpness, pace, SHARP } from '../src/drawing/look-sharpness.ts';

/** What a picture took on an M1 Pro, by pixel ratio, in three large worlds with the look (ms); between them it goes with the pixels. */
const EDEN = [[1.22, 21.7], [1.44, 25], [1.7, 29.4], [2, 35.7]], MARTIANS = [[1.22, 23.8], [1.44, 29.4], [1.7, 35.7], [2, 40]], EASY = [[1.22, 12], [2, 14]];
const costs = (world: number[][], ratio: number) => { const i = Math.min(world.length - 1, Math.max(1, world.findIndex(([r]) => r >= ratio))), [r0, m0] = world[i - 1], [r1, m1] = world[i]; return m0 + (m1 - m0) * (ratio ** 2 - r0 ** 2) / (r1 ** 2 - r0 ** 2); };
type Part = [seconds: number, ms: (ratio: number, t: number) => number];
/** A visit: how long a picture takes in each part of it; on a display of `hz` the page begins one at the first turn after the last but one is done. */
function visit(parts: Part[], { hz = 0, start = 2, most = 2 } = {}) {
  const rule = new LookSharpness(most, 0.5), log: { t: number; ratio: number }[] = []; let t = 1000, ratio = start, took = 0, done = t, frames = 0;
  for (const [seconds, ms] of parts) for (const end = t + seconds * 1000; t < end;) {
    const to = rule.next(t, took, ratio); if (to) { ratio = to.ratio; log.push({ t: (t - 1000) / 1000, ratio }); }
    const before = done; done = Math.max(done, t) + ms(ratio, (t - 1000) / 1000); const next = hz ? Math.max(t + 1000 / hz, Math.ceil(before * hz / 1000 - 1e-6) * 1000 / hz) : done; took = next - t; t = next; frames++;
  }
  return { ratio, log, frames };
}
const changes = (log: { t: number }[], apart: number) => log.every((e, i) => !i || e.t - log[i - 1].t >= apart);

test('the pace leaves stops out, and takes the mean where a display knows only two lengths', () => {
  assert.equal(pace([20, 20]), null); assert.equal(pace([20, 20, 20, 20, 400, 20])!.ms, 20);
  assert.ok(Math.abs(pace([16.7, 33.3, 16.7, 33.3, 16.7, 33.3])!.ms - 25) < 0.1);
});
for (const hz of [0, 60, 120]) for (const [name, world, low, high, least] of [['Eden', EDEN, 1.44, 1.44, 38], ['Little Martians', MARTIANS, 1.02, 1.2, 41]] as const)
  test(`${name} on an M1 Pro, display ${hz || 'without turns'}: one step within two seconds, then at rest for ten minutes`, () => {
    const { ratio, log } = visit([[600, (r) => costs(world, r)]], { hz });
    assert.ok(log[0].t < 2, JSON.stringify(log)); assert.ok(ratio >= low && ratio <= high, JSON.stringify(log)); assert.ok(log.length <= 2 && changes(log, 10), JSON.stringify(log));
    const now = 1000 / costs(world, ratio); assert.ok(now >= least && now < 50, `${now} a second`);
  });
test('a quick machine never moves, whatever stops there are', () => {
  let n = 0; assert.deepEqual(visit([[120, () => ++n % 40 ? 14 : 300]], { hz: 60 }).log, []); assert.deepEqual(visit([[120, (r) => costs(EASY, r)]], { hz: 120 }).log, []);
});
test('programs that stop the page in the first seconds do not make a quick view soft', () => {
  let n = 0; assert.deepEqual(visit([[5, () => ++n % 5 ? 17 : 180], [60, () => 17]]).log, []);
});
test('a view that swings around the limit does not make it swing', () => {
  // panning: dear and cheap views in turn, six seconds each
  const { log } = visit([[300, (r, t) => costs(EDEN, r) * (Math.floor(t / 6) % 2 ? 1.12 : 0.92)]], { hz: 60 });
  assert.ok(log.length <= 4 && changes(log, 10), JSON.stringify(log)); assert.ok(log.filter((e, i) => i && e.ratio > log[i - 1].ratio).length <= 1, JSON.stringify(log));
});
test('from a dear view into an easy one it comes back up, once and slowly', () => {
  const { ratio, log } = visit([[60, (r) => costs(MARTIANS, r)], [120, (r) => costs(EASY, r)]], { hz: 60 });
  assert.equal(ratio, 2, JSON.stringify(log)); assert.ok(log.filter((e) => e.t > 60).every((e) => e.t > 78) && changes(log, 10), JSON.stringify(log));
});
test('a size that proved too much is given back after ten seconds and left alone for two minutes, then longer', () => {
  // sixty a second up to 1.3, and suddenly thirty above it: nobody could have worked that out
  const { log } = visit([[900, (r) => r > 1.3 ? 33.3 : 16.6]], { hz: 60, start: 1.2 }), ups = log.filter((e, i) => i && e.ratio > log[i - 1].ratio);
  assert.ok(changes(log, 9.9), JSON.stringify(log)); assert.ok(ups.length <= 4, JSON.stringify(log)); assert.ok(ups.slice(1).every((e, i) => e.t - ups[i].t > 120), JSON.stringify(log));
});
test('where the pixels are not what takes the time it stays, or goes back to, sharp', () => {
  for (const ms of [34, 40, 45, 60]) { const { ratio, log } = visit([[60, () => ms]]); assert.equal(ratio, 2, `${ms} ${JSON.stringify(log)}`); assert.ok(log.length <= 3 && log.at(-1)!.t < 25, `${ms} ${JSON.stringify(log)}`); }
});
test('a machine far too slow goes under one pixel a point only as far as 30 a second need', () => {
  const of = (full: number) => (r: number) => 4 + full * r * r / 4;
  const one = visit([[120, of(110)]]); assert.equal(one.ratio, 1, JSON.stringify(one.log)); const less = visit([[120, of(200)]]); assert.ok(less.ratio < 0.85 && less.ratio > 0.65, JSON.stringify(less.log)); assert.equal(visit([[240, of(2000)]]).ratio, 0.5);
});
test('pictures that hold a first draw, one in two of the first seconds, are not taken for a slow machine', () => {
  let n = 0; const { log } = visit([[3, () => n++ % 2 ? 60 : 17], [120, () => 17]]);
  assert.deepEqual(log, []);
});
test('after the first step four seconds of an easy view do not bring it back up, only to go down again', () => {
  const { log } = visit([[12, (r) => costs(MARTIANS, r)], [4, (r) => costs(EASY, r)], [30, (r) => costs(MARTIANS, r)]], { hz: 60 });
  assert.equal(log.length, 1, JSON.stringify(log));
});
test('a machine that was only busy with the opening is back at full sharpness soon', () => {
  const { ratio, log } = visit([[12, (r) => costs(MARTIANS, r)], [60, (r) => costs(EASY, r)]]);
  assert.equal(ratio, 2); assert.ok(log.length <= 3 && log.at(-1)!.t < 24, JSON.stringify(log)); assert.ok(changes(log, 10));
});
test('the first look counts the quicker pictures only, so what comes after it does not send the page back up to full size', () => {
  // Little Martians on an M1 Pro: 29 ms a picture between first draws, then 30 to 33 at 1.6 and 36 at 2
  let n = 0; const { ratio, log } = visit([[1.6, () => ++n % 3 ? 29 : 80], [100, (r) => costs(MARTIANS, r) * 0.95]]);
  assert.ok(log.length > 1 && log[0].t < 2 && log[0].ratio > 1.5, JSON.stringify(log)); assert.ok(log.every((e) => e.ratio < 1.7) && ratio <= 1.44, JSON.stringify(log));
});
test('a machine still busy when the second step is due comes back soon as well', () => {
  const { ratio, log } = visit([[15, () => 34], [40, (r) => costs(EASY, r)]]); assert.equal(ratio, 2, JSON.stringify(log)); assert.ok(log.at(-1)!.t < 35, JSON.stringify(log));
});
test('another view right after the first step is not taken for what the pixels cost: Eden stays as sharp as it was before', () => {
  // the page's own film: the views after the step are up to a fifth dearer than the one before it
  for (const dearer of [1, 1.05, 1.1]) { const { ratio, log } = visit([[1.6, (r) => costs(EDEN, r) * 0.88], [4, (r) => costs(EDEN, r) * dearer], [90, (r, t) => costs(EDEN, r) * (Math.floor(t / 5) % 2 ? 1.05 : 0.92)]], { hz: 60 });
    assert.equal(ratio, SHARP, `${dearer} ${JSON.stringify(log)}`); assert.ok(log.length <= 3 && log.every((e) => e.ratio >= SHARP), `${dearer} ${JSON.stringify(log)}`); }
});
test('out of a dear view it comes back up to 1.44 where 40 a second hold there, and stays', () => {
  const { ratio, log } = visit([[60, (r) => costs(MARTIANS, r)], [300, (r) => costs(EDEN, r) * 0.96]], { hz: 60 });
  assert.equal(ratio, SHARP, JSON.stringify(log)); assert.ok(log.filter((e) => e.t > 60).length === 1 && changes(log, 10), JSON.stringify(log));
});
test('a small step down is not undone because the next view is a little dearer', () => {
  const { ratio, log } = visit([[4.3, (r) => costs(EDEN, r) * 0.95], [30, (r) => costs(EDEN, r) * 1.04]], { start: 1.55 });
  assert.equal(ratio, SHARP, JSON.stringify(log)); assert.equal(log.length, 1, JSON.stringify(log));
});
test('dear and easy views in turn, each longer than the steady time, do not take it up and down with them', () => {
  for (const each of [20, 30, 60]) { const { log } = visit([[600, (r, t) => costs(EDEN, r) * 1.03 * (Math.floor(t / each) % 2 ? 1.05 : 0.95)]], { hz: 60 }), ups = log.filter((e, i) => i && e.ratio > log[i - 1].ratio);
    assert.ok(ups.length <= 4 && ups.slice(1).every((e, i) => e.t - ups[i].t > 100), `${each} s: ${JSON.stringify(log)}`); }
});
test('from one pixel a point it comes back to 1.44 in one step', () => {
  const { log } = visit([[60, (r) => costs(EDEN, r) * 0.96]], { hz: 60, start: 1 }); assert.deepEqual(log.map((e) => e.ratio), [SHARP]);
});
test('where the processor takes the time, small steps down are found out and taken back', () => {
  for (const ms of [24.6, 25.4]) { const { ratio, log } = visit([[240, () => ms]]); assert.equal(ratio, 2, `${ms} ${JSON.stringify(log)}`); }
});
test('a much dearer view, minutes after a small step, still brings it down for good', () => {
  const { log } = visit([[4.3, (r) => costs(EDEN, r) * 0.95], [95.7, (r) => costs(EDEN, r) * 1.04], [60, (r) => costs(EDEN, r) * 1.3]], { start: 1.55 });
  assert.ok(log.filter((e) => e.t > 100).every((e) => e.ratio < SHARP), JSON.stringify(log));
});
