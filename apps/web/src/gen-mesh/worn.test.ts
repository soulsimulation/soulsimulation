import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MEAN_NOISE } from './mean-noise.ts';
import { NO_EDGE, WORN, wornAmount } from './worn.ts';

void test('the two numbers a creator sets are read in percent; undone, absent and nonsense are none (#11553)', () => {
  assert.deepEqual([wornAmount('60 20'), wornAmount('0 100'), wornAmount('100 0')], [[0.6, 0.2], [0, 1], [1, 0]]);
  for (const none of ['', undefined, null, 60, '60', '60 20 10', '60  20', ' 60 20', '-5 20', '101 0', '0.5 0', 'worn green', 'NaN NaN', {}, ['60', '20']]) assert.deepEqual(wornAmount(none), [0, 0], JSON.stringify(none));
});

void test('one function for walls and things: nothing asked gives the colour back first of all, and a program may hold the text twice (#11531)', () => {
  assert.match(WORN, /vec3 worn\(vec3 colour,vec3 normal,vec2 along,float up,float tall,float under,float px,vec2 amount\)\{\s*if\(amount\.x<=0\.&&amount\.y<=0\.\)return colour;/);
  for (const text of [WORN, MEAN_NOISE]) assert.equal(text.match(/#ifndef/g)?.length, text.match(/#endif/g)?.length);
  assert.ok(WORN.includes(MEAN_NOISE) && NO_EDGE < 0);
  assert.doesNotMatch(WORN, /dFdx|dFdy|fwidth|texture2D/);
});
