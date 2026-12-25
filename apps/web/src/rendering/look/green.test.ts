import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { applyWorldRealism } from '../../WorldEdenRealism.ts';
import { waterMaterial } from '../../gen-mesh/water.ts';
import { LOOK_DEFAULTS, resolveLook } from './record.ts';
import { lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { WORLD_LOOKS } from './worlds.ts';

const patchOf = (id: string) => lookPatches().find((p) => p.id === id)!;
/** The material's program as three hands it over, after the page's own hooks. */
const shaderOf = (m: THREE.Material): LookShader => { const lib = THREE.ShaderLib.standard, s = { uniforms: {}, vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader } as unknown as LookShader; m.onBeforeCompile(s as never, null as never); return s; };
const turf = () => { const m = new THREE.MeshStandardMaterial(); applyWorldRealism(new THREE.Mesh(new THREE.BufferGeometry(), m), { classify: () => 'ground' }); return m; };

void test('grass and water: nothing unless a world names them', () => {
  assert.deepEqual([LOOK_DEFAULTS.grass.of, LOOK_DEFAULTS.water.of], [[], []]);
  for (const world of Object.values(WORLD_LOOKS)) assert.ok(!world.on || (!world.grass && !world.water));
  const record = resolveLook('full'); assert.equal(patchOf('grass').applies(turf(), null, record, 'full'), false); assert.equal(patchOf('water').applies(waterMaterial(), null, record, 'full'), false);
});
void test('grass finds the turf by name, and the page\'s own noise in its shader; phones and other surfaces keep theirs', () => {
  const record = resolveLook('full', { grass: { of: ['entity-terrain *'] } }), patch = patchOf('grass'), m = turf(), land = new THREE.Mesh(new THREE.BufferGeometry(), m); land.name = 'entity-terrain 0,0';
  assert.equal(patch.applies(m, land, record, 'full'), true); assert.equal(patch.applies(m, land, record, 'phone'), false); assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false);
  const s = shaderOf(m); assert.equal(patch.patch!(s, {} as LookPatchContext), true);
  assert.ok(s.fragmentShader.indexOf('float edenNoise(vec2 p)') < s.fragmentShader.indexOf('float grassField(') && s.fragmentShader.indexOf('float grassField(') < s.fragmentShader.indexOf('void main() {'));
  assert.equal(patch.patch!(shaderOf(new THREE.MeshStandardMaterial()), {} as LookPatchContext), false, 'a turf the page does not vary stays as it is');
});
void test('water: the page\'s cap on its glint goes, for still and flowing water; what is no water is left alone', () => {
  const record = resolveLook('full', { water: { of: ['entity-water'] } }), patch = patchOf('water'), sheet = new THREE.Mesh(new THREE.PlaneGeometry(), waterMaterial()); sheet.name = 'entity-water';
  assert.equal(patch.applies(sheet.material, sheet, record, 'full'), true);
  for (const m of [waterMaterial(), waterMaterial({ flow: 0.7 }), waterMaterial({ letGo: { x: 0, z: 0, r: 100 } })]) { const s = shaderOf(m); assert.equal(patch.patch!(s, {} as LookPatchContext), true); assert.match(s.fragmentShader, /if \( false \) gl_FragColor\.rgb = min/); }
  const other = shaderOf(new THREE.MeshStandardMaterial()), was = other.fragmentShader; assert.equal(patch.patch!(other, {} as LookPatchContext), false); assert.equal(other.fragmentShader, was);
});
