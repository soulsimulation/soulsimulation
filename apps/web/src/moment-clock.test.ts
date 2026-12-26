import assert from 'node:assert/strict';
import test from 'node:test';
import { asItWasAt, momentAgo, momentClock, momentDay, zoneName } from './moment-clock.ts';

test('the moment clock reads to the second, and Back 1 min moves it back exactly one minute', () => {
  const at = Date.UTC(2026, 10, 24, 16, 31, 7);
  assert.equal(momentClock(at, 'UTC', 'en-US'), '4:31:07 PM');
  assert.equal(momentClock(at - 60_000, 'UTC', 'en-US'), '4:30:07 PM');
  assert.equal(momentClock(at, 'America/New_York', 'en-US'), '11:31:07 AM');
  assert.equal(momentDay(at, 'UTC', 'en-US'), 'Tue, Nov 24');
  assert.equal(momentClock(NaN), '');
  assert.equal(momentClock(at, 'Not/A_Zone', 'en-US').length > 0, true, 'an unknown zone falls back to the viewer\'s');
});

test('a zone is said short, summer and winter', () => {
  const winter = Date.UTC(2026, 11, 25, 5), summer = Date.UTC(2026, 6, 25, 5);
  assert.equal(zoneName(winter, 'America/Los_Angeles'), 'PST');
  assert.equal(zoneName(summer, 'America/Los_Angeles'), 'PDT');
  assert.equal(zoneName(winter, 'America/New_York'), 'EST');
  assert.equal(zoneName(winter, 'Not/A_Zone').length > 0, true);
  assert.equal(zoneName(NaN), '');
});

test('how long ago a moment was', () => {
  const now = Date.UTC(2026, 10, 24, 16, 31, 7);
  assert.equal(momentAgo(now - 3000, now), '');
  assert.equal(momentAgo(now - 30_000, now), '30 s ago');
  assert.equal(momentAgo(now - 60_000, now), '1 min ago');
  assert.equal(momentAgo(now - 125 * 60_000, now), '2 h 5 min ago');
  assert.equal(momentAgo(now - 120 * 60_000, now), '2 h ago');
  assert.equal(momentAgo(now - 3 * 86_400_000, now), '3 days ago');
});

test('#10378: a moment shown as an earlier minute left the world says which, and the day when it is another', () => {
  const was = Date.UTC(2026, 10, 24, 15, 0, 17), words = (ms: number, zone = 'UTC') => asItWasAt(was, ms, zone, 'en-US');
  assert.equal(words(was + 24 * 60_000), 'as it was at 3:00 PM');
  assert.equal(words(was + 24 * 60_000, 'America/New_York'), 'as it was at 10:00 AM');
  assert.equal(words(was + 10 * 3_600_000), 'as it was at 3:00 PM on Tue, Nov 24', 'asked for the day after');
  assert.equal(asItWasAt(NaN, was), '');
});
