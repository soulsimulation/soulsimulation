// #10759: the opening card also waits for the models of what a creator placed since the world began, and never for long.
import test, { mock } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { arrivalMark } from '../start/arrival-marks.ts';
import type { MeshCtx } from './registry.ts';
import { arrivalGate, assetShown, covered, deferLoad, dropLate, eagerShas, EAGER_BYTES, isEager, planEager, planLate } from './lazy-assets.ts';

const sha = (c: string) => c.repeat(64), EYE = [0, 20, 60], AT = [0, 0, 0];
const thing = (asset: string, at: [number, number, number], size = 6) => ({ def: { ref: `${asset[0]}@1`, make: { kind: 'mesh', asset }, size: { box: [size, size, size] } } as unknown as StoredDef, at, scale: 1 });
const late = (...things: ReturnType<typeof thing>[]) => planLate(things, EYE, AT, 16 / 9);
/** A page at its start, the clock in the test's hand; the world's first scene has `models` of its own. */
function page(t: { after(fn: () => void): void }, models: [string, number][] = []) {
  let now = 1000; const real = performance.now; performance.now = () => now; mock.timers.enable({ apis: ['setTimeout'] });
  t.after(() => { planEager({ entities: [] }, () => undefined, () => null); performance.now = real; mock.timers.reset(); });
  planEager({ entities: models.map(([asset]) => ({ id: asset, def: asset }) as unknown as Entity), assetBytes: Object.fromEntries(models) }, (ref) => thing(ref, [0, 0, 0]).def, () => [0, 0], [0, 0], [0, 60]);
  return { wait: (ms: number) => { now += ms; mock.timers.tick(ms); } };
}

test('a world of nothing but later things: the card waits until the models of the first view stand', (t) => {
  page(t); assert.equal(arrivalGate.pending(), false, 'nothing planned from the first scene');
  let told = 0; t.after(arrivalGate.subscribe(() => told++));
  late(thing(sha('a'), [0, 0, 0]), thing(sha('b'), [5, 0, 5]), thing(sha('c'), [0, 0, 200]), thing(sha('d'), [3, 0, 0], 0.3));
  assert.deepEqual(eagerShas(), [sha('b'), sha('a')], 'the largest first; none from behind the camera, no small one');
  assert.ok(isEager(sha('a')) && !isEager(sha('c'))); assert.equal(arrivalGate.pending(), true); assert.ok(told > 0);
  assetShown(sha('a')); assert.equal(arrivalGate.pending(), true); assetShown(sha('b')); assert.equal(arrivalGate.pending(), false);
});
test('things drawn before they are planned: their models load now, as the card waits for them', async (t) => {
  page(t); const asked: string[] = [], holder = new THREE.Group();
  for (const asset of [sha('a'), sha('a'), sha('c')]) holder.add(deferLoad(asset, () => { asked.push(asset[0]); assetShown(asset); }, () => new THREE.Object3D(), holder));
  late(thing(sha('a'), [0, 0, 0]), thing(sha('c'), [0, 0, 200])); await new Promise((done) => setImmediate(done));
  assert.deepEqual(asked, ['a', 'a'], 'both things with the planned model; not the one behind the camera'); assert.equal(arrivalGate.pending(), false);
});
test('a model that something stands with already is not waited for', (t) => {
  page(t); assetShown(sha('a')); late(thing(sha('a'), [0, 0, 0])); assert.equal(arrivalGate.pending(), false, 'nobody would tell the card');
  late(thing(sha('b'), [0, 0, 0])); assert.equal(arrivalGate.pending(), true);
});
test('of two things with one model, one stands and the other has put it off: the other gets it now', async (t) => {
  page(t); let asked = 0; const holder = new THREE.Group(); assetShown(sha('a'));
  holder.add(deferLoad(sha('a'), () => { asked++; }, () => new THREE.Object3D(), holder)); late(thing(sha('a'), [0, 0, 0]));
  await new Promise((done) => setImmediate(done)); assert.equal(asked, 1); assert.equal(arrivalGate.pending(), true); assetShown(sha('a')); assert.equal(arrivalGate.pending(), false);
});
test('2 s after all else is ready the card goes, however slow the line', (t) => {
  const clock = page(t); late(thing(sha('a'), [0, 0, 0])); clock.wait(9000); assert.equal(arrivalGate.pending(), true, 'the rest of the page is not ready yet');
  arrivalGate.ready(); clock.wait(1800); arrivalGate.ready(); assert.equal(arrivalGate.pending(), true);
  let told = 0; t.after(arrivalGate.subscribe(() => told++)); clock.wait(200); assert.equal(arrivalGate.pending(), false); assert.ok(told > 0, 'and the card is told');
  late(thing(sha('b'), [0, 0, 0])); assert.equal(arrivalGate.pending(), false, 'what comes after that holds nothing');
});
test('a world whose own models fill the plan opens as before', (t) => {
  page(t, [[sha('e'), EAGER_BYTES]]); const before = eagerShas(); late(thing(sha('a'), [0, 0, 0]));
  assert.deepEqual(eagerShas(), before); assetShown(sha('e')); assert.equal(arrivalGate.pending(), false);
});
test('the last planned model stands only after that time, a later one never comes: the card is told then', (t) => {
  const clock = page(t, [[sha('e'), 1000]]); late(thing(sha('a'), [0, 0, 0])); arrivalGate.ready(); clock.wait(2000); assert.equal(arrivalGate.pending(), true, 'a planned one is missing');
  let told = 0; t.after(arrivalGate.subscribe(() => told++)); assetShown(sha('e')); assert.equal(arrivalGate.pending(), false); assert.ok(told > 0, 'nothing else would take the card away in a page where nothing moves');
});
test('a thing that is taken away behind the card gives its place back; one that another thing still needs keeps it', (t) => {
  page(t); const [a, b, c] = ['a', 'b', 'c'].map((x) => thing(sha(x), [0, 0, 0])); late(a, b); assetShown(sha('b'));
  dropLate(() => [a.def]); assert.deepEqual(eagerShas(), [sha('a')], 'also one whose file has answered already'); assert.equal(arrivalGate.pending(), true);
  dropLate(() => [{ ...c.def, make: { kind: 'mesh', asset: sha('c'), lod1: sha('a') } } as unknown as StoredDef]); assert.deepEqual(eagerShas(), [sha('a')], 'the lighter version of another');
  let told = 0; t.after(arrivalGate.subscribe(() => told++)); dropLate(() => []); assert.deepEqual(eagerShas(), []); assert.equal(arrivalGate.pending(), false); assert.ok(told > 0, 'and the card is told');
});
/** A thing with a model of its own, as the layer draws one; its file comes, or is refused, when the test says so. */
async function drawn(asset: string) {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/w/');
  const { setAssetLoader } = await import('./gltf-assets.ts'), { meshFor } = await import('./registry.ts'); await import('./mesh.mesh.ts');
  let come!: () => void, refuse!: (why: Error) => void; const file = new Promise((ok, no) => { come = () => ok({ scene: new THREE.Group(), animations: [] }); refuse = no; });
  const back = setAssetLoader({ loadAsync: () => file, manager: { abortController: new AbortController(), itemStart() {}, itemEnd() {}, itemError() {} } } as never);
  const ctx = { def: { name: 'camp-tent', make: { kind: 'mesh', asset }, size: { box: [6, 6, 6] }, components: {} }, entity: { id: `e_${asset[0]}` }, model: {}, materials: { get: () => new THREE.MeshBasicMaterial() } } as unknown as MeshCtx;
  const world = new THREE.Group(), holder = meshFor(ctx.def)!.build!(ctx) as THREE.Object3D; world.add(holder);
  return { holder, come, refuse, back, settled: async () => { for (let k = 0; k < 20; k++) await new Promise((done) => setImmediate(done)); } };
}
for (const [end, c] of [['is not there (404)', '7'], ['comes after all', '8']] as const) test(`a thing that is taken away before its file has answered: the card goes when the file ${end}`, async (t) => {
  page(t); late(thing(sha(c), [0, 0, 0])); const d = await drawn(sha(c)); t.after(d.back); await d.settled(); assert.equal(arrivalGate.pending(), true, 'it waits for the thing');
  d.holder.removeFromParent(); await d.settled(); if (c === '7') d.refuse(new Error('404')); else d.come(); await d.settled();
  assert.equal(arrivalGate.pending(), false, 'nobody else would tell the card');
});
test('taken away behind the card, then another of the same model comes with a later change: its load starts at once, as the first one\'s did', (t) => {
  page(t); const a = sha('a'); late(thing(a, [0, 0, 0])); assetShown(a); dropLate(() => []); late(thing(a, [1, 0, 0]));
  assert.equal(isEager(a), true); assert.equal(arrivalGate.pending(), true, 'and the card waits for it');
});
for (const [end, c] of [['is not there', '9'], ['has come', '6']] as const) test(`the same, when the first one's file ${end} only after it had gone`, async (t) => {
  page(t); late(thing(sha(c), [0, 0, 0])); const d = await drawn(sha(c)); t.after(d.back); await d.settled();
  d.holder.removeFromParent(); dropLate(() => []); await d.settled(); if (c === '9') d.refuse(new Error('404')); else d.come(); await d.settled();
  late(thing(sha(c), [1, 0, 0])); assert.equal(isEager(sha(c)), true);
});
test('a card that has gone never comes back', async (t) => {
  page(t); assert.equal(covered(), true); arrivalMark('card-done'); await Promise.resolve(); assert.equal(covered(), false); late(thing(sha('a'), [0, 0, 0])); assert.equal(arrivalGate.pending(), false); assert.deepEqual(eagerShas(), []);
});
