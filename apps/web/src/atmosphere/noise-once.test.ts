// #10596: the weather's noise picture is one texture for every lit material. three clones a material's uniforms, and a
// cloned texture is a new version of its picture: it went to the card again with every material.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installAtmosphereChunks, NOISE_MAP } from './chunks.ts';

test('every material reads the same noise texture, and cloning its uniforms does not send it again', () => {
  installAtmosphereChunks(); const noise = NOISE_MAP.value!, { version } = noise, sent = noise.source.version;
  for (const name of ['standard', 'physical', 'lambert'] as const) for (let i = 0; i < 3; i++) assert.equal(THREE.UniformsUtils.clone(THREE.ShaderLib[name].uniforms).uEdenNoise.value, noise);
  assert.deepEqual([noise.version, noise.source.version], [version, sent]);
});
