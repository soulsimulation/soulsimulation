// The crowns of trees do not mirror a low sun like varnish: which materials get it, where, and that it costs no program.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import './groups/plants.ts';
import { lookLayers } from './presets.ts';
import { resolveLook } from './record.ts';
import { lookPatches } from './registry.ts';
import { WORLD_LOOKS } from './worlds.ts';

const patch = lookPatches().find((p) => p.id === 'crown-rough')!, made = (name: string, roughness: number) => Object.assign(new THREE.MeshStandardMaterial({ roughness }), { name });
const eden = resolveLook('full', ...lookLayers(WORLD_LOOKS['eden-2026-1']));

test('crowns of placed and scattered trees, on computers, where a world has the shared look', () => {
  const asks = (name: string, record = eden, tier: 'full' | 'phone' = 'full') => patch.applies(made(name, 0.6), null, record, tier);
  assert.deepEqual(['kit plant foliage', 'scatter plants crown', 'kit plant trunk', 'scatter plants grass', 'terrain-meadow', ''].map((n) => asks(n)), [true, true, false, false, false, false]);
  assert.equal(asks('kit plant foliage', eden, 'phone'), false);
  assert.equal(asks('kit plant foliage', resolveLook('full')), false, 'neutral values change nothing');
});
test('it only raises a number, puts it back, and adds no shader text', () => {
  assert.equal(patch.patch, undefined); assert.equal(patch.uniforms, undefined);
  const m = made('kit plant foliage', 0.6), key = m.customProgramCacheKey(), undo = patch.enter!(m, null, { material: m, record: eden, tier: 'full' })!;
  assert.equal(m.roughness, 1); assert.equal(m.customProgramCacheKey(), key); undo(); assert.equal(m.roughness, 0.6);
  const rougher = made('kit plant foliage', 0.8); patch.enter!(rougher, null, { material: rougher, record: resolveLook('full', { plants: { crownRough: 0.7 } }), tier: 'full' }); assert.equal(rougher.roughness, 0.8);
});
