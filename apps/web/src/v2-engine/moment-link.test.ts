import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { landingNow, linkOpening, mayListOpening, momentLink, momentTick, openingGivesUp, seekTick } from './moment-link.ts';
import { TICK_US } from './takes.ts';

test('X3: a moment link names the world time and opens a day later at that moment while the history keeps it', () => {
  const hour = 3600e6 / TICK_US, day = 24 * hour, shown = 1_000 * day + 1234;
  assert.equal(momentLink('https://soul.example/w/eden?x=1&onair=1#old', shown), momentLink('https://soul.example/w/eden?x=1', shown), 'the mark of a live stream is not passed on');
  const link = momentLink('https://soul.example/w/eden?x=1#old', shown);
  assert.equal(link, `https://soul.example/w/eden?x=1#t=${shown * TICK_US}`);
  const at = momentTick(new URL(link).hash);
  assert.equal(at, shown);
  // opened a day later: a moved world's history reaches it; a world without one keeps the last hour
  assert.equal(seekTick(at!, shown + day, hour, true), shown);
  assert.equal(seekTick(at!, shown + day, hour, false), shown + day - hour);
  // a time not reached yet shows now; no time, a bad time or a negative one is no moment
  assert.equal(seekTick(shown + 10, shown, hour, true), shown);
  for (const h of ['', '#', '#t=', '#t=abc', '#t=-5', '#t=1.5']) assert.equal(momentTick(h), null, h);
});

test('a link to a past moment of a real-time world is sought at once: now is the wall clock\'s, whatever the stream has shown', () => {
  const wallUs = 1_795_800_000e6, wall = Math.floor(wallUs / TICK_US), min = 60e6 / TICK_US;
  // nothing drawn yet, and a stream that starts at its checkpoint 80 minutes back while the link names 30 minutes ago
  assert.equal(landingNow(null, wall - 30 * min, wallUs), wall);
  assert.equal(landingNow(wall - 80 * min, wall - 30 * min, wallUs), wall);
  // a viewer's clock a little slow: never earlier than what the stream has shown
  assert.equal(landingNow(wall + 2 * min, wall - 30 * min, wallUs), wall + 2 * min);
  // a moment the wall clock has not reached waits for the stream: its clock at the moment, or about now
  assert.equal(landingNow(null, wall + 5 * min, wallUs), null);
  assert.equal(landingNow(wall - 80 * min, wall + 5 * min, wallUs), null);
  assert.equal(landingNow(wall - 1 * min, wall + 5 * min, wallUs), wall - 1 * min);
  assert.equal(landingNow(wall + 6 * min, wall + 5 * min, wallUs), wall + 6 * min);
  // a world whose clock is its own (its day 0 whatever the date) never takes the wall's: it waits for its stream
  assert.equal(landingNow(null, 40 * min, wallUs), null);
  assert.equal(landingNow(10 * min, 40 * min, wallUs), null);
  assert.equal(landingNow(50 * min, 40 * min, wallUs), 50 * min);
});

test('while a link\'s moment is on its way the opening takes no list from the present, and takes the recording\'s', () => {
  const rows = () => [[false, true], [true, true], [false, false]].map(([past, history]) => mayListOpening(past, history));
  assert.deepEqual(rows(), [true, true, true], 'no link: the present is listed at once');
  linkOpening.awaitsPast = true;
  try {
    // a world without a history is sought only once its present is drawn: waiting there would wait for itself
    assert.deepEqual(rows(), [false, true, true]);
  } finally { linkOpening.awaitsPast = false; }
  assert.deepEqual(rows(), [true, true, true], 'the link gave up: the present is listed');
});

test('a world whose clock is its own is sought by its stream\'s clock, before anything is drawn', () => {
  const wallUs = 1_795_800_000e6, min = 60e6 / TICK_US;
  // the opening is not drawn while it waits for the moment, so the clock is the stream's (WorldViewerHandle.streamNow)
  assert.equal(landingNow(null, 40 * min, wallUs), null, 'before the stream\'s first part');
  assert.equal(landingNow(41 * min, 40 * min, wallUs), 41 * min);
});

test('a past that cannot be drawn is given up after a second, and only while the opening has no picture', () => {
  assert.equal(openingGivesUp(true, false, 0), false, 'one bad frame');
  assert.equal(openingGivesUp(true, false, 1000), true);
  assert.equal(openingGivesUp(true, true, 60_000), false, 'a picture stands: the view says what it cannot draw');
  assert.equal(openingGivesUp(false, false, 60_000), false, 'the present is what it would go back to');
});

test('the view and the page\'s frame go by these: the list, the giving up, the stream\'s clock', () => {
  const read = (f: string) => readFileSync(new URL(`../${f}`, import.meta.url), 'utf8'), view = read('world/LiveWorld.tsx'), frame = read('hud/ViewerFrame.tsx');
  assert.match(view, /if\(initialGate&&!initialSnapshot&&mayListOpening\(!!past\.current,!!v2History\(\)\)\)\{const gate=initialGate;initialSnapshot=true;/);
  const broken = view.slice(view.indexOf('a recorded moment could not be drawn\', e)'));
  assert.match(broken.slice(0, 300), /openingGivesUp\(!!past\.current, initialSnapshot && !!shown\.current\.take, now - brokenSince\)\) \{ goLive\(\); sayLinkNote\(/, 'where a take fails to draw');
  assert.match(view, /streamNow: \(\) => serverNow\(/);
  assert.match(frame, /linkOpening\.awaitsPast = landing; return \(\) => \{ linkOpening\.awaitsPast = false; \};/);
  assert.match(frame, /landingNow\(drawn \? state!\.shownTick : handle\.streamNow\?\.\(\) \?\? null, landingMoment,/);
});
