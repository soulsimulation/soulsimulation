import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { EditPreview, floorUnder, kindSize, thingIn, thingSize, within, type Box, type DrawnThing } from './edit-preview.ts';
import { PREVIEW_BOXES, drawnFor, loadPreview, previewBoxes } from './edit-preview-part.ts';
import type { BuildNode } from '../v2-engine/creator-build.ts';
import { previewedAt } from '../v2-engine/previewed.ts';
import { EntityInstancer } from '../drawing/EntityInstancer.ts';

const box: Box = { at: [3, 1, -2], yaw: 0.5, size: [1.6, 0.9, 0.5] };
function page() {
  const scene = new THREE.Scene(), drawn = new Map<string, DrawnThing>();
  let t = 1000, turn: () => void = () => {};
  const p = new EditPreview({ scene: () => scene, drawn: (e) => drawn.get(e), frame: (f) => { turn = f; return 1; }, stop: () => { turn = () => {}; }, now: () => t });
  const stand = (at: readonly number[], yaw: number) => { const obj = new THREE.Object3D(); obj.position.set(at[0]!, at[1]!, at[2]!); obj.rotation.y = yaw; const d = { obj, t0: t, dur: 0.001 }; drawn.set('e_1', d); return d; };
  return { p, scene, drawn, stand, state: () => p.group.userData.state as string, shown: () => p.group.children.filter((c) => c.visible).length, go: (ms: number) => { t += ms; turn(); } };
}

test('the address decides for one page, the switch for the others', () => {
  assert.equal(PREVIEW_BOXES, true); assert.equal(previewBoxes(''), true); assert.equal(previewBoxes('?a=1'), true); assert.equal(previewBoxes('?boxes=1'), true); assert.equal(previewBoxes('?boxes=0'), false);
});
test("the boxes' code is asked for only where they are shown, and one that does not come is no fault", async () => {
  let asked = 0; const load = async () => { asked++; return import('./edit-preview.ts'); };
  assert.equal(await loadPreview(false, load), null); assert.equal(asked, 0);
  assert.equal((await loadPreview(true, load))?.EditPreview, EditPreview);
  assert.equal(await loadPreview(true, async () => { throw new TypeError('Failed to fetch dynamically imported module'); }), null);
  const build = readFileSync(new URL('./BuildBar.tsx', import.meta.url), 'utf8');
  assert.match(build, /import type \{[^}]*\} from '\.\/edit-preview\.ts';/); assert.doesNotMatch(build, /import \{[^}]*\} from '\.\/edit-preview\.ts';/, 'Build holds none of it');
});

test('a kind is as large as the build knows it, else as its entry says, else nobody knows', () => {
  const entries = [{ kind: 'yard:bench', geometry: { bounds_mm: [2000, 500, 400] } }, { kind: 'yard:odd', geometry: {} }];
  assert.deepEqual(kindSize('eden:bench@ab12', entries, { 'eden:bench': [1600, 871, 549] }), [1.6, 0.871, 0.549]);
  assert.deepEqual(kindSize('yard:bench@ab12', entries, {}), [2, 0.5, 0.4]);
  assert.equal(kindSize('yard:odd', entries, {}), null); assert.equal(kindSize('yard:none', null, {}), null);
});

test('the box stands from the press on, and goes only once the thing itself is drawn there, whole', () => {
  const w = page(); w.p.ask(box); w.go(16);
  assert.equal(w.p.group.parent, w.scene); assert.equal(w.state(), 'asked'); assert.equal(w.shown(), 1);
  assert.ok(previewedAt([3, 1, -2]) && !previewedAt([3, 1, -1]), 'the thing asked for appears in its place; another does not');
  const d = w.stand(box.at, box.yaw); d.obj.userData.fills = Promise.resolve(); w.go(16); assert.equal(w.state(), 'asked', 'the world has not answered');
  w.p.took('e_1'); w.go(16); assert.equal(w.state(), 'asked', 'its model is still on its way');
  delete d.obj.userData.fills; w.go(16); assert.equal(w.state(), 'leaving'); assert.equal(w.shown(), 1);
  w.go(200); assert.equal(w.state(), 'none'); assert.equal(w.shown(), 0); assert.ok(!previewedAt([3, 1, -2]));
});

test('a thing moved or turned has a box until it is drawn so', () => {
  const w = page(), d = w.stand([0, 1, 0], 0.5); w.p.ask(box); w.p.took('e_1');
  w.go(16); assert.equal(w.state(), 'asked'); d.obj.position.set(3, 1, -2); w.go(16); assert.equal(w.state(), 'leaving');
  const t = page(), e = t.stand(box.at, 0.2); t.p.ask(box); t.p.took('e_1');
  t.go(16); assert.equal(t.state(), 'asked'); e.obj.rotation.y = 0.5 + 2 * Math.PI; t.go(16); assert.equal(t.state(), 'leaving');
  w.p.dispose(); t.p.dispose();
});

test('what is taken away is boxed until it is gone', () => {
  const w = page(); w.stand(box.at, 0.5); w.p.ask(box, 'goes'); w.go(16); assert.equal(w.state(), 'asked'); assert.ok(!previewedAt([3, 1, -2]));
  w.p.took('e_1'); w.go(16); assert.equal(w.state(), 'asked'); w.drawn.delete('e_1'); w.go(16); assert.equal(w.state(), 'leaving');
});

test('a refused edit takes its box away, and nothing of it is left', () => {
  const w = page(); w.p.ask(box); w.go(16); w.p.refused(); assert.equal(w.state(), 'refused'); assert.ok(!previewedAt([3, 1, -2]));
  w.go(300); assert.equal(w.shown(), 1); w.go(500); assert.equal(w.state(), 'none'); assert.equal(w.shown(), 0);
});

test('a thing the page never draws does not leave its box for ever', () => {
  const w = page(); w.p.ask(box); w.p.took('e_1'); w.go(3900); assert.equal(w.state(), 'asked'); w.go(200); assert.equal(w.state(), 'leaving');
});

test('closing Build leaves nothing in the scene', () => {
  const w = page(); w.p.aim(box); w.go(16); assert.equal(w.state(), 'aim'); w.p.ask(box); w.p.dispose(); assert.equal(w.scene.children.length, 0); assert.ok(!previewedAt([3, 1, -2]));
});

test('in a room a thing stands on its floor, turned as the room is; outside it, or past its walls, on the ground', () => {
  const half = Math.SQRT1_2 * 2 ** 30, node = (id: string, kind: string, parent: string | null, at: number[], more = {}) => [id, { id, kind, parent, pos: at.map((v) => v * 1e6), rot: [2 ** 30, 0, 0, 0], ...more }] as unknown as [string, BuildNode];
  const outline = [[-4000, -2000], [4000, -2000], [4000, 2000], [-4000, 2000]];
  const nodes = new Map([node('w', 'x:world', null, [0, 0, 0]), node('g', 'x:ground', 'w', [0, 0, 0]), node('p', 'x:place', 'g', [0, 0, 0], { outline: [[-90000, -90000], [90000, -90000], [90000, 90000], [-90000, 90000]] }),
    node('h', 'x:house', 'g', [10, 1, 0], { rot: [half, 0, half, 0] }), node('r', 'x:room', 'h', [0, 0.1, 0], { outline }), node('up', 'x:room', 'h', [0, 3.1, 0], { outline })]);
  const look = (eye: number[], to: number[]) => { const e = new THREE.Vector3(...eye as [number, number, number]); return floorUnder(nodes, e, new THREE.Vector3(...to as [number, number, number]).sub(e).normalize()); };
  const f = look([10, 2.7, 3], [10.5, 1.1, -3])!; // the house is turned a quarter: 8 m long along z
  assert.equal(f.room, 'r'); assert.ok(Math.abs(f.yaw - Math.PI / 2) < 1e-6); assert.ok(f.at.distanceTo(new THREE.Vector3(10.5, 1.1, -3)) < 1e-6);
  assert.equal(look([10, 5.7, 3], [10, 4.1, 0])!.room, 'up', 'the nearest floor below');
  assert.equal(look([10, 2.7, 3], [13, 1.1, 3]), null); assert.equal(look([20, 2.7, 0], [10, 1.1, 0]), null); assert.equal(look([10, 2.7, 3], [10, 2.7, -3]), null);
  // what stands in it is picked by its box, turned as it stands; the house round it never is
  nodes.set(...node('b1', 'x:bench', 'r', [3, 0, 0])); nodes.set(...node('b2', 'x:bench', 'r', [-3, 0, 0])); nodes.set(...node('b3', 'x:bench', 'up', [3, 0, 0]));
  const at = (to: number[]) => { const e = new THREE.Vector3(10, 2.7, 1); return thingIn(nodes, 'r', new THREE.Ray(e, new THREE.Vector3(...to as [number, number, number]).sub(e).normalize()), () => [1.6, 0.9, 0.5]); };
  assert.equal(at([10, 1.5, -3]), 'b1'); assert.equal(at([10, 1.5, 3]), 'b2'); assert.equal(at([10, 1.5, -2.3]), 'b1', 'long the way it is turned'); assert.equal(at([11, 1.5, -3]), null); assert.equal(at([10, 1.1, 1.2]), null);
  // what stands on a thing in the room is in the room too, and a thing is as large as it is itself
  nodes.set(...node('v', 'x:bench', 'b1', [0, 0.9, 0])); nodes.set(...node('out', 'x:bench', 'g', [10, 1.1, -3]));
  assert.equal(at([10, 2.4, -3]), 'v'); assert.equal(at([10, 1.5, -3]), 'b1');
  assert.ok(within(nodes, 'v', 'r')); assert.ok(!within(nodes, 'v', 'up')); assert.ok(!within(nodes, 'out', 'r')); assert.ok(!within(nodes, 'h', 'r'));
  assert.deepEqual(thingSize({ ...nodes.get('v')!, scale: 1_500_000 }, () => [2, 1, 0.5]), [3, 1.5, 0.75]); assert.deepEqual(thingSize(nodes.get('v')!, () => [2, 1, 0.5]), [2, 1, 0.5]); assert.equal(thingSize(nodes.get('v')!, () => null), null);
});

test('a click on a book on a desk is on the book, also where all books are drawn as copies of one', () => {
  const things = new THREE.Group(), desk = new THREE.Group(), pool = new EntityInstancer(), book = new THREE.Group(); desk.userData.entity = 'desk';
  const top = new THREE.Mesh(new THREE.BoxGeometry(1.4, 0.1, 0.8)); top.position.y = 0.7; desk.add(top);
  book.add(new THREE.Mesh(new THREE.BoxGeometry(0.2, 0.05, 0.3))); pool.ensure('book', book, null);
  pool.set('book', 'far', new THREE.Vector3(5, 0, 0), 0, 1); pool.set('book', 'near', new THREE.Vector3(0.3, 0.78, 0), 0, 1); pool.updateBounds();
  things.add(desk, pool.group); things.updateMatrixWorld(true);
  const at = (x: number) => new THREE.Raycaster(new THREE.Vector3(x, 3, 0), new THREE.Vector3(0, -1, 0)).intersectObject(things, true).flatMap((h) => drawnFor(h, pool));
  assert.equal(at(0.3)[0], 'near'); assert.equal(at(-0.5)[0], 'desk'); assert.equal(at(5)[0], 'far'); assert.deepEqual(at(9), []);
});
