import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { LOOKS_AT_ONCE, LOOK_HOLDS_MS, WorldBodyModels } from './WorldBodyModels.ts';
import { humanoidKit } from './humanoid/compose.ts';
import { seededLookOf, seededLooksReady } from './v2-engine/take-bodies.ts';

// #8116: a crowd's looks are composed a few at a time, the followed Soul's alone and first, then the nearest in view.
await seededLooksReady();
const camera = new THREE.PerspectiveCamera(60, 1.6, 0.1, 500);
camera.lookAt(0, 0, -10); camera.updateMatrixWorld();
const viewer = (followed: string | null) => ({ followed, eye: camera.position, frustum: new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)) });
type Sync = Parameters<WorldBodyModels['sync']>;
function crowd(n: number) {
  const records: Record<string, { kind: string; body: unknown }> = {}, entities: Record<string, unknown> = {}, who = new Map<string, string>();
  for (let i = 0; i < n; i++) { const id = `s${i}`, body = seededLookOf(`soul-${i}`)!; records[id] = { kind: 'human', body }; entities[id] = { p: [0, 0, -5 - i], state: {} }; who.set(JSON.stringify((body as { params: unknown }).params), id); }
  return { records, entities: entities as Sync[1], who };
}
function kit(t: import('node:test').TestContext, who: Map<string, string>) {
  const loader = {} as GLTFLoader, started: string[] = [], done = new Map<string, () => void>();
  t.mock.method(humanoidKit(loader), 'template', (look: unknown) => new Promise((r) => { const id = who.get(JSON.stringify(look))!; started.push(id); done.set(id, () => r({ name: id, gltf: { scene: new THREE.Group() } })); }));
  return { loader, started, done };
}
const settle = async () => { for (let i = 0; i < 5; i++) await new Promise<void>((r) => setImmediate(r)); };

test('the followed look starts alone, then the nearest, never more than a few at once, and everyone in the end', async (t) => {
  const c = crowd(40), k = kit(t, c.who), m = new WorldBodyModels(k.loader, () => assert.fail('no look failed'));
  m.viewer = viewer('s39');
  const frame = async () => { m.sync(c.records, c.entities); await settle(); };
  await frame(); await frame();
  assert.deepEqual(k.started, ['s39'], 'the followed one, though it is the farthest and last in the list');
  k.done.get('s39')!(); await settle(); await frame();
  assert.deepEqual(k.started.slice(1), Array.from({ length: LOOKS_AT_ONCE }, (_, i) => `s${i}`), 'then the nearest');
  k.done.get('s3')!(); await settle(); await frame();
  assert.equal(k.started.at(-1), `s${LOOKS_AT_ONCE}`); assert.equal(k.started.length, LOOKS_AT_ONCE + 2, 'one done, one more started');
  for (let i = 0; i < 40; i++) { for (const f of k.done.values()) f(); await settle(); await frame(); }
  assert.equal(new Set(k.started).size, 40); assert.equal(k.started.length, 40, 'each once'); assert.equal(m.unresolved.size, 0);
});
test('a look that never comes holds the others back for a few seconds only', async (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  const c = crowd(30), k = kit(t, c.who), m = new WorldBodyModels(k.loader, () => {});
  m.viewer = viewer('s29');
  const frame = async () => { m.sync(c.records, c.entities); await settle(); };
  await frame(); assert.deepEqual(k.started, ['s29']);
  now += LOOK_HOLDS_MS + 1; await frame(); assert.equal(k.started.length, 1 + LOOKS_AT_ONCE);
  await frame(); assert.equal(k.started.length, 1 + LOOKS_AT_ONCE);
  now += LOOK_HOLDS_MS + 1; await frame(); assert.equal(k.started.length, 30);
});
test('without a viewer (a shot) every look starts at once', async (t) => {
  const c = crowd(30), k = kit(t, c.who), m = new WorldBodyModels(k.loader, () => {});
  m.sync(c.records, c.entities); await settle();
  assert.equal(k.started.length, 30);
});
test('held on a phone: one look all the same, of whom the page shows, else the nearest; then two at a time', async (t) => {
  const c = crowd(12), k = kit(t, c.who), m = new WorldBodyModels(k.loader, () => assert.fail('no look failed'));
  m.held = true; m.atOnce = 2; m.viewer = viewer(null); const frame = async () => { m.sync(c.records, c.entities); await settle(); };
  await frame(); assert.deepEqual(k.started, [], 'nothing before its time');
  m.first = true; await frame(); await frame(); assert.deepEqual(k.started, ['s0'], 'the nearest, alone');
  m.viewer = viewer('s9'); await frame(); assert.deepEqual(k.started, ['s0', 's9'], 'whom the page shows does not wait for it');
  for (const f of k.done.values()) f(); await settle(); m.held = false; await frame(); await frame(); assert.deepEqual(k.started.slice(2), ['s1', 's2'], 'then two at a time');
});
