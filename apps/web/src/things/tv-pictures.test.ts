// classroom-tv/1 (#2302): the classroom TV shows the same four pictures as the library television (core-television@2).
import test from 'node:test';
import assert from 'node:assert/strict';
import { TV_PICTURE_ART } from './tv-pictures.ts';
import { PICTURES } from '../../../../packages/world-compiler/src/core-kit/families/television.family.ts';

test('the pictures the page paints on a classroom TV are the core-television@2 pictures', () => {
  assert.deepEqual(JSON.parse(JSON.stringify(TV_PICTURE_ART)), JSON.parse(JSON.stringify(PICTURES)));
});
