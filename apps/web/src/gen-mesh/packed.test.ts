// Houses' normals and colours in the card's small formats (packed.ts): what is held, how near it is to the floats, that the
// worker's soups and the page's own are the same shape, and that merged pieces take them in and stay packed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Builder, packRaw, type Layer } from './building-kit.ts';
import { MaterialLib } from './materials.ts';
import { isPackedColour, isPackedNormal, pack, unpack } from './packed.ts';
import { StaticBatchOwner } from '../rendering/StaticBatchOwner.ts';

const house = (layer: Layer = 'wall', b = new Builder()) => { b.push(3, 0, -2, 0.7); b.box(0, 0, 0, 6, 3, 0.2, '#79331f', layer); b.dome(2, 3, 1, 2, 1.5, '#2b1d14', layer, 24); b.pop(); return b; };
const shape = (b: Builder) => ([...b.emit(new MaterialLib()).groups.values()][0].children[0] as THREE.Mesh).geometry;
const screen = (x: number) => 255 * (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);

test('a corner takes 28 bytes where a pattern is laid along the normal, else 24; its colour and its normal stay where they were', () => {
  for (const [layer, bytes, most] of [['wall', 28, 0.003], ['floor', 28, 0.003], ['roof', 28, 0.003], ['trim', 24, 1 / 3]] as const) {
    const floats = house(layer).raw()[0], g = shape(house(layer)), n = g.attributes.normal, c = g.attributes.color, count = g.attributes.position.count;
    assert.equal(count, floats.p.length / 3);
    assert.equal(Object.values(g.attributes).reduce((sum, a) => sum + a.array.byteLength, 0), count * bytes, layer);
    assert.equal(n.count, count); assert.equal(c.count, count); assert.equal(c.itemSize, 3, 'three: a colour of four is another program');
    let colour = 0, turn = 0; const v = new THREE.Vector3(), w = new THREE.Vector3();
    for (let i = 0; i < count; i++) {
      for (let k = 0; k < 3; k++) colour = Math.max(colour, Math.abs(screen(c.getComponent(i, k)) - screen(floats.c[i * 3 + k])));
      v.fromBufferAttribute(n, i).normalize().cross(w.fromArray(floats.n, i * 3).normalize()); turn = Math.max(turn, Math.asin(Math.min(1, v.length())) * 180 / Math.PI);   // steps of the screen, degrees
    }
    assert.ok(colour < 0.02, `${layer} ${colour}`); assert.ok(turn < most, `${layer} ${turn}`);
  }
});

test('the soups a worker packed make the very shape the page makes itself, and can be added to', () => {
  const made = packRaw(house().raw());
  assert.ok(made[0].n instanceof Int16Array && made[0].c instanceof Uint16Array);
  assert.equal(shape(Builder.fromRaw(made)), shape(house()), 'one shape for both: the same bytes');
  const more = Builder.fromRaw(made), was = made[0].p.length / 3; more.group = 'level-0'; more.box(0, 0, 0, 1, 1, 1, '#ffffff', 'wall');
  const g = shape(more); assert.equal(g.attributes.position.count, was + 36); assert.equal(g.attributes.color.getX(was + 35), 1);
  assert.equal(g.attributes.color.getX(0), shape(house()).attributes.color.getX(0), 'packed a second time it is the same colour');
});

test('a colour brighter than 1 stays a float: the small formats end there', () => {
  assert.equal(pack(new Float32Array([0, 1, 0]), new Float32Array([1.5, 0, 0]), false), null);
  assert.equal(pack(new Float32Array([0, 1, 0]), new Float32Array([NaN, 0, 0]), true), null);
  const b = new Builder(); b.box(0, 0, 0, 1, 1, 1, new THREE.Color(3, 1, 1), 'glow');
  const g = shape(b); assert.ok(g.attributes.color.array instanceof Float32Array); assert.equal(g.attributes.color.getX(0), 3);
  for (const fine of [true, false]) { const back = unpack(pack(new Float32Array([0, -1, 0]), new Float32Array([1, 0, 1]), fine)!); assert.deepEqual([...back.n, ...back.c].map((x) => x + 0), [0, -1, 0, 1, 0, 1]); }
});

for (const [layer, most] of [['wall', 0.006], ['trim', 0.7]] as const) test(`two houses of one finish still merge into one piece, packed, and a changed colour is noticed (${layer})`, async () => {
  const scene = new THREE.Scene(), roots: THREE.Mesh[] = [], owner = new StaticBatchOwner(scene), material = new THREE.MeshStandardMaterial({ vertexColors: true });
  for (const x of [1, 5]) { const m = new THREE.Mesh(shape(house(layer)).clone(), material); m.position.x = x; m.rotation.y = x; roots.push(m); scene.add(m); }
  scene.updateMatrixWorld(true);
  await owner.prepare(roots, { generation: 1 });
  assert.equal(owner.inspection().batchedMeshes, 2);
  const piece = owner.group.children[0] as THREE.Mesh, g = piece.geometry, n = roots[0].geometry.attributes.position.count;
  assert.ok(isPackedNormal(g.attributes.normal)); assert.ok(isPackedColour(g.attributes.color)); assert.equal(g.attributes.position.count, 2 * n);
  const v = new THREE.Vector3(), w = new THREE.Vector3(), floats = house(layer).raw()[0];
  let turn = 0; for (const [k, root] of roots.entries()) for (let i = 0; i < n; i++) {
    for (let j = 0; j < 3; j++) assert.equal(g.attributes.color.getComponent(k * n + i, j), root.geometry.attributes.color.getComponent(i, j));
    v.fromBufferAttribute(g.attributes.normal, k * n + i).normalize().cross(w.fromArray(floats.n, i * 3).transformDirection(root.matrixWorld)); turn = Math.max(turn, Math.asin(Math.min(1, v.length())) * 180 / Math.PI);
  }
  assert.ok(turn < most, `degrees off, rounded once in the house and once in the piece: ${turn}`);
  owner.withRender(() => assert.equal(roots[0].visible, false, 'the piece stands in for it'));
  (roots[0].geometry.attributes.color as THREE.InterleavedBufferAttribute).data.needsUpdate = true;
  owner.withRender(() => assert.equal(roots[0].visible, true, 'its colours were changed: it is drawn itself'));
  await owner.prepare(roots, { generation: 2, sharePlainMaterials: true });
  const plain = (owner.group.children[0] as THREE.Mesh).geometry;
  assert.ok(plain.attributes.normal.array instanceof Float32Array, 'things of one plain material merge with others that are floats');
  assert.ok(Math.abs(plain.attributes.color.getX(0) - floats.c[0]) < 1e-5);
  owner.dispose();
});
