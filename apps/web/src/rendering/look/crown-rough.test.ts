// The crowns of placed trees do not mirror a low sun like varnish: which materials get it, where, and that it costs no program.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext } from './index.ts';
import { lookLayers } from './presets.ts';
import { resolveLook } from './record.ts';
import { lookPatches } from './registry.ts';
import { WORLD_LOOKS } from './worlds.ts';

const patch = lookPatches().find((p) => p.id === 'crown-rough')!, made = (name: string, roughness: number) => Object.assign(new THREE.MeshStandardMaterial({ roughness }), { name });
const eden = resolveLook('full', ...lookLayers(WORLD_LOOKS['eden-2026-1']));

test('crowns of placed trees, on computers, where a world has the shared look', () => {
  const asks = (name: string, record = eden, tier: 'full' | 'phone' = 'full') => patch.applies(made(name, 0.6), null, record, tier);
  assert.deepEqual(['kit plant foliage', 'kit plant trunk', 'scatter plants grass', 'terrain-meadow', ''].map((n) => asks(n)), [true, false, false, false, false]);
  assert.equal(asks('kit plant foliage', eden, 'phone'), false);
  assert.equal(asks('kit plant foliage', resolveLook('full')), false, 'neutral values change nothing');
});
test('it only raises a number, and puts it back', () => {
  assert.equal(patch.patch, undefined); assert.equal(patch.uniforms, undefined);
  const enter = (m: THREE.MeshStandardMaterial) => patch.enter!(m, null, { material: m, record: eden, tier: 'full' }) as () => void;
  const m = made('kit plant foliage', 0.6), undo = enter(m); assert.equal(m.roughness, 0.89); undo(); assert.equal(m.roughness, 0.6);
  const rougher = made('kit plant foliage', 0.95); enter(rougher); assert.equal(rougher.roughness, 0.95);
});
test('a crown dressed again, and a copy of it, keep the program of the first time', (t) => {
  t.mock.method(console, 'warn', () => {}); // features that draw say they are left out: there is no card here
  for (const worldId of ['eden-2026-1', 'mars-2027-1']) {
    const scene = new THREE.Scene(), drawn = { opaque: [] as unknown[], transmissive: [], transparent: [] }, geometry = new THREE.BoxGeometry();
    const look = new LookNext({ worldId, tier: 'full', search: '?look=next', renderer: { renderLists: { get: () => drawn }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer, scene, available: true });
    const draw = (material: THREE.Material) => { const object = new THREE.Mesh(geometry, material); scene.add(object); drawn.opaque = [{ object, material }]; look.collect(); return material.customProgramCacheKey(); };
    const m = made('kit plant foliage', 0.6), first = draw(m); assert.match(first, /look:/); assert.equal(m.roughness, 0.89, worldId);
    look.values({}); assert.equal(draw(m), first, `${worldId}: again`); assert.equal(m.roughness, 0.89);
    const copy = made('kit plant foliage', m.roughness); assert.equal(draw(copy), first, `${worldId}: a copy`);
    look.dispose(); assert.equal(m.roughness, 0.6);
  }
});
