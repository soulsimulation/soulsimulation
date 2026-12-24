import { test } from 'node:test';
import assert from 'node:assert/strict';
import { noCard, pace, plan, table } from './speed.mjs';

test('each setting stands between two readings of the whole look, and look off comes last', () => {
  const names = plan(2).map(([n]) => n);
  assert.ok(names.every((n, i) => (n === 'whole') === (i % 2 === 0))); assert.equal(names.at(-2), 'look off'); for (const n of ['light', 'only its size', 'air off']) assert.equal(names.filter((x) => x === n).length, 2);
});
test('a picture with new shadows every second time does not change the pace', () => {
  assert.equal(pace(Array.from({ length: 48 }, (_, i) => (i % 2 ? 12 : 8))), 10); assert.equal(pace([7, 9, 8]), 8);
});
test('the table compares only within one place', () => {
  const t = table([{ place: 'hall', name: 'whole', ms: 12 }, { place: 'hall', name: 'air off', ms: 10 }, { place: 'hall', name: 'whole', ms: 13 }, { place: 'front', name: 'look off', ms: 5 }]);
  assert.match(t, /\| hall \| air off \| 10\.0 \| 12\.0, 13\.0 \| 2\.5 \|/); assert.doesNotMatch(t, /front/);
});
test('a browser that draws without a graphics card is told apart', () => {
  assert.ok(noCard('ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device), SwiftShader driver)') && noCard('no WebGL 2')); assert.ok(!noCard('ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Max)'));
});
