import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { leafMaterial, smallMaterial, smallReach } from './small-scatter.ts';
import { vertexMaterial } from './soup.ts';

const text = () => ({ vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} as Record<string, { value: number }> });
test('small things have a material of their own, one per height, all with one program, and grow in from their foot', () => {
  const a = smallMaterial(0.5), all = [a, smallMaterial(1), leafMaterial()], texts = all.map((m) => { const t = text(); m.onBeforeCompile(t as never, null as never); return t; });
  assert.notEqual(a, vertexMaterial()); assert.equal(smallMaterial(0.5), a); assert.equal(new Set(all).size, 3);
  assert.equal(new Set(all.map((m) => m.customProgramCacheKey())).size, 1); assert.equal(new Set(texts.map((t) => t.vertexShader + t.fragmentShader)).size, 1, 'one key, one text');
  assert.match(texts[0].vertexShader, /reach = uSmallReach \* length\(instanceMatrix\[1\]/);
  assert.deepEqual(texts.map((t) => t.uniforms.uSmallReach.value), [smallReach(0.5), smallReach(1), 0], 'a leaf is seen however far away');
  assert.ok(smallReach(0.5) * 0.15 > 40, 'a stone of 15 cm is seen over 40 m away');
});
test('a leaf is lit the same from both sides', () => {
  const shader = text(); leafMaterial().onBeforeCompile(shader as never, null as never);
  assert.equal(leafMaterial(), leafMaterial()); assert.match(shader.fragmentShader, /faceDirection = 1\.0;/); assert.doesNotMatch(shader.fragmentShader, /gl_FrontFacing/);
});
