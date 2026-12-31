import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
// three's own bookkeeping of the lights: it decides whether materials are linked anew
import { WebGLLights } from 'three/src/renderers/webgl/WebGLLights.js';
import { SunShadowCache } from './SunShadowCache.ts';
import { NIGHT_EVERY, ShadowTurns } from './ShadowTurns.ts';
import { bakedSunShadowChunk } from './WorldLook.ts';

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { Daylight } = await import('../light/daylight.ts');

const at = (minute: number) => `2026-12-25T${String(Math.floor(minute / 60) % 24).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}:00`;

test('by day every second picture draws the shadows, or every one; who asks out of turn is not refused', () => {
  const turns = new ShadowTurns(), map = { autoUpdate: true, needsUpdate: false }, sun = { intensity: 2 }, drawn: boolean[] = [];
  for (let i = 0; i < 6; i++) { if (i === 3) map.needsUpdate = true; turns.next(map, sun, 2); drawn.push(map.autoUpdate || map.needsUpdate); map.needsUpdate = false; }
  assert.deepEqual(drawn, [true, false, true, true, true, false]);
  turns.next(map, sun, 1); assert.equal(map.autoUpdate, true);
});

test('the shadows rest only while the light that throws them gives nothing, whatever the hour is called', () => {
  // the page's own light through a day: the hours in which it gives nothing are hours of the night, and there are some
  for (const eden of [true, false]) {
    const light = new Daylight(new THREE.Scene()), dark: number[] = []; light.setNightLighting(eden);
    for (let m = 0; m < 1440; m += 5) { light.update(at(m)); if (!(light.sun.intensity > 0)) dark.push(m); }
    assert.ok(dark.length > 60 && dark.includes(1350) && !dark.some((m) => m > 600 && m < 900), `${dark.length} of 288`);
    light.dispose();
  }
  // a light that gives a little at night, as a moon would, keeps its shadows; the faintest light counts
  const map = { autoUpdate: false, needsUpdate: false }, count = (intensity: number) => { const turns = new ShadowTurns(); let n = 0; for (let i = 0; i < NIGHT_EVERY * 2; i++) { map.needsUpdate = false; turns.next(map, { intensity }, 2); if (map.needsUpdate) n++; } return n; };
  assert.equal(count(0.05), NIGHT_EVERY); assert.equal(count(1e-9), NIGHT_EVERY); assert.equal(count(0), 2, 'what came at night is drawn now and then');
});

test('the first picture with light in it draws both maps, for where things stand then', () => {
  const passes: string[] = [], map = { autoUpdate: true, needsUpdate: false, render(lights: THREE.DirectionalLight[], root: THREE.Object3D) {
    if (!this.autoUpdate && !this.needsUpdate) return;
    for (const l of lights) if (l.shadow.autoUpdate || l.shadow.needsUpdate) passes.push(`${l.name} ${l.target.position.x} ${root.children.some((o) => o.name === 'still' && o.visible)}`);
    this.needsUpdate = false;
  } };
  const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(), baked = new THREE.DirectionalLight(), still = new THREE.Mesh(), turns = new ShadowTurns();
  sun.name = 'sun'; baked.name = 'kept'; still.name = 'still'; sun.shadow.mapSize.set(2048, 2048); baked.shadow.autoUpdate = false; sun.position.set(48, 64, 0); scene.add(sun, sun.target, baked, baked.target, still);
  Object.assign(sun.shadow.camera, { left: -48, right: 48, top: 48, bottom: -48 });
  const cache = new SunShadowCache({ shadowMap: map } as unknown as THREE.WebGLRenderer, scene, sun, baked, { enabled: () => true, statics: () => [still], revision: () => 1 });
  let now = 0; const picture = (intensity: number) => { sun.intensity = intensity; turns.next(map, sun, 2); cache.prepare(map.autoUpdate || map.needsUpdate, now += 33); map.render([sun, baked], scene); };
  const walk = (x: number) => { sun.target.position.x = x; sun.position.x = 48 + x; };
  for (let i = 0; i < 4; i++) picture(1);
  passes.length = 0; for (let i = 0; i < 41; i++) { walk(i * 10); picture(0); }
  assert.deepEqual(passes, [], 'a walk of 400 m in the dark');
  picture(1e-6); assert.deepEqual(passes, ['kept 400 true', 'sun 400 false'], 'before anybody reads them');
  picture(1e-5); picture(1e-4); assert.equal(passes.length, 3, 'and on, every second');
});

test('nothing is linked at dusk or dawn: the same lights, the same text, by day and by night', () => {
  const scene = new THREE.Scene(), light = new Daylight(scene), lights = new WebGLLights({ has: () => false } as never), fields = () => { lights.setup([light.sun, light.hemi, light.fill]); return JSON.stringify([lights.state.version, lights.state.hash]); };
  light.setNightLighting(true); light.update(at(720)); const day = fields(); light.update(at(1350));
  assert.equal(light.sun.intensity, 0); assert.equal(light.sun.castShadow, true); assert.equal(fields(), day); light.dispose();
  // whether the maps are asked is decided by the light's number, in front of every line that asks one
  const chunk = bakedSunShadowChunk(THREE.ShaderChunk.lights_fragment_begin), from = chunk.indexOf('EDEN_BAKED_SUN'), lines = chunk.slice(from).split('\n').filter((l) => /receiveShadow/.test(l));
  assert.equal(lines.length, 3); for (const l of lines) assert.match(l, /^\s*if \( directLight\.color != vec3\( 0\.0 \) \) directLight\.color \*= \( directLight\.visible && receiveShadow \) \? /);
});
