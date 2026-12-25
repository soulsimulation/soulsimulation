// #9609: which subjects a world's look gives larger maps, and that nothing else is asked.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { fitTextures } from '../../gen-mesh/texture-budget.ts';
import { mapsFor, type SubjectMaps } from './groups/surface.ts';
import { raiseMaps } from './larger-maps.ts';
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
test('a material looked at anew keeps its larger picture: decoded once, freed when the last lets go', async (t) => {
  let decoded = 0; const all = globalThis as unknown as Record<string, unknown>, had = { ImageBitmap: all.ImageBitmap, createImageBitmap: all.createImageBitmap, Worker: all.Worker }; t.after(() => { Object.assign(all, had); });
  class Bitmap { width: number; height = 1; closed = false; constructor(width: number) { this.width = width; } close() { this.closed = true; } }
  class Decoder { onmessage: ((e: unknown) => void) | null = null; postMessage({ id, file, cap }: { id: number; file?: Blob; cap?: number }) { if (file) decoded++; const bmp = new Bitmap(file ? cap! : 1024); setTimeout(() => this.onmessage?.({ data: { id, bmp } }), 1); } }
  Object.assign(all, { ImageBitmap: Bitmap, createImageBitmap: () => Promise.resolve(new Bitmap(1024)), Worker: Decoder }); t.mock.method(URL, 'createObjectURL', () => 'blob:x');
  const map = new THREE.Texture(new Bitmap(4096) as unknown as HTMLImageElement), one = new THREE.MeshStandardMaterial({ map }), two = new THREE.MeshStandardMaterial({ map }), scene = new THREE.Group().add(new THREE.Mesh(new THREE.BufferGeometry(), one));
  const file = { scene, parser: { json: { textures: [{ source: 0 }], images: [{ bufferView: 0, mimeType: 'image/png' }] }, associations: new Map([[map, { textures: 0 }]]), getDependency: () => Promise.resolve(new ArrayBuffer(8)) } } as unknown as GLTF;
  await fitTextures(file); const wait = () => new Promise((r) => { setTimeout(r, 20); }), to = { map: 2048 }, width = (m: THREE.MeshStandardMaterial) => (m.map!.image as Bitmap).width;
  assert.equal(width(one), 1024); let off = raiseMaps(one, to)!; off(); off = raiseMaps(one, to)!; await wait(); assert.deepEqual([decoded, width(one)], [1, 2048], 'while it is still being decoded');
  const big = one.map!, image = big.image as Bitmap; let gone = 0; big.addEventListener('dispose', () => { gone++; });
  off(); assert.equal(one.map, map, 'off at once'); off = raiseMaps(one, to)!; await wait(); assert.deepEqual([one.map === big, decoded, gone, image.closed], [true, 1, 0, false], 'and once it is there');
  const other = raiseMaps(two, to)!; off(); await wait(); assert.deepEqual([one.map === map, two.map === big, gone], [true, true, 0]);
  other(); await wait(); assert.deepEqual([two.map === map, gone, image.closed], [true, 1, true], 'the last lets go');
  off = raiseMaps(one, to)!; await wait(); assert.deepEqual([decoded, width(one)], [2, 2048], 'then it is made anew'); off();
});
