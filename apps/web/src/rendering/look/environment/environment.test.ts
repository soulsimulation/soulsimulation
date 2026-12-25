import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SkyDome } from '../../../atmosphere/sky.ts';
import { resolveLook } from '../record.ts';
import { WORLD_LOOKS } from '../worlds.ts';
import { LookNext, type LookFrameContext } from '../index.ts';
import { applyAnisotropy, raiseAnisotropy } from './anisotropy.ts';
import { readSky, skyColours, type SkyNow } from './sky-colours.ts';
import { DUSK_ON_GROUND, duskShare, skyShares } from './sky-light.ts';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');  // world-path.ts reads it on import
const { Daylight } = await import('../../../daylight.ts');

const TUNING = { sky: 1, skyHue: 1, nightColour: '', nightCool: 1, ground: '#c08040', bounce: 0.5, nightSky: 1.5, nightLeast: 0 };
function now(sunY: number, intensity: number, daylight: number, sky: [number, number, number]): SkyNow {
  const sun = new THREE.DirectionalLight(0xffffff, intensity), dome = new SkyDome().uniforms;
  sun.position.set(Math.sqrt(1 - sunY * sunY), sunY, 0); dome.uZenith.value.setRGB(...sky); dome.uHorizon.value.setRGB(...sky);
  return { dome, background: new THREE.Color(), sun, daylight };
}

void test('every direction is some of the sky and the ground, and all of it together', () => {
  for (const y of [-1, -0.5, -0.01, 0, 0.01, 0.5, 1]) assert.ok(Math.abs(skyShares(y).reduce((a, b) => a + b) - 1) < 1e-9, String(y));
  assert.deepEqual([skyShares(1), skyShares(0)], [[1, 0, 0], [0, 1, 0]]);
  assert.ok(skyShares(-0.5)[2] > 0.99);
  assert.ok(duskShare(1, 0, 0) > 4 * duskShare(-1, 0, 0)); assert.equal(duskShare(0, -1, 0), 0);
});

void test('what the band under a low sun lays on level ground, and three times as much on a wall that faces the sun', () => {
  const on = (nx: number, ny: number) => { let sum = 0; const N = 200; for (let i = 0; i < N; i++) for (let j = 0; j < 2 * N; j++) { const up = ((i + 0.5) / N - 0.5) * Math.PI, round = (j + 0.5) / N * Math.PI, x = Math.cos(up) * Math.cos(round), y = Math.sin(up); sum += duskShare(x, y, Math.cos(up) * Math.sin(round)) * Math.max(0, x * nx + y * ny) * Math.cos(up) * (Math.PI / N) ** 2; } return sum; };
  assert.ok(Math.abs(on(0, 1) / DUSK_ON_GROUND - 1) < 0.01, String(on(0, 1))); assert.ok(on(1, 0) > 3 * DUSK_ON_GROUND); assert.ok(on(-1, 0) < DUSK_ON_GROUND);
});

void test('the ground throws back its own colour by the sun that falls on it, and next to nothing at night', () => {
  const noon = readSky(now(1, 2.5, 1, [0.1, 0.3, 0.6]), TUNING, skyColours()), low = readSky(now(0.2, 2.5, 1, [0.1, 0.3, 0.6]), TUNING, skyColours());
  assert.ok(noon.ground.r > noon.ground.g && noon.ground.g > noon.ground.b); assert.ok(noon.ground.r > 2 * low.ground.r);
  assert.ok(noon.zenith.equals(new THREE.Color(0.1, 0.3, 0.6)), 'the sky as drawn');
  const night = readSky(now(0.1, 0, 0, [0.006, 0.01, 0.02]), TUNING, skyColours());
  assert.ok(Math.abs(night.zenith.b - 0.03) < 1e-6); assert.ok(night.ground.r < 0.01);
});

void test('less of the sky\'s colour keeps its brightness', () => {
  const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722, at = now(1, 2, 1, [0.1, 0.3, 0.6]);
  const all = readSky(at, TUNING, skyColours()).zenith, grey = readSky(at, { ...TUNING, skyHue: 0 }, skyColours()).zenith;
  assert.ok(Math.abs(luma(all) - luma(grey)) < 1e-6); assert.ok(Math.abs(grey.r - grey.b) < 1e-6);
});

void test('a least light of the night: nothing by day, little under a bright dusk sky, all of it in the dark', () => {
  const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
  const light = (day: number, v: number, nightLeast = 0.1) => luma(readSky(now(day, 0, day, [v, v, v]), { ...TUNING, nightSky: 1, nightLeast }, skyColours()).zenith);
  assert.equal(light(1, 0.3), light(1, 0.3, 0)); assert.ok(light(0.3, 0.2) < 1.13 * light(0.3, 0.2, 0)); assert.ok(light(0, 0.016) > 0.095 && light(0, 0.016) < 0.105, String(light(0, 0.016)));
  const dusk = [[1, 0.33], [0.5, 0.27], [0.3, 0.19], [0.1, 0.154], [0.04, 0.03], [0, 0.016]].map(([d, v]) => light(d, v));
  dusk.forEach((v, i) => assert.ok(!i || v < dusk[i - 1] + 0.01, String(dusk)));
});

void test('a colour of its own for the night sky\'s light: as bright as before, and by day nothing of it', () => {
  const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722, cool = { ...TUNING, nightColour: '#6f9cff' }, sky: [number, number, number] = [0.02, 0.015, 0.012];
  const [day, dayCool] = [TUNING, cool].map((k) => readSky(now(1, 2, 1, sky), k, skyColours()).zenith), [night, blue] = [TUNING, cool].map((k) => readSky(now(0.1, 0, 0, sky), k, skyColours()).zenith);
  assert.ok(day.equals(dayCool)); assert.ok(Math.abs(luma(night) - luma(blue)) < 1e-6); assert.ok(night.r > night.b && blue.b > 2 * blue.r);
});

void test('off unless a world asks, and never on a phone', () => {
  assert.equal(resolveLook('full').environment.on, false); assert.equal(resolveLook('full').environment.anisotropy, 0);
  for (const [id, world] of Object.entries(WORLD_LOOKS)) { const { environment } = resolveLook('phone', world); assert.deepEqual([environment.on, environment.anisotropy], [false, 0], id); }
});

void test('the hemisphere light gives way and comes back, and a photo at another hour takes the plain one', () => {
  const scene = new THREE.Scene(), light = new Daylight(scene); light.update('2026-06-21T12:00:00');
  const whole = light.hemi.intensity;
  light.setSkyShare(0.12); assert.ok(Math.abs(light.hemi.intensity - whole * 0.12) < 1e-9);
  scene.environment = new THREE.Texture(); scene.environmentIntensity = 0.8;
  const undo = light.photo('2026-06-21T12:00:00'); assert.deepEqual([light.hemi.intensity, scene.environmentIntensity], [whole, 0]);
  undo(); assert.ok(Math.abs(light.hemi.intensity - whole * 0.12) < 1e-9); assert.equal(scene.environmentIntensity, 0.8);
  light.setSkyShare(1); assert.equal(light.hemi.intensity, whole); light.dispose();
});

void test('the map that lights the scene is there before the first link, and the first frame draws that very one', () => {
  const drawn: number[] = [], state = { target: null as unknown, face: 0 };
  const renderer = { autoClear: true, toneMapping: THREE.NoToneMapping, outputColorSpace: THREE.LinearSRGBColorSpace, coordinateSystem: THREE.WebGLCoordinateSystem, xr: { enabled: false }, capabilities: { getMaxAnisotropy: () => 16 }, renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) },
    getContext: () => ({ getExtension: () => null }), getRenderTarget: () => state.target, getActiveCubeFace: () => state.face, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { state.target = t; }, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, clear() {}, compile() {}, state: { buffers: { depth: { getReversed: () => false } } }, properties: { get: () => ({}) }, render: () => { drawn.push(1); } } as unknown as THREE.WebGLRenderer;
  const scene = new THREE.Scene(), light = new Daylight(scene), was = new THREE.Texture(); light.update('2026-06-21T12:00:00'); scene.environment = was; scene.environmentIntensity = 0.5;
  // what a lit program's key takes from the map (three's WebGLPrograms.js)
  const key = () => { const t = scene.environment as THREE.Texture & { isPMREMTexture?: boolean; mipmaps: { width: number }[] }; return [t.uuid, t.mapping, t.isPMREMTexture, t.mipmaps.length, t.mipmaps[0]?.width]; };
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: { environment: { on: true } } } }), before = key(), shapes = drawn.length;
  assert.deepEqual(before.slice(2), [true, 5, 128]); assert.notEqual(scene.environment, was);
  look.scan(scene); assert.deepEqual([key(), drawn.length], [before, shapes], 'asked again, nothing is made twice');
  look.frame({ light, daylight: 1, shot: false } as unknown as LookFrameContext); assert.deepEqual(key(), before, 'the same program'); assert.equal(drawn.length - shapes, 30, 'all of it in the first frame, not a black start');
  look.set(false); assert.deepEqual([scene.environment, scene.environmentIntensity], [was, 0.5]);
  look.set(true); look.set(false); assert.deepEqual([scene.environment, scene.environmentIntensity], [was, 0.5], 'also where no frame ran'); look.dispose(); light.dispose();
});

void test('a shared texture keeps the higher anisotropy until its last material lets go, and an uploaded one is set in place', () => {
  const map = new THREE.Texture(), sharp = new THREE.Texture(), a = new THREE.MeshStandardMaterial({ map }), b = new THREE.MeshStandardMaterial({ map, emissiveMap: sharp }); sharp.anisotropy = 16;
  const set: number[] = [], held = {}, gl = { getExtension: () => ({ TEXTURE_MAX_ANISOTROPY_EXT: 1 }), TEXTURE_2D: 2, texParameterf: (_t: number, _p: number, v: number) => set.push(v) };
  const renderer = { getContext: () => gl, capabilities: { getMaxAnisotropy: () => 16 }, properties: { get: (t: THREE.Texture) => t === map ? { __webglTexture: held } : {} }, state: { bindTexture: () => {}, unbindTexture: () => {} } } as unknown as THREE.WebGLRenderer;
  const version = map.version, offs = [raiseAnisotropy(a, 8), raiseAnisotropy(b, 8)]; applyAnisotropy(renderer);
  assert.deepEqual([map.anisotropy, sharp.anisotropy, set], [8, 16, [8]]); assert.equal(map.version, version, 'not uploaded again');
  offs[0]?.(); assert.equal(map.anisotropy, 8);
  offs[1]?.(); applyAnisotropy(renderer); assert.deepEqual([map.anisotropy, set], [THREE.Texture.DEFAULT_ANISOTROPY, [8, 1]]);
});
