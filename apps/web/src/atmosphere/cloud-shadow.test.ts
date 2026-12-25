// #10725: far off the pattern of cloud shadows goes over into its mean, so that no tile shows and the light stays the same.
//   node --test apps/web/src/atmosphere/cloud-shadow.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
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
