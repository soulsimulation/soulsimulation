import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import '../record.ts';
import { resolveLook } from '../record.ts';
import { lookFrames, lookPasses, lookPatches, type LookFrameContext, type LookPassContext } from '../registry.ts';

const pass = lookPasses().find((p) => p.id === 'bloom')!;
const record = (bloom: object) => resolveLook('full', { bloom });

void test('no pass without a strength; the half-float scene alone can be asked for', () => {
  assert.deepEqual([{}, { strength: 0.05 }, { halfFloat: true }].map((b) => pass.wants(record(b), 'full')), [false, true, true]);
});

void test('the light above white goes down three sizes and back to the first, and nothing outlives the pass', () => {
  const filled: number[] = [], made = new Set<THREE.ShaderMaterial>(), gone = new Set<unknown>(), maps = new Map<string, THREE.WebGLRenderTarget>();
  const ctx = { renderer: {}, record: record({ strength: 0.05 }), uniforms: { uLookExposure: { value: 2 } },
    map: (name: string, scale: number) => { if (!maps.has(name)) maps.set(name, new THREE.WebGLRenderTarget(640 * scale, 320 * scale)); return maps.get(name)!; },
    fill: (m: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget) => { filled.push(to.width); if (!made.has(m)) { made.add(m); m.addEventListener('dispose', () => gone.add(m)); } } } as unknown as LookPassContext;
  const undo = pass.start!(ctx) as () => void, out = pass.draw(ctx);
  assert.deepEqual(filled, [160, 40, 10, 160]);
  assert.equal((out!.image as { width: number }).width, 160);
  assert.equal([...made].find((m) => 'uGain' in m.uniforms)!.uniforms.uGain.value, 0.025, 'in the units of the scene\'s light');
  assert.equal(pass.draw({ ...ctx, record: record({ halfFloat: true }) }), null);
  const hour = (night: number) => { lookFrames().find((f) => f.id === 'bloom')!.frame!({ record: ctx.record, night } as unknown as LookFrameContext); return [...made].find((m) => 'uKnee' in m.uniforms)!.uniforms.uKnee.value; };
  assert.deepEqual([hour(0), hour(1)], [1.2, 0.5], 'by day a clear pane over bright sand stays under it; at night a lamp\'s edge counts');
  undo(); assert.equal(gone.size, 3);
});

void test('only what gives or mirrors light says so: opaque lit materials by their light, round glass by the hour, nothing else', () => {
  const r = resolveLook('full', { bloom: { strength: 0.05, lamps: 70 }, subjects: { orbs: ['lamp'] } }), patches = lookPatches().filter((p) => p.id.startsWith('bloom-'));
  const wall = new THREE.MeshStandardMaterial(), label = new THREE.MeshBasicMaterial(), lamp = new THREE.MeshStandardMaterial({ name: 'lamp', transparent: true });
  const by = (m: THREE.Material, record = r) => patches.filter((p) => p.applies?.(m, null, record, 'full')).map((p) => p.id);
  assert.deepEqual([wall, label, lamp].map((m) => by(m)), [['bloom-light'], [], ['bloom-orbs']]);
  assert.deepEqual([wall, lamp].map((m) => by(m, record({}))), [[], []], 'no strength, no patch');
  const shader = { ...THREE.ShaderLib.standard, uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0];
  patches.find((p) => p.id === 'bloom-light')!.patch!(shader, { material: wall, record: r, tier: 'full' });
  assert.match(shader.fragmentShader, /void main\(\) \{ bloomDrawn\(\); gl_FragColor\.a \+= bloomLight; \}\s*$/);
  const before = [lamp.blending, lamp.blendSrcAlpha, lamp.blendAlpha], undo = patches.find((p) => p.id === 'bloom-orbs')!.enter!(lamp, null, { material: lamp, record: r, tier: 'full' }) as () => void;
  const at = (night: number) => { lookFrames().find((f) => f.id === 'bloom')!.frame!({ record: r, night } as unknown as LookFrameContext); return lamp.blendAlpha; };
  assert.deepEqual([at(0), at(0.5), at(1)], [1, 36, 71]);
  undo(); assert.deepEqual([lamp.blending, lamp.blendSrcAlpha, lamp.blendAlpha], before);
});
