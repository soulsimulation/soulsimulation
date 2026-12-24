import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import './index.ts';
import { GROWN } from './plant-surface.ts';
import { resolveLook } from './record.ts';
import { lookFrames, lookPatches, type LookFrameContext } from './registry.ts';
import { WORLD_LOOKS } from './worlds.ts';

const patch = lookPatches().find((p) => p.id === 'motion')!, frame = lookFrames().find((f) => f.id === 'motion')!, world = WORLD_LOOKS['verdelis-eden-1'];
const grown = Object.assign(new THREE.MeshStandardMaterial(), { userData: { [GROWN]: true } });

void test('only what the page has grown moves, never on phones, and not at all by default', () => {
  assert.equal(patch.applies(grown, null, resolveLook('full', world), 'full'), true);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, resolveLook('full', world), 'full'), false);
  assert.equal(patch.applies(grown, null, resolveLook('phone', world), 'phone'), false);
  assert.equal(patch.applies(grown, null, resolveLook('full', {}), 'full'), false);
});

void test('the drawn place moves, and light and shadow are looked up at rest', () => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as Parameters<NonNullable<typeof patch.patch>>[0];
  assert.equal(patch.patch!(shader, { material: grown, record: resolveLook('full', world), tier: 'full' }), true);
  const at = (text: string) => { const i = shader.vertexShader.indexOf(text); assert.ok(i >= 0, text); return i; };
  assert.ok(at('#include <begin_vertex>') < at('transformed += airMove') && at('transformed += airMove') < at('#include <project_vertex>'));
  assert.ok(at('#include <project_vertex>') < at('transformed -= airMove') && at('transformed -= airMove') < at('#include <worldpos_vertex>'));
});

void test('it goes by the page\'s seconds, and stands still for people who ask for less motion', () => {
  const uniforms = patch.uniforms as { uAir: { value: THREE.Vector4 }; uAirWay: { value: THREE.Vector2 } }, was = globalThis.matchMedia, asks = { matches: false }, ctx = { record: resolveLook('full', world), seconds: 12 } as unknown as LookFrameContext;
  try {
    globalThis.matchMedia = (() => asks) as unknown as typeof matchMedia; frame.start!(ctx);
    frame.frame!(ctx); assert.equal(uniforms.uAir.value.x, 12); assert.equal(uniforms.uAir.value.y, resolveLook('full', world).motion.sway); assert.ok(Math.abs(uniforms.uAirWay.value.length() - 1) < 1e-9);
    asks.matches = true; frame.frame!(ctx); assert.equal(uniforms.uAir.value.y, 0);
  } finally { globalThis.matchMedia = was; }
});
