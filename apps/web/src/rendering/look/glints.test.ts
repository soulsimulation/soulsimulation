import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookValues } from './index.ts';
import { NearLamps, type Lamp } from './near-lamps.ts';
import { installNightLighting } from '../../light/WorldNightLights.ts';

const lamp = (x: number, weight = 1): Lamp => ({ x, y: 0, z: 0, weight }), at = (x: number) => ({ x, y: 0, z: 0 });
const lit = (n: NearLamps) => n.places.filter((p) => p.strength > 0).map((p) => +p.x.toFixed(2)).sort((a, b) => a - b);

void test('the nearest lamps get the places; a heavier one counts as nearer; fewer lamps than places leave some dark', () => {
  const n = new NearLamps(2); n.follow([lamp(0), lamp(10), lamp(20), lamp(-14, 3)], 2);
  n.step(at(1), Infinity); assert.deepEqual(lit(n), [-14, 0]);
  n.step(at(19), Infinity); assert.deepEqual(lit(n), [10, 20]);
  n.follow([lamp(10)], 2); n.step(at(19), Infinity); assert.deepEqual(lit(n), [10]);
  n.follow([], 2); n.step(at(19), Infinity); assert.deepEqual(lit(n), []);
});

void test('crossing a row of lamps nothing jumps: a place moves only while dark, and its light changes a little each frame', () => {
  const n = new NearLamps(4), dt = 1 / 60; n.follow(Array.from({ length: 40 }, (_, i) => lamp(i * 5, 0.5 + (i % 3))), 2);
  let before = n.places.map((p) => ({ ...p })), moved = 0;
  for (let f = 0; f < 1200; f++) {
    n.step(at(f * dt * 10), dt);
    n.places.forEach((p, i) => { const b = before[i]; if (p.x !== b.x) { moved++; assert.ok(b.strength < 0.01, `${b.strength}`); } assert.ok(Math.abs(p.strength - b.strength) < 0.1, `${b.strength} ${p.strength}`); });
    before = n.places.map((p) => ({ ...p }));
  }
  assert.ok(moved > 10);
});

void test('a lamp that drifts is followed, not swapped; one that is gone fades out', () => {
  const n = new NearLamps(1); n.follow([lamp(0)], 2); n.step(at(0), Infinity);
  n.follow([lamp(0.5)], 2); n.step(at(0), 0.1); const [p] = n.places;
  assert.ok(p.x > 0 && p.x < 0.2); assert.equal(p.strength, 1);
  for (let i = 0; i < 60; i++) n.step(at(0), 0.1); assert.ok(Math.abs(p.x - 0.5) < 0.01);
  n.follow([lamp(9)], 2); n.step(at(0), 0.1); assert.ok(p.strength > 0 && p.strength < 1); assert.ok(p.x < 1);
  for (let i = 0; i < 20; i++) n.step(at(0), 0.1); assert.equal(p.x, 9); assert.equal(p.strength, 1);
});

void test('two lamps at one distance do not take turns', () => {
  const n = new NearLamps(1); n.follow([lamp(-5), lamp(5)], 2); n.step(at(0), Infinity); const first = n.places[0].x;
  for (let f = 0; f < 200; f++) n.step(at(Math.sin(f) * 0.2), 0.05); assert.equal(n.places[0].x, first);
});

const VALUES: LookValues = { subjects: { glass: ['pane'], box: [-40, -3, -40, 40, 37, 40], lamps: ['lamp-*'], orbs: ['lamp-*'] }, volume: { strength: 2 }, glints: { lamps: 4 } };
const text = (m: THREE.Material) => { const shader = { vertexShader: '', fragmentShader: '#include <common>\n#include <lights_fragment_end>', uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0]; m.onBeforeCompile(shader, null as unknown as THREE.WebGLRenderer); return shader; };

void test('smooth surfaces glint at night, on full only: not rough ground, not the lamps, panes only when asked, nothing by day, no sampler, no light in the scene', () => {
  installNightLighting();
  for (const tier of ['full', 'phone'] as const) {
    const scene = new THREE.Scene(), mesh = (name: string, x: number, m: THREE.Material) => { const o = new THREE.Mesh(new THREE.SphereGeometry(1), m); o.name = name; o.position.set(x, 1, 0); scene.add(o); return m as THREE.MeshStandardMaterial; };
    const stem = mesh('stem', 9, new THREE.MeshStandardMaterial({ roughness: 0.35 })), pane = mesh('pane', 9, new THREE.MeshStandardMaterial({ roughness: 0.1, transparent: true })), ground = mesh('ground', 9, new THREE.MeshStandardMaterial({ roughness: 0.95 })), glass = new THREE.MeshStandardMaterial({ roughness: 0.06, transparent: true });
    for (let i = 0; i < 6; i++) mesh(`lamp-${i}`, i * 6 - 15, glass);
    scene.updateMatrixWorld(true);
    const camera = new THREE.PerspectiveCamera(), renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
    const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: VALUES } });
    const frame = (night: number) => look.frame({ camera, light: { setLookScale() {} } as never, daylight: 1 - night, night, hour: 22, dt: 0.1, seconds: 0, target: null as never, shot: true, groundHeight: () => null });
    look.scan(scene); frame(1);
    if (tier === 'phone') { assert.ok(!text(stem).fragmentShader.includes('uGlint')); look.dispose(); continue; }
    const shader = text(stem); assert.ok(shader.fragmentShader.includes('#define GLINTS 4') && shader.fragmentShader.includes('uGlintAt')); assert.equal(shader.fragmentShader.match(/sampler/g)?.length, 1, 'the volume alone');
    for (const m of [ground, pane, glass]) assert.ok(!text(m).fragmentShader.includes('uGlint'));
    const { uGlintLight, uGlintAt } = shader.uniforms as { uGlintLight: THREE.IUniform<THREE.Vector4>; uGlintAt: THREE.IUniform<THREE.Vector4[]> };
    assert.ok(uGlintLight.value.w > 0); assert.equal(uGlintAt.value.filter((v) => v.w > 0).length, 4);
    let lights = 0; scene.traverse((o) => { if ((o as THREE.Light).isLight) lights++; }); assert.equal(lights, 0);
    frame(0); assert.equal(uGlintLight.value.w, 0);
    look.values({ glints: { onGlass: 0.2 } }); assert.ok(text(pane).fragmentShader.includes('* uGlintLamp.w')); assert.ok(!text(glass).fragmentShader.includes('uGlint'));
    look.values({ glints: { lamps: 0 } }); assert.ok(!text(stem).fragmentShader.includes('uGlint'));
    look.dispose();
  }
});
