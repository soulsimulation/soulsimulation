// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.ground-steps.test.ts
// A large world's real ground comes square by square. What is laid on it (painted ground, roads) is laid again on the real
// ground bit by bit, changes in the same frame as the ground under it, and is not built again for each square it spans.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldModel, applyBatch, coreLibrary } from '@souls/world-compiler';
import type { Entity } from '@souls/world-compiler';
import './gen-mesh/areas.mesh.ts';
import type { FarGround } from './FarGround.ts';
import { NO_GROUND, type Sheet, type Tile } from './v2-engine/source/far-ground.ts';
import { fixTerrain } from './v2-engine/source/scene-offer.ts';
import { SheetGround } from './v2-engine/source/sheet-ground.ts';

type Inner = { model: WorldModel; seq: number; far: FarGround | null; sectors: Map<string, THREE.Mesh>; drawn: Map<string, { obj: THREE.Object3D }>; ahead: Map<string, unknown>; streamParts: unknown; streamQueue: string[]; streamQueued: Set<string>; ring: unknown;
  rebuildTerrain(only?: Set<string>): void; dropFar(): void; landFrom(l: SheetGround | null): void; groundOver(l: SheetGround, extent: number[]): void; groundMade?: Map<string, unknown>; draw(e: Entity, ease: boolean, force?: boolean): void; streamStep(): void; following: unknown; filling: boolean };
const M = 1000, ROUGH = ['1,0', '2,0'], FIVE = ['0,0', '1,0', '2,0', '3,0', '4,0'];

/** 3 km of flat sheets, seen from 200 m beside the field (`at`); two squares east of the middle are rough: their full tiles lie 2 m higher than the sheets say. */
async function world(kind = 'core/lawn@1', rough = ROUGH, area = [[300, 40], [700, 40], [700, 200], [300, 200]], more: number[][][] = [], at = -200, miss = 900, road?: number[][]) {
  (globalThis as { location?: unknown }).location = new URL('http://offline.invalid/w/fixture');
  const { WorldEntityLayer, loadFarGround } = await import('./WorldEntityLayer.ts'); await loadFarGround();
  const model = new WorldModel({ constants: { ground: 'land', extent: 3000 }, seed: 'steps' }); model.library = coreLibrary();
  const r = applyBatch(model, { ops: [{ op: 'place', def: kind, name: 'field', shape: { area } }, ...more.map((a, i) => ({ op: 'place', def: kind, name: `more${i}`, shape: { area: a } })), ...(road ? [{ op: 'place', def: 'core/road@1', name: 'road', shape: { path: road } }] : [])] } as never, 'god', 0) as { result: { accepted: boolean } }; assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const layer = new WorldEntityLayer((p) => p), self = layer as unknown as Inner; self.model = model; layer.active = true; self.seq = 1; layer.streamFrom(new THREE.Vector3(512, 10, at));
  const sheets = [[-1, -1], [0, -1], [-1, 0], [0, 0]].map(([x, z]): Sheet & { changed: [number, number][] } => {
    const n = 65 * 65, heights = new Int32Array(n), squares = []; for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) if (Math.abs(x * 2048 + i * 32) > 1536 || Math.abs(z * 2048 + j * 32) > 1536) heights[j * 65 + i] = NO_GROUND;
    for (let j = 0; j < 8; j++) for (let i = 0; i < 8; i++) { const q = [x * 8 + i, z * 8 + j]; if (q.every((v) => v >= -6 && v < 6)) squares.push({ x: q[0], z: q[1], hash: `h${q}`, bytes: 1, miss: rough.includes(String(q)) ? miss : 0 }); }
    return { x, z, hash: 's', bytes: 1, heights, slopeX: new Int16Array(n), slopeZ: new Int16Array(n), steepest: new Uint8Array(n), lowest: new Int32Array(4096), highest: new Int32Array(4096), classes: new Uint8Array(4096), squares, changed: [] };
  });
  let asked: [number, number][] = []; const groundOf = () => { const g = new SheetGround(); g.ask = (l) => { asked = l; }; g.receive({ t: 'sheets', ground: 'g', sheets, gone: [] }); return g; };
  let ground = groundOf(); const give = (x: number, z: number, mm = 0) => ground.receive({ t: 'square', ground: 'g', x, z, hash: 'h', tiles: Array.from({ length: 16 }, (_, k) => [x * 4 + k % 4, z * 4 + (k >> 2), new Uint8Array(new Int32Array(65 * 65).fill(mm).buffer), new Uint8Array(0)] as Tile) });
  fixTerrain(model.terrain, ground); self.landFrom(ground); self.dropFar(); self.rebuildTerrain();
  const e = model.get('field')!; for (const x of model.entities.values()) self.draw(x, false);
  let now = 1000; const frame = (x = 512) => { now += 16; layer.streamFrom(new THREE.Vector3(x, 10, at)); layer.update(0.016, now); };
  /** A new connection: another ground object, with the same squares to come. */
  const again = () => { ground = groundOf(); self.groundOver(ground, [...model.ground().extent]); };
  /** Somebody shapes the ground 2 km away. */
  const farEdit = () => ground.receive({ t: 'sheets', ground: 'g', sheets: [{ ...sheets[0], changed: [[-6, -6]] }], gone: [] });
  /** How high the field lies on each of the two squares. */
  const heights = () => { const y = [-Infinity, -Infinity]; picture().traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) for (const k of [0, 1]) if (k ? p.getX(i) > 520 : p.getX(i) < 505) y[k] = Math.max(y[k], p.getY(i)); }); return y; };
  const lows = () => { let y = Infinity; picture().traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) y = Math.min(y, p.getY(i)); }); return y; };
  const picture = () => self.drawn.get(e.id)!.obj, top = () => { let y = -Infinity; picture().traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) y = Math.max(y, p.getY(i)); }); return y; };
  return { layer, self, e, give, asked: () => asked, frame, picture, top, again, farEdit, heights, lows };
}
/** Runs with a clock that goes on by `ms` each time it is read: work stops where its time is over, on any machine. */
async function slowly(ms: number, run: () => void | Promise<void>) { const clock = performance.now; let t = clock.call(performance); performance.now = () => (t += ms); try { await run(); } finally { performance.now = clock; } }

test('what lies on a square is laid on its real ground over many frames, and changes with the ground in one; the old picture stays till then', async () => {
  const { layer, self, give, asked, frame, picture, top } = await world(); frame(); const first = picture(); assert.ok(top() < 0.5);
  for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  let frames = 0, waited = 0;
  await slowly(0.5, () => { for (; frames < 6000 && !ROUGH.some((k) => self.sectors.has(k)); frames++) { assert.equal(picture(), first, `frame ${frames}: the old one while the old ground is seen`); frame(); if (self.drawn.size && (self as unknown as { groundWork: { lay?: unknown } | null }).groundWork?.lay) waited++; } });
  assert.ok(ROUGH.some((k) => self.sectors.has(k)), 'the square came'); assert.ok(waited > 10, `laid in ${waited} frames, not in one`);
  assert.notEqual(picture(), first, 'in the same frame'); assert.ok(top() > 2, `${top()} m: on the real ground`); assert.equal(self.ahead.size, 0);
  layer.dispose();
});

test('a picture that spans two squares whose tiles are both here is built once, and again when one of them is another ground', async () => {
  const { layer, self, give, asked, frame, picture } = await world(); frame(); const seen = new Set([picture()]);
  for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  for (let i = 0; i < 1500 && !ROUGH.every((k) => self.sectors.has(k)); i++) { frame(); seen.add(picture()); }
  assert.ok(ROUGH.every((k) => self.sectors.has(k))); assert.equal(seen.size, 2, 'one new picture for both');
  give(1, 0, 3 * M); for (let i = 0; i < 20; i++) { frame(); seen.add(picture()); } assert.equal(seen.size, 3, 'an edit of the ground is followed');
  layer.dispose();
});

test('a square that is left before it is shown leaves nothing behind', async () => {
  const { layer, self, give, asked, frame, picture } = await world(); frame(); const first = picture(), work = () => (self as unknown as { groundWork: { lay?: unknown } | null }).groundWork;
  for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  await slowly(0.5, () => { for (let i = 0; i < 6000 && !work()?.lay; i++) frame(); }); assert.ok(work()?.lay, 'half laid');
  frame(-1300); assert.equal(self.ahead.size, 0); assert.ok(!work()?.lay); assert.equal(picture(), first); layer.dispose();
});

test('a wide thing that comes into the drawn ring is built over many frames, and goes on where it was', async () => {
  const { layer, self, e } = await world(); self.drawn.get(e.id)!.obj.removeFromParent(); self.drawn.delete(e.id);
  self.ring = { update: () => ({ enter: [], leave: [] }), isWanted: () => true, probe: () => true, set: () => {}, has: () => true, delete: () => {}, clear: () => {} }; self.streamQueue = [e.id]; self.streamQueued.add(e.id);
  let frames = 0; await slowly(0.5, () => { for (; frames < 6000 && !self.drawn.has(e.id); frames++) { self.streamStep(); assert.equal(self.drawn.has(e.id), !self.streamQueued.has(e.id)); } });
  assert.ok(self.drawn.has(e.id), 'it came'); assert.ok(frames > 5, `in ${frames} frames`); assert.equal(self.streamParts, null); assert.equal(self.streamQueue.length, 0); layer.dispose();
});

const ring = (self: Inner, e: Entity) => { self.drawn.get(e.id)!.obj.removeFromParent(); self.drawn.delete(e.id); self.ring = { update: () => ({ enter: [], leave: [] }), isWanted: () => true, probe: () => true, set: () => {}, has: () => true, delete: () => {}, clear: () => {} }; self.streamQueue = [e.id]; self.streamQueued.add(e.id); };
const both = (self: Inner) => ROUGH.every((k) => self.sectors.has(k));

test('ground that arrives while a wide thing is being built is under all of it', async () => {
  let halfway = 0; for (let at = 1; at <= 12; at++) {
    const { layer, self, e, give, asked, frame, lows } = await world(); frame(); ring(self, e);
    await slowly(0.5, () => { for (let i = 0; i < at; i++) frame(); if (self.streamParts) halfway++; for (const [x, z] of asked()) give(x, z, 2 * M); for (let i = 0; i < 6000 && !(self.drawn.has(e.id) && both(self)); i++) frame(); });
    for (let i = 0; i < 100; i++) frame(); assert.ok(lows() > 1.5, `the tiles came at frame ${at}: a part lies at ${lows()} m`); layer.dispose();
  }
  assert.ok(halfway > 3, `${halfway} times in the middle of the work`);
});

test('after a new connection what lies on the ground lies on the new one', async () => {
  const { layer, self, give, asked, frame, top, again } = await world(); const come = (mm: number) => { frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? mm : 0); for (let i = 0; i < 1500; i++) frame(); assert.ok(both(self)); };
  come(2 * M); assert.ok(Math.abs(top() - 2) < 0.5, `${top()}`); again(); come(5 * M); assert.ok(Math.abs(top() - 5) < 0.5, `${top()} m on ground of 5 m`); layer.dispose();
});

test('ground shaped far away does not hold up the square under way', async () => {
  const { layer, self, give, asked, frame, farEdit } = await world(); frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  let n = 0; await slowly(0.5, () => { for (; n < 3000 && !both(self); n++) { if (n % 4 === 3) farEdit(); frame(); } }); assert.ok(both(self), `not in ${n} frames`); layer.dispose();
});

test('a field over two squares never lies off the ground that is seen under it: both squares are shown in one frame', async () => {
  const { layer, self, give, asked, frame, heights } = await world(); frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  let n = 0, waited = 0; await slowly(0.25, () => { for (; n < 6000 && !both(self); n++) { frame(); if (self.groundMade?.size) waited++; const at = heights(); ROUGH.forEach((k, i) => assert.ok(Math.abs(at[i] - (self.sectors.has(k) ? 2 : 0)) < 0.5, `frame ${n}: ${at[i]} m on square ${k}, ${self.sectors.has(k) ? 'shown' : 'not shown yet'}`)); } });
  assert.ok(both(self)); assert.ok(waited > 0, `the first waited ${waited} frames`); assert.equal(self.groundMade!.size, 0); assert.equal(self.ahead.size, 0); layer.dispose();
});

test('along a thing over many squares the waiting does not add up: the first is shown after 2 s, the others follow without a new wait', async () => {
  const { layer, self, give, asked, frame } = await world('core/lawn@1', FIVE, [[20, 40], [1240, 40], [1240, 60], [20, 60]]); frame(); for (const [x, z] of asked()) give(x, z, FIVE.includes(`${x},${z}`) ? 2 * M : 0);
  const come: number[] = []; let made = 0, seen = 0, waits = 0, before = false;
  await slowly(2, () => { for (let i = 0; i < 6000 && seen < 5; i++) {
    frame(); const now = performance.now(), waiting = !!self.groundMade!.size; if (waiting && !before) { made = now; waits++; } before = waiting;
    const n = FIVE.filter((k) => self.sectors.has(k)).length; if (n > seen) { if (!seen) assert.ok(now - made < 2500, `${now - made} ms`); seen = n; come.push(now); }
  } });
  assert.equal(seen, 5); assert.ok(come.length > 1, 'the time was over before all were made'); assert.equal(waits, 1, 'one wait for all'); layer.dispose();
});

test('when the wait is over, what lies only on the square still under way stays on the ground that is seen there', async () => {
  const more = Array.from({ length: 30 }, (_, k) => [[540 + k, 20], [740, 20], [740, 235], [540 + k, 235]]), { layer, self, give, asked, frame } = await world('core/lawn@1', ROUGH, undefined, more);
  const only = more.map((_, i) => self.model.get(`more${i}`)!), top = (e: Entity) => { let y = -Infinity; self.drawn.get(e.id)!.obj.traverse((o) => { const at = (o as THREE.Mesh).geometry?.attributes?.position; if (at) for (let i = 0; i < at.count; i += 50) y = Math.max(y, at.getY(i)); }); return y; };
  frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
  let apart = 0; await slowly(1, () => { for (let n = 0; n < 9000 && !both(self); n++) { frame(); if (self.sectors.has('1,0') && !self.sectors.has('2,0')) { apart++; const high = only.filter((e) => top(e) > 1).length; assert.equal(high, 0, `frame ${n}: ${high} fields stand 2 m over the ground seen there`); } } });
  assert.ok(apart > 0, 'the time was over before the second was made'); assert.ok(both(self)); for (const e of only) assert.ok(top(e) > 1.5, 'it lies on the real ground at the end'); assert.equal(self.ahead.size, 0); layer.dispose();
});

/** Twelve rough squares under one wide field; the tiles come one square each `every` ms, the nearest first, on a slow machine's clock.
 *  When each square was shown, in ms after its own tiles. */
async function arriving(every: number, ms: number, x: number, during: (w: Awaited<ReturnType<typeof world>>, frame: number) => void = () => {}) {
  const rough: string[] = []; for (let i = 0; i < 4; i++) for (let j = -1; j < 2; j++) rough.push(`${i},${j}`);
  const w = await world('core/lawn@1', rough, [[20, -240], [1000, -240], [1000, 500], [20, 500]], [], 120), came = new Map<string, number>(), after = new Map<string, number>();
  w.frame(x); const list = w.asked().filter(([i, j]) => rough.includes(`${i},${j}`)); assert.equal(list.length, rough.length);
  await slowly(ms, () => { const t0 = performance.now(); for (let n = 0, i = 0; n < 3000 && after.size < list.length; n++) {
    while (i < list.length && performance.now() - t0 >= i * every) { const [a, b] = list[i++]; w.give(a, b, 2 * M); came.set(`${a},${b}`, performance.now()); }
    during(w, n); w.frame(x); for (const k of w.self.sectors.keys()) if (came.has(k) && !after.has(k)) after.set(k, performance.now() - came.get(k)!);
  } }); w.layer.dispose(); return { first: list[0].join(), all: list.length, after };
}
test('while tiles come one after another, the ground under the camera is shown as soon as it is made, and all the rest comes too', async () => {
  const { first, all, after } = await arriving(100, 0.25, 640); assert.equal(first, '2,0'); assert.ok(after.get(first)! < 400, `${after.get(first)} ms after its tiles`); assert.equal(after.size, all);
});
test('somebody who shapes the next square again and again does not keep the ground under the camera away', async () => {
  const { after } = await arriving(100, 1, 640, (w, n) => { if (n % 15 === 14) w.give(3, 1, n % 2 ? M : 2 * M); }); assert.ok(after.get('2,0')! < 1000, `${after.get('2,0')} ms after its tiles`);
});
test('while the page fills in, a first real square builds nothing that is not drawn yet; the fill draws it on the new ground', async () => {
  for (const at of [120, -200]) {   // under the camera, and further off
    const more = Array.from({ length: 6 }, (_, k) => [[540 + k, 20], [740, 20], [740, 235], [540 + k, 235]]), { self, layer, give, asked, frame } = await world('core/lawn@1', ROUGH, undefined, more, at), later = more.map((_, i) => self.model.get(`more${i}`)!);
    for (const e of later) { self.drawn.get(e.id)!.obj.removeFromParent(); self.drawn.delete(e.id); } self.filling = true;
    frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0); for (let i = 0; i < 1500 && !both(self); i++) frame();
    assert.ok(both(self)); assert.equal(later.filter((e) => self.drawn.has(e.id)).length, 0, 'none was built with the square');
    self.rebuildTerrain(new Set(['8,0'])); assert.equal(later.filter((e) => self.drawn.has(e.id)).length, 0, 'nor when its ground is shaped');
    for (const e of later) self.draw(e, false); self.filling = false;   // as the fill does
    for (const e of later) { let low = Infinity; self.drawn.get(e.id)!.obj.traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i += 20) low = Math.min(low, p.getY(i)); }); assert.ok(low > 1.5, `it lies at ${low} m`); } layer.dispose();
  }
});
test('under the camera no frame is long either: the ground is shown at once, a small thing with it, a wide field soon after, each in one piece', async () => {
  const small = [[540, 100], [548, 100], [548, 108], [540, 108]], { self, layer, give, asked, frame, heights } = await world('core/lawn@1', ROUGH, undefined, [small], 120), first = self.model.get('more0')!;
  frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0); let shown = 0, laid = 0, longest = 0;
  await slowly(0.5, () => { const t0 = performance.now(); for (let n = 0; n < 3000 && !laid; n++) {
    const t = performance.now(); frame(); const now = performance.now(); longest = Math.max(longest, now - t); if (!shown && ROUGH.some((k) => self.sectors.has(k))) shown = now - t0;
    const at = heights(); assert.ok(at.every((y) => Math.abs(y) < 0.5) || at.every((y) => Math.abs(y - 2) < 0.5), `half laid: ${at}`); if (at[0] > 1.5) laid = now - t0;
  } });
  assert.ok(shown > 0 && shown <= laid, `${shown} ms, ${laid} ms`); assert.ok(laid - shown < 3000, `it followed after ${laid - shown} ms`); assert.ok(longest < 80, `a frame of ${longest} ms`);
  for (let i = 0; i < 50; i++) frame(); let low = Infinity; self.drawn.get(first.id)!.obj.traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) low = Math.min(low, p.getY(i)); }); assert.ok(low > 1.5); assert.equal(self.ahead.size, 0); layer.dispose();
});
test('near the camera too a wide field never lies off the ground that is seen under it, and no frame is long', async () => {
  const wide = Array.from({ length: 5 }, (_, k) => [[300 + k, 20], [740, 20], [740, 235], [300 + k, 235]]), { self, layer, give, asked, frame, heights } = await world('core/lawn@1', ROUGH, undefined, wide, 120);
  const makes: string[] = [], inner = self as unknown as { sectorMeshSteps(...a: unknown[]): unknown }, steps = inner.sectorMeshSteps; inner.sectorMeshSteps = function (...a) { makes.push(`${a[0]},${a[1]}`); return steps.apply(this, a); };
  frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0); let n = 0, longest = 0;
  await slowly(0.5, () => { for (; n < 6000 && !both(self); n++) { const t = performance.now(); frame(); longest = Math.max(longest, performance.now() - t); const at = heights(); ROUGH.forEach((k, i) => assert.ok(Math.abs(at[i] - (self.sectors.has(k) ? 2 : 0)) < 0.5, `frame ${n}: ${at[i]} m on square ${k}, ${self.sectors.has(k) ? 'shown' : 'not shown yet'}`)); } });
  assert.ok(both(self)); assert.ok(n > 10, `held for ${n} frames`); for (const k of ROUGH) assert.equal(makes.filter((q) => q === k).length, 1, `square ${k} is made once`); assert.ok(longest < 100, `a frame of ${longest} ms`); assert.equal(self.ahead.size, 0); layer.dispose();
});
test('while wide fields that lie off by little follow the first square near the camera, the second one is made and shown too', async () => {
  const more = Array.from({ length: 12 }, (_, k) => [[300 + k, 20], [740, 20], [740, 235], [300 + k, 235]]), { self, layer, give, asked, frame } = await world('core/lawn@1', ROUGH, undefined, more, 120, 50);
  frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0); let one = false, idle = 0;
  await slowly(0.5, () => { for (let n = 0; n < 3000 && !both(self); n++) { frame(); if (ROUGH.some((k) => self.sectors.has(k))) { one = true; if (!self.following && !both(self)) idle++; } } });
  assert.ok(one && both(self)); assert.equal(idle, 0, 'the second square waited till every field was laid'); layer.dispose();
});
test('small lawns do not wait behind wide fields, though both are built in steps', async () => {
  const wide = Array.from({ length: 6 }, (_, k) => [[300 + k, 20], [740, 20], [740, 235], [300 + k, 235]]), lawns = Array.from({ length: 30 }, (_, k) => { const x = 530 + (k % 10) * 18, z = 40 + Math.floor(k / 10) * 20; return [[x, z], [x + 14, z], [x + 14, z + 9], [x, z + 9]]; });
  const { self, layer, give, asked, frame } = await world('core/lawn@1', ROUGH, undefined, [...wide, ...lawns], 120, 50), of = (from: number, n: number) => Array.from({ length: n }, (_, k) => self.model.get(`more${from + k}`)!), on = () => self.drawn, first = new Map([...of(0, 36)].map((e) => [e.id, on().get(e.id)!.obj]));
  frame(); for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0); let fields = -1, n = 0;
  await slowly(0.5, () => { for (; n < 4000 && of(6, 30).some((e) => on().get(e.id)!.obj === first.get(e.id)); n++) { frame(); } fields = of(0, 6).filter((e) => on().get(e.id)!.obj !== first.get(e.id)).length; });
  assert.ok(n < 4000, 'some lawn was never laid'); assert.ok(fields < 6, `all ${fields} wide fields came before the last lawn`); layer.dispose();
});
for (const what of ['field', 'road']) for (const late of [false, true]) test(`what the fill draws never lies off the ground that is seen, near the camera and far: a ${what} drawn ${late ? 'when the first square is made' : 'while both squares have their tiles and are not shown'} (#11198)`, async () => {
  for (const at of [-200, 120]) {
    const wide = Array.from({ length: 5 }, (_, k) => [[300 + k, 20], [740, 20], [740, 235], [300 + k, 235]]), { self, layer, give, asked, frame } = await world('core/lawn@1', ROUGH, undefined, wide, at, 900, [[300, 60], [740, 60]]), e = self.model.get(what)!; frame();
    self.drawn.get(e.id)!.obj.removeFromParent(); self.drawn.delete(e.id); self.filling = true; const fill = self as unknown as { partsReady(e: Entity, until: number): boolean; dropParts(): void }, seen = new Set<unknown>();
    // how high it lies on each of the two squares, over whatever ground
    const lies = () => { const y = [-Infinity, -Infinity]; self.drawn.get(e.id)!.obj.traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) for (const k of [0, 1]) if (k ? p.getX(i) > 520 : p.getX(i) > 262 && p.getX(i) < 505) y[k] = Math.max(y[k], p.getY(i)); }); return y; };
    for (const [x, z] of asked()) give(x, z, ROUGH.includes(`${x},${z}`) ? 2 * M : 0);
    await slowly(0.5, () => { for (let n = 0, after = 0; n < 9000 && after < 100; n++) {
      if (self.filling && (!late || self.groundMade!.size || ROUGH.some((k) => self.sectors.has(k))) && fill.partsReady(e, performance.now() + 8)) { self.draw(e, false); fill.dropParts(); self.filling = false; }
      frame(); if (both(self)) after++; if (!self.drawn.has(e.id)) continue; seen.add(self.drawn.get(e.id)!.obj);
      const y = lies(); ROUGH.forEach((k, i) => assert.ok(Math.abs(y[i] - (self.sectors.has(k) ? 2 : 0)) < 0.5, `camera ${at}, frame ${n}: at ${y[i]} m on square ${k}, ${self.sectors.has(k) ? 'shown' : 'not shown yet'}`));
    } });
    assert.ok(both(self) && !self.filling); assert.ok(seen.size <= 2, `built ${seen.size} times`); assert.equal(self.ahead.size, 0); layer.dispose();
  }
});
test('a field of 2 km that the fill draws comes though the camera cuts to and fro over it, and lies on the real ground where that is shown', async () => {
  const all: string[] = []; for (let x = -6; x < 6; x++) for (let z = -6; z < 6; z++) all.push(`${x},${z}`);
  const { self, layer, give, asked, frame, picture } = await world('core/lawn@1', all, [[-1000, -1000], [1000, -1000], [1000, 1000], [-1000, 1000]], [], 0, 120), e = self.model.get('field')!, fill = self as unknown as { partsReady(e: Entity, until: number): boolean; dropParts(): void };
  frame(-1000); self.drawn.get(e.id)!.obj.removeFromParent(); self.drawn.delete(e.id); self.filling = true; const has = new Set<string>(); let t0 = 0, came = 0;
  const come = () => { const want = new Set(asked().map(String)); for (const k of has) if (!want.has(k)) has.delete(k); const next = asked().find((q) => !has.has(String(q))); if (next) { has.add(String(next)); give(next[0], next[1], 2 * M); } };
  await slowly(2, () => { t0 = performance.now(); for (let n = 0; self.filling && performance.now() - t0 < 30_000; n++) { // every third frame a square's tiles, every fourth second a cut
    if (n % 3 === 0) come(); if (fill.partsReady(e, performance.now() + 25)) { self.draw(e, false); fill.dropParts(); self.filling = false; came = performance.now() - t0; } frame(Math.floor((performance.now() - t0) / 4000) % 2 ? 1000 : -1000);
  } });
  assert.ok(came > 0 && came < 12_000, `after ${came} ms (0: not in 30 s)`);
  for (let n = 0; n < 4000 && !(self.sectors.size > 3 && !self.following && self.ahead.size === 0 && has.size === asked().length && n > 600); n++) { come(); frame(-1000); }
  const low = new Map<string, number>(); picture().traverse((o) => { const p = (o as THREE.Mesh).geometry?.attributes?.position; if (p) for (let i = 0; i < p.count; i++) { const x = p.getX(i), z = p.getZ(i), k = `${Math.floor(x / 256)},${Math.floor(z / 256)}`; if (x % 256 && z % 256 && self.sectors.has(k)) low.set(k, Math.min(low.get(k) ?? Infinity, p.getY(i))); } });
  assert.ok(low.size > 3, `${low.size} squares`); for (const [k, y] of low) assert.ok(y > 1.5, `it lies at ${y} m on square ${k}, whose ground is at 2 m`); layer.dispose();
});
