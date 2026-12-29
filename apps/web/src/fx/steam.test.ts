import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { setSteam, steam } from './steam.ts';

test('two kettles: each has its own heat and direction, and a cold one leaves a boiling one steaming', () => {
  const [hot, cold] = [steam('kettle'), steam('kettle')], u = (p: THREE.Points) => (p.material as THREE.ShaderMaterial).uniforms;
  setSteam(hot, 1, new THREE.Vector3(1, 0, 0)); setSteam(cold, 0, new THREE.Vector3(0, 0, 1));
  assert.equal(hot.visible, true); assert.equal(u(hot).uHeat.value, 1); assert.deepEqual(u(hot).uJet.value.toArray(), [1, 0, 0]);
  assert.equal(cold.visible, false); assert.equal(u(cold).uHeat.value, 0);
});
