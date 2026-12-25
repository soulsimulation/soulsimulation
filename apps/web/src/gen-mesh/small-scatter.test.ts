import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { leafMaterial, smallMaterial, smallReach } from './small-scatter.ts';
import { vertexMaterial } from './soup.ts';

test('small things have a material of their own, one per height, and grow in from their foot', () => {
  const a = smallMaterial(0.5);
  assert.notEqual(a, vertexMaterial()); assert.equal(smallMaterial(0.5), a); assert.notEqual(smallMaterial(1).customProgramCacheKey(), a.customProgramCacheKey());
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} };
  a.onBeforeCompile(shader as never, null as never);
  assert.match(shader.vertexShader, new RegExp(`reach = ${smallReach(0.5)}\\.0 \\* length\\(instanceMatrix\\[1\\]`));
  assert.ok(smallReach(0.5) * 0.15 > 40, 'a stone of 15 cm is seen over 40 m away');
});
test('a leaf is lit the same from both sides', () => {
  const shader = { vertexShader: '', fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} };
  leafMaterial().onBeforeCompile(shader as never, null as never);
  assert.equal(leafMaterial(), leafMaterial()); assert.match(shader.fragmentShader, /faceDirection = 1\.0;/); assert.doesNotMatch(shader.fragmentShader, /gl_FrontFacing/);
});
