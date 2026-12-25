import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');  // world-path.ts reads it on import
const { Daylight } = await import('../../../daylight.ts');
const { createWorldAtmosphere } = await import('../../../WorldAtmosphere.ts');
const { LookNext } = await import('../index.ts');
const { SKIES, airNow, luma, readAir } = await import('./air.ts');
const { drawAir, isFarLand, isSkyDome, lightFar } = await import('./dome.ts');
const { loadTurning, turning, turnSky } = await import('./moons.ts');
const { BANDS, BANDS_DRAW, BANDS_TOP, HIGH_PARS, afterAt, highUniforms } = await import('./high.ts');
const { STRIPS } = await import('./bands.ts');
const { heightFor, readWeather, weatherNow } = await import('./weather-now.ts');
const { WORLD_LOOKS } = await import('../worlds.ts');
const { resolveLook } = await import('../record.ts');
const { iceAt } = await import('../groups/sky.ts');
const { clockMs } = await import('../../../atmosphere/weather.ts');
import type { SkyDome } from '../../../atmosphere/sky.ts';
import type { LookShader } from '../registry.ts';

type Weather = { kind: string; clouds: number; rain: number; wind: number; fog: number; intensity: number };
const CLEAR: Weather = { kind: 'clear', clouds: 0.1, rain: 0, wind: 0.2, fog: 0, intensity: 0 };
/** The page's own light and atmosphere at a clock, settled in one weather, with the look over it. */
function page(clock: string, weather: Weather = CLEAR) {
  const scene = new THREE.Scene(), light = new Daylight(scene), atmosphere = createWorldAtmosphere(scene), camera = new THREE.PerspectiveCamera();
  const drawn = { strips: 0 }, renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, shadowMap: {}, info: {}, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0,
    getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, setRenderTarget() {}, render: () => { drawn.strips++; } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'phone', search: '', renderer, scene, available: true, worlds: {} });
  let seconds = 0;
  const frame = (n = 1) => { for (let i = 0; i < n; i++) { seconds += 0.5; light.update(clock); atmosphere.update({ seconds, dt: 0.5, clock, daylight: light.daylight, camera, eden: true, profile: 'world', reducedMotion: false, weather: weather as never });
    if (look.on) look.frame({ camera, light, daylight: light.daylight, night: 0, hour: 12, dt: 0.5, seconds, target: new THREE.Vector3(), shot: true, groundHeight: () => null }); } };
  frame(400);
  const dome = (scene.userData.skyNow as () => SkyDome['uniforms'])();
  const all = () => JSON.stringify([Object.entries(dome).filter(([k]) => k !== 'uNoise' && k !== 'uCloud' && k !== 'uBow').map(([, u]) => u.value), dome.uCloud.value.x, dome.uBow.value.y, light.sun.color, light.hemi.color, light.fill.color, light.sun.intensity, light.sun.shadow.radius, scene.fog && (scene.fog as THREE.Fog).color]);
  return { drawn, scene, light, look, dome, frame, all, weather: () => readWeather(dome, light.daylight!, weatherNow()), done: () => { look.dispose(); atmosphere.dispose(); light.dispose(); } };
}
const DUSTY = new Map([['verdelis-eden-1', 'mars-held']]);
void test('a world without a sky line keeps the page\'s own sky', () => {
  for (const tier of ['full', 'phone'] as const) {
    assert.equal(resolveLook(tier).sky.kind, 'page');
    for (const [id, entry] of Object.entries(WORLD_LOOKS)) { assert.equal(resolveLook(tier, entry).sky.kind, DUSTY.get(id) ?? 'page', id); assert.equal(entry.sky !== undefined, DUSTY.has(id), id); }
  }
});
const brown = (c: THREE.Color) => c.r > c.g && c.g > c.b;

void test('off is the page\'s own sky, and switching back leaves nothing behind', () => {
  for (const clock of ['2026-12-23T12:00:00', '2026-12-23T16:40:00', '2026-12-23T22:30:00']) {
    const p = page(clock); p.frame(); const was = p.all();
    p.look.set(true); p.frame(); assert.equal(p.all(), was, 'on, with the page\'s own kind');
    p.look.values({ sky: { kind: 'mars-held' } }); p.frame(3); assert.notEqual(p.all(), was);
    p.look.values({ sky: { kind: 'page' } }); p.frame(2); assert.equal(p.all(), was, 'kind back to page');
    p.look.values({ sky: { kind: 'mars-held' } }); p.frame(3); p.look.set(false); p.frame(); assert.equal(p.all(), was, 'look off');
    p.done();
  }
});

void test('by day the sky, the far things and the fill are brown, the light on things keeps its strength, and no clouds are heaped', () => {
  const p = page('2026-12-23T12:00:00'), sun = luma(p.light.sun.color), hemi = luma(p.light.hemi.color);
  assert.ok(p.dome.uZenith.value.b > p.dome.uZenith.value.r, 'blue on the page');
  p.look.set(true); p.look.values({ sky: { kind: 'mars-held' } }); p.frame(3);
  const fog = (p.scene.fog as THREE.FogExp2).color, { uZenith, uHorizon, uCloud, uMoon } = p.dome;
  assert.ok(brown(uZenith.value) && brown(uHorizon.value) && brown(fog) && brown(p.light.hemi.color));
  assert.ok(luma(uHorizon.value) > 1.8 * luma(uZenith.value), 'paler low down');
  assert.ok(Math.abs(luma(p.light.sun.color) - sun) < 1e-6 && Math.abs(luma(p.light.hemi.color) - hemi) < 1e-6);
  assert.ok(uCloud.value.x < 0 && uMoon.value.w === 0);
  p.done();
});

void test('under a low sun the light this sky gives is raised by what the sky lost, and given back', () => {
  const p = page('2026-06-21T20:10:00'), hemi = luma(p.light.hemi.color), sky = luma(p.dome.uZenith.value) + luma(p.dome.uHorizon.value);
  p.look.set(true); p.look.values({ sky: { kind: 'mars-held', hold: 1 } }); p.frame(3);
  const lost = sky / (luma(p.dome.uZenith.value) + luma(p.dome.uHorizon.value)); assert.ok(lost > 1.1);
  assert.ok(Math.abs(luma(p.light.hemi.color) / hemi - lost) < 0.1, `${luma(p.light.hemi.color) / hemi} for ${lost}`);
  p.look.values({ sky: { kind: 'mars-held', hold: 0 } }); p.frame(3); assert.ok(Math.abs(luma(p.light.hemi.color) - hemi) < 1e-6);
  p.done();
});

void test('the sky stays as light as the day does when the sun is already down, and it never jumps', () => {
  assert.ok(heightFor(-6.5, 0.25) > -2); assert.equal(heightFor(-6.5, 0), -6.5); assert.equal(heightFor(50, 1), 50); assert.equal(heightFor(12, 1), 12);
  for (let sun = -20; sun < 30; sun += 0.5) for (let day = 0; day <= 1; day += 0.01) {
    const h = heightFor(sun, day); assert.ok(h >= sun && Math.abs(heightFor(sun, Math.min(1, day + 0.001)) - h) < 0.5 && Math.abs(heightFor(sun + 0.05, day) - h) < 0.5, `${sun} ${day}`);
  }
});

void test('a creator\'s weather is read back from the page and wins', () => {
  const read = (clock: string, w: Partial<Weather>) => { const p = page(clock, { ...CLEAR, ...w }), out = p.weather(); p.done(); return out; };
  for (const clock of ['2026-12-23T12:00:00', '2026-12-23T22:30:00']) {
    assert.ok(read(clock, {}).fog < 0.05 && Math.abs(read(clock, {}).cloud - 0.1) < 0.02, clock);
    assert.ok(Math.abs(read(clock, { kind: 'fog', fog: 1, clouds: 0.3 }).fog - 1) < 0.08, clock);
    const storm = read(clock, { kind: 'storm', clouds: 1, rain: 1 }); assert.ok(storm.cloud > 0.95 && storm.rain > 0.95, clock);
  }
  const p = page('2026-12-23T12:00:00', { ...CLEAR, kind: 'storm', clouds: 1, rain: 1, wind: 0.8, intensity: 1 }), cover = p.dome.uCloud.value.x, grey = p.dome.uZenith.value.clone();
  p.look.set(true); p.look.values({ sky: { kind: 'mars-held' } }); p.frame(3);
  assert.equal(p.dome.uCloud.value.x, cover, 'the storm\'s clouds'); assert.ok(Math.abs(luma(p.dome.uZenith.value) - luma(grey)) < 0.06);
  p.done();
});

void test('the glow beside the sun is blue when it is low and not when it is high, and dust storms drown it', () => {
  for (const air of Object.values(SKIES)) {
    const high = readAir(air, 50, 0, airNow()); assert.ok(brown(high.around));
    const low = readAir(air, 2, 0, airNow()), glow = low.glow; assert.ok(low.around.b > 1.5 * low.around.r && brown(low.horizon));
    assert.ok(readAir(air, 2, 1, airNow()).glow < glow);
    let last = Infinity; for (let e = 50; e > -30; e--) { const l = luma(readAir(air, e, 0, airNow()).horizon); assert.ok(l <= last + 1e-9, `darker as the sun goes down, ${e}`); last = l; }
  }
});

void test('the sky turns about one axis all year; the near moon goes from west to east in hours, the far one hangs almost still', async () => {
  await loadTurning(); const first = turning(), stars = new THREE.Matrix3(); turnSky(clockMs('2026-06-21T12:00:00')!, first, stars);
  for (const day of ['2026-12-23', '2026-06-21', '2027-03-04']) for (let h = 0; h < 23; h++) {
    const at = (hour: number) => { const t = turning(); assert.ok(turnSky(clockMs(`${day}T${String(hour).padStart(2, '0')}:00:00`)!, t, stars)); return t; }, a = at(h), b = at(h + 1);
    assert.ok(a.pole.angleTo(first.pole) < 0.03, `${day} ${h}`);
    assert.ok(Math.abs(a.near.angleTo(b.near) * 180 / Math.PI - 360 / 11.12) < 1 && a.far.angleTo(b.far) * 180 / Math.PI < 4, `${day} ${h}`);
    assert.ok(a.near.clone().cross(b.near).dot(a.pole) < 0, 'against the sun');
  }
  let some = 0; for (let i = 0; i < 2000; i++) if (iceAt(i * 3600e3, 0.12) > 0) some++; assert.ok(some / 2000 > 0.03 && some / 2000 < 0.25); assert.equal(iceAt(1e12, 0), 0);
});

void test('the page\'s dome takes the drawing, and a dome with other text is left alone', async () => {
  const { SkyDome } = await import('../../../atmosphere/sky.ts'), material = new SkyDome().mesh.material;
  assert.ok(isSkyDome(material)); assert.ok(!isSkyDome(new THREE.ShaderMaterial()));
  const shader = { vertexShader: '', fragmentShader: material.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.ok(drawAir(shader)); assert.equal(shader.fragmentShader.match(/if\(false&&/g)?.length, 4);
  assert.equal(drawAir({ vertexShader: '', fragmentShader: 'void main(){}', uniforms: {} } as unknown as LookShader), false);
  const source = readFileSync(new URL('../../../gen-mesh/scenery.mesh.ts', import.meta.url), 'utf8'), far = new THREE.ShaderMaterial({ fragmentShader: source.slice(source.indexOf('PANO_FRAG'), source.indexOf('type Range')) });
  assert.ok(isFarLand(far) && !isFarLand(material)); const land = { vertexShader: '', fragmentShader: far.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.ok(lightFar(land)); assert.equal(land.fragmentShader.match(/uLight \* uAirFar/g)?.length, 2); assert.equal(lightFar(land), false);
});

void test('the high sky is off unless it is asked for, and changes neither the light nor the two colours others read', () => {
  assert.equal(resolveLook('full').sky.high, 0); assert.equal(resolveLook('full').sky.bands, 0); assert.equal(resolveLook('full').sky.after, 0);
  const h = highUniforms, own = Object.keys(h);
  for (const [clock, ice] of [['2026-12-23T12:00:00', 0.3], ['2026-12-23T22:30:00', 0]] as const) {
    const p = page(clock), read = () => JSON.stringify([p.light.sun.color, p.light.hemi.color, p.light.fill.color, p.light.sun.intensity, p.light.hemi.intensity, Object.entries(p.dome).filter(([k]) => !own.includes(k) && !['uNoise', 'uCloud', 'uBow', 'uStarRot', 'uSun', 'uAirDust'].includes(k)).map(([, u]) => u.value)]);
    p.look.set(true); p.look.values({ sky: { kind: 'mars-held', drawn: true } }); p.frame(3); const was = read();
    assert.deepEqual([h.uAirHigh.value.x, h.uAirHigh.value.y, h.uAirHigh.value.z, h.uAirHighTurn.value.z], [0, 0, 0, 0]);
    p.look.values({ sky: { kind: 'mars-held', drawn: true, high: 1 } }); p.frame(3); assert.equal(read(), was); assert.equal(h.uAirHigh.value.y + h.uAirHigh.value.z, 0, 'the colour alone');
    p.look.values({ sky: { kind: 'mars-held', drawn: true, high: 1, bands: 1 } }); p.frame(1); assert.equal(h.uAirHigh.value.y, 0, 'not before they are drawn');
    p.frame(2); assert.ok(p.drawn.strips >= 2 && p.drawn.strips <= 3, `${p.drawn.strips} strips in 3 frames`); p.frame(STRIPS); assert.equal(p.drawn.strips, STRIPS + 1); p.frame(9); assert.equal(p.drawn.strips, STRIPS + 1, 'drawn once'); assert.equal(read(), was); assert.ok(h.uAirBands.value && h.uAirVeils.value);
    assert.ok(ice ? h.uAirHigh.value.y > ice : h.uAirHigh.value.y > 0 && h.uAirHigh.value.y < 0.04, `ice at ${clock}: ${h.uAirHigh.value.y}`);
    p.done(); assert.equal(h.uAirBands.value, null, 'given back');
  }
});

void test('the bands of ice lie apart, off the ground and off the zenith, wherever one looks at most a few', () => {
  assert.equal(BANDS_DRAW.match(/clear \*= airBand\(/g)?.length, BANDS.length); assert.doesNotMatch(HIGH_PARS, /uNoise|airBand/); assert.ok(BANDS_TOP > 0.8);
  for (const [, height, , , wide, dense] of BANDS) assert.ok(height > 12 && height < 45 && wide < 5 && dense <= 0.8);
  for (let at = 0; at < 360; at += 5) { const n = BANDS.filter(([round]) => Math.abs(((round - at + 540) % 360) - 180) < 33).length; assert.ok(n >= 1 && n <= 3, `${n} at ${at}`); }
});

void test('the glow after sunset is there an hour later, gone by night and by day, and never jumps', () => {
  assert.equal(afterAt(12), 0); assert.equal(afterAt(-58), 0); assert.ok(afterAt(-11) > 0.85 && afterAt(-16) > 0.4 && afterAt(-4.7) > 0.5);
  for (let sun = 8; sun > -30; sun -= 0.1) assert.ok(Math.abs(afterAt(sun) - afterAt(sun - 0.1)) < 0.03);
  const p = page('2026-06-21T21:10:00'), read = () => JSON.stringify([p.light.sun.color, p.light.hemi.color, p.light.fill.color, p.dome.uZenith.value, p.dome.uHorizon.value, p.dome.uDusk.value]);
  p.look.set(true); p.look.values({ sky: { kind: 'mars-held', drawn: true } }); p.frame(3); const was = read(); assert.equal(highUniforms.uAirAfter.value.z, 0);
  p.look.values({ sky: { kind: 'mars-held', drawn: true, after: 1 } }); p.frame(3); assert.equal(read(), was); assert.ok(highUniforms.uAirAfter.value.z > 0.3, String(p.dome.uSun.value.y)); p.done();
});
