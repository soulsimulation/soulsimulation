// #11569: a world's own mood on the page: its sky, light, haze and sight as its creator gave them, by day, by night, in
// clouds and in fog, and all of it gone again when it is taken back.
//   node --test apps/web/src/atmosphere/mood.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { hazeOf, moodOf, paintSky } from './mood.ts';

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { createWorldAtmosphere } = await import('../WorldAtmosphere.ts');

const EVENING = [['mood:zenith', 0x4a6fa5], ['mood:horizon', 0xffb0c0], ['mood:light', 0xffd8dc], ['mood:sun', 0xffa070], ['mood:sun-strength', 60], ['mood:haze', 0xffc4cc], ['mood:sight', 200]];

/** What is drawn of a world with `mood`, after each of `then` was set on the open page. */
function drawn(mood: unknown, { daylight = 1, clouds = 0, fog = 0, then = [] as unknown[], up = 2 } = {}) {
  const scene = new THREE.Scene(), root = new THREE.Group(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 600);
  scene.background = new THREE.Color(daylight > 0.5 ? '#78b2d5' : '#0a1226'); root.userData.edenSkyPalette = 'clear-day'; root.userData.edenSkyMood = mood;
  camera.position.y = up; camera.updateMatrixWorld();
  const sun = new THREE.DirectionalLight('#fff5dd', 2), hemi = new THREE.HemisphereLight('#ffffff', '#888888', 1); sun.castShadow = true; scene.add(root, sun, sun.target, hemi);
  const atmosphere = createWorldAtmosphere(scene);
  const draw = (seconds: number) => atmosphere.update({ seconds, dt: 1 / 60, daylight, camera, eden: true, profile: 'world', reducedMotion: false, clock: daylight > 0.5 ? '2026-06-05T12:00:00' : '2026-06-05T01:00:00', indoors: () => false,
    weather: { kind: fog > 0 ? 'fog' : 'clear', clouds, rain: 0, wind: 0, fog, intensity: 1 } } as Parameters<typeof atmosphere.update>[0]);
  draw(0); then.forEach((m, i) => { root.userData.edenSkyMood = m; draw((i + 1) / 60); });
  const out = { zenith: '', horizon: '', air: '', haze: 0, sun: sun.color.getHexString(), light: hemi.color.getHexString(), sunStrength: sun.intensity };
  scene.traverse((o) => {
    const u = ((o as THREE.Mesh).material as THREE.ShaderMaterial | undefined)?.uniforms;
    if (u?.uZenith && u.uHorizon) { out.zenith = (u.uZenith.value as THREE.Color).getHexString(); out.horizon = (u.uHorizon.value as THREE.Color).getHexString(); }
  });
  const air = scene.fog as THREE.FogExp2; out.air = air.color.getHexString(); out.haze = air.density;
  atmosphere.dispose();
  return { ...out, after: { sun: sun.color.getHexString(), light: hemi.color.getHexString(), sunStrength: sun.intensity } };
}
const bright = (hex: string) => { const c = new THREE.Color(`#${hex}`); return Math.max(c.r, c.g, c.b); };
const near = (a: string, b: string) => { const x = new THREE.Color(`#${a}`), y = new THREE.Color(`#${b}`); return Math.abs(x.r - y.r) + Math.abs(x.g - y.g) + Math.abs(x.b - y.b); };

test('at a clear noon the sky, the haze and the lights are the colours given', () => {
  const plain = drawn(null), own = drawn(EVENING);
  assert.deepEqual([own.zenith, own.horizon, own.air], ['4a6fa5', 'ffb0c0', 'ffc4cc']);
  for (const [part, c] of [['sun', 'ffa070'], ['light', 'ffd8dc']] as const) assert.ok(near(own[part], c) < near(plain[part], c) * 0.6, `${part}: most of the way, ${plain[part]} to ${own[part]}`);
  assert.ok(Math.abs(own.sunStrength / plain.sunStrength - 0.6) < 1e-6);
  assert.ok(own.haze > 5 * plain.haze, 'one sees 200 m');
});

test('what is not given stays the page\'s own', () => {
  const plain = drawn(null), own = drawn([['mood:zenith', 0x402060]]);
  assert.equal(own.zenith, '402060');
  assert.deepEqual([own.horizon, own.air, own.haze, own.sun, own.light, own.sunStrength], [plain.horizon, plain.air, plain.haze, plain.sun, plain.light, plain.sunStrength]);
  assert.deepEqual(drawn([]), plain, 'the empty list is none');
  assert.deepEqual(drawn([['mood:moon', 1], 7, ['mood:sun']]), plain, 'and so is what the page does not know');
});

test('night stays night, in the world\'s own tone', () => {
  const plain = drawn(null, { daylight: 0 }), own = drawn(EVENING, { daylight: 0 });
  assert.notEqual(own.horizon, plain.horizon);
  assert.ok(bright(own.horizon) < 0.12 && bright(own.zenith) < 0.12, `${own.zenith} ${own.horizon}`);
});

test('clouds grey it, and a fog has the haze\'s colour', () => {
  const clear = drawn(EVENING), clouds = drawn(EVENING, { clouds: 1 }), fog = drawn([['mood:haze', 0xe0c040]], { fog: 1 });
  assert.ok(near(clouds.horizon, clear.horizon) > 0.1);
  assert.equal(fog.air, 'e0c040');
  assert.ok(near(fog.horizon, 'e0c040') < 0.15, fog.horizon);
});

test('set, changed and taken back while the page is open, each in the next frame', () => {
  const { after: _, ...own } = drawn(EVENING), { after: __, ...late } = drawn(null, { then: [EVENING] });
  assert.deepEqual(late, own);
  const plain = drawn(null);
  assert.deepEqual(drawn(EVENING, { then: [null] }), plain);
  assert.deepEqual(drawn(EVENING).after, drawn(null).after, 'and nothing of it is left once the page is done with the world');
});

test('one sees as far as was said, and from above still the ground', () => {
  const left = (haze: number, d: number) => Math.exp(-((haze * d) ** 2)), mood = (sight: number) => moodOf([['mood:sight', sight]]);
  for (const sight of [100, 500, 2000]) assert.ok(Math.abs(left(hazeOf(mood(sight), 0.0009, 0, 2), sight) - 0.05) < 1e-9, `${sight} m`);
  assert.ok(left(hazeOf(mood(100), 0.0007, 0, 150), 200) > 0.7, 'the ground from 150 m up');
  assert.equal(hazeOf(null, 0.0009, 0.004, 2), 0.0049);
  const clear = hazeOf(mood(500), 0.0009, 0, 2);
  assert.equal(hazeOf(mood(500), 0.0009, clear / 2, 2), clear, 'a thin fog adds nothing to it');
  assert.equal(hazeOf(mood(500), 0.0009, clear * 2, 2), clear * 2, 'a thicker one is what counts');
});

test('in a world whose look has a sky of its own (Mars), a creator\'s colours are the ones seen, and that sky is back without them', async () => {
  const { Daylight } = await import('../daylight.ts'), { LookNext } = await import('../rendering/look/index.ts');
  const scene = new THREE.Scene(), light = new Daylight(scene), root = new THREE.Group(), camera = new THREE.PerspectiveCamera();
  root.userData.edenSkyPalette = 'clear-day'; scene.add(root);
  const atmosphere = createWorldAtmosphere(scene);
  const renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'phone', search: '', renderer, scene, available: true, worlds: {} });
  look.set(true); look.values({ sky: { kind: 'mars-held' } });
  let seconds = 0;
  const seen = (mood: unknown) => {
    root.userData.edenSkyMood = mood;
    for (let i = 0; i < 200; i++) {
      seconds += 0.5; light.update('2026-12-23T12:00:00');
      atmosphere.update({ seconds, dt: 0.5, clock: '2026-12-23T12:00:00', daylight: light.daylight, camera, eden: true, profile: 'world', reducedMotion: false, indoors: () => false, weather: { kind: 'clear', clouds: 0, rain: 0, wind: 0, fog: 0, intensity: 1 } } as Parameters<typeof atmosphere.update>[0]);
      look.frame({ camera, light, daylight: light.daylight, night: 0, hour: 12, dt: 0.5, seconds, target: new THREE.Vector3(), shot: true, groundHeight: () => null });
    }
    const dome = (scene.userData.skyNow as () => Record<string, { value: THREE.Color }>)();
    return [dome.uZenith.value, dome.uHorizon.value, (scene.fog as THREE.FogExp2).color, light.sun.color, light.hemi.color].map((c) => c.getHexString());
  };
  const mars = seen(null), own = seen(EVENING), sight = seen([['mood:sight', 300]]);
  for (const [i, c] of ['4a6fa5', 'ffb0c0', 'ffc4cc', 'ffa070', 'ffd8dc'].entries()) assert.ok(near(own[i], c) < (i < 3 ? 0.25 : 0.5), `${i}: ${own[i]}, not ${c}`);
  assert.ok(near(mars[0], own[0]) > 0.2, `${mars[0]} ${own[0]}`);
  assert.deepEqual(sight, mars, 'how far one sees changes no colour');
  look.dispose(); atmosphere.dispose(); light.dispose();
});

test('light in a colour as dark as can be still shows faces, and a dark sky stays as dark as was said', () => {
  const plain = drawn(null), own = drawn([['mood:sun', 0x000000], ['mood:light', 0x200000], ['mood:zenith', 0x101018]]);
  assert.equal(own.zenith, '101018');
  for (const part of ['sun', 'light'] as const) assert.ok(bright(own[part]) >= 0.5 && bright(own[part]) <= bright(plain[part]), `${part} ${own[part]}`);
});

test('through dusk the sky goes from the colours given into the night in one tone, without a jump', () => {
  let last = Infinity;
  for (let day = 1; day >= -1e-9; day -= 0.05) {
    const [zenith, horizon, air] = ['20304a', '806050', '907060'].map((c) => new THREE.Color(`#${c}`).multiplyScalar(0.05 + 0.95 * day));
    paintSky(moodOf(EVENING)!, zenith, horizon, air, Math.max(0, day), 0, 0);
    const b = Math.max(horizon.r, horizon.g, horizon.b);
    assert.ok(b <= last && (last === Infinity || last - b < 0.12), `${day.toFixed(2)}: ${last} to ${b}`);
    assert.ok(horizon.r > horizon.b && horizon.r > horizon.g, 'still its rose');
    last = b;
  }
  assert.ok(last > 0.01 && last < 0.12, `night: ${last}`);
});

test('a haze one cannot see far in stands before the sky too, a colour given for the sky stays', () => {
  const yellow = (hex: string) => { const c = new THREE.Color(`#${hex}`); return c.r > c.b; };
  const dust = drawn([['mood:haze', 0xd8a850], ['mood:sight', 120]]);
  assert.ok(yellow(dust.horizon), `the sky low over the hills is dusty: ${dust.horizon}`);
  const far = drawn([['mood:haze', 0xd8a850], ['mood:sight', 1500]]), none = drawn(undefined);
  assert.equal(far.horizon, none.horizon, 'a far sight leaves the sky as it is');
  assert.equal(far.zenith, none.zenith);
  const blue = [['mood:haze', 0xd8a850], ['mood:horizon', 0x3060ff]];
  assert.equal(drawn([...blue, ['mood:sight', 120]]).horizon, drawn(blue).horizon, 'the colour given');
});
