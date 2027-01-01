import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installNightLighting } from '../../light/WorldNightLights.ts';
import { drawOrder } from '../../drawing/InstanceOrder.ts';
import { lookFrames, lookPatches, type LookShader } from './registry.ts';
import { resolveLook, LOOK_DEFAULTS } from './record.ts';
import { findBodies } from './groups/halos.ts';
import { amberNow, amberUniforms } from './lamp-glass.ts';
import { COMES_IN } from './lamp-halos.ts';

const patch = () => lookPatches().find((p) => p.id === 'glow')!;
const record = resolveLook('full', { subjects: { lamps: ['*kit:paint:4*', 'entity bubble-*'], orbs: ['*kit:glass:4'] }, glow: { on: true } });
const drawnAs = (part: string, material: THREE.Material) => { const m = new THREE.InstancedMesh(new THREE.SphereGeometry(0.1), material, 2); m.userData.part = `instances:${part}`; return m; };

void test('a body of its own light that the record names has form; glass, bodies without light and unnamed ones stay', () => {
  const applies = (part: string, m: THREE.Material, r = record) => patch().applies(m, drawnAs(part, m), r, 'full');
  const lit = () => new THREE.MeshStandardMaterial({ emissive: '#ffffff', emissiveIntensity: 1 });
  assert.equal(applies('kit:paint:4', lit()), true);
  assert.equal(applies('kit:paint:0', lit()), false);
  assert.equal(applies('kit:paint:4', new THREE.MeshStandardMaterial()), false);
  assert.equal(applies('kit:glass:4', new THREE.MeshStandardMaterial({ emissive: '#ffffff', transparent: true })), false);
  assert.equal(applies('kit:paint:4', lit(), LOOK_DEFAULTS), false, 'off unless a world asks');
});

void test('its light is shaped after the page has given it its colour, and a shader without the place is left alone', () => {
  const shader = { fragmentShader: THREE.ShaderLib.standard.fragmentShader, vertexShader: '', uniforms: {} } as unknown as LookShader, ctx = { material: new THREE.MeshStandardMaterial(), record, tier: 'full' as const };
  patch().patch!(shader, ctx);
  const text = shader.fragmentShader, at = text.indexOf('float glowFacing');
  assert.ok(at > text.indexOf('#include <emissivemap_fragment>') && at < text.indexOf('#include <lights_physical_fragment>'));
  assert.equal(patch().patch!({ ...shader, fragmentShader: 'void main() {}' } as LookShader, ctx), false);
});

void test('a small body of light has a halo of its own, and the lamps of glass keep theirs without it', () => {
  const scene = new THREE.Scene(), glows = (m: THREE.Material, o: THREE.Object3D) => patch().applies(m, o, record, 'full');
  const ball = drawnAs('kit:paint:4', new THREE.MeshStandardMaterial({ emissive: '#ffffff', emissiveIntensity: 1 })), bubble = new THREE.Mesh(new THREE.SphereGeometry(1), new THREE.MeshStandardMaterial());
  bubble.name = 'entity bubble-1'; scene.add(ball, bubble);
  assert.deepEqual(findBodies(scene, record, glows).map((l) => l.object), [ball, ball]);
  assert.deepEqual(findBodies(scene, record, (m, o) => !glows(m, o)).map((l) => l.object), [bubble]);
});

void test('by day a small lamp is amber glass where the record asks, never on phones, and nothing of it is left at night', () => {
  installNightLighting();
  const glass = lookPatches().find((p) => p.id === 'glow-amber')!, asked = resolveLook('full', { subjects: record.subjects, glow: { on: true, amber: 1 } }), m = new THREE.MeshStandardMaterial({ emissive: '#ffffff', emissiveIntensity: 1 }), ball = drawnAs('kit:paint:4', m);
  assert.equal(glass.applies(m, ball, asked, 'full'), true);
  assert.equal(glass.applies(m, ball, asked, 'phone'), false);
  assert.equal(glass.applies(m, ball, record, 'full'), false, 'off unless a world asks');
  const shader = { fragmentShader: THREE.ShaderLib.standard.fragmentShader, vertexShader: '', uniforms: {} } as unknown as LookShader;
  assert.equal(glass.patch!(shader, { material: m, record: asked, tier: 'full' }), true);
  const text = shader.fragmentShader; assert.equal(text.split('vec3 mirrorMeet(').length, 2); assert.ok(text.indexOf('outgoingLight = mix( outgoingLight, amberLook') < text.indexOf('#include <opaque_fragment>'));
  amberNow(0, 1); assert.equal(amberUniforms.uAmberNow.value.x, 0); assert.match(text, /if \( uAmberNow\.x > 0\.0 \) \{/);
  assert.equal(glass.patch!({ ...shader, fragmentShader: 'void main() {}' } as LookShader, { material: m, record: asked, tier: 'full' }), false);
});

void test('by day the nearest amber balls have the rounder shape, at night each keeps its place in the pool', () => {
  const glass = lookPatches().find((p) => p.id === 'glow-amber')!, frame = lookFrames().find((f) => f.id === 'glow')!, m = new THREE.MeshStandardMaterial();
  const asked = resolveLook('full', { subjects: record.subjects, glow: { on: true, amber: 1, air: 0 }, orbs: { sortEvery: 0.25, roundNearest: 64 } }), at = (night: number) => { frame.frame!({ record: asked, night, changed: false, tier: 'full', scene: new THREE.Scene() } as never); return drawOrder.materials.has(m); };
  const undo = glass.enter!(m, null, { material: m, record: asked, tier: 'full' }) as () => void;
  assert.deepEqual([at(0), at(0.01), at(1), at(0)], [true, false, false, true]);
  undo(); assert.equal(drawOrder.materials.has(m), false); assert.equal(at(0), false);
});

void test('the light around a ball is all there in its middle, so that the middle is no darker spot', () => {
  const { airStart, airReach } = LOOK_DEFAULTS.glow; assert.ok(-airStart / (airReach - airStart) >= COMES_IN);
});
