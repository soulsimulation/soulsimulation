import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { installAtmosphereChunks } from '../../atmosphere/chunks.ts';
import { airLight, readAirLight } from './air-light.ts';
import { AirDust } from './air-dust.ts';
import { dustTime } from './groups/air.ts';
import { LOOK_DEFAULTS, resolveLook } from './record.ts';
import { lookPasses, lookPatches, type LookShader } from './registry.ts';
import { beyond } from '../../gen-mesh/beyond.ts';
import { SOFT_EDGE } from '../../gen-mesh/soft-cut.ts';

const shadowed = (intensity: number) => {
  const l = new THREE.DirectionalLight(0xffffff, intensity); l.position.set(0, 80, 0);
  l.shadow.map = new THREE.WebGLRenderTarget(4, 4, { depthTexture: new THREE.DepthTexture(4, 4) }); return l;
};
const day = (sun: THREE.DirectionalLight, baked: THREE.DirectionalLight | null = null) => ({ sun, baked }) as unknown as Daylight;

void test('a world without air values has no pass, no specks and no distance in its materials', () => {
  const record = resolveLook('full'), pass = lookPasses().find((p) => p.id === 'air')!, patch = lookPatches().find((p) => p.id === 'air-distance')!;
  assert.equal(pass.wants(record, 'full'), false); assert.equal(record.air.specks, 0);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false);
  assert.equal(pass.wants(resolveLook('full', { air: { glow: 1 } }), 'full'), true);
});

void test('the sun is read through both of the page\'s shadow maps, and not at all without a sun or a map', () => {
  const sun = shadowed(3), still = shadowed(0), k = LOOK_DEFAULTS.air;
  assert.equal(readAirLight(day(sun, still), k), true);
  assert.equal(airLight.tAirSunStill.value, still.shadow.map!.depthTexture); assert.equal(airLight.tAirSunMoving.value, sun.shadow.map!.depthTexture);
  assert.equal(airLight.uAirToSun.value.y, 1); assert.ok(airLight.uAirSun.value.r > 0.9);
  assert.equal(readAirLight(day(sun), k), true); assert.equal(airLight.tAirSunStill.value, sun.shadow.map!.depthTexture, 'one map holds everything');
  assert.equal(readAirLight(day(shadowed(0)), k), false); assert.equal(airLight.uAirSun.value.r, 0);
  assert.equal(readAirLight(day(new THREE.DirectionalLight(0xffffff, 3)), k), false);
});

void test('distance goes into what the page fogs, and leaves glow and unfogged things alone', () => {
  installAtmosphereChunks();
  const record = resolveLook('full', { air: { haze: 500 } }), patch = lookPatches().find((p) => p.id === 'air-distance')!, on = (m: THREE.Material) => patch.applies(m, null, record, 'full');
  assert.equal(on(new THREE.MeshStandardMaterial()), true); assert.equal(on(new THREE.MeshBasicMaterial({ fog: false })), false);
  assert.equal(on(new THREE.MeshBasicMaterial({ blending: THREE.AdditiveBlending })), false); assert.equal(on(new THREE.ShaderMaterial()), false);
  assert.equal(on(new THREE.MeshStandardMaterial(SOFT_EDGE)), true, 'an edge cut softly hides what lies behind it: a worn way far off lies in the same air as the ground beside it');
  assert.equal(on(beyond(new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.98 }), 0, true)), true, 'the sea past the view\'s end lies in the same air as the sea before it');
  assert.equal(on(new THREE.MeshStandardMaterial({ transparent: true, blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor })), false);
  const shader = { vertexShader: '', fragmentShader: 'void main() {\n#include <fog_fragment>\ngl_FragColor.a = 1.0 - lookPart;\n}', uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, { material: new THREE.MeshStandardMaterial(), record, tier: 'full' }), false);
  assert.ok(shader.fragmentShader.indexOf('airLeft = airComesThrough') < shader.fragmentShader.indexOf('#include <fog_fragment>')); assert.ok(shader.fragmentShader.includes('lookPart * airLeft'));
});

void test('specks lie in the same places every time, stand still in shots and for less motion, and leave the scene', () => {
  const places = () => { const scene = new THREE.Scene(), dust = new AirDust(scene); dust.resize(50); const at = [...(scene.children[0] as THREE.Points).geometry.attributes.position.array]; dust.resize(0); assert.equal(scene.children.length, 0); return at; };
  assert.deepEqual(places(), places());
  assert.equal(dustTime(5, true, false), dustTime(900, true, false)); assert.equal(dustTime(5, false, true), dustTime(900, false, true)); assert.notEqual(dustTime(5, false, false), dustTime(9, false, false));
});
