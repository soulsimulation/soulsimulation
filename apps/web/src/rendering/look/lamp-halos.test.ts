import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookValues } from './index.ts';
import { crowdShare, neighbours } from './lamp-halos.ts';
import type { LookTier } from './tiered.ts';

const VALUES: LookValues = { subjects: { lamps: ['entity lamp-*'], orbs: ['*glass'], box: [-100, -10, -100, 100, 50, 100] }, halos: { strength: 0.4, crowd: 2 } };
/** Two lamps of two meshes each, and a glass body that is no lamp. */
function place(tier: LookTier = 'full', renderer: object = {}) {
  const scene = new THREE.Scene(), glass = new THREE.MeshStandardMaterial({ transparent: true, name: 'glass' }), ball = (r: number) => new THREE.Mesh(new THREE.SphereGeometry(r), glass);
  const thing = (name: string, x: number) => { const t = new THREE.Group(); t.name = `entity ${name}`; t.userData.entity = name; t.position.set(x, 2, 0); t.scale.setScalar(2); t.add(ball(1), ball(0.4)); scene.add(t); return t; };
  const lamps = [thing('lamp-1', 0), thing('lamp-2', 1)]; thing('marble-1', 5);
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer: { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, ...renderer } as unknown as THREE.WebGLRenderer, scene, available: true, worlds: { w: VALUES } });
  const frame = (night = 1) => { scene.updateMatrixWorld(true); look.frame({ camera: new THREE.PerspectiveCamera(), light: { setLookScale() {} } as never, daylight: 1 - night, night, hour: 22, dt: 0.016, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); };
  const mesh = () => scene.getObjectByName('look: lamp halos') as THREE.Mesh<THREE.InstancedBufferGeometry> | undefined;
  const at = (i: number) => [...(mesh()!.geometry.attributes.aLamp.array as Float32Array).slice(i * 4, i * 4 + 4)].map((v) => Math.round(v * 1000) / 1000);
  return { scene, lamps, look, frame, mesh, at };
}

void test('one halo per lamp, none for glass that lights nothing; it follows its lamp every frame, and goes with it', () => {
  const { scene, lamps, look, frame, mesh, at } = place();
  frame(); assert.equal(mesh()!.geometry.instanceCount, 2); assert.deepEqual(at(0), [0, 2, 0, 2]);
  const share = mesh()!.geometry.attributes.aShare.array[0]; assert.ok(share > 0 && share < 1, 'a neighbour takes some of it');
  const buffer = mesh()!.geometry; lamps[0].position.set(0.3, 2.1, 0); frame(); assert.deepEqual(at(0), [0.3, 2.1, 0, 2]); assert.equal(mesh()!.geometry, buffer, 'nothing is rebuilt');
  lamps[0].visible = false; frame(); assert.equal(at(0)[3], 0);
  lamps[0].visible = true; lamps[0].removeFromParent(); frame(); assert.equal(at(0)[3], 0, 'gone before the next look at the scene');
  lamps[1].position.x = 500; frame(); assert.equal(at(1)[3], 0, 'outside the box');
  look.set(false); assert.equal(mesh(), undefined); assert.equal(scene.children.some((o) => o.name.startsWith('look:')), false);
});

void test('by day, at strength 0 and on phones there is no draw', () => {
  const day = place(); day.frame(0); assert.equal(day.mesh(), undefined);
  day.frame(1); assert.equal(day.mesh()!.visible, true); day.frame(0); assert.equal(day.mesh()!.visible, false);
  day.look.values({ halos: { strength: 0 } }); day.frame(1); assert.equal(day.mesh(), undefined);
  const phone = place('phone'); phone.frame(1); assert.equal(phone.mesh(), undefined);
});

void test('halos give way to bloom only where bloom runs; without it, without half-float and on phones they are as they were', () => {
  const device = (has: boolean) => ({ extensions: { has: () => has }, getContext: () => ({ getInternalformatParameter: () => [4, 2] }) });
  const drawn = (bloom: object, tier: LookTier = 'full', has = true) => { const p = place(tier, device(has)); p.look.values({ bloom }); p.frame();
    const colour = (p.mesh()?.material as THREE.ShaderMaterial | undefined)?.uniforms.uColour.value.toArray(); p.look.set(false); return colour; };
  const before = drawn({}); assert.ok(before![0] > 0);
  assert.deepEqual(drawn({ strength: 0 }), before); assert.deepEqual(drawn({ strength: 0.06 }, 'full', false), before, 'a device that cannot draw bloom');
  assert.equal(drawn({ strength: 0.06 }), undefined);
  assert.equal(drawn({}, 'phone'), undefined); assert.equal(drawn({ strength: 0.06 }, 'phone'), undefined);
});

void test('a lamp in a crowd gets a smaller share, a lone one all of it', () => {
  const at = [0, 0, 0, 1, 1, 0, 0, 1, 0, 1, 0, 1, 50, 0, 0, 1, 0.5, 0, 0, 0], near = neighbours(at, 5, 4);
  assert.equal(near[0], 1.5, 'the last one is hidden and counts for nobody'); assert.equal(near[3], 0);
  assert.equal(crowdShare(0, 3), 1); assert.equal(crowdShare(3, 3), 0.5); assert.equal(crowdShare(9, 0), 1);
});
