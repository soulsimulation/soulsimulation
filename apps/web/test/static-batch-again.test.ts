import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { StaticBatchOwner } from '../src/rendering/StaticBatchOwner.ts';
import { mergeAgain } from '../src/rendering/merge-again.ts';

void test('a merge in which something changed is given up whole; it is asked for again after a quiet moment, and then holds', async () => {
  const scene = new THREE.Scene(), root = new THREE.Group(), owner = new StaticBatchOwner(scene), again = mergeAgain(); scene.add(root); let generation = 0;
  for (let i = 0; i < 24; i++) root.add(new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial({ color: 0x884422 })).translateX(i % 4)); scene.updateMatrixWorld(true);
  const merge = () => owner.prepare([root], { sourcePolicy: 'complete-roots/1', budgetPolicy: 'partial-cells/1', generation: ++generation, sharePlainMaterials: true, incremental: true, hideWholeRoots: true, sliceMs: 0 });
  // one of them gets another colour while they are being copied
  const spot = (root.children[3] as THREE.Mesh).geometry.attributes.position as THREE.BufferAttribute, copy = spot.clone; spot.clone = function () { queueMicrotask(() => { (root.children[3] as THREE.Mesh).material = new THREE.MeshStandardMaterial({ color: 0x224488 }); }); spot.clone = copy; return copy.call(this) as typeof spot; };
  const error = await merge().then(() => null, (e: unknown) => e); assert.match(String(error), /source-changed/); assert.equal(owner.inspection().batchedMeshes, 0, 'nothing at all is merged');
  assert.equal(again(error, 7), 1000); await merge(); assert.equal(owner.inspection().batchedMeshes, 24); owner.dispose();
});
void test('three times for one state of the page, longer each time; a change starts afresh, and a merge that a newer one overtook is left to that', () => {
  const again = mergeAgain(), failed = Error('static-batches.source-changed'); assert.deepEqual([again(failed, 1), again(failed, 1), again(failed, 1), again(failed, 1)], [1000, 2000, 4000, null]);
  assert.equal(again(failed, 2), 1000); assert.equal(again(new DOMException('Obsolete render preparation', 'AbortError'), 2), null); assert.equal(again(failed, 2), 2000);
});
