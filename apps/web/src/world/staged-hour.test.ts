// `god time HH:MM` (#10091): the hour a creator stages the sky at reaches the page's light, and only that.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { clockEaser } from './clock-ease.ts';
import { shotClockAt, stagedHours } from '../light/world-env.ts';

const HOUR = 3_600_000_000;
const world = (hour?: unknown) => new Map<string, object>([['entry:kind', { parent: null }], ['a-2', { parent: 'a-0' }], ['a-0', { parent: null, sky: { 60: 86_400, ...(hour === undefined ? {} : { 91: hour }) } }]]);

test('the staged hour is read from the world\'s own node; live, none or a wrong one is the world\'s own time', () => {
  const staged = stagedHours();
  assert.equal(staged(world(22.5 * HOUR)), 22 * 60 + 30);
  assert.equal(staged(world(BigInt(6 * HOUR))), 360, 'as the stream may give it');
  for (const none of [undefined, 'souls:live', -1, 24 * HOUR, 1.5, null]) assert.equal(staged(world(none)), null, String(none));
  assert.equal(staged(null), null, 'an old world');
  const other = new Map<string, object>([['b-0', { parent: null, sky: { 91: 0 } }]]);
  assert.equal(staged(other), 0, 'another world\'s node is found again');
});

test('the light is drawn at it on the world\'s own date, and the clock itself is untouched', () => {
  const clock = '2026-12-26T11:42:07.250';
  assert.equal(shotClockAt(clock, stagedHours()(world(22.5 * HOUR))), '2026-12-26T22:30:00');
  assert.equal(shotClockAt(clock, stagedHours()(world('souls:live'))), clock);
  let t = 0; const ease = clockEaser({ now: () => t }), night = (c: string) => ease(shotClockAt(c, stagedHours()(world(22.5 * HOUR))));
  assert.equal(night('2026-12-26T23:59:59'), '2026-12-26T22:30:00');
  t = 1000; assert.equal(night('2026-12-27T00:00:00'), '2026-12-27T22:30:00', 'the world\'s midnight moves no sky');
});

test('a moment looked back to has its own time\'s hour, never tonight\'s; a picture\'s or a visitor\'s own hour comes before both', () => {
  const page = readFileSync(new URL('./LiveWorld.tsx', import.meta.url), 'utf8');
  assert.match(page, /stagedClock=\(clock:string\|null\)=>shotClockAt\(clock,past\.current\?v2History\(\)\?\.pinnedHour\(past\.current\.tick\*dtOf\(context\.current\.sim\)\*1e6\)\?\?null:staged\(buildNodes\(\)\)\)/);
  assert.equal(page.match(/shotClockAt\((?:light|sky)Ease\(stagedClock\(/g)?.length, 2, 'the lights and the sky, both');
  assert.equal(page.match(/shotHour\?\?visitorPreviewHour\(\)\)/g)?.length, 2, 'their own hour is laid over it');
  assert.match(page, /const datetime = clock \? shiftIso\(clock, clockOffset\) : null;/, 'the time the page says stays the world\'s');
});

test('#11306: from a pinned now to an unpinned past, on to a pinned one and back to now, the sky changes with the cut', () => {
  let t = 0; const ease = clockEaser({ now: () => t }), clock = '2026-12-26T21:10:00';
  const shown = (hour: number | null, past: boolean, jumped = false) => { t += 16; return ease(shotClockAt(clock, hour), { cut: past || jumped }); };
  assert.equal(shown(14 * 60, false), '2026-12-26T14:00:00', 'now, pinned');
  assert.equal(shown(null, true, true), clock, 'a moment before it was pinned: at once the world\'s own hour');
  assert.equal(shown(14 * 60, true, true), '2026-12-26T14:00:00', 'a pinned one: at once');
  assert.equal(shown(null, true, true), clock);
  assert.equal(shown(14 * 60, false, true), '2026-12-26T14:00:00', 'back to now: at once');
  assert.equal(shown(14 * 60, false), '2026-12-26T14:00:00');
});
