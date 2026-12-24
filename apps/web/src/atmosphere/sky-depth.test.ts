import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SKY_DEPTH, seeTo, skyDepth } from './sky-depth.ts';
import { SkyDome } from './sky.ts';

/** A distance's depth in the picture, as the camera's matrix gives it. */
const depthAt = (camera: THREE.PerspectiveCamera, metres: number) => { const e = camera.projectionMatrix.elements; return (e[10] * -metres + e[14]) / metres; };
/** The mountains' depth, as their shader puts it (gen-mesh/scenery.mesh.ts). */
const mountains = (camera: THREE.PerspectiveCamera, layer: number) => (SKY_DEPTH.value > 0.999995 ? SKY_DEPTH.value - 2e-7 - layer * 1.2e-7 : depthAt(camera, camera.far * 0.88) - layer * 4e-7);

test('a view of 2,400 m and all shorter ones: camera and sky stay as they are (#10191)', () => {
  const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2400), was = [...camera.projectionMatrix.elements];
  for (const end of [0, 1200, 2400]) { seeTo(camera, end); assert.equal(camera.far, 2400); assert.deepEqual([...camera.projectionMatrix.elements], was); assert.equal(SKY_DEPTH.value, 0.99999); assert.equal(skyDepth(end), 0.99999); }
  assert.ok(mountains(camera, 0) < SKY_DEPTH.value);
});

test('a long view: the farthest land before the mountains, the mountains before the sky (#10191)', () => {
  for (const side of [1900, 2450, 3200, 4000]) {
    const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2400), land = side * Math.SQRT2 + 300; seeTo(camera, Math.ceil(land * 1.05));
    try {
      assert.ok(camera.far > land && SKY_DEPTH.value === 0.999999);
      assert.ok(mountains(camera, 0) < SKY_DEPTH.value, 'the farthest mountains before the sky'); assert.ok(mountains(camera, 9) < mountains(camera, 8), 'nearer ranges before farther ones');
      assert.ok(depthAt(camera, land) < mountains(camera, 0), `${side} m: the land's end, ${land} m off, before the mountains' foot`);
      assert.ok(depthAt(camera, side * Math.SQRT2) < mountains(camera, 4), `${side} m: the far corner of the ground before the nearer ranges`);
    } finally { SKY_DEPTH.value = skyDepth(2400); }
  }
});

test('the sky dome reads that one place (#10191)', () => {
  const dome = new SkyDome(); assert.equal(dome.uniforms.uSkyDepth, SKY_DEPTH); assert.ok(dome.mesh.material.vertexShader.includes('gl_Position.w*uSkyDepth')); dome.dispose();
});
