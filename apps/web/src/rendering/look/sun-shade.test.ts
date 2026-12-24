import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bakedSunShadowChunk } from '../WorldLook.ts';
import { resolveLook } from './record.ts';
import { sunShadePatch, sunShadeUniforms, tellSunRim } from './sun-shade.ts';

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

void test('what the page\'s own square holds fades over its last five metres, however large it is, and is asked for no more often', () => {
  const text = patched(new THREE.MeshStandardMaterial()), all = text.slice(text.indexOf('float lookSunShade()')); assert.match(all, /smoothstep\( 0\.0, max\( uSunRim/); assert.equal(all.split('sunRead(').length - 1, 1); assert.ok(!/uSunRim/.test(text.slice(text.indexOf('float lookSunStill()'), text.indexOf('float lookSunShade()'))), 'the whole space\'s map has no rim');
  const { shadow } = new THREE.DirectionalLight(); for (const half of [24, 160]) { shadow.camera.left = -half; shadow.camera.right = half; tellSunRim(shadow); assert.ok(Math.abs(sunShadeUniforms.uSunRim.value * 2 * half - 5) < 1e-9); }
  tellSunRim(undefined); assert.equal(sunShadeUniforms.uSunRim.value, 0);
});

void test('for a weak card eight reads near by, over as wide a disk, chosen by a number in the same program', () => {
  const text = patched(new THREE.MeshStandardMaterial()); assert.match(text, /uSunReads > 8\.0 \? getShadow\( map,/); assert.equal(sunShadeUniforms.uSunReads.value, 16);
  const eight = text.slice(text.indexOf('float sunEight('), text.indexOf('float sunRead(')), [x, y] = /radius \* vec2\( ([\d.]+), ([\d.]+) \)/.exec(eight)!.slice(1).map(Number);
  assert.ok(eight.includes('sunFew(')); assert.ok(Math.abs(Math.sqrt((x * x + y * y + 0.19 ** 2 + 0.38 ** 2) / 2) - Math.SQRT1_2) < 0.03, 'the sixteen lie this far from the middle, on average');
});
