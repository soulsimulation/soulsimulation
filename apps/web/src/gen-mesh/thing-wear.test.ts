import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { StaticBatchOwner } from '../rendering/StaticBatchOwner.ts';
import { weather } from './thing-wear.ts';

/** A post 2 m high, as a kind's builder gives it: shared geometry, one painted material, a pane of glass on top. */
const shaft = new THREE.BoxGeometry(0.2, 2, 0.4).translate(0, 1, 0), pane = new THREE.BoxGeometry(0.3, 0.3, 0.3);
const paint = new THREE.MeshStandardMaterial({ color: '#aa5533', name: 'paint' }), glass = new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.4 });
function post(): THREE.Group {
  const g = new THREE.Group(), head = new THREE.Mesh(pane, glass); g.userData.instanceKey = 'kit|post'; head.position.y = 2.2;
  g.add(new THREE.Mesh(shaft, paint), head); return g;
}
const wears = (weathered: unknown, id = 'a', r: number | number[] = 0) => ({ id, r, state: { weathered } }), at = { yaw: 0, s: 1 }, bodyOf = (g: THREE.Group) => g.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.Material>;
const compiled = (m: THREE.Material) => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} };
  m.onBeforeCompile(shader as never, null as never); return shader;
};

test('a thing without wear stays as its kind draws it: its material, its geometry and its pool', () => {
  for (const none of [undefined, '', '0 0', '101 0', 'worn']) {
    const g = post(); assert.equal(weather(g, wears(none), at), null);
    assert.equal(bodyOf(g).material, paint); assert.equal(bodyOf(g).geometry, shaft); assert.equal(g.userData.instanceKey, 'kit|post');
  }
});

test('a worn thing carries its numbers on its own vertices, and its glass stays glass', () => {
  const g = post(); const made = weather(g, wears('60 20'), { yaw: 0, s: 1.5 });
  const { geometry, material } = bodyOf(g), by = geometry.attributes.wornBy; assert.deepEqual(made, [geometry]);
  assert.notEqual(geometry, shaft); assert.equal(shaft.attributes.wornBy, undefined, 'the kind\'s own geometry is nobody\'s to write on');
  for (let i = 0; i < by.count; i++) {
    assert.ok(Math.abs(by.getX(i) - 0.6) < 1e-6 && Math.abs(by.getY(i) - 0.2) < 1e-6);
    assert.ok(Math.abs(by.getZ(i) - geometry.attributes.position.getY(i) * 1.5) < 1e-6, 'metres over its foot, at its real size'); assert.ok(Math.abs(by.getW(i) - 3) < 1e-5);
  }
  assert.notEqual(material, paint); assert.equal(paint.onBeforeCompile, THREE.Material.prototype.onBeforeCompile);
  assert.equal((g.children[1] as THREE.Mesh).material, glass); assert.equal(g.userData.instanceKey, undefined);
  const { fragmentShader, vertexShader } = compiled(material), at = fragmentShader.indexOf('=worn(');
  assert.match(vertexShader, /vWornBy=wornBy/); assert.ok(at > fragmentShader.indexOf('<color_fragment>') && at < fragmentShader.indexOf('<lights_physical_fragment>'));
});

test('one that has fallen over is measured as it lies', () => {
  // the second is turned a quarter and lies all the same: the angles as the layer has them, of one stand
  for (const [yaw, r] of [[0, [0, 0, Math.PI / 2]], [Math.PI / 2, [Math.PI / 2, Math.PI / 2, 0]]] as const) {
    const g = post(); g.remove(g.children[1]); weather(g, wears('0 80', 'a', [...r]), { yaw, s: 1 }); const { geometry } = bodyOf(g), by = geometry.attributes.wornBy;
    const o = new THREE.Object3D(); o.rotation.set(r[1], yaw, r[2]); o.updateMatrixWorld(); const box = new THREE.Box3().setFromBufferAttribute(geometry.attributes.position.clone().applyMatrix4(o.matrixWorld) as THREE.BufferAttribute), high = box.max.y - box.min.y;
    let most = 0; for (let i = 0; i < by.count; i++) most = Math.max(most, by.getZ(i));
    assert.ok(Math.abs(most - high) < 1e-5 && Math.abs(by.getW(0) - high) < 1e-5, `lies ${high.toFixed(2)} m high, not ${most.toFixed(2)}`);
  }
});

test('two alike have one material between them and different stains, and a copy of it is worn too', () => {
  const a = post(), b = post(); weather(a, wears('60 20'), at); weather(b, wears('10 90', 'b'), at);
  assert.equal(bodyOf(a).material, bodyOf(b).material); assert.notDeepEqual([...bodyOf(a).geometry.attributes.wornAt.array], [...bodyOf(b).geometry.attributes.wornAt.array]);
  const worn = bodyOf(a).material, copy = worn.clone();
  assert.equal(copy.customProgramCacheKey(), worn.customProgramCacheKey()); assert.notEqual(worn.customProgramCacheKey(), paint.customProgramCacheKey()); assert.match(compiled(copy).fragmentShader, /=worn\(/);
});

test('worn things are drawn in one go, whatever their numbers, and apart from those without wear', async () => {
  const scene = new THREE.Scene(), things = ['60 20', '10 90', '100 0', '', '', ''].map((wear, i) => { const g = post(); g.remove(g.children[1]); weather(g, wears(wear, `t${i}`), at); g.position.x = i; scene.add(g); return g; });
  scene.updateMatrixWorld(true); const owner = new StaticBatchOwner(scene); await owner.prepare(things, { generation: 1, sharePlainMaterials: true });
  const batches = owner.group.children.filter((o): o is THREE.Mesh => (o as THREE.Mesh).isMesh); assert.equal(batches.length, 2);
  const worn = batches.filter((m) => m.geometry.attributes.wornBy); assert.equal(worn.length, 1); assert.equal(worn[0].geometry.attributes.wornBy.count, 3 * shaft.attributes.position.count);
  owner.reset();
});

test('on a phone the numbers arrive and the picture stays plain', () => {
  const g = globalThis as { __soulsQuality?: unknown }, was = g.__soulsQuality; g.__soulsQuality = { tier: 'phone' };
  try { const p = post(); assert.equal(weather(p, wears('60 20'), at), null); assert.equal(bodyOf(p).material, paint); } finally { g.__soulsQuality = was; }
});
