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
import { opens } from './groups/tone.ts';
import { resolveLook } from './record.ts';
import { airNow, airOf, luma, readAir } from './sky/air.ts';
import { heightFor } from './sky/weather-now.ts';
import { WORLD_LOOKS } from './worlds.ts';

/** What the open sky lays on level ground as the screen shows it, before the curve; no sun, no lamps. */
function dusk(from: number, to: number, step: number) {
  const k = resolveLook('full', Object.values(WORLD_LOOKS).find((w) => (w.tone?.late ?? 0) > 0)!), dome = new SkyDome().uniforms, air = airNow(), days = createEdenDaylight(), out: { at: string; light: number }[] = [];
  dome.uCloud.value.x = 0; dome.uBow.value.w = 0;
  setEquatorSun(true);
  try {
    for (let m = from; m <= to; m += step) {
      const at = `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`, time = `2026-06-21T${at}:00`, sun = solarPosition(time, ...sunSite(time), 0).elevationDeg;
      const day = days(time, { daylight: 0, warmth: 0, blueHour: 0 }).daylight;
      readAir(airOf(k.sky.kind)!, heightFor(sun, day), 0, air); dome.uZenith.value.copy(air.zenith); dome.uHorizon.value.copy(air.horizon); dome.uDusk.value.set(0, 0, 0, 0);
      const { zenith, horizon } = readSky({ dome, background: new THREE.Color(), sun: new THREE.DirectionalLight(0xffffff, 0), daylight: day }, k.environment, skyColours());
      out.push({ at, light: (luma(zenith) + luma(horizon)) / 2 * lookExposure(day, 1.4) * (k.tone.nightExposure + (k.tone.exposure - k.tone.nightExposure) * opens(day, k.tone.late)) });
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
    assert.ok(light < 1.2 * least, `${all[i].at}: brighter again\n${said}`);
  });
  assert.ok(all[0].light > 1.4 * least, said);
});
