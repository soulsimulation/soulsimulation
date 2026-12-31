// #10596: the maps over a world's ground (night lights, contact shade) are one empty point until something is painted.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installNightLighting, paintOnlySources } from '../src/light/WorldNightLights.ts';
import { paintGroundOcclusion, type WorldMapTexture } from '../src/ground/WorldGroundOcclusion.ts';

const lib = THREE.ShaderLib.standard.uniforms as Record<string, { value: unknown }>;
const lamp = { x: 10, z: 10, radius: 4, intensity: 1, color: '#ffcf8a', base: 0 };
const watched = (map: WorldMapTexture) => { const seen = { freed: 0 }; map.addEventListener('dispose', () => { seen.freed++; }); return seen; };
const lit = (map: WorldMapTexture) => (map.image.data as Uint8Array).some((v) => v > 0);

test('a world without lamps keeps one empty point, and is not sent to the card again', () => {
  installNightLighting();
  const map = lib.uEdenNightMap.value as WorldMapTexture, version = map.version;
  assert.deepEqual([map.image.width, map.image.height, [...map.image.data as Uint8Array]], [1, 1, [0, 0, 0, 0]]);
  paintOnlySources([]); assert.ok(map.empty); assert.equal(map.version, version);
});

test('the first lamp makes the full map once, in the same texture; later paints reuse it, also when the lamps go', () => {
  const map = lib.uEdenNightMap.value as WorldMapTexture, seen = watched(map), version = map.version;
  paintOnlySources([lamp]);
  assert.equal(lib.uEdenNightMap.value, map); assert.equal((lib.uEdenLightMap.value as { map: unknown }).map, map);
  assert.deepEqual([map.image.width, map.image.height, seen.freed], [1536, 1024, 1]); assert.ok(map.version > version && lit(map));
  const bytes = map.image.data; paintOnlySources([{ ...lamp, x: 30 }]); paintOnlySources([]);
  assert.equal(map.image.data, bytes); assert.equal(seen.freed, 1); assert.ok(!lit(map), 'no lamp: dark again');
});

test('the contact shade: one empty point until buildings are painted, then the full map once', () => {
  const map = lib.uEdenAoMap.value as WorldMapTexture, seen = watched(map);
  assert.ok(map.empty); assert.equal(map.clone(), map);
  for (let i = 0; i < 2; i++) assert.equal(paintGroundOcclusion([{ corners: [[40, 10], [46, 10], [46, 16], [40, 16]] }], () => 2), 1);
  assert.deepEqual([map.image.width, map.image.height, seen.freed], [1536, 1024, 1]); assert.ok(lit(map));
});
