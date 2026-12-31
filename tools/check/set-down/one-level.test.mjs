// #9806: what the script writes, and what it leaves alone.
import test from 'node:test';
import assert from 'node:assert/strict';
import {leftOut, oneLevel, written} from './one-level.mjs';

// a block from y0 to y1 over [x0, z0, x1, z1]: its top and its underside
const block = (y0, y1, [x0, z0, x1, z1]) => [[true, y1], [false, y0]].flatMap(([up, y]) => [[up, false, [x0, y, z0], [x1, y, z1], [x1, y, z0]], [up, false, [x0, y, z0], [x0, y, z1], [x1, y, z1]]]);
const top = block(720, 750, [-600, -300, 600, 300]);
const entry = more => ({kind: 'eden:thing', owner: 'thing', geometry: {bounds_mm: [1200, 1000, 600], ...more?.geometry}, points: more?.points, slots: more?.slots});

test('a desk with a lamp gets one box: its sides as they were, its top where it is drawn', () => {
  const r = oneLevel([...top, ...block(750, 1000, [450, -250, 550, -150])], [1200, 1000, 600]);
  assert.deepEqual([r.row, r.y], [[0, 0, 600, 300, 0, 0, 750], 750]);
  assert.ok(r.share > 0.95 && r.share < 1);
});

test('no box is guessed: two levels, half a plan, a low top, a box that is right already, a middle that is not the top', () => {
  const no = (drawn, bounds = [1200, 1000, 600]) => oneLevel(drawn, bounds).no;
  assert.match(no([...top, ...block(750, 1000, [0, -300, 600, 300])]), /several levels/);
  assert.match(no(block(720, 750, [-600, -300, 0, 300])), /50% of its plan/);
  assert.match(no(block(0, 200, [-600, -300, 600, 300])), /walk over/);
  assert.match(no(top, [1200, 765, 600]), /already ends within 20 mm/);
  assert.match(no([...top, ...block(750, 1000, [-50, -50, 50, 50])]), /at its middle or a corner/);
});

test('left out by what the entry says', () => {
  assert.equal(leftOut(entry()), null);
  assert.match(leftOut(entry({slots: {seat: {admits: 'body'}}})), /sits or lies/);
  assert.match(leftOut(entry({points: {a: {role: 'grip'}, b: {role: 'grip'}}})), /a crew/);
  assert.match(leftOut(entry({geometry: {solids_mm: [[0, 0, 1, 1, 0, 0, 1]]}})), /boxes of its own/);
  assert.match(leftOut(entry({geometry: {bounds_mm: [9000, 1000, 600]}})), /no furniture/);
});

test('the box is written after the size, and nothing else of the file changes', () => {
  const row = [0, 0, 600, 300, 0, 0, 750];
  for (const text of [JSON.stringify(entry()), JSON.stringify(entry(), null, 1), JSON.stringify(entry(), null, 2), '{"geometry": {\n  "bounds_mm": [1200, 1000, 600]\n }}\n']) {
    const out = written(text, row), {geometry: {solids_mm, ...geometry}, ...rest} = JSON.parse(out), {geometry: was, ...before} = JSON.parse(text);
    assert.deepEqual([solids_mm, geometry, rest], [[row], was, before]);
    const [a, b] = [text.split('\n'), out.split('\n')], kept = a.filter(l => b.includes(l));
    assert.ok(a.length - kept.length <= 1, 'one line of the old text changes at most');
  }
  assert.throws(() => written('{"geometry": {}}', row), /its size is not written/);
});
