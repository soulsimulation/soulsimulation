import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { BEFORE_SKY, RANGE_STEP, SKY_DEPTH, seeTo, skyDepth, viewPast } from './sky-depth.ts';
import { SkyDome } from './sky.ts';
import { STACK } from '../gen-mesh/beyond.ts';

/** A distance's depth in the picture, as the camera's matrix gives it. */
const depthAt = (camera: THREE.PerspectiveCamera, metres: number) => { const e = camera.projectionMatrix.elements; return (e[10] * -metres + e[14]) / metres; };
/** The depth of the mountains' foot, and of a range before it, as their shader puts them (gen-mesh/scenery.mesh.ts). */
const foot = (camera: THREE.PerspectiveCamera) => (SKY_DEPTH.value > 0.999995 ? SKY_DEPTH.value - BEFORE_SKY : depthAt(camera, camera.far * 0.88)) + STACK.foot;
const mountains = (camera: THREE.PerspectiveCamera, layer: number) => foot(camera) - STACK.foot + STACK.ranges - layer * RANGE_STEP;

test('a view of 2,400 m and all shorter ones: camera and sky stay as they are (#10191)', () => {
  const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2400), was = [...camera.projectionMatrix.elements];
  for (const end of [0, 1200, 2400]) { seeTo(camera, end); assert.equal(camera.far, 2400); assert.deepEqual([...camera.projectionMatrix.elements], was); assert.equal(SKY_DEPTH.value, 0.99999); assert.equal(skyDepth(end), 0.99999); }
  assert.ok(foot(camera) < SKY_DEPTH.value && mountains(camera, 0) < foot(camera));
});

test('a long view: the farthest land before the mountains, the mountains before the sky (#10191)', () => {
  for (const side of [1900, 2450, 3200, 4000]) {
    const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2400), land = side * Math.SQRT2 + 300; seeTo(camera, Math.ceil(viewPast(land)));
    try {
      assert.ok(camera.far > land && SKY_DEPTH.value === 0.999999);
      assert.ok(foot(camera) < SKY_DEPTH.value && mountains(camera, 0) < foot(camera), 'the farthest mountains before their foot, that before the sky'); assert.ok(mountains(camera, 9) < mountains(camera, 8), 'nearer ranges before farther ones');
      assert.ok(depthAt(camera, land) < mountains(camera, 9), `${side} m: the land's end, ${land} m off, before the nearest of nine ranges`);
    } finally { SKY_DEPTH.value = skyDepth(2400); }
  }
});

test('mountains and sky, and two ranges, stand as far apart as in today\'s view (#10191)', () => {
  const step = 2 / 2 ** 24, today = new THREE.PerspectiveCamera(45, 1, 0.1, 2400);
  assert.ok(BEFORE_SKY > 0.99999 - foot(today), `${BEFORE_SKY / step} steps of the depth buffer`); assert.ok(RANGE_STEP / step > 3);
});

test('a small world after a large one in the same page has its own sky again (#10191)', () => {
  seeTo(new THREE.PerspectiveCamera(45, 1, 0.1, 2400), 6000); assert.equal(SKY_DEPTH.value, 0.999999);
  const next = new THREE.PerspectiveCamera(45, 1, 0.1, 2400); seeTo(next, 0); assert.equal(SKY_DEPTH.value, 0.99999); assert.equal(next.far, 2400);
});

test('the sky dome reads that one place (#10191)', () => {
  const dome = new SkyDome(); assert.equal(dome.uniforms.uSkyDepth, SKY_DEPTH); assert.ok(dome.mesh.material.vertexShader.includes('gl_Position.w*uSkyDepth')); dome.dispose();
});
