// #10596: the sun's shadow maps carry one byte of colour a point, not four; their depth is what three itself would make.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Daylight } from '../src/light/daylight.ts';

test('both shadow maps of the sun: one channel of colour, the depth as three makes it for soft shadows', () => {
  const light = new Daylight(new THREE.Scene(), { bakedShadow: true });
  assert.ok(light.baked, 'the cached map is there');
  for (const { shadow } of [light.sun, light.baked!]) {
    const map = shadow.map as THREE.WebGLRenderTarget, depth = map.depthTexture!;
    assert.deepEqual([map.texture.format, map.texture.type, map.texture.generateMipmaps, map.width], [THREE.RedFormat, THREE.UnsignedByteType, false, shadow.mapSize.x]);
    assert.deepEqual([depth.format, depth.type, depth.compareFunction, depth.minFilter, depth.magFilter], [THREE.DepthFormat, THREE.UnsignedIntType, THREE.LessEqualCompare, THREE.LinearFilter, THREE.LinearFilter]);
  }
});
