import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { installAtmosphereChunks } from '../../atmosphere/chunks.ts';
import { airLight, readAirLight, sideAt } from './air-light.ts';
import { AirDust } from './air-dust.ts';
import { panesNow } from './pane-glass.ts';
import { dustTime, insideShell, sunHigh } from './groups/air.ts';
import { LOOK_DEFAULTS, resolveLook } from './record.ts';
import { lookPasses, lookPatches, type LookShader } from './registry.ts';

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

void test('the sun is low up to 20 degrees and high from 50, wherever its light aims', () => {
  const at = (degrees: number) => { const target = new THREE.Object3D(); target.position.set(40, 3, -7); const a = degrees * Math.PI / 180; return sunHigh({ position: new THREE.Vector3(40 + 90 * Math.cos(a), 3 + 90 * Math.sin(a), -7), target }); };
  assert.equal(at(12), 0); assert.equal(at(19), 0); assert.ok(at(35) > 0.3 && at(35) < 0.7); assert.equal(at(51), 1); assert.equal(at(90), 1);
});

void test('light from the side comes with the sun\'s height and only where a world asks for it', () => {
  const at = (deg: number, from = 12) => sideAt(Math.sin(THREE.MathUtils.degToRad(deg)), from), k = LOOK_DEFAULTS.air, sun = shadowed(3);
  assert.deepEqual([at(-3), at(11.8), at(18.6), at(60), at(2, 0)], [0, 0, 1, 1, 1]); assert.ok(at(15) > 0.3 && at(15) < 0.7);
  readAirLight(day(sun), k); assert.equal(airLight.uAirSide.value.y, 0, 'none by itself');
  readAirLight(day(sun), { ...k, side: 3, sideFrom: 12, sideMost: 2 }); assert.deepEqual(airLight.uAirSide.value.toArray(), [3, 1, 4, 0.5]);
  const thick = { ...k, side: 3, sidePanes: true }; readAirLight(day(sun), thick); assert.equal(airLight.uAirSide.value.x, 0, 'a shell without thick panes'); assert.equal(airLight.uAirSide.value.y, 0);
  const were = panesNow.meshes; try { panesNow.meshes = [new THREE.Mesh()]; readAirLight(day(sun), thick); assert.equal(airLight.uAirSide.value.x, 3, 'and with them'); } finally { panesNow.meshes = were; }
});

void test('beams from the side need the dust of a hall: outside all is as without them, in the middle whole, through the wall without a step', () => {
  const hall = { at: (x: number) => x < 0 ? 1 : 0 }, k = { ...LOOK_DEFAULTS.air, side: 3.6, sideMost: 2 }, sun = day(shadowed(3)), side = (x: number) => { readAirLight(sun, k, null, insideShell(hall, new THREE.Vector3(x, 2, 0))); return airLight.uAirSide.value.toArray(); };
  readAirLight(sun, k); const whole = airLight.uAirSide.value.toArray();
  assert.equal(side(10)[1], 0); assert.equal(side(10)[0], 0, 'to the last bit what it is with `side` at 0'); assert.deepEqual(side(-10), whole);
  for (let x = -5; x < 5; x += 0.25) assert.ok(side(x)[1] >= side(x + 0.25)[1] && side(x)[1] - side(x + 0.25)[1] < 0.3);
  assert.ok(side(-1)[1] > 0 && side(1)[1] < 1, 'spread over some metres');
});

void test('an eye goes into a shell without a step, and is outside where there is none', () => {
  const shell = { at: (x: number) => x < 0 ? 1 : 0 }, at = (x: number) => insideShell(shell, new THREE.Vector3(x, 2, 0));
  assert.equal(at(-10), 1); assert.equal(at(10), 0); assert.equal(insideShell(null, new THREE.Vector3()), 0);
  for (let x = -5; x < 5; x += 0.5) assert.ok(at(x) - at(x + 0.5) >= 0 && at(x) - at(x + 0.5) < 0.3);
});

void test('distance goes into what the page fogs, and leaves glow and unfogged things alone', () => {
  installAtmosphereChunks();
  const record = resolveLook('full', { air: { haze: 500 } }), patch = lookPatches().find((p) => p.id === 'air-distance')!, on = (m: THREE.Material) => patch.applies(m, null, record, 'full');
  assert.equal(on(new THREE.MeshStandardMaterial()), true); assert.equal(on(new THREE.MeshBasicMaterial({ fog: false })), false);
  assert.equal(on(new THREE.MeshBasicMaterial({ blending: THREE.AdditiveBlending })), false); assert.equal(on(new THREE.ShaderMaterial()), false);
  const shader = { vertexShader: '', fragmentShader: 'void main() {\n#include <fog_fragment>\ngl_FragColor.a = 1.0 - lookPart;\n}', uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, { material: new THREE.MeshStandardMaterial(), record, tier: 'full' }), false);
  assert.ok(shader.fragmentShader.indexOf('airLeft = airComesThrough') < shader.fragmentShader.indexOf('#include <fog_fragment>')); assert.ok(shader.fragmentShader.includes('lookPart * airLeft'));
});

void test('specks lie in the same places every time, stand still in shots and for less motion, and leave the scene', () => {
  const places = () => { const scene = new THREE.Scene(), dust = new AirDust(scene); dust.resize(50); const at = [...(scene.children[0] as THREE.Points).geometry.attributes.position.array]; dust.resize(0); assert.equal(scene.children.length, 0); return at; };
  assert.deepEqual(places(), places());
  assert.equal(dustTime(5, true, false), dustTime(900, true, false)); assert.equal(dustTime(5, false, true), dustTime(900, false, true)); assert.notEqual(dustTime(5, false, false), dustTime(9, false, false));
});
