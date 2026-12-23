import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { commonLevel, FADED, groundAhead, groundLight, groundMiddle, LAYERS, layerHeight, sortScene } from './ground-light.ts';
import './index.ts';
import { lookPatches } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

void test('the map lies in front of the viewer, on whole steps, and stays until the viewer is well away', () => {
  const at = groundMiddle({ x: 3, z: 1 }, { x: 103, z: 1 }, 128, null);
  assert.deepEqual(at, { x: 32, z: 0 });
  assert.equal(groundMiddle({ x: 12, z: 5 }, { x: 112, z: 5 }, 128, at), at, 'a few steps on it is the same map');
  const next = groundMiddle({ x: 23, z: 1 }, { x: 123, z: 1 }, 128, at);
  assert.notEqual(next, at); assert.equal(next.x % 8, 0);
  assert.deepEqual(groundMiddle({ x: 0, z: 0 }, { x: 0, z: 0 }, 128, null), { x: 0, z: 0 }, 'looking straight down');
  assert.deepEqual(groundMiddle({ x: 0, z: 0 }, { x: 8, z: 0 }, 128, null), { x: 8, z: 0 }, 'not past what it looks at');
});

void test('the light has faded out before the end of the map, wherever the viewer is when the map moves on', () => {
  let at: ReturnType<typeof groundMiddle> | null = null, most = 0;
  for (let i = 0; i < 4000; i++) {
    const turn = i * 0.013, eye = { x: i * 0.11, z: 30 * Math.sin(i / 90) }, target = { x: eye.x + 50 * Math.cos(turn), z: eye.z + 50 * Math.sin(turn) };
    at = groundMiddle(eye, target, 128, at); const now = groundAhead(eye, target, 128);
    most = Math.max(most, Math.abs(now.x - at.x), Math.abs(now.z - at.z));
  }
  assert.ok(most > 5 && most + FADED * 128 < 64, String(most));
});

void test('layers start at the ground, end at the top and lie closer together near the ground', () => {
  const all = Array.from({ length: LAYERS }, (_, i) => layerHeight(i, 60));
  assert.equal(all[0], 0); assert.ok(Math.abs(all.at(-1)! - 60) < 1e-9);
  for (let i = 2; i < LAYERS; i++) assert.ok(all[i] - all[i - 1] > all[i - 1] - all[i - 2]);
});

void test('the level is the one most of the ground is at, whatever stands or falls away beside it', () => {
  assert.equal(commonLevel([-2.2, -2.2, -2.2, 14, -30, NaN, -2.2]), -2.2);
  assert.equal(commonLevel([NaN]), null);
});

void test('sky, bodies and glow are no ground, light comes through glass, and the key tells when something comes or goes', () => {
  const scene = new THREE.Scene(), box = new THREE.BoxGeometry(), add = (name: string, m: THREE.Material, mesh = new THREE.Mesh(box, m)) => { mesh.name = name; scene.add(mesh); return mesh; };
  const floor = add('floor', new THREE.MeshStandardMaterial()), pane = add('pane', new THREE.MeshStandardMaterial({ transparent: true })), halo = add('halo', new THREE.MeshBasicMaterial({ blending: THREE.AdditiveBlending }));
  const body = add('body', new THREE.MeshStandardMaterial(), new THREE.SkinnedMesh(box, new THREE.MeshStandardMaterial())), hidden = add('hidden', new THREE.MeshStandardMaterial()); hidden.visible = false;
  const sky = new THREE.Group(), dome = new THREE.Mesh(box, new THREE.MeshBasicMaterial()); sky.name = 'atmosphere (test)'; sky.add(dome); scene.add(sky);
  const hemi = new THREE.HemisphereLight(); scene.add(hemi); floor.onBeforeRender = () => {};
  const was = sortScene(scene);
  assert.deepEqual(new Set(was.left), new Set([halo, body, dome])); assert.deepEqual(was.clear, [pane]); assert.deepEqual(was.hooked, [floor]); assert.deepEqual(was.lights, [hemi]);
  assert.equal(sortScene(scene).key, was.key);
  add('bench', new THREE.MeshStandardMaterial()); assert.notEqual(sortScene(scene).key, was.key);
});

void test('one lookup in every lit material on full, none on phones, and off by default', () => {
  installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'bounce')!, lit = new THREE.MeshStandardMaterial(), world = WORLD_LOOKS['verdelis-eden-1'];
  assert.equal(patch.applies(lit, null, resolveLook('full', {}), 'full'), false);
  assert.equal(patch.applies(lit, null, resolveLook('phone', world), 'phone'), false);
  assert.equal(patch.applies(lit, null, resolveLook('full', world), 'full'), true);
  assert.equal(patch.applies(new THREE.MeshBasicMaterial(), null, resolveLook('full', world), 'full'), false);
  for (const name of ['standard', 'lambert', 'phong', 'toon'] as const) {
    const shader = { fragmentShader: THREE.ShaderLib[name].fragmentShader, vertexShader: THREE.ShaderLib[name].vertexShader, uniforms: {} } as Parameters<NonNullable<typeof patch.patch>>[0];
    assert.equal(patch.patch!(shader, { material: lit, record: resolveLook('full', world), tier: 'full' }), true, name);
    assert.equal(shader.fragmentShader.split('textureLod( uGroundLight').length, 2);
  }
  assert.equal(groundLight.uGroundLightOn.value, 0);
});
