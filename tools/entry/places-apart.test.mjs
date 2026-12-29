// Two bodies in two places of one thing do not stand or sit inside each other. Read from every entry, so a new boat, bench or
// ride is checked when it is added. Standing or lying, two bodies keep what the world keeps between two at rest (`Size::apart_mm`,
// v2/crates/replica/src/kinds/sizes.rs: 560 mm for two standard ones); sitting side by side, the breadth of one across the
// shoulders as it is drawn (look.mjs `BODY`: 190 mm to each, 60 mm round them). A place one over the other counts by the height
// between. Several in one place are laid out by the world, never nearer than that (`replica::arrange`).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync, readFileSync} from 'node:fs';
import {join} from 'node:path';
import {KINDS_DIR} from './check.mjs';

const files = (dir) => readdirSync(dir, {withFileTypes: true}).flatMap((d) =>
  d.isDirectory() ? files(join(dir, d.name)) : d.name.endsWith('.json') ? [join(dir, d.name)] : []);
/** mm between two bodies' middles: at rest standing or lying, and side by side sitting. */
const REST = 560, SIT = 500;
/** How high a body is over its place, mm: a second one is over it from there on. */
const HIGH = {sit: 1070, lie: 700, stand: 2050};
/** Pairs that are nearer on purpose, each with why. A pair that no longer is comes off the list. */
const NEARER = {
  'eden:piano bench+treble': 'one plays alone in the middle, or two play side by side: each form asks that the other is not going on',
  'eden:piano bench+bass': 'as the treble',
  'eden:fist_bump one+other': 'they touch', 'eden:handshake one+other': 'they touch', 'eden:high_five one+other': 'they touch', 'eden:hug one+other': 'they touch',
  'eden:sofa seat_1+arm_l': 'on the arm, close beside whoever sits next to it', 'eden:sofa seat_3+arm_r': 'as the other arm',
};

/** The pairs of `entry`'s places for bodies that are nearer than two bodies need: `[its name, mm, mm needed]`. */
function near(entry) {
  const places = Object.entries(entry.slots ?? {}).filter(([, s]) => s.admits === 'body' && s.at_mm).map(([name, s]) => ({name, at: s.at_mm, how: s.posture ?? 'stand'}));
  return places.flatMap((a, i) => places.slice(i + 1).flatMap((b) => {
    const low = a.at[1] <= b.at[1] ? a : b, apart = Math.round(Math.hypot(a.at[0] - b.at[0], a.at[2] - b.at[2])), need = a.how === 'sit' && b.how === 'sit' ? SIT : REST;
    return Math.abs(a.at[1] - b.at[1]) < HIGH[low.how] && apart < need ? [[`${entry.kind} ${a.name}+${b.name}`, apart, need]] : [];
  }));
}

test('two places of a thing are as far apart as two bodies need', () => {
  const entries = files(KINDS_DIR).map((f) => JSON.parse(readFileSync(f, 'utf8'))), found = entries.flatMap(near);
  assert.ok(entries.filter((e) => Object.values(e.slots ?? {}).filter((s) => s.admits === 'body').length > 1).length > 30, 'the entries are read');
  assert.deepEqual(found.filter(([pair]) => !NEARER[pair]).map(([pair, apart, need]) => `${pair}: ${apart} mm apart, two bodies need ${need}`), []);
  assert.deepEqual(Object.keys(NEARER).filter((pair) => !found.some(([p]) => p === pair)), [], 'only pairs that are nearer stand on the list');
});

test('a pair that is too near is found, whether they stand, sit, lie or lie one over the other', () => {
  const two = (posture, a, b) => near({kind: 'fixture:two', slots: {a: {admits: 'body', posture, at_mm: a}, b: {admits: 'body', posture, at_mm: b}, top: {admits: 'thing', at_mm: a}}}).length;
  assert.deepEqual([two(undefined, [0, 100, 0], [500, 100, 0]), two(undefined, [0, 100, 0], [0, 100, 560])], [1, 0]);
  assert.deepEqual([two('sit', [0, 450, 0], [450, 450, 0]), two('sit', [0, 450, 0], [500, 450, 0]), two('sit', [0, 450, 0], [0, 900, 0])], [1, 0, 1]);
  assert.deepEqual([two('lie', [0, 400, 0], [0, 900, 0]), two('lie', [0, 400, 0], [0, 1350, 0])], [1, 0]);
});
