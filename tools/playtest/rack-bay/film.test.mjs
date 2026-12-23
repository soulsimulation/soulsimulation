import assert from 'node:assert/strict';
import test from 'node:test';
import { CAMERA, cameraOf, moveOf } from './film.mjs';

test('a camera is where it stands, what it looks at and its angle; anything else is refused', () => {
  assert.deepEqual(cameraOf('-5.4,2.8,14.4/3,1.5,7.6/37.5'), { position: [-5.4, 2.8, 14.4], target: [3, 1.5, 7.6], fov: 37.5 });
  assert.equal(moveOf(CAMERA).path.length, 3);
  for (const bad of ['1,2,3/4,5,6', '1,2/4,5,6/40', '1,2,x/4,5,6/40', '1,2,3/4,5,6/0']) assert.throws(() => cameraOf(bad), /a camera is/);
});

test('one camera stands still; several are one move, each at its second and in order', () => {
  assert.deepEqual(moveOf(['1,2,3/4,5,6/40']), { fixed: { position: [1, 2, 3], target: [4, 5, 6], fov: 40 } });
  assert.deepEqual(moveOf(['1,2,3/4,5,6/40@0', '1,2,4/4,5,6/38@20']).path.map(p => [p.at, p.fov]), [[0, 40], [20, 38]]);
  assert.throws(() => moveOf(['1,2,3/4,5,6/40@20', '1,2,4/4,5,6/38@20']), /in order/);
  assert.throws(() => moveOf(['1,2,3/4,5,6/40', '1,2,4/4,5,6/38@20']), /in order/);
});
