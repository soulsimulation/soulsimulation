// Where the creator's camera goes to see a new thing, in a drawn yard with a shed: the page's own camera and rays.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import type { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { createWorldOrbitControls } from '../camera/WorldNavigation.ts';
import { cameraGround } from '../camera/WorldCameraGround.ts';
import { WorldRtsCamera } from '../camera/WorldRtsCamera.ts';
import type { LandingWorld } from '../camera/landing.ts';
import type { V3 } from '../camera/place-shot.ts';
import { freshView, type Box } from './fresh-view.ts';

const HALF = Math.tan(Math.PI / 8);
/** x, y (its foot), z, width, height, depth. */
type Block = [number, number, number, number, number, number];
const block = ([x, y, z, w, h, d]: Block) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshBasicMaterial()); m.position.set(x, y + h / 2, z); return m; };
/** Four walls and a roof round (x, z), its door side open toward +z. */
const shed = (x: number, z: number, w = 6, d = 5, h = 2.8): Block[] => [[x, 0, z - d / 2, w, h, 0.1], [x - w / 2, 0, z, 0.1, h, d], [x + w / 2, 0, z, 0.1, h, d], [x - w / 3, 0, z + d / 2, w / 3, h, 0.1], [x + w / 3, 0, z + d / 2, w / 3, h, 0.1], [x, h, z, w + 0.6, 0.15, d + 0.6]];
const duck: Block = [0, 0, 0, 1.6, 1.8, 1.6], boxOf = ([x, y, z, w, h, d]: Block): Box => ({ min: [x - w / 2, y, z - d / 2], max: [x + w / 2, y + h, z + d / 2] });
function yard(blocks: Block[]): { all: THREE.Group; world: LandingWorld } {
  const all = new THREE.Group(); all.add(new THREE.Mesh(new THREE.PlaneGeometry(400, 400).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial()), ...blocks.map(block)); all.updateMatrixWorld(true);
  const ray = new THREE.Raycaster();
  return { all, world: { bodies: [], ground: () => 0, solid: (f, u, far) => { ray.set(new THREE.Vector3(...f), new THREE.Vector3(...u)); ray.far = far; return ray.intersectObject(all, true)[0]?.distance ?? null; } } };
}
/** By the blocks' measures, not by rays: the eye is in or under none, and no block but the thing's own is on the way to it. */
function free(blocks: Block[], thing: Block, eye: V3) {
  const at = new THREE.Vector3(...eye), to = new THREE.Vector3(thing[0], thing[1] + thing[4] / 2, thing[2]), ray = new THREE.Ray(at, to.clone().sub(at).normalize()), met = new THREE.Vector3();
  for (const b of blocks) {
    if (b === thing) continue;
    const { min, max } = boxOf(b), box = new THREE.Box3(new THREE.Vector3(...min), new THREE.Vector3(...max));
    assert.ok(!(eye[0] > min[0] && eye[0] < max[0] && eye[2] > min[2] && eye[2] < max[2] && eye[1] < max[1]), `the eye ${eye} is in or under ${b}`);
    assert.ok(!ray.intersectBox(box, met) || met.distanceTo(at) > to.distanceTo(at), `${b} stands before the thing from ${eye}`);
  }
}

test('from every side the creator may look, beside a shed: in no house, behind no wall, the thing in the middle', () => {
  const blocks = [duck, ...shed(0, 8), ...shed(-9, 0)], { world } = yard(blocks);
  for (let i = 0; i < 12; i++) for (const [up, off] of [[1.7, 8], [12, 16], [60, 40]] as const) {
    const a = i * Math.PI / 6, eye: V3 = [Math.sin(a) * off, up, Math.cos(a) * off], v = freshView(world, boxOf(duck), eye, HALF, 16 / 9);
    assert.ok(v, `none from ${eye}`); free(blocks, duck, v.eye);
    const d = Math.hypot(v.eye[0], v.eye[1] - 0.9, v.eye[2]), look = [Math.sin(v.yaw) * Math.cos(v.pitch), Math.sin(v.pitch), -Math.cos(v.yaw) * Math.cos(v.pitch)];
    assert.ok(Math.hypot(v.eye[0] + look[0]! * d, v.eye[1] + look[1]! * d - 0.9, v.eye[2] + look[2]! * d) < 0.01, 'it looks at the thing');
    assert.ok(d >= 5.9 && d < 13, `${d} m off`);
  }
});

test('on open ground the creator keeps their own side; a large thing is seen from farther, an upright phone too', () => {
  const { world } = yard([duck]), v = freshView(world, boxOf(duck), [0, 30, 40], HALF, 16 / 9)!;
  assert.ok(Math.abs(v.eye[0]) < 0.01 && v.eye[2] > 0);
  const far = (b: Block, aspect: number) => { const at = freshView(yard([b]).world, boxOf(b), [0, 30, 40], HALF, aspect)!.eye; return Math.hypot(at[0] - b[0], at[2] - b[2]); };
  assert.ok(far([0, 0, 0, 10, 7, 9], 16 / 9) > 2 * far(duck, 16 / 9)); assert.ok(far(duck, 0.46) > 1.5 * far(duck, 16 / 9));
});

test('a thing in a closed house, or walled in, has no free view', () => {
  const inside: Block = [0, 0, 8, 1, 1, 1];
  assert.equal(freshView(yard([inside, ...shed(0, 8), [0, 0, 10.5, 2, 2.8, 0.1]]).world, boxOf(inside), [0, 8, 20], HALF, 16 / 9), null);
  assert.equal(freshView(yard([duck, [0, 5, 0, 60, 0.2, 60]]).world, boxOf(duck), [0, 8, 20], HALF, 16 / 9), null, 'a hall over all of it');
});

test("a search that has used up the page's time ends there: the rest is never asked in one frame", () => {
  const { world } = yard([duck, [0, 5, 0, 60, 0.2, 60]]), asks = (cut?: number) => { let n = 0; assert.equal(freshView({ ...world, cut, solid: (f, u, far) => { n++; return world.solid(f, u, far); } }, boxOf(duck), [0, 8, 20], HALF, 16 / 9), null); return n; };
  const all = asks(), some = asks(20); assert.ok(all > 60 && some > 20 && some < 45, `${some} of ${all} rays`);
});

type Mode = { now: 'manual' | 'follow' | 'broadcast' };
function camera(all: THREE.Object3D, mode: Mode) {
  const doc = Object.assign(new EventTarget(), { defaultView: new EventTarget(), activeElement: null, hidden: false, querySelector: () => null });
  const canvas: any = Object.assign(new EventTarget(), { ownerDocument: doc, style: {}, dataset: {}, clientWidth: 1600, clientHeight: 900, getRootNode: () => doc, focus() {}, blur() {}, setPointerCapture() {}, releasePointerCapture() {}, hasPointerCapture: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1600, height: 900 }) });
  cameraGround.bindGround(() => 0, () => 0); const cam = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 2400); cam.position.set(30, 20, 60); cam.lookAt(30, 0, 30); cam.updateMatrixWorld();
  const controls: OrbitControls = createWorldOrbitControls(cam, canvas, new THREE.Vector3(30, 0, 30), { mode: 'manual', navigation: 'orbit', lifecycle: '' }), root = new THREE.Scene(); root.add(all); let took = 0, back = 0;
  const rts = new WorldRtsCamera(canvas, cam, { controls: () => controls, mode: () => mode.now, takeOver() { took++; mode.now = 'manual'; }, resume() { back++; mode.now = 'broadcast'; }, scene: () => root, pickRoots: () => [all], extent: () => [-200, -200, 200, 200] });
  return { rts, cam, controls, took: () => took, back: () => back, frames: (n: number) => { while (n--) { rts.update(1 / 60); if (mode.now === 'manual') controls.update(); rts.afterControls(); cam.updateMatrixWorld(); } }, end: () => { rts.dispose(); controls.dispose(); cameraGround.bindGround(undefined); } };
}
const see = (c: ReturnType<typeof camera>, b: Block, how = {}) => c.rts.flyToFound(new THREE.Vector3(b[0], b[1] + b[4] / 2, b[2]), (w, eye) => freshView(w, boxOf(b), eye, HALF, 16 / 9), how);

test("the creator's own camera flies there and ends with the thing in the middle", () => {
  const blocks = [duck, ...shed(4, 6)], c = camera(yard(blocks).all, { now: 'manual' }); try {
    c.frames(2); assert.equal(see(c, duck), true); c.frames(400); assert.equal(c.took(), 1);
    free(blocks, duck, c.cam.position.toArray()); const p = new THREE.Vector3(0, 0.9, 0).project(c.cam); assert.ok(Math.abs(p.x) < 0.02 && Math.abs(p.y) < 0.02 && p.z < 1, `${p.toArray()}`);
  } finally { c.end(); }
});
test('who follows a Soul stays there, also who goes there while the view is looked for', () => {
  const f = camera(yard([duck]).all, { now: 'follow' }), here = f.cam.position.clone(); try { assert.equal(see(f, duck), false); f.frames(200); assert.equal(f.took(), 0); assert.equal(f.cam.position.distanceTo(here), 0); } finally { f.end(); }
  const mode: Mode = { now: 'manual' }, c = camera(yard([duck]).all, mode); try { c.frames(2); see(c, duck); mode.now = 'follow'; c.frames(3); const was = c.cam.position.clone(); mode.now = 'manual'; c.frames(200); assert.equal(c.took(), 0); assert.ok(c.cam.position.distanceTo(was) < 1e-6); } finally { c.end(); }
});
test('who has just moved the view keeps it for a while, and who has the thing in view already', () => {
  const c = camera(yard([duck]).all, { now: 'manual' }); try {
    c.frames(5); assert.equal(see(c, duck, { seen: true }), false); c.cam.position.x += 1; c.controls.target.x += 1; c.frames(60); assert.equal(see(c, duck), false); c.frames(9 * 60 - 20); assert.equal(see(c, duck), false); c.frames(80); assert.equal(see(c, duck), true); c.frames(200); assert.equal(c.took(), 1);
  } finally { c.end(); }
});
test('Broadcast shows it for six seconds and goes on by itself; a viewer who takes the camera meanwhile keeps it', () => {
  const mode: Mode = { now: 'broadcast' }, c = camera(yard([duck]).all, mode); try {
    c.frames(2); let hold = true; assert.equal(see(c, duck, { hold: () => hold }), true); c.frames(300); assert.equal(c.took(), 1); const p = new THREE.Vector3(0, 0.9, 0).project(c.cam); assert.ok(Math.abs(p.x) < 0.02 && Math.abs(p.y) < 0.02, 'in the middle');
    c.frames(600); assert.equal(c.back(), 0, 'God Mode lies over the picture'); hold = false; c.frames(5.8 * 60); assert.equal(c.back(), 0); c.frames(20); assert.equal(c.back(), 1); assert.equal(mode.now, 'broadcast');
    see(c, duck); c.frames(300); assert.equal(c.took(), 2); c.cam.position.x += 1; c.controls.target.x += 1; c.frames(900); assert.equal(c.back(), 1, 'moved by hand'); assert.equal(mode.now, 'manual');
    mode.now = 'broadcast'; c.frames(5); see(c, duck); c.frames(300); assert.equal(c.took(), 3); c.rts.release(); c.frames(900); assert.equal(c.back(), 1, 'Free chosen in the menu');
  } finally { c.end(); }
});
test('no free view: the camera stays', () => {
  const c = camera(yard([duck, [0, 5, 0, 60, 0.2, 60]]).all, { now: 'manual' }); try { c.frames(2); const was = c.cam.position.clone(); see(c, duck); c.frames(300); assert.equal(c.took(), 0); assert.ok(c.cam.position.distanceTo(was) < 1e-6); } finally { c.end(); }
});
