// #10571: a floating body takes the place of the sphere that stood in for it softly, once somebody has seen the sphere.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { FloaterView } from '../../../mars/viewer/app/engine-view/floaters.ts';
import { WorldSoulAvatars, soulAvatars } from '../src/SoulAvatars.ts';

const R = 0.35, BODY = { family: 'floater', model: 'verdelis', radius: R } as const;
/** A view whose body arrives when the test says so, on a clock of the test's own. */
function page(t: { after(fn: () => void): void }, change?: () => number) {
  const parent = new THREE.Group(), own = performance.now; let ms = 1000; performance.now = () => ms;
  const waits: ((g: unknown) => void)[] = [], there = (g: unknown) => { for (const r of waits.splice(0)) r(g); };
  const view = new FloaterView(parent, { baseUrl: '/', loader: { loadAsync: () => new Promise((r) => { waits.push(r); }) } as never, change });
  t.after(() => { view.dispose(); performance.now = own; });
  view.add('m', BODY);
  const meshes = () => { const all: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>[] = []; view.root.traverse((o) => { if ((o as THREE.Mesh).isMesh) all.push(o as never); }); return all; };
  return { view, parent, meshes, ball: () => meshes().find((m) => m.userData.bodyModel === 'stand-in'), body: () => meshes().find((m) => m.name === 'head'),
    /** One picture, `later` ms after the last; three calls onBeforeRender of what it draws. */
    picture(later = 16) { ms += later; view.update({ m: { p: [0, 0, 0], yaw: 0, activity: 'idle' } } as never, 0); if (view.object('m')?.visible) for (const m of meshes()) m.onBeforeRender(null as never, null as never, null as never, null as never, null as never, null as never); },
    async arrives() { const scene = new THREE.Group(), head = new THREE.Mesh(new THREE.BoxGeometry(1, 2, 1.4), new THREE.MeshStandardMaterial()); head.name = 'head'; scene.add(head); there({ scene }); await view.ready(); } };
}
/** How far the body's farthest corner lies from the sphere's middle, in the sphere's radii. */
const reach = (p: ReturnType<typeof page>) => { p.view.root.updateMatrixWorld(true); const middle = p.view.object('m')!.getWorldPosition(new THREE.Vector3()), at = p.body()!.geometry.attributes.position; let far = 0; for (let i = 0; i < at.count; i++) far = Math.max(far, new THREE.Vector3().fromBufferAttribute(at as THREE.BufferAttribute, i).applyMatrix4(p.body()!.matrixWorld).distanceTo(middle)); return far / R; };

test('sphere and body are both there for the change, then the body alone at its own size', async (t) => {
  const p = page(t, () => 0.4); for (let i = 0; i < 5; i++) p.picture(); assert.ok(p.ball()); assert.equal(p.body(), undefined);
  await p.arrives(); assert.equal(p.ball()!.material.opacity, 1); assert.ok(reach(p) <= 1.0001, 'it begins wholly inside the sphere, so nothing of it stands there at once');
  let was = 1, size = reach(p), both = 0; for (let i = 0; p.ball(); i++) { assert.ok(i < 40, 'it ends'); p.picture(); if (!p.ball()) break; both++; const { opacity } = p.ball()!.material; assert.ok(p.body()); assert.ok(opacity <= was && was - opacity < 0.1, `no step: ${was} to ${opacity}`); assert.ok(reach(p) >= size); was = opacity; size = reach(p); }
  assert.ok(both >= 23 && both <= 25, `0.4 s of pictures 16 ms apart: ${both}`); assert.equal(p.meshes().length, 1, 'nothing more is drawn afterwards'); assert.ok(Math.abs(reach(p) - Math.hypot(1, 2, 1.4) / 2) < 1e-6, 'its own size');
});

test('a long picture does not swallow the change', async (t) => {
  const p = page(t, () => 0.4); p.picture(); await p.arrives(); p.picture(900); assert.ok(p.ball()!.material.opacity > 0.9); p.picture(900); assert.ok(p.ball());
});

test('no sphere where nobody saw one, where the page waited for the body, with no change asked for, and without the option', async (t) => {
  const unseen = page(t, () => 0.4); await unseen.arrives(); assert.equal(unseen.ball(), undefined); assert.ok(unseen.body());
  const awaited = page(t, () => 0.4); awaited.picture(); const ready = awaited.view.readyInitial(['m']); await awaited.arrives(); await ready; assert.equal(awaited.ball(), undefined);
  const anew = page(t, () => 0.4); anew.picture(); const both = anew.view.readyInitial(['m']); anew.view.add('m', { ...BODY, model: 'mycos' }); anew.picture(); await anew.arrives(); await both; assert.equal(anew.ball(), undefined, 'made anew while the page waits');
  for (const change of [() => 0, undefined]) { const p = page(t, change); p.picture(); await p.arrives(); assert.equal(p.ball(), undefined); assert.ok(Math.abs(reach(p) - Math.hypot(1, 2, 1.4) / 2) < 1e-6); }
});

test('leaving during the change leaves nothing behind; the next one starts with a whole sphere', async (t) => {
  const p = page(t, () => 0.4); p.picture(); await p.arrives(); for (let i = 0; i < 10; i++) p.picture(); const ball = p.ball()!; let freed = 0; ball.geometry.addEventListener('dispose', () => freed++);
  p.view.sync(new Map()); assert.equal(p.view.root.children.length, 0); assert.equal(freed, 1); p.picture();
  p.view.add('m', { ...BODY, model: 'mycos' }); assert.equal(p.ball()!.material, ball.material, 'its material is used again'); assert.equal(p.ball()!.material.opacity, 1);
});

test('a body out of the picture during the change is whole when it is back', async (t) => {
  const p = page(t, () => 0.4); p.picture(); await p.arrives(); p.picture(); p.view.update({}, 0); assert.equal(p.ball(), undefined); assert.equal(p.view.object('m')!.visible, false); p.picture(); assert.ok(Math.abs(reach(p) - Math.hypot(1, 2, 1.4) / 2) < 1e-6);
});

test('no portrait is taken while the body grows out of the sphere: the one before stays, the next is of the body alone', async (t) => {
  const p = page(t, () => 0.4), g = globalThis as { document?: unknown }, had = g.document; t.after(() => { g.document = had; soulAvatars.images.delete('soul'); soulAvatars.sources.delete('soul'); });
  g.document = { createElement: () => ({ getContext: () => ({ createImageData: () => ({ data: new Uint8ClampedArray(96 * 96 * 4) }), putImageData() {} }), toDataURL: () => 'data:image/png;base64,' }) };
  const taken: number[] = [], renderer = { autoClear: false, getRenderTarget: () => null, getViewport: (v: unknown) => v, getScissor: (v: unknown) => v, getScissorTest: () => false, setRenderTarget() {}, setViewport() {}, setScissor() {}, setScissorTest() {},
    render(scene: THREE.Scene) { let n = 0; scene.traverse((o) => { if ((o as THREE.Mesh).isMesh) n++; }); taken.push(n); }, readRenderTargetPixelsAsync: async () => {} };
  const avatars = new WorldSoulAvatars(renderer as never), look = () => avatars.capture('soul', 'k', p.view.object('m')!, true, performance.now()), of = () => soulAvatars.sources.get('soul')?.model;
  p.picture(); await look(); assert.deepEqual([taken, of()], [[1], 'stand-in']);
  await p.arrives(); await look(); for (let i = 0; i < 20; i++) { p.picture(); await look(); }
  assert.ok(p.ball(), 'still changing'); assert.deepEqual([taken, of()], [[1], 'stand-in'], 'nothing drawn, and nothing called the body\'s');
  while (p.ball()) p.picture(); p.picture(); await look(); assert.deepEqual([taken, of()], [[1, 1], 'verdelis']);
});
