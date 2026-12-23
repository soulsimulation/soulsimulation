import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { regionFor } from './ground/map.ts';
import type { GroundMap } from './ground/map.ts';
import { AT_WALL, driftGeometry, driftTile, UNDERFOOT } from './ground/drift.ts';
import { patience, Still } from './ground/still.ts';
import { CLASSES, hash, STEP, stoneGeometry, tailGeometry, thickness } from './ground/stones.ts';
import { bodiesOf, restone, Strewn } from './ground/strewn.ts';
import { groundUniforms } from './ground/surface.ts';
import { findGround, ground } from './groups/ground.ts';
import { chooseSubjects } from './groups/reflections.ts';
import { lookFrames, lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

const mesh = (name: string, material: THREE.Material = new THREE.MeshStandardMaterial()) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), material); m.name = name; return m; };

void test('the square seen from above lies around what is looked at, and stays put for small moves', () => {
  const eye = new THREE.Vector3(0, 2, 0), ahead = new THREE.Vector3(0, -0.05, -1).normalize(), first = regionFor(eye, ahead, 0, 256, null);
  assert.ok(Math.abs(first.x) < 9 && first.z < 0 && first.z > -80);
  assert.equal(regionFor(eye.clone().add(new THREE.Vector3(20, 0, 20)), ahead, 0, 256, first), first);
  assert.notEqual(regionFor(eye.clone().add(new THREE.Vector3(120, 0, 0)), ahead, 0, 256, first), first);
  // from high up: the place looked at, not the place under the camera
  const wide = regionFor(new THREE.Vector3(-190, 70, 170), new THREE.Vector3(190, -52, -170).normalize(), 0, 256, null); assert.ok(Math.hypot(wide.x, wide.z) < 90);
  // straight down and at the sky: still a finite square
  for (const f of [new THREE.Vector3(0, -1, 0), new THREE.Vector3(0, 1, 0)]) assert.ok(Object.values(regionFor(eye, f, 0, 256, null)).every(Number.isFinite));
});

void test('a stone is a closed round body with normals that point out, and the same one every time', () => {
  for (let s = 0; s < 6; s++) {
    const g = stoneGeometry(s, 2), p = g.attributes.position, n = g.attributes.normal, a = new THREE.Vector3(), b = new THREE.Vector3();
    for (let i = 0; i < p.count; i++) { a.fromBufferAttribute(p, i); b.fromBufferAttribute(n, i); assert.ok(a.length() > 0.3 && a.length() < 1.3); assert.ok(a.dot(b) > 0, `stone ${s}, corner ${i}`); assert.ok(Math.abs(b.length() - 1) < 1e-3); }
    assert.deepEqual(stoneGeometry(s, 2).attributes.position.array, p.array);
  }
});

void test('no stone is longer than 30 cm, and the sand behind one faces up and runs out at its end', () => {
  assert.ok(CLASSES.every((c) => c.most <= 0.15 && c.least < c.most));
  const g = tailGeometry(), p = g.attributes.position, n = g.attributes.normal;
  for (let i = 0; i < p.count; i++) { assert.ok(n.getY(i) > 0, `corner ${i}`); assert.ok(p.getX(i) >= 0 && p.getX(i) <= 1); if (p.getX(i) === 1) assert.ok(p.getY(i) <= 0); }
});

void test('stones lie thicker beside things, never thicker than one, by the place alone', () => {
  let open = 0, beside = 0;
  for (let i = 0; i < 400; i++) { const x = hash(i, 1, 1) * 300, z = hash(i, 2, 1) * 300, a = thickness(x, z, 0), b = thickness(x, z, 0.4); assert.ok(a >= 0 && b <= 1 && b >= a); open += a; beside += b; }
  assert.ok(beside > open * 1.5); assert.equal(thickness(3, 4, 0), thickness(3, 4, 0));
});

void test('ground is what the record names; glass, bodies that walk and its own shapes do not stand on it', () => {
  const scene = new THREE.Scene(), plain = mesh('lawn plain'), wall = mesh('wall'), fern = mesh('fern'), pane = mesh('pane', new THREE.MeshStandardMaterial({ transparent: true })), own = mesh('drift'), gone = mesh('gone');
  own.userData.lookGround = true; gone.visible = false; const body = new THREE.SkinnedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); scene.add(plain, wall, fern, pane, own, gone, body);
  const found = findGround(scene, ['lawn *'], ['fern']);
  assert.deepEqual(found.ground, [plain]); assert.deepEqual(found.standing.map((t) => [t.object.name, t.plant]), [['wall', false], ['fern', true]]);
});

void test('nothing is drawn by default, nor on phones; the shader text it edits is there', () => {
  assert.deepEqual(ground.of, []); installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'ground')!, record = resolveLook('phone', { ground: { of: ['*'] } });
  assert.ok(lookFrames().some((x) => x.id === 'ground')); assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'phone'), false);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false, 'only the copies the feature made');
  const lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, {} as LookPatchContext), false);
  for (const name of Object.keys(groundUniforms)) assert.ok(shader.fragmentShader.includes(name), name);
  assert.equal(patch.patch!({ vertexShader: '', fragmentShader: 'void main() {}', uniforms: {} } as unknown as LookShader, {} as LookPatchContext), false);
});

/** A map of flat ground, 32 squares of a quarter metre, on which these squares hold something. */
function flatMap(solid: (i: number, j: number) => boolean, gathered = 1): GroundMap {
  const side = 32, size = 8, cell = (v: number) => Math.floor((v / size + 0.5) * side);
  return { region: { x: 0, z: 0, size, base: 0 }, ready: true, side, height: () => 0, mark: (_x: number, _z: number, c: number) => c === 1 ? gathered : 0, stands: solid, cell } as unknown as GroundMap;
}
const highest = (g: THREE.BufferGeometry | null, where: (i: number, j: number) => boolean) => { let top = -1; const p = g?.attributes.position; for (let k = 0; p && k < p.count; k++) if (where(Math.round((p.getX(k) / 8 + 0.5) * 32 - 0.5), Math.round((p.getZ(k) / 8 + 0.5) * 32 - 0.5))) top = Math.max(top, p.getY(k)); return top; };

void test('heaped sand hides no foot: high only at the wall itself, low where a body can stand, none in a doorway', () => {
  const wall = (_i: number, j: number) => j === 16, along = driftGeometry(flatMap(wall), 0.42);
  assert.ok(highest(along, wall) > 0.1 && highest(along, wall) <= AT_WALL); assert.ok(highest(along, (i, j) => !wall(i, j)) <= UNDERFOOT); assert.ok(highest(along, (_i, j) => j === 18) > 0.02);
  // a gap of a metre and a half in that wall
  const door = (i: number, j: number) => j === 16 && (i < 13 || i > 18), through = driftGeometry(flatMap(door), 0.42);
  assert.ok(highest(through, (i, j) => j === 16 && i > 12 && i < 19) <= 0); assert.ok(highest(through, (i, j) => j === 17 && i < 6) > 0.02);
  // a bay between two ribs is no doorway: a wall closes it
  const bay = (i: number, j: number) => j === 16 || (j > 16 && j < 20 && (i === 10 || i === 16)); assert.ok(highest(driftGeometry(flatMap(bay), 0.42), (i, j) => j === 18 && i === 13) > 0.02);
});

void test('strewn rocks become stone where they lay: as many, as large, and given back as they were', () => {
  const a = new THREE.BoxGeometry(1.2, 0.3, 0.8).rotateY(0.5).translate(2, 0.1, 0), b = new THREE.BoxGeometry(0.2, 0.18, 0.2).translate(-1, 0.05, 1), was = new THREE.BufferGeometry();
  was.setAttribute('position', new THREE.Float32BufferAttribute([...a.toNonIndexed().attributes.position.array, ...b.toNonIndexed().attributes.position.array], 3)); was.computeBoundingBox();
  assert.equal(bodiesOf(was).length, 2);
  const now = restone(was, [new THREE.Color('#5b5049')], 900), x = was.boundingBox!, y = now.boundingBox!; assert.ok(bodiesOf(now).length > 2, 'the slab is a pile of beds');
  for (const k of ['x', 'z'] as const) { assert.ok(Math.abs(x.min[k] - y.min[k]) < 0.4, k); assert.ok(Math.abs(x.max[k] - y.max[k]) < 0.4, k); }
  assert.ok(Math.abs(y.max.y - x.max.y) < 0.01 && y.min.y < x.min.y - 0.05, 'as high as it was, and deeper in the ground');
  assert.ok(now.attributes.position.count / 3 <= 900);
  const own = new THREE.MeshStandardMaterial(), field = new THREE.InstancedMesh(was, own, 3), drawn = mesh('ripples', own), shape = drawn.geometry, scene = new THREE.Scene(), strewn = new Strewn(); scene.add(field, drawn);
  strewn.dress([field], [drawn], ['#5b5049']); strewn.dress([field], [drawn], ['#5b5049']); assert.notEqual(field.geometry, was); assert.equal((drawn.material as THREE.Material).visible, false);
  const pool = new THREE.InstancedMesh(field.geometry, field.material, 3); scene.add(pool);
  strewn.dispose(scene); for (const m of [field, pool]) { assert.equal(m.geometry, was); assert.equal(m.material, own); } assert.equal(drawn.geometry, shape); assert.equal(drawn.material, own);
});

void test('no stone it adds stands higher than a foot steps over', () => {
  for (const c of CLASSES) for (let k = 0; k < 40; k++) { const size = c.least + (c.most - c.least) * (k / 39), sunk = Math.max(0.06, 1.3 - STEP / size); assert.ok(size * (0.42 - sunk + 0.95) <= STEP + 0.02, `${size}`); }
});

void test('the ground is drawn again for what was built or moved, not for what moves by itself or is only sorted', () => {
  const box = (x: number) => { const m = mesh('thing'); m.position.x = x; m.updateMatrixWorld(true); return m; };
  const wall = box(0), fan = box(100), pool = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 4), m = new THREE.Matrix4();
  [1, 2, 3, 40].forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 1))); const all = [wall, fan, pool], still = new Still();
  still.look(all, 0, 0); assert.ok(still.changed().length > 0); still.drew(); assert.deepEqual(still.changed(), []);
  [40, 3, 1, 2].forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 1))); pool.instanceMatrix.needsUpdate = true;
  still.look(all, 0, 2000); assert.deepEqual(still.changed(), [], 'the same places in another order');
  pool.setMatrixAt(0, m.makeTranslation(50, 0, 1)); pool.instanceMatrix.needsUpdate = true;
  still.look(all, 0, 4000); assert.ok(still.changed().length > 0 && still.changed().every((c) => c.x0 === 32), 'one copy moved: only its own square'); still.drew();
  let redrawn = 0; for (let t = 0; t < 300; t++) { fan.position.x += 1; fan.updateMatrixWorld(true); still.look(all, 0, 6000 + t * 2000); if (still.changed().length) { redrawn++; still.drew(); } }
  assert.ok(redrawn <= 1, `drawn ${redrawn} times for a thing that never rests`); assert.ok(still.restless(fan) && !still.restless(wall));
  still.look(all, 0, 6000 + 299 * 2000 + patience(300)); assert.ok(still.changed().length > 0, 'and once more when it rests');
  still.drew(); wall.position.x = 5; wall.updateMatrixWorld(true); still.look(all, 0, 2e6); assert.equal(still.changed().length, 2, 'a wall moved once counts at once: where it was and where it is');
});
void test('sand worked out in tiles is the sand worked out at once, without a seam', () => {
  const map = flatMap((_i, j) => j === 16), run = (w: Generator<void, THREE.BufferGeometry | null>) => { for (;;) { const s = w.next(); if (s.done) return s.value!; } };
  const points = (g: THREE.BufferGeometry) => { const p = g.attributes.position, n = g.attributes.normal, out = new Set<string>(); for (let i = 0; i < p.count; i++) out.add([p.getX(i), p.getY(i), p.getZ(i), n.getX(i), n.getY(i), n.getZ(i)].map((v) => v.toFixed(5)).join()); return out; };
  const whole = points(driftGeometry(map, 0.42)!), tiles = new Set([...points(run(driftTile(map, 0.42, 0, 0, 16, 32))), ...points(run(driftTile(map, 0.42, 16, 0, 32, 32)))]);
  assert.deepEqual([...tiles].sort(), [...whole].sort());
});

void test('a plant the page grows itself is a plant to the ground: its published drawing says where, the grown mesh beside it that it is one', () => {
  const scene = new THREE.Scene(), kinds = new THREE.Group(), pot = (undrawn: boolean) => { const m = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 2); m.name = 'instances:kit/2|0123:{}::0'; m.userData.undrawn = undrawn; return m; };
  const grown = new THREE.BatchedMesh(4, 100, 100, new THREE.MeshStandardMaterial()); grown.name = 'grown forms'; const hidden = pot(true), drawn = pot(false); kinds.add(hidden, drawn, grown); scene.add(kinds);
  const plant = (o: THREE.Object3D) => findGround(scene, [], (WORLD_LOOKS['verdelis-eden-1'].ground as { plants: string[] }).plants).standing.find((s) => s.object === o)?.plant;
  assert.equal(plant(hidden), true); assert.equal(plant(drawn), false); assert.equal(plant(grown), undefined);
});

void test('what the ground lays round the camera is not in the picture glass mirrors, and does not ask for a new one', () => {
  const scene = new THREE.Scene(), wall = mesh('wall'), record = resolveLook('full', { subjects: { box: [-20, 0, -20, 20, 10, 20] } }), at = new THREE.Vector3(0, 2, 0); wall.scale.setScalar(9); wall.position.x = 12; scene.add(wall); scene.updateMatrixWorld(true);
  const before = chooseSubjects(scene, record, at); assert.notEqual(before.key, '');
  const sand = new THREE.Group(), tile = mesh('look ground drift'); sand.userData.lookGround = true; tile.scale.setScalar(30); tile.position.x = 25; sand.add(tile); scene.add(sand); scene.updateMatrixWorld(true);
  const after = chooseSubjects(scene, record, at); assert.equal(after.key, before.key); assert.ok(after.left.includes(tile));
});
