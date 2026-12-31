// #11832: snow as one more weather (node --test apps/web/src/atmosphere/snow.test.ts): it falls only where a world says so,
// is no rain, wets nothing, and goes with the wind without a jump.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { FLAKES, LAMPS, NEAR_M, Snow } from './snow.ts';
import { RAIN_DROPS } from './rain.ts';
import { copyWeather, easeWeather, parseWeatherOverride, targetFor, weatherKindAt, type WeatherState } from './weather.ts';

const HOUR = 3_600_000, dry = (): WeatherState => ({ cloud: 0, rain: 0, wind: 0, fog: 0, mist: 0, wet: 0, snow: 0 });

test('the schedule never has snow: ten years, two hours at a time', () => {
  const seen = new Set<string>();
  for (let t = Date.UTC(2026, 0, 1); t < Date.UTC(2036, 0, 1); t += 2 * HOUR) seen.add(weatherKindAt(t));
  assert.deepEqual([...seen].sort(), ['clear', 'cloudy', 'fog', 'rain', 'storm', 'wind']);
});

test('snow is no rain: nothing gets wet, and every other kind has no snow, also in a state used again', () => {
  const t = targetFor('snow', 12);
  assert.deepEqual([t.snow, t.rain, t.wet], [1, 0, 0]);
  for (const kind of ['clear', 'cloudy', 'rain', 'wind', 'fog', 'storm'] as const) assert.equal(targetFor(kind, 12, { ...t }).snow, 0, kind);
  const s = copyWeather(dry(), t); assert.equal(s.snow, 1);
  for (let i = 0; i < 30; i++) easeWeather(s, targetFor('clear', 12), 1);
  assert.ok(s.snow < 0.05, 'it stops within half a minute, as rain does');
  assert.deepEqual(parseWeatherOverride('?weather=snow'), { kind: 'snow' });
});

const camera = (x = 0, y = 2, z = 0) => { const c = new THREE.PerspectiveCamera(); c.position.set(x, y, z); c.updateMatrixWorld(true); return c; };
test('it costs less to place than rain, and nothing is drawn when none falls', () => {
  assert.ok(FLAKES < RAIN_DROPS * 6);
  const s = new Snow(); s.update(1, 0.016, 0, 1, camera(), 1, 0, 0.5, null, 0); assert.equal(s.points.visible, false);
  s.update(1, 0.016, 0.5, 1, camera(), 1, 0, 0.5, null, 0); assert.equal(s.points.visible, true); s.dispose();
});

test('a turn or a gust of the wind moves the flakes on from where they are', () => {
  const s = new Snow(), at = () => s.uniforms.uDrift.value.clone(), far = NEAR_M * 3; let was = at(), most = 0;
  for (let i = 0; i < 4000; i++) {
    const a = i * 0.7; s.update(7000 + i * 0.1, 0.1, 1, 1, camera(), Math.cos(a), Math.sin(a), i % 2, null, 0);
    const now = at(), step = (d: number) => Math.min(Math.abs(d), far - Math.abs(d));
    most = Math.max(most, step(now.x - was.x), step(now.y - was.y)); was = now;
    assert.ok(now.x >= 0 && now.x < far && now.y >= 0 && now.y < far);
  }
  assert.ok(most < 0.4, `at most ${most} m in a tenth of a second`); s.dispose();
});

test('the nearest lamps light the flakes, by night alone', () => {
  const s = new Snow(), glow = new THREE.InstancedMesh(new THREE.PlaneGeometry(), new THREE.MeshBasicMaterial(), 9);
  for (let i = 0; i < 9; i++) glow.setMatrixAt(i, new THREE.Matrix4().makeTranslation(3 + i * 6, 3, 0));
  const lit = () => s.uniforms.uLamps.value.filter((l) => l.w > 0).map((l) => l.x);
  s.update(1, 0.1, 1, 0, camera(), 1, 0, 0, glow, 1); assert.deepEqual(lit(), [3, 9, 15, 21].slice(0, LAMPS));
  s.update(2, 0.1, 1, 0, camera(50), 1, 0, 0, glow, 1); assert.equal(lit()[0], 51, 'the nearest first, as the camera goes on');
  s.update(3, 0.1, 1, 1, camera(), 1, 0, 0, glow, 0); assert.deepEqual(lit(), []); s.dispose();
});

test('its part is loaded by itself: nothing on the page takes the file in', () => {
  const page = readFileSync(new URL('../light/WorldAtmosphere.ts', import.meta.url), 'utf8');
  assert.match(page, /import type \{Snow\} from '\.\.\/atmosphere\/snow\.ts'/); assert.match(page, /if\(target\.snow>0&&[^\n]*import\('\.\.\/atmosphere\/snow\.ts'\)/);
  assert.equal(page.match(/atmosphere\/snow\.ts/g)!.length, 2);
});

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { createWorldAtmosphere } = await import('../light/WorldAtmosphere.ts');
/** The whole atmosphere under a weather as the world says it, `s` seconds on. */
async function under(weather: object, s = 20) {
  const scene = new THREE.Scene(), atm = createWorldAtmosphere(scene); let roof = false, seconds = 0;
  const go = (n: number, w = weather) => { for (let i = 0; i < n * 10; i++) atm.update({ seconds: seconds += 0.1, dt: 0.1, clock: '2026-01-12T12:30:00', daylight: 1, camera: camera(), eden: true, profile: 'world', reducedMotion: false, weather: w, indoors: () => roof } as never); };
  go(1); await import('./snow.ts'); await new Promise((f) => setTimeout(f, 20)); go(s);
  /** As a picture is drawn: the page asks for a roof over the camera then. */
  const seen = (name: string) => { scene.onBeforeRender(null as never, scene, camera(), null as never, null as never, null as never); return seenNow(name); }, seenNow = (name: string) => !!scene.getObjectByName(`atmosphere: ${name}`)?.visible;
  return { atm, go, seen, there: (name: string) => !!scene.getObjectByName(`atmosphere: ${name}`), under: (on: boolean) => { roof = on; } };
}
const SAID = { clouds: 0.85, rain: 0.6, wind: 0.1, fog: 0, intensity: 1 };
test('what a world says of its snow is drawn as snow, with no rain, no wet ground and no lightning; none under a roof', async () => {
  const w = await under({ kind: 'snow', ...SAID }), { state } = w.atm.inspect();
  assert.deepEqual([state.snow, state.rain, state.wet], [0.6, 0, 0]); assert.equal(w.atm.inspect().lightning, 0);
  w.go(0.1); assert.deepEqual([w.seen('snow'), w.there('rain')], [true, true]);
  w.under(true); w.go(0.2); assert.equal(w.seen('snow'), false, 'a camera under a roof sees none, as with rain');
  w.under(false); w.go(60, { kind: 'clear', clouds: 0.1, rain: 0, wind: 0.1, fog: 0, intensity: 1 }); assert.equal(w.seen('snow'), false, 'it stops'); w.atm.dispose();
});
test('a world where it rains, or nothing falls, never asks for the snow\'s part', async () => {
  for (const kind of ['rain', 'storm', 'clear', 'fog']) { const w = await under({ kind, ...SAID }, 5); assert.equal(w.there('snow'), false, kind); assert.equal(w.atm.inspect().state.snow, 0); w.atm.dispose(); }
});
