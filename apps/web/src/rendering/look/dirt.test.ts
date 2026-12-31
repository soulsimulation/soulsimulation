import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { installNightLighting } from '../../light/WorldNightLights.ts';
import { dirt } from './groups/dirt.ts';
import { dirtUniforms, TRACK_MAIN } from './ground/dirt.ts';
import { lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { lookLayers } from './presets.ts';
import { WORLD_LOOKS } from './worlds.ts';
import './index.ts';

const patch = (id: string) => lookPatches().find((p) => p.id === id)!;
const text = (): LookShader => ({ vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} }) as unknown as LookShader;
const named = (name: string, track = false) => { const m = new THREE.Mesh(new THREE.PlaneGeometry(), new THREE.MeshStandardMaterial()); m.name = name; if (track) m.geometry.setAttribute('track', new THREE.Float32BufferAttribute(new Float32Array(12), 3)); return m; };

void test('dirt lies where the record says and nowhere by default; a phone gets no line of it', () => {
  assert.deepEqual([dirt.of, dirt.tracks], [[], []]); installNightLighting();
  const land = named('land 1'), wall = named('wall'), marks = named('marks 1', true), asked = { dirt: { of: ['land *'], tracks: ['*'] } }, on = resolveLook('full', asked), a = (id: string, m: THREE.Mesh, r = on, tier: 'full' | 'phone' = 'full') => patch(id).applies(m.material as THREE.Material, m, r, tier);
  assert.deepEqual([a('dirt', land), a('dirt', wall), a('dirt', land, resolveLook('full'))], [true, false, false]);
  assert.deepEqual([a('dirt-tracks', marks), a('dirt-tracks', wall)], [true, false], 'only what says how far across a mark it is');
  assert.deepEqual([a('dirt', land, on, 'phone'), a('dirt-tracks', marks, on, 'phone')], [false, false]);
});
void test('the shader text it edits is there, and six reads are the most it makes', () => {
  installNightLighting(); const shader = text(), marks = text();
  assert.notEqual(patch('dirt').patch!(shader, {} as LookPatchContext), false); assert.notEqual(patch('dirt-tracks').patch!(marks, {} as LookPatchContext), false);
  for (const name of Object.keys(dirtUniforms)) assert.ok(shader.fragmentShader.includes(name), name);
  assert.equal(shader.fragmentShader.split('dirtAt( dp').length - 1, 5); assert.equal(shader.fragmentShader.split('textureLod( map').length - 1, 1);
  assert.equal(marks.fragmentShader.split('dirtAt( tp').length - 1, 1, 'a mark reads once');
  assert.equal(shader.fragmentShader.split('dirtNoise( vec2( dot( dp').length - 1, 4, 'slow changes come from the place, not from a tile that stands in rows');
  for (const { fragmentShader } of [shader, marks]) assert.ok(!/--|\+\+(?!\s*\))|\bNaN\b|undefined/.test(fragmentShader.replace(/\/\/.*|\/\*[^]*?\*\//g, '').replace(/\bi ?\+\+/g, '')), 'numbers written into the text keep it a program');
  assert.ok(marks.vertexShader.includes('vTrack = track;')); assert.ok(marks.fragmentShader.trimEnd().endsWith('}'));
});
void test('a mark changes what is under it, paler or darker, while the look is on, and is as it was after', () => {
  const m = new THREE.MeshStandardMaterial(), was = [m.transparent, m.blending, m.depthWrite, m.blendDst], undo = patch('dirt-tracks').enter!(m, null, {} as LookPatchContext)!;
  assert.deepEqual([m.blendSrc, m.blendDst, m.depthWrite], [THREE.DstColorFactor, THREE.SrcColorFactor, false], 'twice the shader times the ground'); assert.match(TRACK_MAIN, /\* 0\.5, 1\.0 \);\s*}$/, 'so one half leaves the ground as it is'); undo(); assert.deepEqual([m.transparent, m.blending, m.depthWrite, m.blendDst], was);
});
void test('no ground is asked for by both this and `ground`', () => {
  for (const [id, world] of Object.entries(WORLD_LOOKS)) { const r = resolveLook('full', ...lookLayers(world)); assert.ok(!(r.dirt.of.length && r.ground.of.length), id); }
});
