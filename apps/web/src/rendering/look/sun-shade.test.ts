import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bakedSunShadowChunk } from '../WorldLook.ts';
import { resolveLook } from './record.ts';
import { sunShadePatch } from './sun-shade.ts';

const patched = (material: THREE.Material, fragmentShader = THREE.ShaderLib.standard.fragmentShader) => {
  const shader = { vertexShader: '', fragmentShader, uniforms: {} }; assert.equal(sunShadePatch.patch!(shader as never, { material } as never), true); return shader.fragmentShader;
};

void test('the light loop asks the cheaper way only in a surface that carries it; all others ask as before', () => {
  const chunk = bakedSunShadowChunk(THREE.ShaderChunk.lights_fragment_begin), at = chunk.indexOf('#ifdef LOOK_SUN_SHADE'), other = chunk.indexOf('#else', at);
  assert.ok(at > 0 && chunk.slice(at, other).includes('directLight.color *= ( directLight.visible && receiveShadow ) ? LOOK_SUN_SHADE : 1.0;')); assert.ok(chunk.slice(other).includes('min( getShadow( directionalShadowMap[ i ]'));
  assert.ok(!THREE.ShaderLib.standard.fragmentShader.includes('LOOK_SUN_SHADE'));
});

void test('near by as the page reads it, far off by four reads that are always the same, each in a place of its own seen from either side', () => {
  const text = patched(new THREE.MeshStandardMaterial()); assert.match(text, /#define LOOK_SUN_SHADE lookSunShade\(\)/); assert.match(text, /if \( far < 1\.0 \)[^;]*getShadow\( map,/);
  const four = text.slice(text.indexOf('float sunFour('), text.indexOf('float sunRead(')); assert.equal(four.split('texture( map').length - 1, 4); assert.ok(!/interleaved|gl_FragCoord/.test(four), 'no grain');
  const [x, y] = /radius \* vec2\( ([\d.]+), ([\d.]+) \)/.exec(four)!.slice(1).map(Number); assert.ok(x > 0 && y > x, 'turned');
});

void test('only where one map holds the whole space, on a computer', () => {
  const record = resolveLook('full'), box = [-1, -1, -1, 1, 1, 1] as never, asks = (whole: boolean, b: unknown, tier: 'full' | 'phone', m: THREE.Material = new THREE.MeshStandardMaterial()) =>
    sunShadePatch.applies(m, null, { ...record, light: { ...record.light, wholeShadows: whole }, subjects: { ...record.subjects, box: b } } as never, tier);
  assert.equal(asks(true, box, 'full'), true); assert.equal(asks(false, box, 'full'), false); assert.equal(asks(true, null, 'full'), false); assert.equal(asks(true, box, 'phone'), false);
  assert.equal(asks(true, box, 'full', new THREE.MeshBasicMaterial()), false);
});
