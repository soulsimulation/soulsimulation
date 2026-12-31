// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/world/WorldEntityLayer.given-off.test.ts
// A creator's kettle in a world, from its record to what is drawn: it steams while it is hot, goes on where it is moved to,
// and nothing is left of it when it is gone.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { kindDef } from '../v2-engine/creator-kinds.ts';

test('a kettle of a creator\'s own steams while it is hot, where it stands', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('../gen-mesh/kit.mesh.ts');
  const { setLooksClock } = await import('../gen-mesh/vocab-look.ts'); setLooksClock(() => 1_000_000);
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
  const drawn = () => { let p: THREE.Mesh | undefined; scene.traverse((o) => { if (o.name.startsWith('given off')) p = o as THREE.Mesh; }); return p; };
  const rowsOf = (i: number) => { const t = (drawn()!.material as THREE.ShaderMaterial).uniforms.uSources.value.image.data as Float32Array; return Array.from(t.subarray(i * 32, i * 32 + 4)).map((v) => Math.round(v * 100) / 100); }, rows = () => [0, 1].map(rowsOf);
  tell([kettle('k1', 1, false), kettle('k2', 4, true)], [], [def]);
  assert.equal(drawn(), undefined, 'its drawing is fetched at the first thing that needs it'); await (layer as unknown as { givenOff: { ready: Promise<void> } }).givenOff.ready; frames(1);
  assert.equal(layer.stats.lastError ?? null, null);
  assert.ok(drawn(), 'one draw for all'); assert.equal(drawn()!.visible, true);
  assert.deepEqual(rows(), [[1, 0.24, 0, 0], [4, 0.24, 0, 1]], 'the cold one gives nothing off, the hot one does');
  tell([kettle('k1', 1, true), kettle('k2', 7, false)]);
  assert.deepEqual(rows(), [[1, 0.24, 0, 1], [7, 0.24, 0, 0]]);
  // drawn as one of many: hidden while a look back shows it in a hand, or before it was there
  layer.pastThings({ k1: { pose: null } }); frames(3); assert.equal(drawn()!.visible, false, 'not there then: nothing off it'); layer.pastThings(); frames(3); assert.equal(drawn()!.visible, true);
  // a look back at the other one, hot then and cold now: the puffs of then, as long as its picture stands there
  const then = layer.pictureThen({ e: kettle('k2', 7, true) as never, defs: [] })!, all = () => [0, 1, 2].map((i) => rowsOf(i)); frames(2);
  assert.equal(all().filter((r) => r[3] === 1).length, 1, 'a picture that is not shown gives nothing off');
  layer.pastThings({ 'k2@then': { pose: { p: [9, 0, 0], q: [1, 0, 0, 0] }, made: then } as never }); frames(3);
  assert.ok(all().some((r) => r[0] === 9 && r[3] === 1), JSON.stringify(all()));
  layer.pastThings(); then.dispose(); frames(3); assert.deepEqual(rows(), [[1, 0.24, 0, 1], [7, 0.24, 0, 0]]);
  tell([], ['k1']); assert.equal(drawn()!.visible, false, 'the hot one is gone');
  layer.dispose(); setLooksClock(() => null);
});
