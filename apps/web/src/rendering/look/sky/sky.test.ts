import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');  // world-path.ts reads it on import
const { Daylight } = await import('../../../light/daylight.ts');
const { createWorldAtmosphere } = await import('../../../light/WorldAtmosphere.ts');
const { LookNext } = await import('../index.ts');
const { SKIES, airNow, luma, readAir } = await import('./air.ts');
const { domeUniforms, drawAir, isFarLand, isSkyDome, lightFar } = await import('./dome.ts');
const { loadTurning, turning, turnSky } = await import('./moons.ts');
const { heightFor, readWeather, weatherNow } = await import('./weather-now.ts');
const { WORLD_LOOKS } = await import('../worlds.ts');
const { resolveLook } = await import('../record.ts');
const { lookLayers } = await import('../presets.ts');
const { iceAt } = await import('../groups/sky.ts');
const { clockMs } = await import('../../../atmosphere/weather.ts');
import type { SkyDome } from '../../../atmosphere/sky.ts';
import type { LookShader } from '../registry.ts';

type Weather = { kind: string; clouds: number; rain: number; wind: number; fog: number; intensity: number };
const CLEAR: Weather = { kind: 'clear', clouds: 0.1, rain: 0, wind: 0.2, fog: 0, intensity: 0 };
/** The page's own light and atmosphere at a clock, settled in one weather, with the look over it. */
function page(clock: string, weather: Weather = CLEAR) {
  const scene = new THREE.Scene(), light = new Daylight(scene), atmosphere = createWorldAtmosphere(scene), camera = new THREE.PerspectiveCamera();
  const renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'phone', search: '', renderer, scene, available: true, worlds: {} });
  let seconds = 0;
  const frame = (n = 1) => { for (let i = 0; i < n; i++) { seconds += 0.5; light.update(clock); atmosphere.update({ seconds, dt: 0.5, clock, daylight: light.daylight, camera, eden: true, profile: 'world', reducedMotion: false, weather: weather as never });
    if (look.on) look.frame({ camera, light, daylight: light.daylight, night: 0, hour: 12, dt: 0.5, seconds, target: new THREE.Vector3(), shot: true, groundHeight: () => null }); } };
  frame(400);
  const dome = (scene.userData.skyNow as () => SkyDome['uniforms'])();
  const all = () => JSON.stringify([Object.entries(dome).filter(([k]) => k !== 'uNoise' && k !== 'uCloud' && k !== 'uBow').map(([, u]) => u.value), dome.uCloud.value.x, dome.uBow.value.y, light.sun.color, light.hemi.color, light.fill.color, light.sun.intensity, light.sun.shadow.radius, scene.fog && (scene.fog as THREE.Fog).color]);
  return { scene, light, look, dome, frame, all, weather: () => readWeather(dome, light.daylight!, weatherNow()), done: () => { look.dispose(); atmosphere.dispose(); light.dispose(); } };
}
const DUSTY = new Map([['verdelis-eden-1', 'mars-held']]);
void test('a world without a sky line keeps the page\'s own sky', () => {
  for (const tier of ['full', 'phone'] as const) {
    assert.equal(resolveLook(tier).sky.kind, 'page');
    for (const [id, entry] of Object.entries(WORLD_LOOKS)) { assert.equal(resolveLook(tier, ...lookLayers(entry)).sky.kind, DUSTY.get(id) ?? 'page', id); if (!entry.preset) assert.equal(entry.sky !== undefined, DUSTY.has(id), id); }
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

void test('#11569: a creator who asks for the light alone gets that light under the look\'s own sky; one who gives the sky a colour gets that sky', () => {
  const seen = (rows: [string, number][] | null) => {
    const p = page('2026-12-23T12:00:00'), world = new THREE.Group(); Object.assign(world.userData, { edenSkyPalette: 'eden-summer', edenSkyMood: rows }); p.scene.add(world);
    p.look.set(true); p.look.values({ sky: { kind: 'mars-held' } }); p.frame(60);
    const c = (x: THREE.Color) => x.clone(), out = { zenith: c(p.dome.uZenith.value), horizon: c(p.dome.uHorizon.value), sun: c(p.light.sun.color), sky: c(p.light.hemi.color) }; p.done(); return out;
  };
  const far = (a: THREE.Color, b: THREE.Color) => Math.hypot(a.r - b.r, a.g - b.g, a.b - b.b), blueness = (c: THREE.Color) => c.b / (c.r + c.g + c.b);
  const plain = seen(null), blue = seen([['mood:sun', 0x3050ff]]), both = seen([['mood:sun', 0x3050ff], ['mood:light', 0x3050ff]]), green = seen([['mood:zenith', 0x20c040], ['mood:horizon', 0x20c040]]);
  for (const s of [blue, both]) { assert.ok(far(s.zenith, plain.zenith) < 0.01 && far(s.horizon, plain.horizon) < 0.01, 'its own sky stays'); assert.ok(blueness(s.sun) > blueness(plain.sun) + 0.1, 'the sun as asked'); }
  assert.ok(far(blue.sky, plain.sky) < 0.01, 'the sky\'s light, not asked for, stays'); assert.ok(blueness(both.sky) > blueness(plain.sky) + 0.1, 'and as asked');
  assert.ok(green.zenith.g > green.zenith.r * 1.5 && green.horizon.g > green.horizon.r * 1.5, 'a sky of the creator\'s own');
});

void test('#11978: this sky has its two small moons, and a creator\'s own moon in their place; the stars\' strength is not taken for fog', async () => {
  await loadTurning(); const CLOCK = '2026-05-31T23:00:00';   // the page's moon is up, and Mars' two
  const seen = (rows: [string, number][] | null) => {
    const p = page(CLOCK), world = new THREE.Group(); Object.assign(world.userData, { edenSkyPalette: 'eden-summer', edenSkyMood: rows }); p.scene.add(world); p.frame(60);
    const { fog } = p.weather(); p.look.set(true); p.look.values({ sky: { kind: 'mars-held', drawn: true } }); p.frame(60);
    const out = { small: [domeUniforms.uAirMoonNear.value.w, domeUniforms.uAirMoonFar.value.w], page: p.dome.uMoon.value.w, own: p.dome.uMoonUp.value, stars: p.dome.uBow.value.y, fog }; p.done(); return out;
  };
  const plain = seen(null), own = seen([['mood:moon-size', 600]]), few = seen([['mood:stars', 25]]), back = seen(null);
  assert.ok(Math.min(...plain.small) > 0.5 && plain.page === 0, JSON.stringify(plain));
  assert.deepEqual(own.small, [0, 0]); assert.ok(own.own > 0.9 && own.page === 0); assert.equal(own.stars, plain.stars);
  assert.deepEqual(few.small, plain.small); assert.ok(Math.abs(few.stars - plain.stars / 4) < 1e-9); assert.ok(few.fog < 0.05, `${few.fog}`);
  assert.deepEqual(back, plain);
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
  const mine = new SkyDome(); mine.wear({ moon: true, aurora: true }, false); const own = { vertexShader: '', fragmentShader: mine.mesh.material.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.ok(drawAir(own)); assert.equal(own.fragmentShader.match(/if\(false&&/g)?.length, 3); assert.ok(own.fragmentShader.includes(' if(uMoonUp>0.0){'), 'a moon a creator gave the world is drawn in this sky too');
  const source = readFileSync(new URL('../../../gen-mesh/scenery.mesh.ts', import.meta.url), 'utf8'), far = new THREE.ShaderMaterial({ fragmentShader: source.slice(source.indexOf('PANO_FRAG'), source.indexOf('type Range')) });
  assert.ok(isFarLand(far) && !isFarLand(material)); const land = { vertexShader: '', fragmentShader: far.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.ok(lightFar(land)); assert.equal(land.fragmentShader.match(/uLight \* uAirFar/g)?.length, 2); assert.equal(lightFar(land), false);
});
