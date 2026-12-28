import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { edenLived } from '../../WorldEdenRealism.ts';
import { DRIP } from '../../gen-mesh/drip.ts';
import { MaterialLib } from '../../gen-mesh/materials.ts';
import { lookFrames, lookPatches, type LookFrameContext, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { lookLayers } from './presets.ts';
import { WORLD_LOOKS } from './worlds.ts';
import './index.ts';

void test('rain and dust lie on walls where the record says, never on a phone, and are gone with the look (#11531)', () => {
  const frame = lookFrames().find((f) => f.id === 'weather')!, asked = { weather: { walls: 0.5 } }, at = (tier: 'full' | 'phone', ...v: Parameters<typeof resolveLook>[1][]) => ({ record: resolveLook(tier, ...v), tier }) as unknown as LookFrameContext;
  const undo = frame.start!(at('full')); frame.frame!(at('full')); assert.deepEqual(edenLived.value.toArray(), [0, DRIP]);
  frame.frame!(at('full', asked)); assert.equal(edenLived.value.x, 0.5);
  frame.frame!(at('phone', asked)); assert.equal(edenLived.value.x, 0);
  frame.frame!(at('full', asked)); (undo as () => void)(); assert.equal(edenLived.value.x, 0);
});

void test('Eden is a town some years old, on computers only, and no other world is (#11531)', () => {
  for (const id of Object.keys(WORLD_LOOKS)) { const { walls, things } = resolveLook('full', ...lookLayers(WORLD_LOOKS[id])).weather; assert.deepEqual([walls, things], id === 'eden-2026-1' ? [0.67, 0.67] : [0, 0], id); }
});

void test('stone, plaster and wood of the library get a grain around their own colour, nothing else does (#11531)', () => {
  const patch = lookPatches().find((p) => p.id === 'uneven')!, lib = new MaterialLib(), on = resolveLook('full', { weather: { things: 1 } }), asks = (m: THREE.Material, record = on, tier: 'full' | 'phone' = 'full') => patch.applies(m, null, record, tier);
  const stone = lib.get('stone', undefined, { vertexColors: true, glow: 0, vertexGlow: true }), wood = lib.get('wood', '#885533');
  assert.deepEqual([asks(stone), asks(wood), asks(stone.clone()), asks(lib.get('plaster', '#ffffff')), asks(lib.get('paint', undefined, { vertexColors: true, buildingFinish: 'trim' }))], [true, true, true, true, true]);
  assert.deepEqual([asks(lib.get('metal', '#ffffff')), asks(lib.get('paint', '#ffffff')), asks(lib.get('paint', undefined, { vertexColors: true })), asks(lib.get('stone', undefined, { glow: 0.4 })), asks(lib.get('stone', undefined, { surface: { cls: 'stone', pattern: 0 } })), asks(lib.get('plaster', undefined, { buildingFinish: 'wall-1' })), asks(new THREE.MeshStandardMaterial())], [false, false, false, false, false, false, false]);
  assert.deepEqual([asks(stone, resolveLook('full')), asks(stone, on, 'phone')], [false, false]);
  const text = (m: THREE.Material) => { const s = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as LookShader; assert.notEqual(patch.patch!(s, { material: m, record: on, tier: 'full' } as LookPatchContext), false); return s; };
  assert.equal(text(stone).fragmentShader, text(wood).fragmentShader, 'one text for all of them'); assert.notDeepEqual(text(stone).uniforms.uStuff.value, text(wood).uniforms.uStuff.value);
});
