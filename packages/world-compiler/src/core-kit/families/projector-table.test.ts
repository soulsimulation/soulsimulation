// #8503, #8497: Chiba's projector table has its real tops, and its projector and laptop are things of their own.
import test from 'node:test';
import assert from 'node:assert/strict';
import mars from '../mars.json' with { type: 'json' };
import { CLOTH_TOP, PRESENTER_LAPTOP_1, PROJECTOR_1, PROJECTOR_TABLE_2, RUNNER_TOP } from './projector-table.family.ts';
import { coreLibrary } from '../../library.ts';
import { WorldModel } from '../../model.ts';

type Box = { kind: string; at: number[]; size: number[]; collide?: boolean };
const boxes = () => (PROJECTOR_TABLE_2.make as unknown as { args: { shapes: Box[] } }).args.shapes;
const top = (b: Box) => b.at[1] + b.size[1] / 2;
/** The highest top of the table over a point of its plan. */
const over = (x: number, z: number) =>
  Math.max(...boxes().filter((b) => Math.abs(x - b.at[0]) < b.size[0] / 2 && Math.abs(z - b.at[2]) < b.size[2] / 2).map(top));

test('projector-table@2 is the table alone, at the heights of its cloth and its runner; @1 keeps its bytes', () => {
  const library = coreLibrary(), old = library.get('core/mars-projector-table@1')!, next = library.get('core/mars-projector-table@2')!;
  assert.deepEqual(old.make, (mars.find((d) => d.name === 'core-mars-projector-table') as unknown as { make: unknown }).make);
  assert.equal(old.hash, '6f95fe2f662d7df2bd6e9202917f00e5caf0857ac9f795543b05734ad518fc90', '@1 keeps its bytes');
  assert.ok(boxes().every((b) => b.collide), 'every part is a box the engine reads');
  for (const [x, z] of [[0, 0], [-0.3, 0.1], [0.3, -0.1]]) assert.ok(Math.abs(over(x, z) - RUNNER_TOP) < 1e-9, `the runner at ${x}, ${z}`);
  for (const [x, z] of [[0, 0.4], [-0.3, -0.5], [0.3, 0.3]]) assert.ok(Math.abs(over(x, z) - CLOTH_TOP) < 1e-9, `the cloth at ${x}, ${z}`);
  // Nothing of it is as high as what stood on it (the laptop's display reached 0.975 m).
  assert.ok(Math.max(...boxes().map(top)) <= RUNNER_TOP + 1e-9);
  // The slot is at the lower top, and the same slot.
  assert.deepEqual(next.slots.map((s) => [s.id, s.p, s.height]), [['top', [0, CLOTH_TOP, 0], CLOTH_TOP]]);
  assert.equal(next.slots[0].capacity, old.slots[0].capacity);
});

test('what stands on it is two things, each as big as in the old model', () => {
  const library = coreLibrary(), m = new WorldModel({ constants: { ground: 'land' }, seed: 'projector' });
  m.library = library;
  for (const d of [PROJECTOR_TABLE_2, PROJECTOR_1, PRESENTER_LAPTOP_1]) {
    const def = library.get(`core/${d.name.replace('core-', '')}@${d.version}`)!;
    const { box, colliders } = m.bake(def, {}, 1);
    for (const k of [0, 1, 2]) assert.ok(Math.abs(box[k] - d.size!.box[k]) < 0.012, `${d.name} axis ${k}: ${box[k]} against ${d.size!.box[k]}`);
    assert.ok(Math.abs(Math.min(...colliders.map((c) => c.y0))) < 0.005, `${d.name} stands on its foot`);
  }
});
