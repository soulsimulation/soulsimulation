import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { groundContact } from './ground-contact.ts';
import type { LookRecord } from './record.ts';
import type { LookShader } from './registry.ts';

const on = (name: string, material: THREE.Material, tier: 'full' | 'phone' = 'full') => { const mesh = new THREE.Mesh(new THREE.PlaneGeometry(), material); mesh.name = name; return groundContact.applies(material, mesh, {} as LookRecord, tier); };

void test('only the land, which throws no shadow of its own, asks the sun from where it lies (#10212)', () => {
  assert.equal(on('entity-terrain 0,-3', new THREE.MeshStandardMaterial()), true);
  assert.equal(on('entity-terrain 0,-3', new THREE.MeshStandardMaterial(), 'phone'), false);
  assert.equal(on('hedge', new THREE.MeshStandardMaterial()), false);
  // the ground for that: were the land drawn into the maps, it would speckle itself
  const page = readFileSync(new URL('../../WorldEntityLayer.ts', import.meta.url), 'utf8'), at = page.indexOf('mesh.name = `entity-terrain'), about = page.slice(at - 600, at + 600);
  assert.ok(at > 0); assert.match(about, /receiveShadow = true/); assert.doesNotMatch(about, /castShadow/);
});

void test('the foot of a ball at noon: half a metre of light about it before, no more than the blur of the edge after', () => {
  const lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.notEqual(groundContact.patch!(shader, {} as never), false); assert.equal(shader.fragmentShader, lib.fragmentShader);
  const text = shader.vertexShader, after = text.slice(text.indexOf('#include <shadowmap_vertex>')); assert.match(after, /vDirectionalShadowCoord\[ i \] = directionalShadowMatrix\[ i \] \* worldPosition;/);
  const back = Number(/\.z -= ([\d.]+) \* directionalLightShadows\[ i \]\.shadowBias/.exec(after)![1]);
  // the maps hold the ball's underside, r * r / 2R over the ground at r from its foot; light falls where the ground asks from above that
  const toSun = 0.0002 * 399, ring = (above: number, R = 1) => Math.sqrt(2 * R * above);
  assert.ok(ring(0.05 + toSun) > 0.5); assert.ok(toSun * (1 - back) > 0.004 && ring(toSun * (1 - back)) < 0.18, 'within the 18 cm of the soft edge');
  assert.equal(groundContact.patch!({ vertexShader: 'other', fragmentShader: '', uniforms: {} } as unknown as LookShader, {} as never), false);
});
