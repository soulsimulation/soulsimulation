import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { MotionInstancer } from '../../MotionInstancer.ts';
import { StillThings } from './still-things.ts';

const box = new THREE.BoxGeometry(1, 1, 1), paint = new THREE.MeshBasicMaterial(), at = new THREE.Matrix4();
function world() {
  const scene = new THREE.Scene(), layer = new THREE.Group(), pools = new THREE.Group(); scene.add(layer); layer.add(pools);
  const thing = (name: string) => { const g = new THREE.Group(); g.name = name; g.add(new THREE.Mesh(box, paint)); layer.add(g); return g; };
  const copies = (name: string, n = 2) => { const m = new THREE.InstancedMesh(box, paint, n); m.name = name; m.castShadow = true; pools.add(m); return m; };
  const things = new StillThings(); let now = 0; const list: THREE.Object3D[] = [];
  const names = (o: readonly THREE.Object3D[]) => o.map((x) => x.name).sort();
  return { scene, pools, thing, copies, things, list, changed: (ms = 16) => { now += ms; scene.updateMatrixWorld(); return things.changed(scene, now); }, held: () => names(things.gather(scene, list, now)) };
}

test('copies of one model that stand still are held, though the page does not list them', () => {
  const w = world(), house = w.thing('house'), trees = w.copies('trees'); w.list.push(house);
  assert.equal(w.changed(), true); assert.deepEqual(w.held(), ['house', 'trees']);
  assert.equal(w.changed(), false, 'nothing new'); assert.equal(w.changed(600), false, 'nor at the next search');
  // the near model takes over for one copy: its place among the copies is emptied. The rest stays held through it
  trees.setMatrixAt(0, at.makeScale(0, 0, 0)); trees.instanceMatrix.needsUpdate = true;
  assert.equal(w.changed(), true); assert.deepEqual(w.held(), ['house', 'trees']); assert.equal(w.changed(), false);
  const stones = w.copies('stones'); assert.equal(w.changed(600), true, 'found at the next search'); assert.deepEqual(w.held(), ['house', 'stones', 'trees']);
  stones.castShadow = false; assert.equal(w.changed(600), true); assert.deepEqual(w.held(), ['house', 'trees']);
});

test('so are different models that the page draws in one batch', () => {
  const w = world(), batch = new THREE.BatchedMesh(4, 100, 200, paint); batch.name = 'batch'; batch.castShadow = true; w.pools.add(batch);
  const id = batch.addGeometry(box), one = batch.addInstance(id); batch.setMatrixAt(one, at.makeTranslation(3, 0, 0));
  assert.equal(w.changed(), true); assert.deepEqual(w.held(), ['batch']); assert.equal(w.changed(), false);
  batch.setMatrixAt(one, at.makeTranslation(4, 0, 0)); assert.equal(w.changed(), true, 'one of them was moved'); assert.deepEqual(w.held(), ['batch']);
  batch.addInstance(id); assert.equal(w.changed(), true, 'one more');
});

test('copies that move all the time are let go, and held again once they rest', () => {
  const w = world(), balls = w.copies('balls'); w.changed(); assert.deepEqual(w.held(), ['balls']);
  let told = 0; for (let i = 0; i < 60; i++) { balls.setMatrixAt(0, at.makeTranslation(i, 0, 0)); balls.instanceMatrix.needsUpdate = true; if (w.changed()) told++; }
  assert.deepEqual(w.held(), []); assert.ok(told <= 11, `asked to draw anew ${told} times, not in every frame`);
  assert.equal(w.changed(900), false); assert.equal(w.changed(200), true); assert.deepEqual(w.held(), ['balls']);
});

test('a thing the page takes out for some frames keeps its shadow while it stays where it was', () => {
  const w = world(), house = w.thing('house'), tree = w.thing('tree'); w.list.push(house, tree); w.changed(); w.held();
  w.list.pop(); assert.deepEqual(w.held(), ['house', 'tree']); assert.equal(w.changed(), false);
  w.list.push(tree); assert.deepEqual(w.held(), ['house', 'tree'], 'back, and there once');
  w.list.pop(); w.held(); tree.position.x = 1; assert.equal(w.changed(), true, 'someone moves it'); assert.deepEqual(w.held(), ['house']);
  tree.position.x = 0; w.list.push(tree); w.changed(); w.held(); w.list.pop(); w.held(); assert.equal(w.changed(600), true, 'it stays out'); assert.deepEqual(w.held(), ['house']);
  w.list.push(tree); w.changed(); w.held(); w.list.pop(); tree.removeFromParent(); assert.deepEqual(w.held(), ['house'], 'gone is gone');
});

test('copies under a hidden group throw no shadow', () => {
  const w = world(); w.copies('trees'); w.changed(); assert.deepEqual(w.held(), ['trees']);
  w.pools.visible = false; assert.equal(w.changed(), true); assert.deepEqual(w.held(), []);
  w.pools.visible = true; assert.equal(w.changed(), true); assert.deepEqual(w.held(), ['trees']);
});

test('things that can move are never held, also at rest: one that starts leaves the still ones as they are (#10633)', () => {
  const w = world(), motion = new MotionInstancer(), door = w.thing('door'), leaf = door.children[0] as THREE.Mesh; leaf.castShadow = true; w.scene.add(motion.group); motion.track(door);
  const trees = w.copies('trees'); motion.sync(); assert.equal(w.changed(), true); assert.deepEqual(w.held(), ['trees']);
  let told = 0; for (let i = 0; i < 200; i++) { if (i > 100 && i < 140) door.position.x += 0.1; motion.sync(); if (w.changed()) told++; }
  assert.equal((motion.group.children[0] as THREE.InstancedMesh).castShadow, true); assert.equal(told, 0); assert.deepEqual(w.held(), ['trees']); assert.ok(trees.castShadow);
  motion.dispose();
});
