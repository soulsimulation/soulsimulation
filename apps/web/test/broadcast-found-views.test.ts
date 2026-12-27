import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { WorldBroadcast, openGroundScene, type StageLoader } from '../src/WorldBroadcast.ts';
import * as views from '../src/camera/broadcast-views.ts';
import { SpaceWorkerState } from '../src/camera/space-map/space-map.worker.ts';
import { SpaceMap } from '../src/camera/space-map/space-map.ts';
import { WorldRenderedVisibility } from '../src/WorldRenderedVisibility.ts';
import { loaded } from './broadcast-stage-fake.ts';
(globalThis as { location?: unknown }).location = { search: '?director=today', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/?director=today' }; // (#10948: the views are looked for alike whoever directs; these pages have no facts for the other one)

// #10665: the automatic camera looks for its found views a few ms a frame. The views are those a search in one go finds,
// and a search the world changes under begins again.
type Box = [x: number, z: number, wide: number, high: number];
const houses: Box[] = [[0, 0, 9, 6], [3, 14, 8, 5], [60, 40, 10, 8], [66, 52, 7, 4], [-70, 30, 9, 7], [-60, 36, 9, 5], [-64, 44, 6, 3]];
const obstacles = (boxes: Box[]) => ({ obstacles: boxes.map(([x, z, w, h], i) => ({ id: 'h' + i, obb: { c: [x, z], half: [w / 2, w / 2], yaw: 0 }, y0: 0, y1: h })) }) as never;

/** What is drawn: the houses (instanced), a finely divided ground that has to be cut into cells, and small things about. */
function drawn(boxes: Box[]) {
  const root = new THREE.Group(), mat = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });
  const walls = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), mat, boxes.length), q = new THREE.Quaternion();
  boxes.forEach(([x, z, w, h], i) => walls.setMatrixAt(i, new THREE.Matrix4().compose(new THREE.Vector3(x, h / 2, z), q, new THREE.Vector3(w, h, w))));
  walls.geometry.computeBoundingSphere(); walls.computeBoundingSphere();
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(400, 400, 150, 150).rotateX(-Math.PI / 2), mat); ground.geometry.computeBoundingSphere();
  root.add(walls, ground);
  for (let i = 0; i < 40; i++) { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 24, 16), mat); m.geometry.computeBoundingSphere(); m.position.set((i * 37) % 150 - 75, 1, (i * 53) % 120 - 40); root.add(m); }
  root.updateMatrixWorld(true); return root;
}
const ids = ['a', 'b', 'c', 'd', 'e', 'f'], records = Object.fromEntries(ids.map(id => [id, { id, kind: 'human' }])) as never;
const frame = Object.fromEntries(ids.map((id, i) => [id, { p: [i < 3 ? i * 3 : 62 + i * 2, 0, i < 3 ? 20 : 30 + i], yaw: 0 }])) as never;
type Inside = { found: { merged: { views: unknown[]; landmarks: unknown[] } | null } | null; search: { done: number } | null; choice: { kind: string } | null };

async function world(lookMs: number | undefined, named: { id: string; label: string; p: [number, number, number]; target: [number, number, number]; radius: number }[] = [], seed?: number) {
  const worker = new SpaceWorkerState(), map = new SpaceMap(), stats = { lastMs: 0, updates: 0, changes: 0 };
  const build = (boxes: Box[]) => { map.apply(worker.receive({ t: 'scene', scene: obstacles(boxes) })!); stats.updates++; stats.changes++; };
  build(houses);
  class BroadcastStage { follow = { world: { space: { map, stats } } }; filming = false; leave() {} stories() { return []; } screened() {} screen() {} shot() { return null; } }
  const loader = { views: async () => views, load: async () => ({ BroadcastStage }), retryMs: 0, ...(lookMs === undefined ? {} : { lookMs }) } as unknown as StageLoader;
  const b = new WorldBroadcast(loader, seed), scene = openGroundScene([-200, -200, 200, 200]);
  b.hints = () => ({ soulEntity: () => null, daylight: .8, views: named }) as never;
  await loaded(); await loaded();
  let n = 0, later = 0; const root = drawn(houses), roots = [root];
  return { b: b as unknown as Inside, build, root, wait: (s: number) => { later += s; },
    step() { n++; return b.sample(frame, records, scene, 1000 + n, .016, 16 / 9, 50 + later + n / 60, .016, roots); } };
}
const told = (w: { b: Inside }) => JSON.stringify([w.b.found!.merged!.views, w.b.found!.merged!.landmarks]);
const hall = [{ id: 'god:x', label: 'The hall', p: [20, 9, 20] as [number, number, number], target: [0, 2, 0] as [number, number, number], radius: 8 }];
/** Frames until the next search has begun and is through. */
const again = (w: { b: Inside; step(): unknown }) => { let n = 0; do { w.step(); assert.ok(++n < 2000, 'it looks again'); } while (!w.b.search); do { w.step(); assert.ok(++n < 2000, 'the search comes to an end'); } while (w.b.search); return n; };
/** Into a search that goes in pieces, two views done: the second one, for without a named view the first goes in one go. */
const halfway = (w: { b: Inside; step(): unknown }) => { let n = 0; do { w.step(); assert.ok(++n < 2000, 'a search in pieces'); } while (!(w.b.search && w.b.search.done > 1)); };
/** Until the search under way is through. */
const ends = (w: { b: Inside; step(): unknown }) => { let n = 0; while (w.b.search) { w.step(); assert.ok(++n < 2000, 'the search comes to an end'); } };
/** Frames until the search is through. */
const through = (w: { b: Inside; step(): unknown }) => { let n = 0; do { w.step(); assert.ok(++n < 2000, 'the search comes to an end'); } while (!w.b.found); return n; };

test('#10665: found a piece a frame, the views are those found in one go, in the same order, to the last digit', async () => {
  for (const named of [[], hall]) {
    const whole = await world(Infinity, named), pieces = await world(0, named), usual = await world(undefined, named);
    assert.equal(through(whole), 1, 'in one go: in the frame that asks');
    // (a world without a named view has nothing to show until then: its first search goes in one go, so the camera begins when it did)
    const n = through(pieces); if (named.length) assert.ok(n > 8, 'no time to spare: a piece a frame'); else { assert.equal(n, 1, 'no picture later than before'); again(pieces); } through(usual);
    assert.ok(whole.b.found!.merged!.views.length >= (named.length ? 2 : 5), told(whole));
    assert.equal(told(pieces), told(whole)); assert.equal(told(usual), told(whole));
  }
});

test('#10665: a Broadcast built with a seed finds its views in the frame that asks', async () => { assert.equal(through(await world(undefined, [], 7)), 1); });

test('#10665: until they are found, the named views alone; after that the views found before', async () => {
  const w = await world(0, hall);
  assert.ok(w.step(), 'a view from the first frame on'); assert.equal(w.b.found, null);
  through(w); const before = told(w);
  let looking = 0; for (let i = 0; i < 90; i++) { assert.ok(w.step()); if (w.b.search) looking++; assert.equal(told(w), before); }
  assert.ok(looking > 3, 'a second later it looks again');
});

test('#10665: what is built while it looks is looked at: no view from inside it', async () => {
  const plain = await world(0); through(plain); const eye = (plain.b.found!.merged!.views[0] as { p: number[] }).p;
  const w = await world(0); halfway(w);   // its first view has passed
  const tower: Box = [eye[0], eye[2], 6, eye[1] + 3], more = [...houses, tower];
  w.root.clear(); w.root.add(...drawn(more).children); w.root.updateMatrixWorld(true); w.build(more);
  ends(w);
  const inside = (v: { p: number[] }) => Math.abs(v.p[0] - tower[0]) < 3 && Math.abs(v.p[2] - tower[1]) < 3 && v.p[1] < tower[3];
  assert.ok(!(w.b.found!.merged!.views as { p: number[] }[]).some(inside), told(w));
});

test('#10665: what is built late in a search, after its first second, is not filmed from inside either', async () => {
  const plain = await world(0); through(plain); const eyes = (plain.b.found!.merged!.views as { p: number[] }[]).map(v => v.p);
  const w = await world(0); halfway(w);
  w.wait(1.2); w.step(); assert.ok(w.b.search, 'still looking');
  const towers = eyes.map((e): Box => [e[0], e[2], 6, e[1] + 3]), more = [...houses, ...towers];
  w.root.clear(); w.root.add(...drawn(more).children); w.root.updateMatrixWorld(true); w.build(more); ends(w);
  const inside = (v: { p: number[] }) => towers.some(([x, z, , high]) => Math.abs(v.p[0] - x) < 3 && Math.abs(v.p[2] - z) < 3 && v.p[1] < high);
  // (all are built over: none may be left, not even a list of none)
  assert.ok(!(w.b.found!.merged?.views as { p: number[] }[] | undefined)?.some(inside));
});

test('#10665: back after a while without a picture, the world built over meanwhile: no view from before is offered', async () => {
  for (const named of [[], hall]) {
    const w = await world(0, named); through(w); const eyes = (w.b.found!.merged!.views as { id: string; p: number[] }[]).filter(v => v.id !== 'god:x').map(v => v.p); assert.ok(eyes.length >= 2);
    const towers = eyes.map((e): Box => [e[0], e[2], 6, e[1] + 3]), more = [...houses, ...towers];
    w.wait(600); w.root.clear(); w.root.add(...drawn(more).children); w.root.updateMatrixWorld(true); w.build(more); w.step();
    const inside = (v: { id: string; p: number[] }) => v.id !== 'god:x' && towers.some(([x, z, , high]) => Math.abs(v.p[0] - x) < 3 && Math.abs(v.p[2] - z) < 3 && v.p[1] < high);
    assert.ok(!(w.b.found?.merged?.views as { id: string; p: number[] }[] | undefined)?.some(inside), 'in the first picture already');
  }
});

test('#10665: a pause before the first views are found does not put the whole search into one frame', async () => {
  const usual = await world(0, hall), n = through(usual); assert.ok(n > 8);
  for (const after of [1, 4]) {
    const w = await world(0, hall); for (let i = 0; i < after; i++) w.step();
    assert.equal(w.b.found, null); w.wait(3); assert.ok(w.step(), 'the named views meanwhile'); assert.equal(w.b.found, null, 'not in the frame after the pause');
    // (it begins anew, but what was cut into cells before the pause stays cut)
    assert.ok(through(w) > n / 2, 'still in pieces'); assert.equal(told(w), told(usual));
  }
});

test('#10665: a world always being built still has its views found', async () => {
  const w = await world(undefined); let n = 0;
  while (!w.b.found) { w.build(houses); w.step(); assert.ok(++n < 400, 'found within a few seconds'); }
  assert.ok(w.b.found.merged!.views.length > 2);
});

test('#10665: a search left half done while the viewer held the camera is not gone on with', async () => {
  const w = await world(0); do w.step(); while (!(w.b.search && w.b.search.done > 1));
  w.wait(60); w.step(); assert.equal(w.b.search?.done ?? 0, 0, 'it begins anew'); through(w);
});

test('#10665: once warmed, the first ray cuts nothing into cells, small meshes included', () => {
  const check = { near: [[-90, 1, 0]], eye: [-90, 1, 0], target: [90, 1, 0] };
  const cuts = (warm: boolean) => {
    const r = new WorldRenderedVisibility(), own = THREE.BufferGeometry.prototype.setIndex; let n = 0;
    // (cells are kept with the geometry: a scene of its own for each)
    r.prepare([drawn(houses)]); if (warm) { let turns = 0; while (!r.warm([check], .8, 0)) assert.ok(++turns < 500); }
    THREE.BufferGeometry.prototype.setIndex = function (this: THREE.BufferGeometry, ...a: Parameters<typeof own>) { n++; return own.apply(this, a); } as typeof own;
    try { const reach = r.drawn(() => r.reach(check.eye, check.target)); return { n, reach }; } finally { THREE.BufferGeometry.prototype.setIndex = own; }
  };
  const cold = cuts(false), warm = cuts(true);
  assert.ok(cold.n > 100, `${cold.n}`); assert.equal(warm.n, 0); assert.equal(warm.reach, cold.reach);
});

test('#10665: the scene is listed once a search, however many frames it takes, and again when something is built meanwhile', async () => {
  const seen = WorldRenderedVisibility.prototype, own = seen.prepare; let n = 0; seen.prepare = function (roots) { n++; own.call(this, roots); };
  try {
    const w = await world(0); do w.step(); while (!(w.b.search && w.b.search.done > 0)); const first = n;
    w.step(); w.step(); assert.equal(n, first); w.build(houses); do w.step(); while (!(w.b.search && w.b.search.done > 0)); assert.equal(n, first + 1);
  } finally { seen.prepare = own; }
});
