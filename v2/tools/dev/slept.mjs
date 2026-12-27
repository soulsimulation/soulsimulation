#!/usr/bin/env node
// What a copy's world does with the time its computer slept, or it was stopped (#10888). World time never stops: at its
// start a world goes through every step it owes, some thousand a second. But one that runs counts by the steady clock,
// which stands still while the computer sleeps, so it wakes hours behind and stays so until it is started again.
//
//   node slept.mjs since <folder>        before a start: what the world will owe, as the <state> of the next line
//   node slept.mjs look <folder> <state> every ten seconds while there is something to say. Prints `SAY=` what a person
//                                        is told, `RESTART=1` when the world must be started again, and always `STATE=`
//
// It reads `world/health.json`, which a world writes every two seconds: `clock.ahead_ms`, how far the world's clock is
// ahead of the machine's (below 0: behind), and `ticks.count`, the steps since its start. The clock does not say when a
// world has caught up; the count does, for one that is on time makes 20 steps a second.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../../tools/lib/is-main.mjs';

const STEPS = 20, MOST = 30, SLEPT = 60_000, EVERY = 60_000;
export const long = (ms) => {
  const min = Math.round(ms / 60_000), h = Math.floor(min / 60);
  return ms < 60_000 ? `${Math.max(1, Math.round(ms / 1000))} s` : h ? `${h} h${min % 60 ? ` ${min % 60} min` : ''}` : `${min} min`;
};
const GOES = 'It goes through that time now, faster than the clock, so nothing that would have happened in it is skipped';

/** What the state is made of: when the catching up began, how much was owed then (both ms), the last reading (the steps
 *  since the start, and when), and when a person was last told. */
const read = (s) => { const [since, owed, count, at, said] = (s || '').split(' ').map(Number); return since ? { since, owed, count, at, said } : null; };
const state = (s) => (s ? [s.since, s.owed, s.count, s.at, s.said].join(' ') : '');

/** One look at `health`: {say, restart, state}. `before` is the last look's state, '' when nothing was owed. */
export function look(health, before = '', now = Date.now()) {
  const was = read(before), at = health?.at_unix_ms, count = health?.ticks?.count, behind = -(health?.clock?.ahead_ms ?? 0);
  // Not written yet, or by the world's program as it was before it was started again.
  if (!Number.isFinite(at) || !Number.isFinite(count) || (was && at <= was.since)) return { state: before };
  if (behind > SLEPT) {
    const left = was ? Math.max(0, was.owed - (count / STEPS) * 1000) : 0;
    return { say: `The computer slept for ${long(behind)}, and this world with it. ${GOES}`, restart: true, state: state({ since: now, owed: behind + left, count: -1, at: 0, said: now }) };
  }
  if (!was) return { state: '' };
  const again = { ...was, count, at };
  if (was.count < 0 || count < was.count || at - was.at < 1000) return { state: was.count < 0 || count < was.count ? state(again) : before };
  const made = count - was.count, rate = (made / (at - was.at)) * 1000;
  if (made && rate < MOST) return { say: `The world has caught up, in about ${long(was.at - was.since)}: it is at the present again`, state: '' };
  if (now - was.said < EVERY) return { state: state(again) };
  return { say: `The world is catching up: ${long(Math.min(was.owed, (count / STEPS) * 1000))} of ${long(was.owed)} gone through`, state: state({ ...again, said: now }) };
}

/** What a stopped world owes at its next start: the time since it last ran, and what it stood behind then. */
export const owes = (health, now = Date.now()) => now - health?.at_unix_ms - Math.min(0, health?.clock?.ahead_ms ?? 0);
/** What a person is told of that; nothing under a minute. */
export function since(health, now = Date.now()) {
  const owed = owes(health, now);
  return owed > SLEPT ? { say: `This world was stopped for ${long(owed)}. ${GOES}`, state: state({ since: now, owed, count: -1, at: 0, said: now }) } : { state: '' };
}

if (isMain(import.meta.url)) {
  const [what, dir, before] = process.argv.slice(2);
  let health = null;
  try { health = JSON.parse(readFileSync(join(dir, 'world/health.json'), 'utf8')); } catch { /* none yet */ }
  const r = what === 'since' ? since(health) : look(health, before);
  console.log([r.say && `SAY=${r.say}`, r.restart && 'RESTART=1', `STATE=${r.state}`].filter(Boolean).join('\n'));
}
