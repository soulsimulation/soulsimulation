// The plants of a growing planter: they grow with its stage and wilt as its water runs out.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { isGrowingDef, plantGroup, plantLookOf, posePlants } from './plant-growth.ts';

const def = { state: { growth: { type: 'number', default: 0 }, moisture: { type: 'number', default: 0.1 }, thirst: { type: 'number', default: 0 } } };

test('a planter\'s look is its state: growth within its five stages, wilting only when dry, and more the thirstier', () => {
  assert.equal(isGrowingDef(def), true);
  assert.equal(isGrowingDef({ state: { on: { type: 'boolean' } } }), false);
  assert.deepEqual(plantLookOf({ growth: 2, moisture: 0.8, thirst: 3 }, def), { g: 2, w: 0, m: 0.8 });
  assert.deepEqual(plantLookOf({ growth: 9, moisture: 0.8 }, def).g, 4);
  assert.deepEqual(plantLookOf(undefined, def), { g: 0, w: 0.35, m: 0.1 });
  assert.equal(plantLookOf({ moisture: 0, thirst: 3 }, def).w, 1);
  assert.equal(plantLookOf({ moisture: 0, thirst: 9 }, def).w, 1);
});

test('its plants stand taller stage by stage, flower and then bear fruit, and bow down when they wilt', () => {
  const plants = plantGroup(7, { g: 0, w: 0, m: 1 });
  const shown = (name: string) => {
    const mesh = plants.children.find((c) => c.name === name) as THREE.InstancedMesh, m = new THREE.Matrix4();
    let n = 0, top = 0;
    for (let i = 0; i < mesh.count; i++) { mesh.getMatrixAt(i, m); if (m.determinant() !== 0) { n++; top = Math.max(top, new THREE.Vector3().setFromMatrixPosition(m).y); } }
    return { n, top };
  };
  const at = (g: number, w = 0) => { posePlants(plants, { g, w, m: 1 }); return { leaf: shown('cosmos leaves').top, petals: shown('cosmos petals').n, fruit: shown('tomatoes').n }; };
  const [seed, sprout, leafy, flowering, fruiting] = [0, 1, 2, 3, 4].map((g) => at(g));
  assert.deepEqual([seed.leaf, seed.petals, seed.fruit], [0, 0, 0], 'a seed shows nothing above the soil');
  assert.ok(sprout.leaf > 0 && leafy.leaf > sprout.leaf && flowering.leaf > leafy.leaf, `${sprout.leaf}, ${leafy.leaf}, ${flowering.leaf}`);
  assert.ok(leafy.petals === 0 && flowering.petals > 0, 'flowers after the leaves');
  assert.ok(flowering.fruit === 0 && fruiting.fruit > 0, 'fruit after the flowers');
  assert.ok(at(3, 1).leaf < flowering.leaf, 'a dry plant hangs lower');
});
