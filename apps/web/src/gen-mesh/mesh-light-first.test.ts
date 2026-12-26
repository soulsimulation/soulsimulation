// #10212: a near model stands in its lighter version until its own file is there; and what happens when one of the two fails, or its own is in memory.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { comesNew, unseen } from '../rendering/newly-come.ts';
(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
const later = globalThis.setTimeout; globalThis.setTimeout = ((f: () => void, ms = 0) => { const t = later(f, ms); if (ms >= 6000) t.unref(); return t; }) as never;   // the page's long waits don't hold this file open
const { setAssetLoader } = await import('./gltf-assets.ts'), { planEager } = await import('./lazy-assets.ts'), { meshFor } = await import('./registry.ts');
await import('./mesh.mesh.ts'); await new Promise((r) => setTimeout(r, 1));

type File = { ms: number; fails?: boolean };
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms)), cam = new THREE.PerspectiveCamera(); cam.position.set(0, 1, 10); cam.updateMatrixWorld();
let frame = 0;
const draw = (root: THREE.Object3D) => { const all: THREE.Object3D[] = []; root.traverse((o) => { if (o.onBeforeRender !== THREE.Object3D.prototype.onBeforeRender) all.push(o); }); frame++; for (const o of all) try { o.onBeforeRender({ info: { render: { frame } } } as never, null as never, cam, null as never, null as never, null as never); } catch { /* a hook that needs a real renderer */ } };
const own = (n: string) => n.repeat(64), light = (n: string) => n.repeat(63) + '0', other = (n: string) => n.repeat(63) + '1';
/** What stands there and what was asked for, picture after picture, for `ms`. */
async function stand(name: string, files: { own: File; light: File }, ms: number, lod1 = light(name)) {
  const asked: string[] = [], which = (url: string) => (url.includes(lod1) ? 'light' : 'own');
  const loader = new GLTFLoader(); loader.loadAsync = (async (url: string) => {
    const w = which(url); asked.push(w); await wait(files[w].ms); if (files[w].fails) throw new Error('404');
    const g = new THREE.Group(); g.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); return { scene: g, scenes: [g], animations: [], userData: {} };
  }) as never;
  setAssetLoader(loader); planEager({ entities: [] }, () => undefined, () => null);
  const def = { ref: `x/${name}@1`, name: `x-${name}`, hash: name, tags: [], size: { box: [2, 2, 2] }, components: {}, params: {}, slots: [], surfaces: [], parts: [], solids: [], make: { kind: 'mesh', asset: own(name), lod1 } } as unknown as StoredDef;
  const holder = meshFor(def)!.build({ def, entity: { id: `e_${name}`, def: def.ref } as Entity, materials: { get: () => new THREE.MeshStandardMaterial() } } as never) as THREE.Object3D;
  const scene = new THREE.Scene(); comesNew(holder); scene.add(holder); scene.updateMatrixWorld(true);
  const seen: string[] = [], look = () => { const c = holder.children.find((x) => /^lod[01]$/.test(x.name) && x.visible && x.children.length); return !c ? 'nothing' : c.getObjectByName('asset missing') ? 'box' : c.name === 'lod0' ? 'own' : 'light'; };
  for (const end = performance.now() + ms; performance.now() < end; await wait(2)) { draw(holder); const s = look(); if (seen.at(-1) !== s) seen.push(s); }
  const stoodFor = holder.children.filter((x) => /^lod[01]$/.test(x.name) && !unseen(x)).map((x) => x.name);
  holder.removeFromParent(); holder.dispatchEvent({ type: 'removed' } as never);
  return { seen, asked, stoodFor };
}

test('the lighter version stands first, then its own; opened again, its own stands at once', async () => {
  const files = { own: { ms: 60 }, light: { ms: 10 } };
  const { seen, stoodFor } = await stand('a', files, 250); assert.deepEqual(seen, ['nothing', 'light', 'own']); assert.deepEqual(stoodFor, ['lod0'], 'the second one takes the place of the first: the new look may not leave it out');
  assert.deepEqual(await stand('a', files, 80, other('a')), { seen: ['nothing', 'own'], asked: [], stoodFor: [] }, 'and no lighter one is asked for');
});
test('its own file fails: the lighter version stays, no box in its place', async () => {
  assert.deepEqual((await stand('b', { own: { ms: 40, fails: true }, light: { ms: 10 } }, 200)).seen, ['nothing', 'light']);
});
test('the lighter one fails: its own comes; both fail: the box stands', async () => {
  assert.deepEqual((await stand('c', { own: { ms: 40 }, light: { ms: 10, fails: true } }, 200)).seen, ['nothing', 'own']);
  assert.equal((await stand('d', { own: { ms: 40, fails: true }, light: { ms: 10, fails: true } }, 200)).seen.at(-1), 'box');
});
