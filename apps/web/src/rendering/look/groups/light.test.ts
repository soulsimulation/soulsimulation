import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { skyColours, skyOnGround, UP } from '../environment/sky-colours.ts';
import { duskShare, skyShares } from '../environment/sky-light.ts';
import { divided, divideLight, flat, nightLift, PAGE_SHARE, skyKeeps } from './light.ts';
import { lookFrames, lookPatches } from '../registry.ts';
import { resolveLook } from '../record.ts';
import { WORLD_LOOKS } from '../worlds.ts';

(globalThis as { location?: unknown }).location ??= new URL('https://example.org/w/test/');   // the page's address, which the sun's place asks for
const { Daylight } = await import('../../../light/daylight.ts');
const near = (a: number, b: number, by = 1e-6) => assert.ok(Math.abs(a - b) <= by * Math.max(1, Math.abs(b)), `${a} is not ${b}`);

void test('the sum on flat ground stays, and the sun has the share asked for where the page has its usual one', () => {
  for (const [sun, sky, share] of [[1.4, 1.7, 0.8], [0.2, 1.2, 0.8], [0, 0.3, 0.8], [2, 1, 0.3]] as const) {
    const by = divideLight(sun, sky, share); near(sun * by.sun + sky * by.sky, sun + sky); assert.ok(by.sun > 0 && by.sky > 0);
  }
  const by = divideLight(PAGE_SHARE, 1 - PAGE_SHARE, 0.8); near(by.sun * PAGE_SHARE, 0.8);
  const kept = divideLight(2, 1.5, 0.8, 0.7); near(kept.sky, 0.7); near(2 * kept.sun + 1.5 * kept.sky, 3.5);
  assert.deepEqual(divideLight(0.3, 1.2, 0.8, 0.7), divideLight(0.3, 1.2, 0.8), 'a low sun is not held back');
  assert.deepEqual(divideLight(1, 1, 0), { sun: 1, sky: 1 });
  assert.equal(divideLight(0, 0.3, 0.8).sky, 1, 'at night nothing is taken from the sky');
});

void test('a real day: from hour to hour the ground is as bright as the page makes it, and the page gets its own light back', () => {
  const lights = new Daylight(new THREE.Scene()), light = lookFrames().find((f) => f.id === 'light')!, record = resolveLook('full', { light: { sunShare: 0.8, skyLeast: 0 } });
  const own = { sun: 1, hemi: 1, skyShare: 1 }, end = light.start?.({ light: lights } as never);
  let clearest = 0;
  for (const hour of ['07:00', '09:30', '12:00', '15:00', '17:10', '18:30', '22:30']) {
    const at = `2026-03-20T${hour}:00`; lights.setLookScale(1, 1, 1); divided.sun = divided.hemi = 1; lights.update(at);
    const page = flat(lights, own);
    for (let i = 0; i < 3; i++) { light.frame!({ light: lights, daylight: lights.daylight, record } as never); lights.update(at); }   // as the page does: new shares count from its next update on
    const now = flat(lights, own); near(now.sun + now.sky, page.sun + page.sky, 0.004); assert.ok(now.sun >= page.sun);
    clearest = Math.max(clearest, now.sun / (now.sun + now.sky));
    lights.update(at); near(flat(lights, divided).sun, page.sun, 0.004); near(flat(lights, divided).sky, page.sky, 0.004);
  }
  assert.ok(clearest > 0.7 && clearest < 0.85, String(clearest));
  const fresh = new Daylight(new THREE.Scene()); fresh.update('2026-03-20T22:30:00');
  if (typeof end === 'function') end(); lights.update('2026-03-20T22:30:00'); near(lights.hemi.intensity, fresh.hemi.intensity); near(lights.sun.intensity, fresh.sun.intensity);
});

void test('a sky\'s brightness for flat ground is what the shapes of the drawn map add up to', () => {
  let zenith = 0, dusk = 0; const N = 400, M = 72;   // over the half ball, by the cosine
  for (let i = 0; i < N; i++) { const y = (i + 0.5) / N; zenith += skyShares(y)[0] * 2 * y / N; for (let j = 0; j < M; j++) { const a = j / M * 2 * Math.PI, r = Math.sqrt(1 - y * y); dusk += duskShare(r * Math.cos(a), y, r * Math.sin(a)) * 2 * y / N / M; } }
  near(UP.zenith, zenith, 0.002); near(UP.dusk, dusk, 0.002);
  const grey = skyColours(); grey.zenith.setScalar(0.5); grey.horizon.setScalar(0.5); grey.dusk.setScalar(0); near(skyOnGround(grey), 0.5);
});

void test('calm land: only the land takes it, only where a record asks, and the text stands where the relief is worked out', () => {
  const patch = lookPatches().find((p) => p.id === 'calm-land')!, m = new THREE.MeshStandardMaterial(), land = new THREE.Mesh(undefined, m), wall = new THREE.Mesh(undefined, new THREE.MeshStandardMaterial());
  land.name = 'entity-terrain 0,0'; wall.name = 'wall';
  const none = resolveLook('full'), asked = resolveLook('full', { light: { calmLand: 0.5 } });
  assert.deepEqual([patch.applies(m, land, none, 'full'), patch.applies(m, land, asked, 'full'), patch.applies(wall.material, wall, asked, 'full')], [false, true, false]);
  const shader = { uniforms: {}, vertexShader: '', fragmentShader: '#include <common>\nvoid main() {\n#include <normal_fragment_maps>\n}' };
  assert.equal(patch.patch!(shader as never, { record: asked, tier: 'full', material: m } as never), true);
  const { fragmentShader: f } = shader; assert.ok(f.indexOf('uniform float uCalmLand') < f.indexOf('void main') && f.indexOf('normal = normalize') > f.indexOf('<normal_fragment_maps>'));
});

void test('the sky keeps its part at noon, and lets it go smoothly as the sun goes down', () => {
  const at = (degrees: number) => skyKeeps(Math.sin(degrees * Math.PI / 180));
  assert.deepEqual([at(-5), at(14.9), at(35.1), at(90)], [0, 0, 1, 1]); near(at(24.6), 0.5, 0.02);
  for (let d = 15; d < 35; d++) assert.ok(at(d + 1) > at(d));
});

void test('a night drawn through a dark curve gets more light from the sky, a day never, and a world that is bright enough nothing', () => {
  const dim = { curve: 'neutral', nightExposure: 1.35 };
  near(nightLift(dim, 0), 1.5 / 1.35); assert.equal(nightLift(dim, 1), 1); assert.equal(nightLift({ ...dim, curve: 'page' }, 0), 1);
  for (const id of ['verdelis-eden-1', 'eden-2026-1']) assert.equal(nightLift(WORLD_LOOKS[id]!.tone as typeof dim, 0), 1, id);
  const lights = new Daylight(new THREE.Scene()), light = lookFrames().find((f) => f.id === 'light')!, end = light.start?.({ light: lights } as never);
  const of = (nightExposure: number, at: string) => {
    const record = resolveLook('full', { light: { sunShare: 0.8 }, environment: { on: true, hold: true }, tone: { curve: 'neutral', nightExposure } });
    lights.setLookScale(1, 1, 1); divided.sun = divided.hemi = 1; lights.update(at);
    for (let i = 0; i < 3; i++) { light.frame!({ light: lights, daylight: lights.daylight, record } as never); lights.update(at); }
    return [lights.sun.intensity, lights.hemi.intensity, divided.sky];
  };
  const noon = '2026-03-20T12:00:00', night = '2026-03-20T22:30:00';
  assert.deepEqual(of(1.35, noon), of(1.5, noon));
  const [, hemi, sky] = of(1.35, night), [, hemiWas, skyWas] = of(1.5, night); near(hemi! / hemiWas!, 1.5 / 1.35, 0.004); near(sky! / skyWas!, 1.5 / 1.35, 0.004);
  if (typeof end === 'function') end(); lights.update(night); const fresh = new Daylight(new THREE.Scene()); fresh.update(night);
  near(lights.hemi.intensity, fresh.hemi.intensity); near(lights.fill.intensity, fresh.fill.intensity);
});
