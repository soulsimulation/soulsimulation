import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { anyBody } from '../../humanoid/compose.ts';
import { humanoidMaterial } from '../../humanoid/material.ts';
import { arrivalMark } from '../../arrival-marks.ts';
import { comesSoon } from '../newly-come.ts';
import type { FirstPicture } from './first-picture.ts';
import { LookNext } from './runtime.ts';
import { canvas, world } from '../../../test/counting-canvas.ts';

// #11800: a Soul that takes its marker's place just after the page's cover. One page a row, and all of them before the mark that ends the arrival of this file's page.
let now = 1000; const nap = () => new Promise((r) => { setImmediate(r); });
const light = (sun: THREE.DirectionalLight) => ({ sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} }) as never;
const lookAt = (renderer: THREE.WebGLRenderer, scene: THREE.Scene, tier: 'full' | 'phone' = 'full') => new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: {} } });
/** `frame` draws one picture as the page does. `never`: no program is ever ready. */
async function page(never = false) {
  const { seen, renderer } = canvas(), { scene, camera } = world(), sun = scene.children.find((o) => (o as THREE.DirectionalLight).isLight) as THREE.DirectionalLight, { shadowMap } = renderer; seen.ready = true; Object.assign(shadowMap, { enabled: true, autoUpdate: false });
  const many = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 2); many.castShadow = many.receiveShadow = true; scene.add(many); // as in every world: copies and single things by turns, so three asks anew which program a shadow needs
  for (let i = 0; i < 3; i++) { shadowMap.needsUpdate = true; renderer.render(scene, camera); }
  const look = lookAt(renderer, scene), first = (look as unknown as { first: FirstPicture }).first; comesSoon.ready = null; for (let i = 0; i < 99 && !comesSoon.ready; i++) await nap(); const ready = comesSoon.ready!; assert.ok(ready, 'its code has come');
  const frame = async (ms = 16) => { now += ms; look.frame({ camera, light: light(sun), daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); if (!look.rest()) { first.drawing(scene); renderer.render(scene, camera); look.collect(); } await nap(); };
  assert.ok(first.start()); assert.equal(ready(anyBody()), null, 'behind the cover nobody waits'); const from = now; if (never) { seen.ready = false; const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); o.castShadow = o.receiveShadow = true; scene.add(o); } while (look.waiting && now - from < 60_000) { await frame(never ? 250 : 60); ready(anyBody()); } const covered = now - from; if (!never) assert.ok(covered < 1200, `${covered}`);
  let there = false; void ready(anyBody())!.then(() => { there = true; }); return { seen, renderer, scene, look, frame, covered, there: () => there };
}
const body = () => { const g = new THREE.BufferGeometry(); for (const [k, a] of Object.entries(anyBody().geometry.attributes)) g.setAttribute(k, (a as THREE.BufferAttribute).clone()); const o = new THREE.SkinnedMesh(g, humanoidMaterial(new Float32Array(54), 1)), bone = new THREE.Bone(); o.add(bone); o.bind(new THREE.Skeleton([bone])); o.castShadow = o.receiveShadow = true; o.frustumCulled = false; o.userData.bodyModel = 'humanoid2-0'; return o; };
const pages = (async () => { const own = performance.now; performance.now = () => now; const both = [await page(), await page()] as const, stuck = await page(true); arrivalMark('card-done'); await nap(); return { both, stuck, back: () => { performance.now = own; } }; })();

void test('a Soul keeps its marker until its body can be drawn without a wait, in colour and in the shadows, and nothing more is on the card then', async () => {
  const { seen, renderer, scene, look, frame, there } = (await pages).both[0], { memory } = renderer.info, was = { ...memory }, { held, linked } = seen; seen.ready = false;
  for (let i = 0; i < 12; i++) await frame(); assert.ok(seen.linked >= linked + 2, 'its programs are asked for, those of its shadow too'); assert.deepEqual([there(), seen.held], [false, held], 'nobody waits');
  seen.ready = true; for (let i = 0; i < 12 && !there(); i++) await frame(); assert.equal(there(), true); assert.deepEqual({ ...memory }, was, 'pictures and shapes as before'); assert.ok(!scene.children.some((o) => o.userData.toCome));
  seen.ready = false; const asked = seen.linked; scene.add(body()); renderer.shadowMap.needsUpdate = true; await frame(); assert.deepEqual([seen.linked, seen.held], [asked, held], 'the body itself: no program more, no wait'); look.dispose();
});

void test('where its programs do not come the body is put there after a short time all the same, and the page waits for them, as without all this', async () => {
  const { seen, scene, look, frame, there } = (await pages).both[1], { held } = seen; seen.ready = false; for (let i = 0; i < 22; i++) await frame(100); assert.deepEqual([there(), seen.held], [false, held]); for (let i = 0; i < 4; i++) await frame(100); assert.equal(there(), true, 'after 2.5 s');
  scene.add(body()); await frame(); assert.ok(seen.held > held); look.dispose();
});

void test('the cover goes after 15 seconds at the latest, also when no program is ever ready and bodies ask all the while; and who asks then has an answer', async () => {
  const { look, frame, covered, there } = (await pages).stuck; assert.ok(covered > 1200 && covered <= 16_000, `${covered} ms`); assert.equal(look.waiting, false); for (let i = 0; i < 40 && !there(); i++) await frame(100); assert.equal(there(), true); look.dispose();
});

void test('nobody waits on a phone, where the browser cannot tell whether a program is there, and on a page that made no first picture', async (t) => {
  (await pages).back(); comesSoon.ready = null;
  for (const [tier, tells] of [['phone', true], ['full', false], ['full', true]] as const) { const { renderer } = canvas(); if (!tells) t.mock.method(renderer.extensions, 'has', () => false); const look = lookAt(renderer, new THREE.Scene(), tier); for (let i = 0; i < 9; i++) await nap(); assert.equal(comesSoon.ready, null, `${tier} ${tells}`); look.dispose(); }
});
