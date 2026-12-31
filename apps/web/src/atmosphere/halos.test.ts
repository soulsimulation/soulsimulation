// #12091: where a world publishes more lights than the glow sprites have places, the ones that look largest have them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Halos, type HaloSource } from './halos.ts';

test('a small lantern near the camera has its glow though a whole town of lamps was published before it; far away they have theirs', () => {
  const halos = new Halos(10), town = Array.from({ length: 30 }, (_, i): HaloSource => [100 + 5 * i, 0, 0, 'lamp', 1]), lantern: HaloSource = [0, 1, 0, 'festoon', 0.5];
  const drawn = () => { const m = new THREE.Matrix4(), p = new THREE.Vector3(); return Array.from({ length: halos.size }, (_, i) => { halos.mesh.getMatrixAt(i, m); return Math.round(p.setFromMatrixPosition(m).x); }).sort((a, b) => a - b); };
  halos.setSources([...town, lantern]);
  assert.equal(halos.size, 10); assert.ok(!drawn().includes(0), 'no camera yet: in the order they were published');
  halos.choose(new THREE.Vector3(2, 2, 2), 1000);
  assert.deepEqual(drawn(), [0, 100, 105, 110, 115, 120, 125, 130, 135, 140]);
  halos.moveSource(30, 1, 1, 0); assert.ok(drawn().includes(1), 'it is carried on by the number it was published with');
  halos.choose(new THREE.Vector3(245, 2, 2), 1100); assert.ok(drawn().includes(1), 'not in every picture');
  halos.choose(new THREE.Vector3(245, 2, 2), 1700); assert.deepEqual(drawn(), [200, 205, 210, 215, 220, 225, 230, 235, 240, 245]);
  halos.setSources([lantern, ...town.slice(0, 3)]); assert.deepEqual(drawn(), [0, 100, 105, 110], 'with places for all, all of them');
  halos.dispose();
});
