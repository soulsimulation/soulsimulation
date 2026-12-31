// #10725: far off the pattern of cloud shadows goes over into its mean, so that no tile shows and the light stays the same.
//   node --test apps/web/src/atmosphere/cloud-shadow.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { readFileSync } from 'node:fs';
import { LAND_BEYOND_M, largeGround } from '../ground/ground-size.ts';
import { SKY_DEPTH, inLongView, seeTo, skyDepth, viewPast } from './sky-depth.ts';
import { cloudMean, installAtmosphereChunks, makeAtmosphereNoise } from './chunks.ts';

const smooth = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
test('the mean that takes over far off is that of the pattern nearby, at every cover', () => {
  const data = makeAtmosphereNoise().image.data!, n = data.length / 4;
  for (let y = 0.32; y <= 0.741; y += 0.06) {
    let sum = 0; for (let i = 0; i < n; i++) sum += smooth(y - 0.1, y + 0.1, data[i * 4] / 255);
    assert.ok(Math.abs(cloudMean(y) - sum / n) < 0.02, `${y.toFixed(2)}: ${cloudMean(y)} for ${sum / n}`);
  }
});
test('the pattern is whole up to 800 m and costs no further lookup', () => {
  installAtmosphereChunks(); const text = THREE.ShaderChunk.lights_fragment_end, shadow = text.slice(text.indexOf('if(uEdenAtmos.x>0.0){'), text.indexOf('#ifndef USE_SKINNING'));
  assert.equal(shadow.split('texture2D(').length - 1, 1); assert.ok(shadow.includes('smoothstep(800.0,2000.0,vFogDepth)')); assert.ok(!shadow.includes('CLOUD_MEAN'));
});
test('in a long view the air eases off and ends as thick as before the sea and the mountains; in every other it is three\'s own to the bit (#10677)', () => {
  installAtmosphereChunks(); const text = THREE.ShaderChunk.fog_fragment, at = text.indexOf('float edenAir=vFogDepth;if(uEdenDust.w>0.0){'); assert.ok(at > 0 && text.includes('fogDensity * fogDensity * edenAir * edenAir )') && !text.includes('vFogDepth * vFogDepth'));
  // the arithmetic of the chunk itself, in the numbers a card has
  const body = text.slice(at, text.indexOf('\n', at)).replace(/float /g, 'var ').replace('uEdenDust.w', 'w').replace('return', ''), air = new Function('vFogDepth', 'w', 'min', 'clamp', `${body} return edenAir;`) as (d: number, w: number, min: unknown, clamp: unknown) => number;
  const f = (d: number, w: number) => air(d, w, Math.min, (x: number, a: number, b: number) => Math.min(b, Math.max(a, x)));
  for (let d = 0; d < 6000; d += 7.3) assert.equal(f(d, 0), d);
  let was = 0, step = 10; for (let d = 10; d < 6000; d += 10) { const v = f(d, 1), s = v - was; assert.ok(s >= -1e-9 && s <= step + 1e-9 && step - s < 0.2, `no edge at ${d}`); was = v; step = s; }
  assert.equal(f(1500, 1), 1500); assert.equal(f(2700, 1), 2100); assert.equal(f(9000, 1), 2100);
});
test('the worlds of today keep the air they have; only one too large for the usual view has a long one (#10677)', () => {
  const extents = new Map(['eden-2026', 'mars-two', 'littlemartians-two'].map((name) => { const { constants } = JSON.parse(readFileSync(new URL(`../../../../worlds/templates/${name}.json`, import.meta.url), 'utf8')) as { constants: { extent: number } }, h = constants.extent / 2; return [name, [-h, -h, h, h] as const]; }));
  // as WorldEntityLayer sets the view's end and LiveWorld hands it on, each frame
  const page = (extent: readonly [number, number, number, number]) => { const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2400); seeTo(camera, largeGround(extent) ? Math.ceil(viewPast(Math.hypot(extent[2] - extent[0], extent[3] - extent[1]) + LAND_BEYOND_M)) : 0); return camera.far; };
  try {
    for (const [name, extent] of extents) { assert.equal(page(extent), 2400, name); assert.equal(inLongView(), false, name); }
    assert.equal(page([-1950, -650, 500, 2048]), 5128); assert.equal(inLongView(), true); assert.equal(page([-2000, -2000, 2000, 2000]), 7744);
    page([-500, -500, 500, 500]); assert.equal(inLongView(), false, 'a small world after a large one');
  } finally { SKY_DEPTH.value = skyDepth(2400); }
});
