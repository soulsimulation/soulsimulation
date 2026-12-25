import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { setTextureRenderer } from './texture-budget.ts';

test('a download finishing after remount remains cacheable without preparing GPU resources in the new view', async t => {
  const location = Object.getOwnPropertyDescriptor(globalThis, 'location');
  Object.defineProperty(globalThis, 'location', { configurable: true, value: new URL('http://localhost/w/texture-lifecycle-test') });
  t.after(() => { setTextureRenderer(null); if (location) Object.defineProperty(globalThis, 'location', location); else Reflect.deleteProperty(globalThis, 'location'); });
  const { loadAsset, setAssetLoader, instantiate } = await import('./gltf-assets.ts');
  const scene = new THREE.Group(); scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ map: new THREE.Texture({ width: 1, height: 1 }) })));
  const gltf = { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF;
  let finish!: (g: GLTF) => void;
  const a = new GLTFLoader(); a.loadAsync = () => new Promise(resolve => { finish = resolve; });
  const log: string[] = [], renderer = (name: string) => ({ compile: () => { log.push(name + ':compile'); return new Set(); }, initTexture: () => { log.push(name + ':upload'); } }) as unknown as THREE.WebGLRenderer;
  const releaseA = setTextureRenderer(renderer('A'), new THREE.Scene(), new THREE.Camera()); setAssetLoader(a);
  const sha = 'b'.repeat(64), pending = loadAsset(sha);
  releaseA(); setTextureRenderer(renderer('B'), new THREE.Scene(), new THREE.Camera()); setAssetLoader(new GLTFLoader());
  finish(gltf); assert.equal(await pending, gltf); assert.deepEqual(log, []);
  assert.equal(await loadAsset(sha), gltf);
  const instance = instantiate(gltf, { height: 2 }); assert.ok(instance.object.children.length); instance.dispose();
});

function assetModel() {
  const scene = new THREE.Group(); scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()));
  return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF;
}
function fixtureLocation(t: import('node:test').TestContext) {
  const location = Object.getOwnPropertyDescriptor(globalThis, 'location');
  Object.defineProperty(globalThis, 'location', { configurable: true, value: new URL('http://localhost/w/asset-loader-lifecycle') });
  t.after(() => { setTextureRenderer(null); if (location) Object.defineProperty(globalThis, 'location', location); else Reflect.deleteProperty(globalThis, 'location'); });
}

test('an old loader release cannot clear a new registration of the same loader', async t => {
  fixtureLocation(t);
  const { loadAsset, setAssetLoader } = await import('./gltf-assets.ts');
  const loader = new GLTFLoader(), gltf = assetModel(); let calls = 0;
  loader.loadAsync = async () => { calls++; return gltf; };
  const releaseA = setAssetLoader(loader), releaseB = setAssetLoader(loader); t.after(releaseB);
  releaseA(); releaseA();
  assert.equal(await loadAsset('c'.repeat(64)), gltf); assert.equal(calls, 1);
  assert.equal(await loadAsset('c'.repeat(64)), gltf); assert.equal(calls, 1);
});

test('a new loader replaces an in-flight cache entry and a late old success cannot replace the new cached asset', async t => {
  fixtureLocation(t);
  const { loadAsset, setAssetLoader } = await import('./gltf-assets.ts');
  const a = new GLTFLoader(), b = new GLTFLoader(), ga = assetModel(), gb = assetModel(); let finish!: (g: GLTF) => void, calls = 0;
  a.loadAsync = () => new Promise(resolve => { finish = resolve; }); b.loadAsync = async () => { calls++; return gb; };
  const releaseA = setAssetLoader(a), pending = loadAsset('d'.repeat(64));
  const releaseB = setAssetLoader(b); t.after(releaseB); releaseA();
  assert.equal(await loadAsset('d'.repeat(64)), gb); finish(ga); assert.equal(await pending, ga);
  assert.equal(await loadAsset('d'.repeat(64)), gb); assert.equal(calls, 1);
});

test('a late failure from a replaced loader cannot mark the replacement asset failed', async t => {
  fixtureLocation(t);
  const { loadAsset, setAssetLoader, assetFailed } = await import('./gltf-assets.ts');
  const a = new GLTFLoader(), b = new GLTFLoader(), gb = assetModel(); let fail!: (e: Error) => void;
  a.loadAsync = () => new Promise((_resolve, reject) => { fail = reject; }); b.loadAsync = async () => gb;
  const releaseA = setAssetLoader(a), pending = loadAsset('e'.repeat(64));
  const rejected = assert.rejects(pending, /old request/);
  const releaseB = setAssetLoader(b); t.after(releaseB); releaseA();
  assert.equal(await loadAsset('e'.repeat(64)), gb); fail(Error('old request')); await rejected;
  assert.equal(assetFailed('e'.repeat(64)), false); assert.equal(await loadAsset('e'.repeat(64)), gb);
});

test('settled failures keep the existing retry delay after releasing their loader reference', async t => {
  fixtureLocation(t); t.mock.timers.enable({ apis: ['setTimeout'] });
  const { loadAsset, setAssetLoader, assetFailed } = await import('./gltf-assets.ts');
  const loader = new GLTFLoader(), gltf = assetModel(); let calls = 0;
  loader.loadAsync = async () => { if (++calls === 1) throw Error('temporary failure'); return gltf; };
  const release = setAssetLoader(loader); t.after(release); const sha = 'f'.repeat(64);
  await assert.rejects(loadAsset(sha), /temporary failure/); assert.equal(assetFailed(sha), true);
  await assert.rejects(loadAsset(sha), /temporary failure/); assert.equal(calls, 1);
  t.mock.timers.tick(30_000); assert.equal(assetFailed(sha), false);
  assert.equal(await loadAsset(sha), gltf); assert.equal(calls, 2);
});

/** A model file with one triangle. */
function triangle(): ArrayBuffer {
  const at = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]), json = Buffer.from(JSON.stringify({ asset: { version: '2.0' }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ mesh: 0 }], meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
    accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] }], bufferViews: [{ buffer: 0, byteLength: 36 }], buffers: [{ byteLength: 36 }] })), text = Buffer.concat([json, Buffer.alloc((4 - json.length % 4) % 4, 32)]);
  const head = (n: number, kind: number) => { const b = Buffer.alloc(8); b.writeUInt32LE(n, 0); b.writeUInt32LE(kind, 4); return b; }, start = Buffer.alloc(12); start.writeUInt32LE(0x46546c67, 0); start.writeUInt32LE(2, 4); start.writeUInt32LE(28 + text.length + 36, 8);
  return new Uint8Array(Buffer.concat([start, head(text.length, 0x4e4f534a), text, head(36, 0x004e4942), Buffer.from(at.buffer)])).buffer;
}
test('before the page hands over a loader, the first model brings its reader along: asked for beside the file, one for all, and nobody takes it for ready before it is read', async t => {
  fixtureLocation(t); const own = globalThis.fetch, { Request } = globalThis, asked: string[] = []; t.after(() => { globalThis.fetch = own; globalThis.Request = Request; });
  globalThis.Request = class extends Request { constructor(at: string, how?: RequestInit) { super(new URL(at, 'http://localhost'), how); } } as typeof globalThis.Request;
  const { assetFailed, loadAsset, whenAssetsSettled } = await import('./gltf-assets.ts'), gate: (() => void)[] = [];
  globalThis.fetch = (async (r: Request | string) => { asked.push(typeof r === 'string' ? r : r.url); await new Promise<void>((go) => { gate.push(go); }); return new Response(triangle()); }) as typeof fetch;
  globalThis.ProgressEvent ??= class extends Event {} as never;
  const one = loadAsset('1'.repeat(64)), two = loadAsset('2'.repeat(64)); assert.equal(loadAsset('1'.repeat(64)), one, 'asked for once');
  let settled = false; const all = whenAssetsSettled().then(() => { settled = true; }); for (let i = 0; gate.length < 2 && i < 400; i++) await new Promise((r) => { setTimeout(r, 5); }); assert.equal(asked.length, 2); assert.equal(settled, false, 'a picture waits for them');
  for (const go of gate) go(); const [a, b] = await Promise.all([one, two]); await all; assert.equal(a.parser.fileLoader.manager, b.parser.fileLoader.manager); assert.equal(settled, true); assert.equal(assetFailed('1'.repeat(64)), false);
  let corners = 0; a.scene.traverse((o) => { corners += (o as THREE.Mesh).geometry?.attributes.position?.count ?? 0; }); assert.ok(corners >= 3, 'it is read');
  assert.equal(await loadAsset('1'.repeat(64)), a, 'kept');
});
test('the page\'s first part names the reader of model files by its type only', () => {
  const text = readFileSync(new URL('./gltf-assets.ts', import.meta.url), 'utf8');
  assert.doesNotMatch(text, /^import (?!type )[^\n]*(?:GLTFLoader|DRACOLoader|meshopt|gltf-loader)/m); assert.match(text, /import\('\.\/gltf-loader\.ts'\)/);
});
test('the reader of model files is asked for twice more, after 0.5 and 2 s, before the models are given up', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const { comes } = await import('./gltf-assets.ts'), turn = async () => { for (let i = 0; i < 10; i++) await Promise.resolve(); };
  let asked = 0; const after = (bad: number) => { asked = 0; return comes(async () => { if (++asked <= bad) throw Error(`cut ${asked}`); return 'here'; }); };
  assert.equal(await after(0), 'here'); assert.equal(asked, 1, 'once when it comes');
  const back = after(2); await turn(); t.mock.timers.tick(499); await turn(); assert.equal(asked, 1); t.mock.timers.tick(1); await turn(); assert.equal(asked, 2);
  t.mock.timers.tick(1_999); await turn(); assert.equal(asked, 2); t.mock.timers.tick(1); assert.equal(await back, 'here'); assert.equal(asked, 3);
  const gone = assert.rejects(after(3), /cut 3/); await turn(); t.mock.timers.tick(500); await turn(); t.mock.timers.tick(2_000); await gone; assert.equal(asked, 3, 'then given up');
});
