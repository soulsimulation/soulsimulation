// #10877: a file downloaded before its place is free (gltf-assets.ts, asset-fetch.ts): asked for once, read by its load; let go of, or failed, it goes the way it always went.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/addons/loaders/GLTFLoader.js';

type Msg = { id: number; url?: string; images?: boolean; cancel?: boolean; cdnSends?: boolean };
const asked: Msg[] = [], cancelled: number[] = [];
let page!: { onmessage: ((ev: { data: unknown }) => void) | null };
class FakeWorker { onmessage: ((ev: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null; constructor() { page = this; } terminate() {}
  postMessage(m: Msg) { if (m.cancel) cancelled.push(m.id); else if (m.url) asked.push(m); } }
Object.defineProperty(globalThis, 'Worker', { configurable: true, value: FakeWorker });
Object.defineProperty(globalThis, 'location', { configurable: true, value: new URL('https://world.example/w/files-ahead') });
const { deferLoad, early } = await import('./lazy-assets.ts'), { arrivalMark } = await import('../start/arrival-marks.ts'), { assetFailed, loadAsset, setAssetLoader } = await import('./gltf-assets.ts');

const turn = () => new Promise<void>((resolve) => setTimeout(resolve, 5)), sha = (c: string) => c.repeat(64), of = (s: string) => asked.filter((m) => m.url!.includes(s));
const answer = (m: Msg, bytes: number) => { page.onmessage!({ data: { id: m.id, total: bytes } }); page.onmessage!({ data: { id: m.id, loaded: bytes, buffer: new ArrayBuffer(bytes), images: [] } }); };
function world() {
  const manager = new THREE.LoadingManager(), loader = new GLTFLoader(manager), read: number[] = [];
  loader.parseAsync = async (b) => { read.push((b as ArrayBuffer).byteLength); const scene = new THREE.Group(); scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF; };
  return { manager, read, release: setAssetLoader(loader) };
}

test('downloaded ahead it is asked for once, its images stay packed, its size is told; its load reads it', async (t) => {
  const w = world(); t.after(w.release); const sizes: number[] = [];
  const undo = early.fetch!(sha('a'), (n) => sizes.push(n)); assert.ok(undo); await turn();
  assert.equal(of(sha('a')).length, 1); assert.equal(of(sha('a'))[0].images, false);
  assert.equal(early.fetch!(sha('a'), () => {}), null);   // it lies there already
  answer(of(sha('a'))[0], 70); await turn(); assert.deepEqual([...new Set(sizes)], [70]); assert.deepEqual(w.read, []);
  await loadAsset(sha('a')); assert.deepEqual(w.read, [70]); assert.equal(of(sha('a')).length, 1);
  undo!(); assert.deepEqual(cancelled, []); assert.equal(early.fetch!(sha('a'), () => {}), null);   // loaded: nothing to download
  // one whose turn comes while it is still under way
  early.fetch!(sha('b'), () => {}); await turn(); const load = loadAsset(sha('b')); await turn(); assert.equal(of(sha('b')).length, 1);
  answer(of(sha('b'))[0], 80); await load; assert.deepEqual(w.read, [70, 80]);
  // without anything ahead: as before
  const plain = loadAsset(sha('c')); await turn(); assert.equal(of(sha('c'))[0].images, true); answer(of(sha('c'))[0], 90); await plain;
});

test('let go of, it is cancelled and later asked for anew; a world that is left lets go of all, also of one its load has taken', async (t) => {
  const w = world(); t.after(w.release);
  const undo = early.fetch!(sha('d'), () => {})!; await turn(); undo(); undo(); assert.deepEqual(cancelled.splice(0), [of(sha('d'))[0].id]);
  const again = loadAsset(sha('d')); await turn(); assert.equal(of(sha('d')).length, 2); answer(of(sha('d'))[1], 10); await again;
  early.fetch!(sha('e'), () => {}); early.fetch!(sha('f'), () => {}); await turn();
  const taken = loadAsset(sha('e')); w.release(); w.manager.abort();
  await assert.rejects(taken, { name: 'AbortError' }); assert.deepEqual(cancelled.splice(0).sort(), [of(sha('e'))[0].id, of(sha('f'))[0].id].sort());
  assert.equal(early.fetch!(sha('1'), () => {}), null);   // no world is shown: nothing is downloaded ahead
  const next = world(); t.after(next.release); const fresh = loadAsset(sha('f')); await turn(); assert.equal(of(sha('f')).length, 2); answer(of(sha('f'))[1], 11); await fresh;
});

test('one that failed is heard once, by its load', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const soon = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };
  const w = world(), errors: string[] = []; t.after(w.release); w.manager.onError = (url) => errors.push(url);
  early.fetch!(sha('2'), () => {}); await soon(); await new Promise((r) => setImmediate(r));
  page.onmessage!({ data: { id: of(sha('2'))[0].id, error: 'HTTP 404', status: 404 } }); await soon(); assert.deepEqual(errors, []);
  await assert.rejects(loadAsset(sha('2')), /HTTP 404/); await soon();
  assert.equal(of(sha('2')).length, 1); assert.equal(errors.length, 1); assert.equal(assetFailed(sha('2')), true);
});

test('nothing is downloaded ahead while the arrival card stands, also when the places are given out already; then at once', async (t) => {
  const own = early.fetch, ahead: string[] = [], started: string[] = []; early.fetch = (s) => { ahead.push(s); return () => {}; };
  const parent = new THREE.Group(), camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), frame: (() => void)[] = [];
  t.after(() => { early.fetch = own; parent.children.slice().forEach((o) => o.removeFromParent()); });
  for (let i = 0; i < 5; i++) { const thing = new THREE.Group(); thing.position.z = -10 - i; parent.add(thing);
    thing.add(deferLoad(`t${i}`, () => { started.push(`t${i}`); return new Promise(() => {}); }, (fn) => { frame.push(() => fn(camera)); return new THREE.Object3D(); }, thing)); }
  camera.updateMatrixWorld(true); parent.updateMatrixWorld(true);
  for (let i = 0; i < 3; i++) { frame.forEach((fn) => fn()); await turn(); }
  assert.deepEqual(started, ['t0', 't1']); assert.deepEqual(ahead, []);
  arrivalMark('card-done'); await turn(); assert.deepEqual(started, ['t0', 't1']); assert.deepEqual(ahead, ['t2', 't3', 't4']);
});
