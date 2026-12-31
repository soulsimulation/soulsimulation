// #11569: a world's own mood on the page: its sky, light, haze and sight as its creator gave them, by day, by night, in
// clouds and in fog, and all of it gone again when it is taken back.
//   node --test apps/web/src/atmosphere/mood.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as THREE from 'three';
import { hazeOf, moodOf, northernLights, ownMoon, paintSky } from './mood.ts';
import { MOON_R, SkyDome } from './sky.ts';

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { createWorldAtmosphere } = await import('../light/WorldAtmosphere.ts');

const EVENING = [['mood:zenith', 0x4a6fa5], ['mood:horizon', 0xffb0c0], ['mood:light', 0xffd8dc], ['mood:sun', 0xffa070], ['mood:sun-strength', 60], ['mood:haze', 0xffc4cc], ['mood:sight', 200]];

/** What is drawn of a world with `mood`, after each of `then` was set on the open page. */
function drawn(mood: unknown, { daylight = 1, clouds = 0, fog = 0, then = [] as unknown[], up = 2 } = {}) {
  const scene = new THREE.Scene(), root = new THREE.Group(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 600);
  scene.background = new THREE.Color(daylight > 0.5 ? '#78b2d5' : '#0a1226'); root.userData.edenSkyPalette = 'clear-day'; root.userData.edenSkyMood = mood;
  camera.position.y = up; camera.updateMatrixWorld();
  const sun = new THREE.DirectionalLight('#fff5dd', 2), hemi = new THREE.HemisphereLight('#ffffff', '#888888', 1); sun.castShadow = true; scene.add(root, sun, sun.target, hemi);
  const atmosphere = createWorldAtmosphere(scene);
  const draw = (seconds: number) => atmosphere.update({ seconds, dt: 1 / 60, daylight, camera, eden: true, profile: 'world', reducedMotion: false, clock: daylight > 0.5 ? '2026-06-05T12:00:00' : '2026-06-01T21:00:00', indoors: () => false,
    weather: { kind: fog > 0 ? 'fog' : 'clear', clouds, rain: 0, wind: 0, fog, intensity: 1 } } as Parameters<typeof atmosphere.update>[0]);
  draw(0); then.forEach((m, i) => { root.userData.edenSkyMood = m; draw((i + 1) / 60); });
  const out = { zenith: '', horizon: '', air: '', haze: 0, sun: sun.color.getHexString(), light: hemi.color.getHexString(), sunStrength: sun.intensity, program: '', stars: 0, moon: [] as number[], aurora: [] as number[] };
  scene.traverse((o) => {
    const u = ((o as THREE.Mesh).material as THREE.ShaderMaterial | undefined)?.uniforms;
    if (u?.uZenith && u.uHorizon) {
      out.program = ((o as THREE.Mesh).material as THREE.ShaderMaterial).fragmentShader; out.stars = u.uBow.value.y; out.moon = [...u.uMoonOwn.value.toArray(), u.uMoonUp.value, u.uMoon.value.w]; out.aurora = u.uAurora.value.toArray();
      out.zenith = (u.uZenith.value as THREE.Color).getHexString(); out.horizon = (u.uHorizon.value as THREE.Color).getHexString();
    }
  });
  const air = scene.fog as THREE.FogExp2; out.air = air.color.getHexString(); out.haze = air.density;
  atmosphere.dispose(); assert.deepEqual(['skyMine', 'lightMine', 'moonMine'].filter((k) => k in scene.userData), [], 'nothing of it stays on the scene');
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
  assert.deepEqual(drawn([['mood:comet', 1], 7, ['mood:sun']]), plain, 'and so is what the page does not know');
  assert.deepEqual(drawn([['mood:comet', 1], ...EVENING, ['mood:comet-tail', 0xffffff]]), drawn(EVENING), 'which harms nothing that stands beside it');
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
  const { Daylight } = await import('../light/daylight.ts'), { LookNext } = await import('../rendering/look/index.ts');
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

const NIGHT = { daylight: 0 }, GREEN = [['mood:aurora', 0x39ff9c]];
/** The program of a sky nobody gave a moon or northern lights. It is drawn in every world in every frame, so it changes only when that
 *  is meant; then the new number goes here. */
const PLAIN = '3154fb17ecb701af';
test('a world without a moon or lights of its own keeps the sky\'s program to the letter', () => {
  const plain = new SkyDome(), { version } = plain.mesh.material, text = plain.mesh.material.fragmentShader;
  assert.equal(createHash('sha256').update(text + plain.mesh.material.vertexShader).digest('hex').slice(0, 16), PLAIN);
  for (const mood of [null, [], EVENING, [['mood:stars', 200]]]) for (const daylight of [0, 1]) assert.equal(drawn(mood, { daylight }).program, text);
  plain.wear({ moon: false, aurora: false }, false); assert.equal(plain.mesh.material.version, version, 'and it is not built again');
  plain.wear({ moon: true, aurora: true }, false); const own = plain.mesh.material; assert.notEqual(own.fragmentShader, text); assert.equal(own.version, version + 1);
  plain.wear({ moon: true, aurora: true }, false); assert.equal(own.version, version + 1, 'once for what is asked');
  const parts = own.defines.AURORA_PARTS as number; plain.wear({ moon: false, aurora: false }, true); assert.equal(own.fragmentShader, text); assert.deepEqual(own.defines, {});
  plain.wear({ moon: false, aurora: true }, true); assert.ok((own.defines.AURORA_PARTS as number) < parts, 'a phone has less to do'); plain.dispose();
});

test('a moon of the world\'s own: its colour and size, up when the page\'s own is, and the page\'s own again without it', () => {
  const red = drawn([['mood:moon', 0xd8402a], ['mood:moon-size', 1500]], NIGHT), c = new THREE.Color(0xd8402a), plain = drawn(null, NIGHT);
  assert.deepEqual(red.moon.slice(0, 3), [c.r, c.g, c.b]); assert.ok(Math.abs(red.moon[3] / MOON_R - 15) < 1e-9); assert.ok(red.moon[4] > 0.9);
  assert.equal(drawn([['mood:moon', 0xd8402a]], NIGHT).moon[3], MOON_R, 'a colour alone keeps the size');
  assert.deepEqual(drawn([['mood:moon-size', 600]], NIGHT).moon.slice(0, 3), [.96, .94, .88], 'a size alone the colour');
  for (const daylight of [0, 1]) { const { moon } = drawn([['mood:moon', 0xd8402a]], { daylight }); assert.equal(moon[4], moon[5], 'seen by day and by night as well as the page\'s own'); }
  assert.deepEqual(drawn([['mood:moon-size', 600], ...GREEN], { ...NIGHT, then: [null] }).program, plain.program);
  assert.deepEqual([red.zenith, red.horizon, red.air, red.light, red.sun], [plain.zenith, plain.horizon, plain.air, plain.light, plain.sun], 'and nothing else changes');
});

/** What the sky is told of a moon of its own that stands `up` degrees high, the sun 40 degrees round to the side and below the horizon. */
const moonAt = (rows: unknown, up: number) => {
  const a = up * Math.PI / 180, moon = new THREE.Vector3(Math.cos(a), Math.sin(a), 0), sun = new THREE.Vector3(-1, -.4, .6).normalize(), u = { uMoonOwn: { value: new THREE.Vector4() }, uMoonSun: { value: new THREE.Vector4() }, uMoonUp: { value: 0 } };
  ownMoon(moodOf(rows)!.moon!, MOON_R, { moon, sun, illumination: .7 }, 1, u);
  const { x, y, z, w } = u.uMoonSun.value, light = new THREE.Vector3(x, y, z); return { up: u.uMoonUp.value, light, share: w, moon, sun, face: .5 * (1 - light.dot(moon)) };
};
test('#11996: a moon is seen from when its upper rim is, however wide, and goes the same way', () => {
  const rim = (size: number) => (size / 100 - 1) * MOON_R * 180 / Math.PI;
  for (const size of [100, 600, 1500]) { const at = (up: number) => moonAt([['mood:moon-size', size]], up - rim(size)).up; assert.equal(at(-1.6), 0, `${size}: wholly down`); assert.ok(Math.abs(at(0) - .5) < 1e-6); assert.ok(at(1.6) > 1 - 1e-9, `${size}: its rim is up`); }
  assert.equal(moonAt([['mood:moon-size', 1500]], -5).up, 1, 'a quarter of a huge one stands over the horizon'); assert.equal(moonAt([['mood:moon-size', 50]], -1.6).up, 0);
});

test('#11996: how much of its face is lit is what was said, from the sun\'s side, and the date\'s where nothing was', () => {
  for (const lit of [0, 25, 50, 100]) { const m = moonAt([['mood:moon-lit', lit]], 20); assert.ok(Math.abs(m.face - lit / 100) < 1e-6 && Math.abs(m.light.length() - 1) < 1e-6, `${lit}: ${m.face}`); assert.equal(m.share, lit / 100); }
  const half = moonAt([['mood:moon-lit', 50]], 20); assert.ok(half.light.dot(half.sun) > .3, 'the side the sun is on');
  const date = moonAt([['mood:moon-size', 600]], 20); assert.ok(date.light.distanceTo(date.sun) < 1e-6); assert.equal(date.share, .7);
  const straight = { uMoonOwn: { value: new THREE.Vector4() }, uMoonSun: { value: new THREE.Vector4() }, uMoonUp: { value: 0 } }, up = new THREE.Vector3(0, 1, 0);
  ownMoon(moodOf([['mood:moon-lit', 30]])!.moon!, MOON_R, { moon: up, sun: up.clone().negate(), illumination: 1 }, 1, straight); assert.ok(straight.uMoonSun.value.toArray().every(Number.isFinite), 'the sun right behind');
});

test('#11996: a colour given to the sky comes no farther from what was said than by mixing the light alone', () => {
  for (const say of [0xffd0e0, 0xff8030, 0x2a1150, 0x4a6fa5, 0xffffff]) for (const cloud of [0, .3, .8, 1]) {
    const own = [new THREE.Color(0x78b2d5), new THREE.Color(0xc8d2dc), new THREE.Color(0xc0c8d0)], [zenith, horizon, air] = own.map((c) => c.clone()), to = new THREE.Color(say);
    paintSky(moodOf([['mood:zenith', say], ['mood:horizon', say]])!, zenith, horizon, air, 1, cloud, 0);
    for (const [now, was] of [[zenith, own[0]], [horizon, own[1]]]) for (const x of ['r', 'g', 'b'] as const) assert.ok(Math.abs(now[x] - to[x]) <= Math.abs(was[x] + (to[x] - was[x]) * (1 - .5 * cloud) - to[x]) + 1e-9, `${say.toString(16)} ${cloud} ${x}`);
  }
});

test('stars as strong as was said, and none by day', () => {
  const plain = drawn(null, NIGHT); assert.ok(plain.stars > 0.3);
  for (const [say, times] of [[0, 0], [50, .5], [300, 3]]) { const own = drawn([['mood:stars', say]], NIGHT); assert.ok(Math.abs(own.stars - plain.stars * times) < 1e-9); assert.equal(own.program, plain.program); }
  assert.equal(drawn([['mood:stars', 300]]).stars, 0);
});

test('northern lights from dusk to dawn, by day only what is asked over 100 and faint, none behind cloud or in fog', () => {
  const at = (x: number, on: Parameters<typeof drawn>[1]) => drawn([...GREEN, ['mood:aurora-strength', x]], on).aurora[3];
  assert.equal(at(100, NIGHT), 1); assert.equal(at(50, NIGHT), .5); assert.equal(at(100, {}), 0);
  assert.ok(at(200, {}) > 0.1 && at(200, {}) < 0.5); assert.equal(at(0, NIGHT), 0);
  assert.equal(at(200, { ...NIGHT, clouds: 1 }), 0); assert.equal(at(200, { ...NIGHT, fog: 1 }), 0);
  assert.equal(drawn([['mood:aurora-top', 0xff4fa0]], NIGHT).aurora[3], 1, 'one row is enough');
  const green = new THREE.Color(...drawn(GREEN, NIGHT).aurora.slice(0, 3) as [number, number, number]); assert.ok(green.g > 2 * green.r);
});

test('northern lights go slowly and never jump, for hours', () => {
  const u = { uAurora: { value: new THREE.Vector4() }, uAuroraTop: { value: new THREE.Color() }, uAuroraAt: { value: new THREE.Vector4() } }, own = moodOf(GREEN)!.aurora!;
  const at = (seconds: number) => { northernLights(own, u, 0, 0, 0, seconds); const { x, y, z, w } = u.uAuroraAt.value; return [Math.sin(x), Math.cos(x), Math.sin(y), Math.cos(y), Math.sin(z), Math.cos(z), Math.sin(w * Math.PI), Math.cos(w * Math.PI)]; };
  for (let s = 0; s < 20000; s += 7.3) { const a = at(s), b = at(s + 1); a.forEach((x, i) => assert.ok(Math.abs(x - b[i]) < 0.04, `${s}`)); }
  assert.ok(at(0).some((x, i) => Math.abs(x - at(20)[i]) > 0.3), 'but they do go');
});

test('#11978: a deep violet is drawn deep, not mixed with the pale sky it stands in for, and stays violet by night', () => {
  const DEEP = [['mood:zenith', 0x2a1150]], deep = new THREE.Color(0x2a1150), blueness = (hex: string) => { const c = new THREE.Color(`#${hex}`); return c.b / Math.max(c.g, 1e-4); };
  const noon = drawn(DEEP, { clouds: 0.18 }).zenith, night = drawn(DEEP, NIGHT).zenith, page = drawn(null, NIGHT).zenith;
  assert.ok(near(noon, '2a1150') < 0.06, `noon with a few clouds: ${noon}`);
  assert.ok(blueness(night) > 2.5 && blueness(night) < blueness(deep.getHexString()) + 1, `night: ${night}`);
  assert.ok(bright(night) >= bright(page) * 0.7 && bright(night) < 0.12, `as dark as the page's own night, ${page}, and no darker: ${night}`);
});
