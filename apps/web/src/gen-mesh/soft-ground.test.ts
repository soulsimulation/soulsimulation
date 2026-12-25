// #10526: a ground without an outline: where it fades to, and that two halves of one agree.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EDGE_M, softAlong, softAway, softGround, softSides } from './soft-ground.ts';

const box = (x0: number, z0: number, x1: number, z1: number): [number, number][] => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
test('it fades to every side but those it is whole toward, whichever way its outline runs', () => {
  for (const poly of [box(0, 0, 400, 100), box(0, 0, 400, 100).reverse()]) {
    assert.equal(softSides(poly).fade.length, 4);
    const open = softSides(poly, 'se').fade; assert.equal(open.length, 2);
    assert.equal(softAway(open)(399, 99), 99);          // from the north side, not from the south or the east one a metre off
    assert.equal(softAway(softSides(poly).fade)(399, 99), 1);
  }
  assert.equal(softAway([])(0, 0), EDGE_M);
});
test('an end toward the edge of the world only runs out, and no other piece that faces the same way does', () => {
  const step: [number, number][] = [[0, 0], [300, 0], [300, 100], [600, 100], [600, 300], [0, 300]], { fade, past } = softSides(step, 's', 'e');
  assert.deepEqual(past, [[[600, 100], [600, 300]]]); assert.equal(fade.length, 4); assert.equal(softAway(past)(590, 200), 10); assert.equal(softAway(fade)(290, 50), 10);
});
test('two halves of one ground say the same at their seam, and their streaks run the same way', () => {
  const west = softSides(box(0, 0, 500, 200), 'e').fade, east = softSides(box(500, 0, 900, 200), 'w').fade;
  for (const z of [10, 60, 100]) assert.equal(softAway(west)(500, z), softAway(east)(500, z));
  assert.deepEqual(softAlong([[0, 0], [500, 40], [500, 200], [0, 160]]), softAlong(box(500, 0, 900, 200)));
});
test('the short lists of a block say what all pieces say', () => {
  const poly = Array.from({ length: 60 }, (_, i): [number, number] => { const a = (i / 60) * Math.PI * 2, r = 300 + 40 * Math.sin(a * 7); return [Math.cos(a) * r, Math.sin(a) * r]; }), sides = softSides(poly).fade, away = softAway(sides);
  for (let i = 0; i < 400; i++) { const x = ((i * 97) % 700) - 350, z = ((i * 53) % 700) - 350, all = Math.min(EDGE_M, ...sides.map((s) => softAway([s])(x, z))); assert.ok(Math.abs(away(x, z) - all) < 1e-9, `${x}, ${z}`); }
});
test('one material for one look; it is blended, and never hides what lies on it', () => {
  const of = { color: '#aaacaa', fade: 40, streaks: 0.5, streak: '#ffffff', along: [1, 0] as [number, number] }, m = softGround(of);
  assert.equal(softGround({ ...of }), m); assert.notEqual(softGround({ ...of, fade: 20 }), m); assert.equal(m.transparent, true); assert.equal(m.depthWrite, false);
});
