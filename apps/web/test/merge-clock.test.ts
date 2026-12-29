import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { MergeClock } from '../src/rendering/merge-clock.ts';
import { StaticBatchOwner } from '../src/rendering/StaticBatchOwner.ts';

/** Asks every 10 ms, and says at which it was time. */
const when = (clock: MergeClock, state: (now: number) => number, from: number, to: number) => { for (let now = from; now <= to; now += 10) if (clock.due(state(now), now)) return now; return null; };
void test('a state is merged once it has rested for a moment, or after three seconds of changes, and not again while its merge holds', () => {
  const clock = new MergeClock(); assert.equal(when(clock, () => 1, 0, 1000), 310); clock.start(1)(true, 900); assert.equal(when(clock, () => 1, 910, 60_000), null);
  const busy = when(clock, (now) => 2 + Math.floor(now / 100), 60_000, 70_000)!; assert.ok(busy > 63_000 && busy < 63_100, `${busy}`);
});
void test('#11010: behind the cover a state that keeps changing is merged after half a second, one that rests as soon as ever', () => {
  const clock = new MergeClock(); let at = 0; for (let now = 0; !at; now += 10) if (clock.due(Math.floor(now / 100), now, true)) at = now;
  assert.ok(at > 500 && at < 600, `${at}`); const calm = new MergeClock(); let rest = 0; for (let now = 0; !rest; now += 10) if (calm.due(1, now, true)) rest = now; assert.equal(rest, 310);
});
void test('a state whose merge failed is not counted as merged: tried again after five seconds, then after twice as long each time', () => {
  const clock = new MergeClock(), waits: number[] = []; let now = when(clock, () => 1, 0, 1000)!;
  for (let k = 0; k < 6; k++) { const ended = clock.start(1); assert.equal(when(clock, () => 1, now, now + 5000), null, 'one at a time'); ended(false, now); const next = when(clock, () => 1, now, now + 200_000)!; waits.push(next - now); now = next; }
  assert.deepEqual(waits, [5000, 10_000, 20_000, 40_000, 80_000, 160_000]);
  assert.equal(when(clock, () => 2, now, now + 1000)! - now, 310, 'a change is merged as soon as ever'); clock.start(2)(false, now); assert.equal(when(clock, () => 2, now, now + 9000)! - now, 5000, 'and starts afresh');
});
void test('a merge that a newer one has overtaken says nothing any more; when the pieces are thrown away, the same state is merged again', () => {
  const clock = new MergeClock(), old = clock.start(1), late = clock.start(2); old(true, 0); old(false, 0); assert.equal(clock.due(2, 9000), false, 'still under way'); late(true, 0); assert.equal(when(clock, () => 2, 9000, 20_000), null);
  clock.forget(); assert.equal(when(clock, () => 2, 20_000, 21_000), 20_310); const lost = clock.start(2); clock.forget(); lost(true, 0); assert.equal(when(clock, () => 2, 30_000, 31_000), 30_310);
});
void test('in the page: one thing changes during the merge, nothing is merged, and the next try holds', async () => {
  const scene = new THREE.Scene(), root = new THREE.Group(), owner = new StaticBatchOwner(scene), clock = new MergeClock(); scene.add(root); let generation = 0, now = when(clock, () => 7, 0, 1000)!;
  for (let i = 0; i < 24; i++) root.add(new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial({ color: 0x884422 })).translateX(i % 4)); scene.updateMatrixWorld(true);
  const merge = () => { const ended = clock.start(7); return owner.prepare([root], { sourcePolicy: 'complete-roots/1', budgetPolicy: 'partial-cells/1', generation: ++generation, sharePlainMaterials: true, incremental: true, hideWholeRoots: true, sliceMs: 0 }).then(() => ended(true, now), () => ended(false, now)); };
  const thing = root.children[3] as THREE.Mesh, spot = thing.geometry.attributes.position as THREE.BufferAttribute, copy = spot.clone; spot.clone = function () { queueMicrotask(() => { thing.material = new THREE.MeshStandardMaterial({ color: 0x224488 }); }); spot.clone = copy; return copy.call(this) as typeof spot; };
  await merge(); assert.equal(owner.inspection().batchedMeshes, 0, 'nothing at all is merged'); now = when(clock, () => 7, now, 10_000)!; await merge(); assert.equal(owner.inspection().batchedMeshes, 24); assert.equal(when(clock, () => 7, now, 90_000), null); owner.dispose();
});
