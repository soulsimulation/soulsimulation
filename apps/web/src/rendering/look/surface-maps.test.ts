// #9609: which subjects a world's look gives larger maps, and that nothing else is asked.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { mapsFor, type SubjectMaps } from './groups/surface.ts';
import { lookFrames, lookPatches, type LookFrameContext } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';

/** A scanned head as the page draws it: nameless meshes under a holder that says which body it is. */
function head(model: string) {
  const holder = new THREE.Group(), mesh = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial());
  holder.userData = { entity: 'e1', bodyModel: model }; mesh.userData.entity = 'e1'; holder.add(new THREE.Group().add(mesh));
  return mesh;
}
const maps: SubjectMaps[] = [{ of: 'body:kalama', px: { map: 2048 } }, { of: 'dome-*', px: { map: 4096, normalMap: 2048 } }, { of: 'body:*', px: { map: 1536 } }];

test('a subject is a floating body, or a material, mesh, thing or entity; the first entry that fits counts', () => {
  const kalama = head('kalama'), ada = head('ada'), clay = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial({ name: 'dome-clay' })), other = new THREE.Mesh();
  assert.deepEqual([kalama, ada, clay, other].map((m) => mapsFor(maps, m.material as THREE.Material, m)?.map), [2048, 1536, 4096, undefined]);
  assert.equal(mapsFor([], kalama.material as THREE.Material, kalama), null);
});
test('never on phones, and on no material while the record names no subject', () => {
  const patch = lookPatches().find((p) => p.id === 'surface-maps')!, m = head('kalama'), named = { surface: { maps } }, asks = (tier: 'full' | 'phone', ...layers: Parameters<typeof resolveLook>[1][]) => patch.applies(m.material as THREE.Material, m, resolveLook(tier, ...layers), tier);
  assert.deepEqual([asks('full', named), asks('phone', named), asks('full')], [true, false, false]);
  for (const [id, world] of Object.entries(WORLD_LOOKS)) assert.deepEqual(resolveLook('phone', world).surface.maps, [], `${id}: phones keep the usual sizes`);
  const start = lookFrames().find((f) => f.id === 'surface-maps')!.start!, holds = (tier: 'full' | 'phone', ...layers: Parameters<typeof resolveLook>[1][]) => { const undo = start({ record: resolveLook(tier, ...layers), tier } as LookFrameContext); if (undo) undo(); return !!undo; };
  assert.deepEqual([holds('full', named), holds('phone', named), holds('full')], [true, false, false], 'files are kept for nobody else');
  assert.equal(patch.patch, undefined); assert.equal(patch.uniforms, undefined, 'no shader text and no sampler');
});
