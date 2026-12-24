import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { lookPatches, type LookShader } from './registry.ts';
import { resolveLook, LOOK_DEFAULTS } from './record.ts';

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
