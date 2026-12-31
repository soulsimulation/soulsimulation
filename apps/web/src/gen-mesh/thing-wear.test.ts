import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { StaticBatchOwner } from '../rendering/StaticBatchOwner.ts';
import { EntityInstancer } from '../drawing/EntityInstancer.ts';
import { setMaterialPatches } from '../rendering/look/material-hooks.ts';
import { weather } from './thing-wear.ts';

/** A post 2 m high, as a kind's builder gives it: shared geometry, one painted material, a pane of glass on top. */
const shaft = new THREE.BoxGeometry(0.2, 2, 0.4).translate(0, 1, 0), pane = new THREE.BoxGeometry(0.3, 0.3, 0.3);
const paint = new THREE.MeshStandardMaterial({ color: '#aa5533', name: 'paint' }), glass = new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.4 });
function post(): THREE.Group {
  const g = new THREE.Group(), head = new THREE.Mesh(pane, glass); g.userData.instanceKey = 'kit|post'; head.position.y = 2.2;
  g.add(new THREE.Mesh(shaft, paint), head); return g;
}
const wears = (weathered: unknown, id = 'a') => ({ id, state: { weathered } }), bodyOf = (g: THREE.Group) => g.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.Material>;
const near = (a: number, b: number) => Math.abs(a - b) < 1e-5;
const compiled = (m: THREE.Material) => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} };
  m.onBeforeCompile(shader as never, null as never); return shader;
};

test('a thing without wear stays as its kind draws it: its material, its geometry and its pool', () => {
  for (const none of [undefined, '', '0 0', '101 0', 'worn']) {
    const g = post(); assert.equal(weather(g, wears(none), 1), null);
    assert.equal(bodyOf(g).material, paint); assert.equal(bodyOf(g).geometry, shaft); assert.equal(g.userData.instanceKey, 'kit|post');
  }
});

test('a worn thing alone carries its numbers on its own vertices, and its glass stays glass', () => {
  const g = post(); const made = weather(g, wears('60 20'), 1.5);
  const { geometry, material } = bodyOf(g), { wornOf: of, wornAt: place, position } = geometry.attributes; assert.deepEqual(made, [geometry]);
  assert.notEqual(geometry, shaft); assert.equal(shaft.attributes.wornAt, undefined, 'the kind\'s own geometry is nobody\'s to write on');
  for (let i = 0; i < of.count; i++) {
    assert.equal(of.getX(i), 60 + 101 * 20); assert.equal(of.getZ(i), 1.5, 'its size'); assert.ok(of.getY(i) >= 0 && of.getY(i) < 1);
    assert.ok(near(place.getY(i), position.getY(i)) && near(place.getW(i), 2), 'over its foot, and how high it is');
  }
  assert.notEqual(material, paint); assert.equal(paint.onBeforeCompile, THREE.Material.prototype.onBeforeCompile);
  assert.equal((g.children[1] as THREE.Mesh).material, glass); assert.equal(g.userData.instanceKey, undefined);
  const { fragmentShader, vertexShader } = compiled(material), at = fragmentShader.indexOf('=worn(');
  assert.match(vertexShader, /vWornBy=/); assert.ok(at > fragmentShader.indexOf('<color_fragment>') && at < fragmentShader.indexOf('<lights_physical_fragment>'));
});

test('a thing that is made worn on an open page is drawn so, though the look has long rewritten its kind\'s material', () => {
  const own = new THREE.MeshStandardMaterial({ name: 'seen' }), g = new THREE.Group(); g.add(new THREE.Mesh(shaft, own));
  const line = '#include <normal_fragment_begin>', look = { id: 'same-text', patch: (s: { fragmentShader: string }) => { s.fragmentShader = s.fragmentShader.replace(line, '/* the look\'s own */'); } };
  setMaterialPatches(own, [look as never], { record: {} } as never); assert.doesNotMatch(compiled(own).fragmentShader, /#include <normal_fragment_begin>/, 'the look has written over it');
  weather(g, wears('100 100'), 1); const worn = bodyOf(g).material; assert.match(compiled(worn).fragmentShader, /=worn\(/);
  setMaterialPatches(worn, [look as never], { record: {} } as never); assert.match(compiled(worn).fragmentShader, /the look's own[^]*=worn\(/, 'and the look comes over it as over any other');
});

test('worn things of one kind share a pool apart from the plain ones, each with its own numbers, also once it has grown', () => {
  const pools = new EntityInstancer(), at = new THREE.Vector3(), numbers = new Map<string, number[]>();
  const put = (id: string, wear: string, size: number) => {
    const g = post(), had = pools.has('kit|post|weathered'), made = weather(g, wears(wear, id), size, pools), key = g.userData.instanceKey as string;
    if (wear && had) { assert.deepEqual(made, []); assert.equal(bodyOf(g).geometry, shaft, 'nothing to dress: the pool is there'); }
    pools.ensure(key, g); if (g.userData.ofCopy) { pools.own(key, id, g.userData.ofCopy as number[]); numbers.set(id, g.userData.ofCopy as number[]); }
    pools.set(key, id, at.set(numbers.size, 0, 0), 0, size); return key;
  };
  assert.equal(put('plain', '', 1), 'kit|post');
  for (let i = 0; i < 20; i++) assert.equal(put(`t${i}`, `${i * 5} ${100 - i}`, 1 + i / 10), 'kit|post|weathered');
  const pool = (key: string) => [...pools.placed()].find((p) => p.key === key)!, worn = pool('kit|post|weathered');
  assert.equal(pool('kit|post').meshes[0].instanceColor, null); assert.equal(pool('kit|post').meshes[0].material, paint);
  const reads = () => { for (const [id, of] of numbers) { const c = worn.meshes[0].instanceColor!, i = worn.slots.get(id)!; [c.getX(i), c.getY(i), c.getZ(i)].forEach((v, k) => assert.ok(near(v, of[k]), `${id} ${k}`)); } };
  assert.equal(worn.meshes.length, 2); assert.equal(worn.meshes[1].instanceColor, null, 'its glass is as it was'); reads();
  assert.equal(new Set([...numbers.values()].map((n) => n[1])).size, 20, 'no two have the same stains');
  // one goes, another takes its place; one is worn more
  pools.remove('kit|post|weathered', 't3'); numbers.delete('t3'); put('new', '7 7', 1); numbers.set('t5', [100, 0.5, 1]); pools.own('kit|post|weathered', 't5', [100, 0.5, 1]); reads();
  pools.dispose();
});

test('two alike have one material between them and different stains, and a copy of it is worn too', () => {
  const a = post(), b = post(); weather(a, wears('60 20'), 1); weather(b, wears('10 90', 'b'), 1);
  assert.equal(bodyOf(a).material, bodyOf(b).material); assert.notEqual(bodyOf(a).geometry.attributes.wornOf.getY(0), bodyOf(b).geometry.attributes.wornOf.getY(0));
  const worn = bodyOf(a).material, copy = worn.clone();
  assert.equal(copy.customProgramCacheKey(), worn.customProgramCacheKey()); assert.notEqual(worn.customProgramCacheKey(), paint.customProgramCacheKey()); assert.match(compiled(copy).fragmentShader, /=worn\(/);
});

test('worn things are drawn in one go, whatever their numbers, and apart from those without wear', async () => {
  const scene = new THREE.Scene(), things = ['60 20', '10 90', '100 0', '', '', ''].map((wear, i) => { const g = post(); g.remove(g.children[1]); weather(g, wears(wear, `t${i}`), 1); g.position.x = i; scene.add(g); return g; });
  scene.updateMatrixWorld(true); const owner = new StaticBatchOwner(scene); await owner.prepare(things, { generation: 1, sharePlainMaterials: true });
  const batches = owner.group.children.filter((o): o is THREE.Mesh => (o as THREE.Mesh).isMesh); assert.equal(batches.length, 2);
  const worn = batches.filter((m) => m.geometry.attributes.wornOf); assert.equal(worn.length, 1); assert.equal(worn[0].geometry.attributes.wornOf.count, 3 * shaft.attributes.position.count);
  owner.reset();
});

test('on a phone the numbers arrive and the picture stays plain', () => {
  const g = globalThis as { __soulsQuality?: unknown }, was = g.__soulsQuality; g.__soulsQuality = { tier: 'phone' };
  try { const p = post(); assert.equal(weather(p, wears('60 20'), 1), null); assert.equal(bodyOf(p).material, paint); } finally { g.__soulsQuality = was; }
});
