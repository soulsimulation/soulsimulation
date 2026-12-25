import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { arrivalMark } from '../../arrival-marks.ts';
import { BEHIND_MS, behindCard, frameShare, LookAgain, shotPage } from './behind-card.ts';
import { placeModel, type PlacedModel } from '../../gen-mesh/placed-models.ts';

void test('several who work behind the card share its turns, each in its time, and one that ends leaves them to the others', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); let now = performance.now(); const from = now; t.mock.method(performance, 'now', () => now);
  const had = [0, 0, 0], ends = had.map((_, i) => behindCard('start', (until) => { had[i] += until - now; now = until; })); had.fill(0); const began = now;
  for (let i = 0; i < 30; i++) t.mock.timers.tick(14); assert.ok(Math.abs(now - began - 30 * BEHIND_MS) < 1e-6, 'one turn at a time'); assert.ok(had.every((ms) => Math.abs(ms - 10 * BEHIND_MS) < 1e-6), String(had));
  ends[1](); const [a, b, c] = had; for (let i = 0; i < 4; i++) t.mock.timers.tick(14); assert.ok(had[1] === b && had[0] > a && had[2] > c); ends[0](); ends[2](); const last = now; for (let i = 0; i < 4; i++) t.mock.timers.tick(14); assert.equal(now, last); assert.ok(now > from);
});
void test('a frame\'s share: a whole turn while the card hides it; which page is a ?shot page', () => {
  assert.deepEqual([frameShare(2, 0.016, 'full'), frameShare(2, 0.05, 'full'), frameShare(24, 0.016, 'full'), frameShare(2, 0.016, 'phone')], [BEHIND_MS, BEHIND_MS, 24, 2]);
  assert.deepEqual(['?look=next&shot=1', '?shot', '?look=next', ''].map((s) => shotPage(s)), [true, true, false, false]);
});
void test('the scene is walked again when a file came, and else every so often', () => {
  const again = new LookAgain(2000), file = () => placeModel({ gltf: {} } as PlacedModel); assert.equal(again.due(0), true); assert.deepEqual([again.due(1000), again.dueForFile(1000)], [false, false]);
  file(); assert.equal(again.due(1000), true, 'at once'); file(); assert.deepEqual([again.due(1100), again.due(1250)], [false, true], 'not for each of many'); assert.deepEqual([again.dueForFile(9000), again.due(3249), again.due(3250)], [false, false, true]); again.forget(); assert.equal(again.due(3251), true);
});
void test('work behind the arrival card: in turns, from when the world stands, and not once the page is live', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  let early = 0, built = 0, ended = 0, broken = 0; const say = mock.method(console, 'warn', () => {});
  behindCard('start', (until) => { early++; assert.ok(until - performance.now() <= BEHIND_MS); }); behindCard('built', () => { built++; }); const end = behindCard('start', () => { ended++; }); behindCard('start', () => { broken++; throw Error('no'); });
  assert.deepEqual([early, built, ended, broken], [1, 0, 1, 1]); end();
  mock.timers.tick(100); const after = early; assert.ok(after > 1); assert.deepEqual([built, ended, broken], [0, 1, 1]); assert.equal(say.mock.callCount(), 1);
  arrivalMark('entity-built'); await Promise.resolve(); await Promise.resolve(); assert.equal(built, 1);
  arrivalMark('first-live-frame'); const now = [early, built]; mock.timers.tick(1000); assert.deepEqual([early, built], now);
  behindCard('start', () => { early++; }); assert.equal(early, now[0]);
  assert.deepEqual([0.008, 0.016, 0.04].map((dt) => frameShare(2, dt, 'full')), [4, 2, 1], 'in the open more on a quick page, less on a slow one');
});
