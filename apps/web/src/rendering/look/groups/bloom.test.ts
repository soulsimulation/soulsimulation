import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import '../record.ts';
import { resolveLook } from '../record.ts';
import { lookPasses, type LookPassContext } from '../registry.ts';

const pass = lookPasses().find((p) => p.id === 'bloom')!;
const record = (bloom: object) => resolveLook('full', { bloom });

void test('no pass without a strength; the half-float scene alone can be asked for', () => {
  assert.deepEqual([{}, { strength: 0.05 }, { halfFloat: true }].map((b) => pass.wants(record(b), 'full')), [false, true, true]);
});

void test('the light above white goes down six sizes and up to a quarter, and nothing outlives the pass', () => {
  const filled: number[] = [], made = new Set<THREE.ShaderMaterial>(), gone = new Set<unknown>(), maps = new Map<string, THREE.WebGLRenderTarget>();
  const ctx = { renderer: {}, record: record({ strength: 0.05 }), uniforms: { uLookExposure: { value: 2 } },
    map: (name: string, scale: number) => { if (!maps.has(name)) maps.set(name, new THREE.WebGLRenderTarget(640 * scale, 320 * scale)); return maps.get(name)!; },
    fill: (m: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget) => { filled.push(to.width); if (!made.has(m)) { made.add(m); m.addEventListener('dispose', () => gone.add(m)); } } } as unknown as LookPassContext;
  const undo = pass.start!(ctx) as () => void, out = pass.draw(ctx);
  assert.deepEqual(filled, [320, 160, 80, 40, 20, 10, 20, 40, 80, 160]);
  assert.equal((out!.image as { width: number }).width, 160);
  assert.equal([...made].find((m) => 'uGain' in m.uniforms)!.uniforms.uGain.value, 0.025, 'in the units of the scene\'s light');
  assert.equal(pass.draw({ ...ctx, record: record({ halfFloat: true }) }), null);
  undo(); assert.equal(gone.size, 3);
});
