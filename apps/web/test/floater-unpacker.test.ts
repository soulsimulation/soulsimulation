// #10212: what unpacks the character scans (Draco) is fetched beside the first of them, not after it; nothing is fetched
// in a world without them, nor for a body made elsewhere, which may not be packed so.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { DRACOLoader } from 'three/addons/loaders/DRACOLoader.js';
import { FloaterView } from '../../../mars/viewer/app/engine-view/floaters.ts';

/** three's own unpacker, its files counted instead of fetched; and a loader whose models never come. */
function stage(fails = false) {
  const files: string[] = [], models: string[] = [], draco = new DRACOLoader().setDecoderPath('/draco/');
  (draco as unknown as { _loadLibrary: (url: string) => Promise<unknown> })._loadLibrary = (url) => { files.push(url); return fails ? Promise.reject(new Error('not there')) : new Promise(() => {}); };
  const loader = { dracoLoader: draco, loadAsync: (file: string) => { models.push(file); return new Promise(() => {}); } };
  const view = new FloaterView(new THREE.Group(), { baseUrl: '/characters/', loader: loader as never }), ask = (file: string) => void (view as unknown as { template(f: string): Promise<unknown> }).template(file);
  return { files, models, ask };
}

test('the unpacker is asked for with the first scan, before it is here, and once for all of them', () => {
  const s = stage(); assert.deepEqual(s.files, [], 'no scan yet, nothing fetched');
  s.ask('one.glb'); assert.equal(s.files.length, 2, 'its program and the glue around it'); assert.deepEqual(s.models, ['/characters/one.glb']);
  s.ask('kin/two.glb'); s.ask('one.glb'); assert.equal(s.files.length, 2); assert.equal(s.models.length, 2);
});

test('a body made elsewhere does not ask for it', () => {
  const s = stage(); s.ask('/v1/edge/body/assets/body_1.glb'); assert.deepEqual(s.files, []); assert.equal(s.models.length, 1);
});

test('an unpacker that does not come breaks nothing here, nor does a loader that has none', async () => {
  const loud: unknown[] = [], hear = (e: unknown) => loud.push(e); process.on('unhandledRejection', hear);
  try { const s = stage(true); s.ask('one.glb'); await new Promise((r) => setTimeout(r, 20)); assert.equal(s.models.length, 1); } finally { process.off('unhandledRejection', hear); }
  assert.deepEqual(loud, []);
  const view = new FloaterView(new THREE.Group(), { baseUrl: '/', loader: { loadAsync: () => new Promise(() => {}) } as never });
  void (view as unknown as { template(f: string): Promise<unknown> }).template('one.glb');
});
