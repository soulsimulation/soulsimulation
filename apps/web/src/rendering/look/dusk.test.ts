// #10198: how bright the served world's own dusk gets, minute by minute, from the numbers in its record.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { solarPosition } from '../../../../../mars/viewer/engine/env/sun.ts';
import { SkyDome } from '../../atmosphere/sky.ts';
import { createEdenDaylight } from '../../atmosphere/visual-transitions.ts';
import { setEquatorSun, sunSite } from '../../sun-site.ts';
import { lookExposure } from '../WorldLook.ts';
import { readSky, skyColours } from './environment/sky-colours.ts';
import { sunLeft, westGlow } from './groups/light.ts';
import { lookedExposure, nightOver } from './groups/tone.ts';
import { lampsUp } from './groups/volume.ts';
import { resolveLook } from './record.ts';
import { lookFrames } from './registry.ts';
import { airNow, airOf, luma, readAir } from './sky/air.ts';
import { heightFor, starsBefore } from './sky/weather-now.ts';
import { WORLD_LOOKS } from './worlds.ts';

/** What the open sky lays on level ground as the screen shows it, before the curve, without the sun; and the lamps' share of
 *  what they give at night. */
function dusk(from: number, to: number, step: number) {
  const k = resolveLook('full', Object.values(WORLD_LOOKS).find((w) => (w.tone?.late ?? 0) > 0)!), dome = new SkyDome().uniforms, air = airNow(), days = createEdenDaylight(), out: { at: string; light: number; lamps: number; sun: number }[] = [];
  dome.uCloud.value.x = 0; dome.uBow.value.w = 0;
  setEquatorSun(true);
  try {
    for (let m = from; m <= to; m += step) {
      const at = `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`, time = `2026-06-21T${at}:00`, sun = solarPosition(time, ...sunSite(time), 0).elevationDeg;
      const day = days(time, { daylight: 0, warmth: 0, blueHour: 0 }).daylight;
      readAir(airOf(k.sky.kind)!, heightFor(sun, day), 0, air); dome.uZenith.value.copy(air.zenith); dome.uHorizon.value.copy(air.horizon); dome.uDusk.value.set(0, 0, 0, 0);
      const page = lookExposure(day, 1.4), shown = lookedExposure(page, day, k.tone), toNight = nightOver(page, day, k.tone);
      const { zenith, horizon } = readSky({ dome, background: new THREE.Color(), sun: new THREE.DirectionalLight(0xffffff, 0), daylight: day, toNight }, k.environment, skyColours());
      out.push({ at, light: (luma(zenith) + luma(horizon)) / 2 * shown, lamps: lampsUp((1 - day) ** 1.5, sun, toNight) * shown / (1.4 * k.tone.nightExposure), sun: sunLeft(sun, k.light.sunsetFrom) });
    }
  } finally { setEquatorSun(false); }
  return out;
}

void test('from 17:10 to 19:20 it grows dark evenly: no step a visitor sees, and hardly any light comes back', () => {
  const all = dusk(17 * 60 + 10, 19 * 60 + 20, 2), said = all.map(({ at, light }) => `${at} ${light.toFixed(3)}`).join('  ');
  let least = Infinity;
  all.forEach(({ light }, i) => {
    least = Math.min(least, light);
    if (i) { const by = light / all[i - 1].light; assert.ok(by > 0.88 && by < 1.04, `${all[i].at}: ${by.toFixed(3)} times the light of two minutes before\n${said}`); }
    assert.ok(light < 1.09 * least, `${all[i].at}: brighter again\n${said}`);
  });
  assert.ok(all[0].light > 1.35 * least, said);
});

void test('the lamps are there when the sun goes, and a hall they light is never brighter later in the evening', () => {
  const all = dusk(17 * 60 + 40, 22 * 60 + 30, 2), night = all.at(-1)!, said = all.map(({ at, lamps, sun }) => `${at} ${lamps.toFixed(2)} ${sun.toFixed(2)}`).join('  ');
  let least = Infinity; const row: number[] = [];
  for (const { at, light, lamps, sun } of all) {
    assert.ok(lamps + sun < 1.2 && (sun > 0 || lamps > 0.3), `${at}: both at once, or the lamps not there\n${said}`);
    if (sun > 0) continue;
    // as the screen shows it: at night the lamps give a hall about as much again as the sky (measured in the served world's own)
    const shown = (light / night.light + 0.86 * lamps) ** (1 / 2.2); least = Math.min(least, shown); row.push(shown); assert.ok(shown > 0.9 * 1.86 ** (1 / 2.2), `${at}: darker than at night, ${shown.toFixed(3)}`);
    // that is what falls on its walls. The sky a visitor sees through the panes, a good half of a view, falls faster meanwhile, and the
    // whole view stays level: measured on the page, not here
    assert.ok(shown < 1.12 * least, `${at}: ${(shown / least).toFixed(3)} times its darkest\n${said}`);
    const before = row.at(-4); if (before) assert.ok(shown < 1.03 * before, `${at}: ${(shown / before).toFixed(3)} times what it was 6 minutes before`);
  }
  assert.ok(Math.abs(night.lamps - 1) < 1e-9); assert.ok(all.filter((x) => x.at >= '18:48').every((x) => x.lamps > 0.999), 'all of it once the sky is dark');
});

void test('the sun\'s light, and every shadow with it, is gone once the disc is down, while the daylight goes on', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.test/');   // the page's code reads its own address
  const { Daylight } = await import('../../daylight.ts'), light = new Daylight(new THREE.Scene()); light.setNightLighting(true); setEquatorSun(true);
  try {
    const at = (time: string, from: number) => { const clock = `2026-06-21T${time.length > 5 ? time : `${time}:00`}`; light.setLookScale(1, 1, 1); light.update(clock); const page = light.sun.intensity; light.setLookScale(sunLeft(light.elevation, from), 1, 1); light.update(clock); return { page, look: light.sun.intensity, height: light.elevation! }; };
    for (const time of ['12:00', '17:10', '17:45', '17:56']) { const { page, look } = at(time, 1); assert.equal(look, page, time); }
    for (const time of ['18:12', '18:24', '18:36', '18:48']) { const { page, look, height } = at(time, 1); assert.ok(height < 0 && page > 0.1, `${time}: the page's own sun still shines (${page.toFixed(2)})`); assert.equal(look, 0, time); assert.equal(at(time, 0).look, page); }
    // its last degree takes four minutes: no half minute of them takes a step one sees
    let was = Infinity; for (let s = (17 * 60 + 50) * 60; s <= (18 * 60 + 6) * 60; s += 30) { const time = [s / 3600, s / 60 % 60, s % 60].map((v) => String(Math.floor(v)).padStart(2, '0')).join(':'), { look } = at(time, 1); assert.ok(look <= was && (was === Infinity || was - look < 0.35), `${time}: ${was} to ${look}`); was = look; }
  } finally { setEquatorSun(false); }
});

void test('from 17:15 on the sun fades evenly to nothing at 18:05, and open ground stays as bright: the sky takes over', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.test/');
  const { Daylight } = await import('../../daylight.ts'), scene = new THREE.Scene(), light = new Daylight(scene); light.setNightLighting(true); setEquatorSun(true);
  const world = resolveLook('full', Object.values(WORLD_LOOKS).find((w) => (w.tone?.late ?? 0) > 0)!), days = createEdenDaylight(), frame = lookFrames().find((f) => f.id === 'light')!.frame!;
  const at = (minutes: number, own: Partial<typeof world.light> = {}) => {
    const time = `2026-06-21T${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}:00`, { daylight } = days(time, { daylight: 0, warmth: 0, blueHour: 0 }), record = { ...world, light: { ...world.light, ...own } };
    for (let i = 0; i < 4; i++) { light.update(time); frame({ scene, light, daylight, record } as never); } light.update(time);
    const up = Math.max(0, light.sun.position.clone().sub(light.sun.target.position).normalize().y);
    return { sun: light.sun.intensity, flat: luma(light.sun.color) * light.sun.intensity * up + luma(light.hemi.color) * light.hemi.intensity + westGlow.ground * luma(westGlow.colour), daylight };
  };
  try {
    for (const m of [12 * 60, 16 * 60, 17 * 60 + 10, 17 * 60 + 14]) assert.equal(at(m).sun, at(m, { sunsetFrom: 1 }).sun, `${m}: as it was until 17:15`);
    const first = at(17 * 60 + 15).sun; let was = first;
    for (let m = 17 * 60 + 20; m <= 18 * 60 + 5; m += 5) { const { sun } = at(m), step = (was - sun) / first; assert.ok(step > 0.03 && step < 0.17, `${m}: ${step.toFixed(3)} of it in five minutes`); was = sun; }
    assert.equal(was, 0); assert.equal(at(18 * 60 + 20).sun, 0);
    for (let m = 17 * 60 + 20; m <= 18 * 60 + 40; m += 5) { const now = at(m), before = at(m, { sunsetFrom: 0 }); assert.ok(Math.abs(now.flat / before.flat - 1) < 0.01, `${m}: open ground ${now.flat.toFixed(3)}, with all of the sun ${before.flat.toFixed(3)}`); }
  } finally { light.setLookScale(1, 1, 1); setEquatorSun(false); }
});

void test('stars come out once the sky before them is nearly as dark as at night, not while it is still blue', () => {
  const own = airOf('mars-held')!, air = airNow(), night = luma(readAir(own, -90, 0, air).zenith), days = createEdenDaylight(), shown: number[] = [];
  setEquatorSun(true);
  try {
    for (const at of ['18:36', '18:48', '19:00', '19:12', '22:30']) {
      const time = `2026-06-21T${at}:00`, day = days(time, { daylight: 0, warmth: 0, blueHour: 0 }).daylight;
      shown.push(starsBefore(luma(readAir(own, heightFor(solarPosition(time, ...sunSite(time), 0).elevationDeg, day), 0, air).zenith), night));
    }
  } finally { setEquatorSun(false); }
  const said = shown.map((v) => v.toFixed(2)).join(' ');
  assert.ok(shown[0] === 0 && shown[1] === 0, said); assert.ok(shown[2] > 0.2 && shown[2] < 0.9, said); assert.ok(shown[3] === 1 && shown[4] === 1, said);
});
