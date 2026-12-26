import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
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
  const w = world(), balls = w.copies('balls', 100); w.changed(); assert.deepEqual(w.held(), ['balls']);
  let told = 0; for (let i = 0; i < 60; i++) { for (let k = 0; k < 100; k++) balls.setMatrixAt(k, at.makeTranslation(i, k, 0)); balls.instanceMatrix.needsUpdate = true; if (w.changed()) told++; }
  assert.deepEqual(w.held(), []); assert.ok(told <= 11, `asked to draw anew ${told} times, not in every frame`);
  assert.equal(w.changed(900), false); assert.equal(w.changed(200), true); assert.deepEqual(w.held(), ['balls']); assert.equal(w.changed(), false);
});

test('a copy that moves leaves alone, at its first step, and comes back after some quiet seconds: one map each', () => {
  const w = world(), carts = w.copies('carts', 5), moveTo = (i: number, x: number) => { carts.setMatrixAt(i, at.makeTranslation(x, 0, 0)); carts.instanceMatrix.needsUpdate = true; }, on = () => [...w.things.of(carts)!.loose];
  for (let i = 0; i < 5; i++) moveTo(i, i); w.changed(); assert.deepEqual(w.held(), ['carts']); assert.deepEqual(on(), []);
  moveTo(2, 2.1); assert.equal(w.changed(), true, 'at once'); assert.deepEqual(w.held(), ['carts'], 'the others stay'); assert.deepEqual(on(), [2]); const { version } = w.things.of(carts)!;
  let told = 0; for (let i = 0; i < 300; i++) { if (i % 5 === 0) moveTo(2, 2.1 + i / 100); if (w.changed(33)) told++; } assert.equal(told, 0, 'however long it is on its way'); assert.equal(w.things.of(carts)!.version, version);
  moveTo(4, 9); assert.equal(w.changed(), true); assert.deepEqual(on(), [2, 4]);
  for (let i = 0; i < 28; i++) assert.equal(w.changed(100), false); told = 0; for (let i = 0; i < 4; i++) if (w.changed(100)) told++; assert.ok(told >= 1 && told <= 2, 'they rest'); assert.deepEqual(on(), []); assert.equal(w.changed(500), false);
  carts.instanceMatrix.needsUpdate = true; assert.equal(w.changed(), false, 'sent again as they were: nobody moved');
  // one that comes or goes is no step of anybody
  carts.count = 4; assert.equal(w.changed(), true); assert.deepEqual(on(), []);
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
