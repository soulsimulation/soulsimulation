import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SkyDome } from '../../../atmosphere/sky.ts';
import { resolveLook } from '../record.ts';
import { WORLD_LOOKS } from '../worlds.ts';
import { LookNext, type LookFrameContext } from '../index.ts';
import { applyAnisotropy, raiseAnisotropy } from './anisotropy.ts';
import { readSky, skyColours, skyOnGround, type SkyNow } from './sky-colours.ts';
import { duskShare, skyShares } from './sky-light.ts';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');  // world-path.ts reads it on import
const { Daylight } = await import('../../../daylight.ts');
const { createWorldAtmosphere } = await import('../../../WorldAtmosphere.ts');
const { lookExposure } = await import('../../WorldLook.ts');

const TUNING = { sky: 1, skyHue: 1, ground: '#c08040', bounce: 0.5, nightSky: 1.5, nightLeast: 0, nightColour: '#ffffff' };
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

void test('a least light for the night: it lifts the dark, in its own colour, and leaves day and dusk as they are', () => {
  const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722, moon = { ...TUNING, nightSky: 1, nightLeast: 0.05 }, none = { ...moon, nightLeast: 0 };
  const of = (day: number, v: number, k: typeof TUNING) => readSky(now(day, 0, day, [v, v, v]), k, skyColours()).zenith;
  assert.deepEqual(of(1, 0.4, moon).toArray(), of(1, 0.4, none).toArray());
  assert.ok(luma(of(0.5, 0.3, moon)) < 1.03 * luma(of(0.5, 0.3, none)), 'dusk'); assert.ok(Math.abs(luma(of(0, 0.01, moon)) - 0.051) < 1e-3, 'night');
  const blue = of(0, 0.01, { ...moon, nightColour: '#0000ff' }), dusk = of(0.5, 0.3, { ...moon, nightColour: '#0000ff' }); assert.ok(blue.b > 10 * blue.r); assert.ok(dusk.r > 0.96 * dusk.b);
  assert.deepEqual([resolveLook('full').environment.nightLeast, resolveLook('full').environment.nightColour], [0, '#ffffff']);
});

void test('Little Martians: from sunset to night the open land is never lighter than the look already had it at dusk, and the night is moonlit', () => {
  const { environment: k, light: share, tone } = resolveLook('full', WORLD_LOOKS['verdelis-eden-1']), before = { ...k, nightLeast: 0, nightColour: '#ffffff' };
  const scene = new THREE.Scene(), light = new Daylight(scene), sky = createWorldAtmosphere(scene), camera = new THREE.PerspectiveCamera(); light.setNightLighting(true);
  /** What the page's own sky and sun put on flat ground at that minute, times the exposure. */
  const at = (minute: number) => {
    const clock = `2026-06-21T${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}:00`; light.update(clock);
    sky.update({ seconds: 1, dt: 0, clock, daylight: light.daylight, camera, eden: true, profile: 'world', reducedMotion: true, weather: null });
    const day = light.daylight!, by = lookExposure(day, 0), exposure = lookExposure(day, 1.4) * (tone.nightExposure + (tone.exposure - tone.nightExposure) * by);
    const dome = (scene.getObjectByName('atmosphere: sky and clouds') as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>).material.uniforms as SkyDome['uniforms'];
    const height = light.sun.position.clone().sub(light.sun.target.position).normalize().y, sun = share.sun * light.sun.intensity * height / Math.PI;
    const land = (tuning: typeof k) => exposure * (sun + k.strength * skyOnGround(readSky({ dome, background: scene.background as THREE.Color, sun: light.sun, daylight: day }, tuning, skyColours())));
    return { day, minute, was: land(before), is: land(k) };
  };
  const evening = Array.from({ length: 12 * 12 }, (_, i) => at(12 * 60 + i * 5)), sunset = evening.findIndex((x) => x.day <= 0.5), rest = evening.slice(sunset), night = evening.at(-1)!;
  assert.ok(sunset > 0 && night.day === 0);
  // the exposure opens a little before the sky fades, so dusk is lightest some minutes after sunset, with the least light and without
  const lightest = Math.max(...rest.map((x) => x.was)), say = (x: (typeof rest)[number]) => `minute ${x.minute}, daylight ${x.day.toFixed(2)}: ${x.is.toFixed(3)}, before ${x.was.toFixed(3)}, lightest ${lightest.toFixed(3)}`;
  assert.ok(lightest < 1.1 * rest[0].was, `${lightest} against ${rest[0].was} at sunset`);
  for (const x of rest) { assert.ok(x.is <= lightest * 1.02, say(x)); if (x.day > 0.2) assert.ok(x.is <= x.was * 1.05, say(x)); }
  assert.ok(night.is > 3 * night.was, `${night.is} against ${night.was}`); light.dispose(); sky.dispose();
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
