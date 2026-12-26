import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import * as THREE from 'three';
import { WorldBodyModels, peopleShown } from './WorldBodyModels.ts';

// P1 phones: a held WorldBodyModels fetches nothing (a simple figure stands in: the body stays unresolved); once released,
// the next sync starts the load.
const url = '/v1/edge/body/assets/body_' + 'a'.repeat(64) + '.glb';
const records = { s1: { kind: 'human', body: { family: 'humanoid', modelUrl: url } } };
const entities = { s1: { p: [0, 0, 0], state: {} } } as unknown as Parameters<WorldBodyModels['sync']>[1];

test('held: unresolved, nothing fetched; released: the next sync fetches once', () => {
  const asked: string[] = [];
  const loader = { loadAsync: (u: string) => { asked.push(u); return new Promise(() => {}); } } as unknown as GLTFLoader;
  const m = new WorldBodyModels(loader, () => {});
  m.held = true;
  m.sync(records, entities); m.sync(records, entities);
  assert.deepEqual(asked, []); assert.ok(m.unresolved.has('s1'));
  m.held = false;
  m.sync(records, entities); m.sync(records, entities);
  assert.equal(asked.length, 1); assert.ok(String(asked[0]).endsWith(url)); assert.ok(m.unresolved.has('s1'));
});

test('not held (desktop, old worlds): the first sync fetches', () => {
  const asked: string[] = [];
  const loader = { loadAsync: (u: string) => { asked.push(u); return new Promise(() => {}); } } as unknown as GLTFLoader;
  new WorldBodyModels(loader, () => {}).sync(records, entities);
  assert.equal(asked.length, 1);
});

test('held, but the first person is asked for: an uploaded body only of whom the page shows', () => {
  const asked: string[] = [], loader = { loadAsync: (u: string) => { asked.push(u); return new Promise(() => {}); } } as unknown as GLTFLoader;
  const m = new WorldBodyModels(loader, () => {}); m.held = m.first = true;
  const viewer = (followed: string | null) => ({ followed, eye: new THREE.Vector3(), frustum: new THREE.Frustum() });
  m.sync(records, entities); m.viewer = viewer(null); m.sync(records, entities); assert.deepEqual(asked, []);
  m.viewer = viewer('s1'); m.sync(records, entities); m.sync(records, entities); assert.equal(asked.length, 1);
});

test('whom the page shows: the chosen Soul, then whom Broadcast wants, then whom it shows; each once', () => {
  assert.deepEqual(peopleShown(null, null), []); assert.deepEqual(peopleShown('a', null), ['a']);
  assert.deepEqual(peopleShown(undefined, { subject: 'b' }), ['b']); assert.deepEqual(peopleShown(null, { subject: null }), []);
  assert.deepEqual(peopleShown('a', { subject: 'b', wanted: ['c', 'b', 'a'] }), ['a', 'c', 'b']);
});
