import test from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '../../library.ts';
import { WorldModel } from '../../model.ts';
import postbox from '../../../../../content/kinds/signage/postbox.json' with { type: 'json' };
import fountain from '../../../../../content/kinds/washing/drinking_fountain.json' with { type: 'json' };

const model = new WorldModel({ constants: { ground: 'land' }, seed: 'street' });
model.library = coreLibrary();

for (const [name, stand, hash] of [
  ['postbox', postbox.points.front, '6fb6de51c510b9697aa4e13cdb7025e0dd457a1161b6dedf4fc2d231f4c9b5c8'],
  ['drinking-fountain', fountain.points.drink, 'f32b853fae1c4a82a5253426f22d0f3475706616fec0b93f77ce92cb53333a03'],
] as const) {
  test(`${name} blocks walking through the column and keeps its front stand clear`, () => {
    const old = coreLibrary().get(`core/${name}@1`)!, next = coreLibrary().get(`core/${name}@2`)!;
    assert.equal(old.hash, hash);
    assert.deepEqual(old.actions, next.actions);
    assert.deepEqual(old.state, next.state);
    for (const sz of [0.8, 1, 1.3]) {
      const result = model.bake(next, { sz }, 0);
      const spot = result.slots.find(s => s.kind === 'stand')!;
      if (sz === 1) assert.deepEqual(spot.p.map(n => Math.round(n * 1000)), stand.at_mm);
      // Both the foot of the column and its widest upper section block the walker.
      for (const [y, radius] of [[0.45, 0.22], [name === 'postbox' ? 1.28 : 0.99, 0.27]]) {
        assert.ok(result.colliders.some(b => b.y0 <= y && b.y1 >= y &&
          b.half[0] - Math.abs(b.c[0]) >= radius - 1e-6 &&
          b.half[1] - Math.abs(b.c[1]) >= sz * radius - 1e-6), `column at ${y} m, depth ${sz}`);
      }
      const front = Math.max(...result.colliders.map(b => b.c[1] + b.half[1]));
      assert.ok(spot.p[2] - front >= 0.341, `stand clear at depth ${sz}`);
    }
  });
}
