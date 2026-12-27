// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.given-off.test.ts
// A creator's kettle in a world, from its record to what is drawn: it steams while it is hot, goes on where it is moved to,
// and nothing is left of it when it is gone.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { kindDef } from './v2-engine/creator-kinds.ts';

test('a kettle of a creator\'s own steams while it is hot, where it stands', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./gen-mesh/kit.mesh.ts');
  const { setLooksClock } = await import('./gen-mesh/vocab-look.ts'); setLooksClock(() => 1_000_000);
  const { def } = kindDef('mine:kettle@0123456789ab', new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'kettle', geometry: { bounds_mm: [200, 200, 200] },
    state: { hot: { n: 1, type: 'bool', default: false } },
    looks: { shape: { shapes: [{ kind: 'box', at: [0, 100, 0], size: [200, 200, 200], color: '#888888' }] }, gives_off: [{ like: 'steam', from: [0, 240, 0], field: 'hot', at: { true: 1000, false: 0 } }] } })))!;
  const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'kettle' }); model.library = coreLibrary();
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as { model: WorldModel; now: number; seq: number };
  inner.model = model; layer.active = true; inner.seq = 10; inner.now = 1000;
  const scene = new THREE.Scene(); scene.add(layer.group); let now = 1000, seq = 11;
  const frames = (n = 60) => { for (let i = 0; i < n; i++) { now += 33; inner.now = now; layer.update(0.033, now); scene.updateMatrixWorld(); } };
  const tell = (upserts: unknown[], removes: string[] = [], defs: unknown[] = []) => { layer.applyEdge([{ type: 'edge', kind: 'world-diff', seq: seq++, by: 'engine', diff: { upserts, removes, defs, tiles: [] } } as never]); frames(); };
  const kettle = (id: string, x: number, hot: boolean) => ({ id, def: def.ref, p: [x, 0, 0], in: { parent: 'world' }, state: { hot } });
  const drawn = () => { let p: THREE.Points | undefined; scene.traverse((o) => { if (o.name.startsWith('given off')) p = o as THREE.Points; }); return p; };
  const rows = () => { const t = (drawn()!.material as THREE.ShaderMaterial).uniforms.uSources.value.image.data as Float32Array; return [0, 1].map((i) => Array.from(t.subarray(i * 28, i * 28 + 4)).map((v) => Math.round(v * 100) / 100)); };
  tell([kettle('k1', 1, false), kettle('k2', 4, true)], [], [def]);
  assert.equal(layer.stats.lastError ?? null, null);
  assert.ok(drawn(), 'one draw for all'); assert.equal(drawn()!.visible, true);
  assert.deepEqual(rows(), [[1, 0.24, 0, 0], [4, 0.24, 0, 1]], 'the cold one gives nothing off, the hot one does');
  tell([kettle('k1', 1, true), kettle('k2', 7, false)]);
  assert.deepEqual(rows(), [[1, 0.24, 0, 1], [7, 0.24, 0, 0]]);
  tell([], ['k1']); assert.equal(drawn()!.visible, false, 'the hot one is gone');
  layer.dispose(); setLooksClock(() => null);
});
