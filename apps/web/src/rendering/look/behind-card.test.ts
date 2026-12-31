import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { arrivalMark } from '../../start/arrival-marks.ts';
import { BEHIND_MS, behindCard } from './behind-card.ts';

void test('work behind the arrival card: in turns, from when the world stands, and not once the page is live', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  let early = 0, built = 0, ended = 0, broken = 0; const say = mock.method(console, 'warn', () => {});
  behindCard('start', (until) => { early++; assert.ok(until - performance.now() <= BEHIND_MS); }); behindCard('built', () => { built++; }); const end = behindCard('start', () => { ended++; }); behindCard('start', () => { broken++; throw Error('no'); });
  assert.deepEqual([early, built, ended, broken], [1, 0, 1, 1]); end();
  mock.timers.tick(100); const after = early; assert.ok(after > 1); assert.deepEqual([built, ended, broken], [0, 1, 1]); assert.equal(say.mock.callCount(), 1);
  arrivalMark('entity-built'); await Promise.resolve(); await Promise.resolve(); assert.equal(built, 1);
  arrivalMark('first-live-frame'); const now = [early, built]; mock.timers.tick(1000); assert.deepEqual([early, built], now);
  behindCard('start', () => { early++; }); assert.equal(early, now[0]);
});
