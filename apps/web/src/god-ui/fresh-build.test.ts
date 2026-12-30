import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import * as THREE from 'three';
import { WorldFound, type BuildNode } from '../v2-engine/creator-build.ts';
import type { LandingWorld } from '../camera/landing.ts';
import { entityId } from '../v2-engine/entity-id.ts';
import { LOOK_MS, batchBox, inView, standing, watchFreshBuilds } from './fresh-build.ts';

const Q = 2 ** 30, R: [number, number, number, number] = [Q, 0, 0, 0];
const node = (id: string, kind: string, parent: string | null, at: [number, number, number] = [0, 0, 0], more: Partial<BuildNode> = {}): BuildNode =>
  ({ id, kind, parent, pos: at.map((v) => v * 1e6) as [number, number, number], rot: R, ...more });
const world = (...extra: BuildNode[]) => new Map([node('w.0', 'souls:place', null), node('w.1', 'eden:ground', 'w.0'), ...extra].map((n) => [n.id, n]));

test('#6933: of what creators placed, what stands in the world counts; a body, the ground and what a hand holds do not', () => {
  const ada = node('s.1', 'souls:humanoid', 'w.1', [5, 0, 5], { soul: 'grant-1' });
  const nodes = world(ada, node('t.2', 'eden:exercise_chair', 'w.1'), node('t.4', 'eden:cup', 's.1'));
  assert.deepEqual(standing(nodes, ['w.1', 's.1', 't.2', 't.4', 'gone.1']), ['t.2']);
});

test('#6933: a batch is the box round its things: as drawn, or a metre at the place of one that is not', () => {
  const drawn = new THREE.Mesh(new THREE.BoxGeometry(2, 4, 2)); drawn.position.set(10, 2, 0);
  const layer = { contextObjects: (id: string) => (id === entityId('t.1') ? [drawn] : []) }, nodes = world(node('t.1', 'eden:duck', 'w.1', [10, 0, 0]), node('t.2', 'eden:cup', 'w.1'));
  assert.deepEqual(batchBox(layer, nodes, ['t.1', 't.2']), { min: [-0.5, 0, -1], max: [11, 4, 1] });
});

test('#6933: things are in view only inside the picture and near enough to read', () => {
  const cam = new THREE.PerspectiveCamera(50, 16 / 9, 0.1, 5000);
  cam.position.set(0, 12, 20); cam.lookAt(0, 0, 0);
  assert.equal(inView(cam, [[0, 0, 0], [1.5, 0, 0]]), true, 'a few metres ahead');
  assert.equal(inView(cam, [[0, 0, 0], [0, 0, 60]]), false, 'one behind the camera');
  cam.position.set(0, 180, 160); cam.lookAt(0, 0, 0);
  assert.equal(inView(cam, [[0, 0, 0]]), false, 'in the picture of an overview, but too far to read');
});

test('#8060: the world as found is what the stream shows once it has played the parts its first pointer named', () => {
  const f = new WorldFound();
  f.take({ t: 'snapshot', s: { nodes: [], removed: [] } });
  f.take({ t: 'pointer', p: { newest: 7 } });
  f.take({ t: 'part', p: { number: 6 } });
  assert.equal(f.found, false, 'still catching up');
  f.take({ t: 'pointer', p: { newest: 9 } });
  f.take({ t: 'part', p: { number: 7 } });
  assert.equal(f.found, true, 'the newest part there was when the page opened');
  const none = new WorldFound();
  none.take({ t: 'pointer', p: { newest: null } });
  assert.equal(none.found, true, 'a stream with no parts to play');
});

/** A page with the watcher on it: `flights` are the views asked of the camera. */
function page(t: { mock: typeof import('node:test').mock; after(fn: () => void): void }, at: V3, open = false) {
  t.mock.timers.enable({ apis: ['setInterval'] });
  const camera = new THREE.PerspectiveCamera(50, 16 / 9, 0.1, 5000); camera.position.set(...at); camera.lookAt(0, 0, 0);
  const g = globalThis as unknown as { window?: unknown }, had = g.window, flights: THREE.Vector3[] = [];
  const drawn = new Map<string, THREE.Mesh>();
  g.window = { __soulsEntity: { camera, layer: { contextObjects: (id: string) => (drawn.has(id) ? [drawn.get(id)!] : []) }, flyToFound: (p: THREE.Vector3, choose: (w: LandingWorld, eye: V3) => unknown, how: { seen: boolean; hold(): boolean }) => {
    if (how.seen) return false; assert.equal(how.hold(), open); assert.ok(choose({ bodies: [], ground: () => 0, solid: () => null }, at)); flights.push(p); return true;
  } } };
  const s = { nodes: world(), found: true, built: [] as string[], closed: 0 };
  const stop = watchFreshBuilds({ open: () => open, close: () => { s.closed++; } } as { open(): boolean }, { nodes: () => s.nodes, found: () => s.found, built: () => s.built.splice(0) });
  t.after(() => { stop(); g.window = had; });
  const put = (n: BuildNode, built: boolean) => { const m = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1)); m.position.fromArray(n.pos!.map((v) => v / 1e6)); drawn.set(entityId(n.id), m); s.nodes = new Map([...s.nodes, [n.id, n]]); if (built) s.built.push(n.id); };
  return { s, flights, put, look: (n = 1) => { while (n--) t.mock.timers.tick(LOOK_MS); } };
}
type V3 = [number, number, number];

test('what creators placed is told once each, from the parts after the world as found, those passed over too', () => {
  const f = new WorldFound(), made = (...ids: string[]) => ids.map((id) => ({ at: 1, node: 'w.1', name: 'souls:placed', made: id }));
  f.take({ t: 'pointer', p: { newest: 7 } });
  f.take({ t: 'part', p: { number: 7, happened: made('a.1') } });
  f.take({ t: 'part', p: { number: 8, happened: [...made('a.2'), { at: 1, node: 'w.1', name: 'souls:moved' }] } });
  f.take({ t: 'snapshot', s: { nodes: [], removed: [], passed: { happened: made('a.3') } } });
  assert.deepEqual(f.takeBuilt(), ['a.2', 'a.3']);
  assert.deepEqual(f.takeBuilt(), []);
});

test('#8060: God Mode opened while the stream catches up stays open; a build after the world as found is flown to', (t) => {
  const p = page(t as never, [0, 12, 200], true); p.s.found = false; p.look();
  // the parts since the last checkpoint: the things that stood there before the page opened
  p.put(node('t.1', 'eden:park_bench', 'w.1', [9, 0, 9]), true); p.look();
  p.s.found = true; p.look(); p.look();
  assert.equal(p.flights.length, 0, 'the world as found is not a fresh build');
  p.put(node('t.3', 'eden:camp_chair', 'w.1', [2, 0, 0]), true); p.look(4);
  assert.equal(p.flights.length, 1, 'a thing placed after it is flown to'); p.look(20);
  assert.equal(p.flights.length, 1, 'once');
  // #8254: a build the owner asked for in God Mode keeps God Mode open, so its ticket is seen reaching Done there
  assert.equal(p.s.closed, 0, 'God Mode stays open through the build');
});

test('what Souls start is no build: a dance, a hug or a game that puts its own things in the world moves no camera', (t) => {
  const p = page(t as never, [0, 12, 200]); p.look();
  p.put(node('d.1', 'eden:dance', 'w.1', [4, 0, 4]), false); p.look(20);
  assert.equal(p.flights.length, 0);
  p.put(node('t.1', 'eden:duck', 'w.1', [4, 0, 4]), true); p.look(4);
  assert.equal(p.flights.length, 1, 'the duck the creator asked for does');
});

test('a thing drawn before the world has said who placed it is flown to once that is said', (t) => {
  const p = page(t as never, [0, 12, 200]); p.look();
  p.put(node('t.1', 'eden:duck', 'w.1', [4, 0, 4]), false); p.look(); p.s.built.push('t.1'); p.look(4);
  assert.equal(p.flights.length, 1);
});

test('a street built one house after the other gets one flight; what is built a good while later gets its own', (t) => {
  const p = page(t as never, [0, 12, 200]); p.look(); let k = 0; const house = () => p.put(node(`h.${++k}`, 'eden:house', 'w.1', [k * 12, 0, 0]), true);
  for (let i = 0; i < 6; i++) { house(); p.look(); } p.look(4);
  assert.equal(p.flights.length, 1); assert.ok(p.flights[0]!.x > 12, 'the first houses together');
  for (let i = 0; i < 10; i++) { house(); p.look(20); } assert.equal(p.flights.length, 1, 'the street goes on');
  p.look(60); house(); p.look(5); assert.equal(p.flights.length, 2);
});

test('a build that never pauses is looked at after some seconds', (t) => {
  const p = page(t as never, [0, 12, 200]); p.look(); for (let i = 0; i < 20; i++) { p.put(node(`h.${i}`, 'eden:house', 'w.1', [i, 0, 0]), true); p.look(); } assert.equal(p.flights.length, 1);
});
test('what is in view already moves nothing', (t) => {
  const p = page(t as never, [0, 12, 20]); p.look(); p.put(node('t.1', 'eden:duck', 'w.1', [1, 0, 1]), true); p.look(20); assert.equal(p.flights.length, 0);
});
