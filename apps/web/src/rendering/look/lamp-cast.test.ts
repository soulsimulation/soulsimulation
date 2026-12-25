import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CastBodies, castRect, columnsOf, coverOf, LampCast, lampChannels, lampsFor } from './lamp-cast.ts';
import { lampGives, lampLaw, VolumeFill, volumeGrid, type VolumeLamp } from './light-volume.ts';
import type { LookPassContext } from './registry.ts';
import { ScreenShade, screenShade } from './screen-shade.ts';

const law = lampLaw({ reach: 28, soft: 2, limit: 0.3 }), lamp = (x: number, y: number, z: number, weight = 1): VolumeLamp => ({ x, y, z, weight, radius: 0.5, from: 'subject' });
const thing = (w: number, h: number, d: number, at: [number, number, number], casts = true) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshStandardMaterial()); m.position.set(...at); m.castShadow = casts; return m; };
const sceneOf = (...all: THREE.Object3D[]) => { const s = new THREE.Scene(); s.add(...all); s.updateMatrixWorld(true); return s; };

void test('a body takes the light of its strongest lamp; where all give the same, nothing falls', () => {
  const [one, ...none] = lampsFor({ x: 0, y: 0.2, z: 0 }, 0.2, [lamp(2, 1, 0)], law); assert.equal(one.lamp, 0); assert.equal(none.length, 0); assert.ok(one.much > 0.99);
  const ring = [0, 1, 2, 3, 4, 5].map((i) => lamp(6 * Math.cos(i * Math.PI / 3), 1, 6 * Math.sin(i * Math.PI / 3)));
  assert.equal(lampsFor({ x: 0, y: 0.2, z: 0 }, 0.2, ring, law).length, 0);
  assert.equal(lampsFor({ x: 2.1, y: 1, z: 0 }, 0.2, [lamp(2, 1, 0)], law).length, 0, 'none from a lamp it stands in');
  assert.equal(lampsFor({ x: 0, y: 3, z: 0 }, 0.2, [lamp(2, 1, 0)], law).length, 0, 'none from a lamp well below it');
  assert.equal(lampsFor({ x: 0, y: 0, z: 0 }, 0.2, [lamp(40, 1, 0)], law).length, 0, 'none from beyond its reach');
});

void test('the law is the one the light volume is filled by', () => {
  const box = [0, 0, 0, 40, 10, 20] as const, options = { reach: 28, soft: 2, limit: 0.3, cell: 2 }, at = lamp(20, 5, 10, 0.7), fill = new VolumeFill(box, [at], options), { nx, ny, dx, dy, dz } = volumeGrid(box, 2); fill.step();
  for (const [i, j, k] of [[8, 2, 4], [13, 2, 6], [5, 1, 5]]) {
    const d2 = (at.x - (i + 0.5) * dx) ** 2 + (at.y - (j + 0.5) * dy) ** 2 + (at.z - (k + 0.5) * dz) ** 2, s = lampGives(law, at.weight, d2), held = fill.cells[((k * ny + j) * nx + i) * 4 + 3];
    assert.ok(Math.abs(s * law.limit / (law.limit + s) / held - 1) < 0.01, `${s} against ${held}`);
  }
});

void test('on the way from lamp to lamp no shade jumps', () => {
  const lamps = [lamp(0, 1, 2), lamp(5, 1, -2, 0.8), lamp(10, 1, 2), lamp(15, 1.4, -2, 1.3)]; let last = new Map<number, number>(), most = 0;
  for (let i = 0; i <= 3000; i++) {
    const now = new Map(lampsFor({ x: 15 * i / 3000, y: 0.2, z: 0 }, 0.2, lamps, law).map((p) => [p.lamp, p.much]));
    if (i) for (const k of new Set([...now.keys(), ...last.keys()])) most = Math.max(most, Math.abs((now.get(k) ?? 0) - (last.get(k) ?? 0)));
    last = now;
  }
  assert.ok(most < 0.02, `${most} in a step of 5 mm`);
});

void test('lamps beside each other have channels of their own', () => {
  const at = [[0, 0], [1, 0], [0, 1], [1, 1], [20, 0], [21, 0], [20, 1], [21, 1]].map(([x, z]) => ({ x, y: 1, z })), of = lampChannels(at);
  assert.equal(new Set(of.slice(0, 4)).size, 4); assert.equal(new Set(of.slice(4)).size, 4);
});

void test('the part of the picture holds the whole shade, also of one that goes past the eye', () => {
  const eye = new THREE.PerspectiveCamera(50, 16 / 9, 0.1, 100); eye.position.set(0, 1, 5); eye.lookAt(0, 0, 0); eye.updateMatrixWorld(); const to = new THREE.Matrix4().multiplyMatrices(eye.projectionMatrix, eye.matrixWorldInverse), rect = new THREE.Vector4(), a = new THREE.Vector3(0.5, 0.2, 0), b = new THREE.Vector3(-1.5, -0.3, 1);
  assert.equal(castRect(a, 0.2, b, 0.6, to, rect), true);
  for (let i = 0; i <= 20; i++) for (const [x, y, z] of [[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]]) {
    const r = 0.2 + 0.4 * i / 20, p = new THREE.Vector3().lerpVectors(a, b, i / 20).add(new THREE.Vector3(x, y, z).multiplyScalar(r)).project(eye);
    assert.ok(p.x >= rect.x - 1e-6 && p.x <= rect.z + 1e-6 && p.y >= rect.y - 1e-6 && p.y <= rect.w + 1e-6);
  }
  assert.ok((rect.z - rect.x) * (rect.w - rect.y) < 1.2, 'and little more');
  assert.equal(castRect(new THREE.Vector3(0, 0, 9), 0.2, new THREE.Vector3(0, 0, 12), 0.5, to, rect), false, 'behind the eye');
  assert.equal(castRect(new THREE.Vector3(30, 0, 0), 0.2, new THREE.Vector3(33, 0, 0), 0.5, to, rect), false, 'beside the picture');
  assert.equal(castRect(new THREE.Vector3(0, 0, 0), 0.2, new THREE.Vector3(0, 1, 9), 0.5, to, rect), true); assert.ok(rect.w === 1 || rect.y === -1, 'what goes past the eye reaches the picture\'s side');
});

void test('bodies are the small things that throw a shadow: the whole of one with parts, each copy, and none of a lamp or a wall', () => {
  const eye = new THREE.Vector3(), stone = thing(0.4, 0.4, 0.4, [2, 0.2, 0]), wall = thing(40, 3, 0.2, [0, 1.5, -6]), quiet = thing(0.4, 0.4, 0.4, [3, 0.2, 0], false), glows = thing(0.4, 0.4, 0.4, [4, 0.2, 0]), far = thing(0.4, 0.4, 0.4, [60, 0.2, 0]);
  const table = new THREE.Group(); table.userData.entity = 'table'; table.add(thing(1, 0.1, 1, [0, 0.7, 0]), thing(0.1, 0.7, 0.1, [0, 0.35, 0])); table.position.set(-3, 0, 0);
  const many = new THREE.InstancedMesh(new THREE.BoxGeometry(0.3, 0.3, 0.3), new THREE.MeshStandardMaterial(), 3); many.castShadow = true; for (let i = 0; i < 3; i++) many.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i === 2 ? 70 : i, 0, 4));
  const scene = sceneOf(stone, wall, quiet, glows, far, table, many), all = new CastBodies(); all.look(scene, eye, (m) => m === glows, 0, true);
  const now = [...all.now(Infinity)]; assert.equal(now.length, 4);
  const t = now.find((b) => b.at.x === -3)!; assert.ok(Math.abs(t.at.y - 0.375) < 1e-6 && Math.abs(t.wide / t.high - 0.5 / 0.375) < 1e-6 && t.wide < 0.35, 'and light passes under a table');
  stone.position.x = 2.5; stone.updateMatrixWorld(); assert.ok([...all.now(0)].some((b) => b.at.x === 2.5), 'it goes with the thing at once');
  stone.removeFromParent(); all.look(scene, eye, () => false, 100); assert.equal(all.count, 4, 'the search has its pause'); all.look(scene, eye, () => false, 5000); assert.equal([...all.now(1)].length, 4, 'the stone is gone, and what was a lamp counts now');
});

void test('a body keeps off as much light as what is there of it', () => {
  const of = (g: THREE.BufferGeometry) => { g.computeBoundingBox(); return coverOf([{ shape: g, at: null }], g.boundingBox!); };
  assert.ok(Math.abs(of(new THREE.SphereGeometry(0.3, 48, 32)) - 1) < 0.08, 'a ball is itself'); assert.ok(Math.abs(of(new THREE.BoxGeometry(1, 2, 0.5)) - 1.128) < 0.01, 'a box is a little more');
  const legs = [[0, 0], [1, 0], [0, 1], [1, 1]].map(([x, z]) => ({ shape: new THREE.BoxGeometry(0.05, 1, 0.05), at: new THREE.Matrix4().makeTranslation(x, 0.5, z) }));
  assert.ok(coverOf(legs, new THREE.Box3(new THREE.Vector3(-0.025, 0, -0.025), new THREE.Vector3(1.025, 1, 1.025))) < 0.5, 'four thin legs are little');
});

void test('a tree throws the shade of its trunk: the lowest metres in columns, and of a building nothing', () => {
  const trunk = new THREE.CylinderGeometry(0.4, 0.4, 8, 32, 40), place = new THREE.Matrix4().makeTranslation(5, 4, 0); trunk.computeBoundingBox(); const all = columnsOf(trunk, place); assert.ok(all.length >= 1 && all.length <= 4, `${all.length} columns`); assert.ok(all.every((c) => c.on), 'it goes on above them'); const low = new THREE.CylinderGeometry(2, 2, 2.4, 32, 12); low.computeBoundingBox(); assert.ok(columnsOf(low, place).every((c) => !c.on), 'this one ends there');
  for (const c of all) { const at = c.at.clone().applyMatrix4(place); assert.ok(Math.hypot(at.x - 5, at.z) < 0.4 && at.y > 1.4 && at.y < 1.7 && c.high > 1 && c.high < 1.9 && c.wide > 0.1 && c.wide < 0.5); }
  const tree = new THREE.Mesh(trunk, new THREE.MeshStandardMaterial()), hall = thing(80, 30, 60, [0, 15, 0]), bodies = new CastBodies(); tree.position.set(5, 4, 0); tree.castShadow = true;
  bodies.look(sceneOf(tree, hall), new THREE.Vector3(), () => false, 0, true); assert.equal(bodies.count, all.length);
  tree.position.x = 9; tree.updateMatrixWorld(); for (const b of bodies.now(0)) assert.ok(Math.abs(b.at.x - 9) < 0.4, 'they stand where it stands');
});

void test('a box that is turned about its height is no wider for it', () => {
  const box = thing(0.4, 0.4, 0.4, [0, 0.2, 0]), all = new CastBodies(); box.rotation.y = Math.PI / 4; all.look(sceneOf(box), new THREE.Vector3(), () => false, 0, true);
  const [b] = all.now(0); assert.ok(Math.abs(b.wide - 0.2 * Math.sqrt(4 / Math.PI)) < 1e-3 && b.here === 0); assert.equal([...all.now(0.25)][0].here, 0.5, 'its shade comes in half a second');
});

void test('when there are more things than places the smallest go first, and their shade has run out by then', () => {
  const cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(60, 1, 0.1, 100); camera.position.set(0, 2, 8); camera.lookAt(0, 0, 0); camera.updateMatrixWorld();
  cast.bodies.look(sceneOf(...[0.8, 0.7, 0.6, 0.5, 0.49, 0.2].map((w, i) => thing(w, w, w, [i - 3, w / 2, 0]))), camera.position, () => false, 0, true);
  const ctx = { camera, dt: 0, shot: true, groundHeight: () => 0 }, lamps = [lamp(0, 1.5, -3)];
  assert.equal(cast.plan(ctx, lamps, law, 48), 6); assert.deepEqual(cast.stats, { bodies: 6, shades: 6 });
  const strength = () => Array.from({ length: cast.stats.shades }, (_, i) => ((cast as unknown as { parts: THREE.InstancedBufferAttribute[] }).parts[3]).getW(i));
  const all = strength(); assert.equal(cast.plan(ctx, lamps, law, 4), 4); const few = strength();
  assert.ok(few[0] === all[0] && few[3] < 0.1 * all[3], `${few} of ${all}`); cast.dispose();
});

void test('things throw the lamps\' shade only at night, in a world that asks for it and has lamps', () => {
  const drawn: string[] = [], walks: number[] = [], scene = sceneOf(thing(0.4, 0.4, 0.4, [0, 0.2, 0])), camera = new THREE.PerspectiveCamera(); camera.position.set(0, 1, 5); camera.updateMatrixWorld();
  const renderer = { extensions: { has: () => true }, getPixelRatio: () => 1, autoClear: false, getClearAlpha: () => 1, getClearColor: (c: THREE.Color) => c.set(0x123456), setClearColor: (c: THREE.Color | number, a: number) => { drawn.push(`clear ${typeof c === 'number' ? c : c.getHex()} ${a}`); }, setRenderTarget: () => {}, render: () => { drawn.push('cast'); } };
  const ctx = (cast: number) => ({ renderer, scene, camera, dt: 0, uniforms: {}, shot: true, groundHeight: () => 0, record: { subjects: { lamps: [] }, occlusion: { ...screenShade, strength: 1, cast } },
    map: () => new THREE.WebGLRenderTarget(4, 4, { count: 2 }), fill: (m: THREE.ShaderMaterial) => { if (m.fragmentShader.includes('uCast;')) walks.push(m.uniforms.uCast.value as number); } }) as unknown as LookPassContext;
  const shade = new ScreenShade(ctx(1)), lamps = { all: [lamp(1, 1, 0)], law };
  shade.draw(ctx(1), 1, lamps); assert.deepEqual(drawn, ['clear 0 0', 'cast', 'clear 1193046 1']); assert.equal(renderer.autoClear, false);
  shade.draw(ctx(1), 0, lamps); shade.draw(ctx(0), 1, lamps); shade.draw(ctx(1), 1, { all: [], law }); shade.draw(ctx(1), 1); assert.equal(drawn.length, 3);
  shade.draw(ctx(1), 0.5, lamps); shade.dispose(); assert.deepEqual(walks, [1, 0, 0, 0, 0, 0.5]); assert.equal(screenShade.cast, 0);
});

void test('after a jump of the eye it looks at once, though no time went by', () => {
  const near = thing(0.4, 0.4, 0.4, [0, 0.2, 0]), far = thing(0.4, 0.4, 0.4, [60, 0.2, 0]), scene = sceneOf(near, far), all = new CastBodies(), seen = () => [...all.now(0)].map((b) => Math.round(b.at.x));
  all.look(scene, new THREE.Vector3(0, 1, 3), () => false, 0, true); assert.deepEqual(seen(), [0]);
  all.look(scene, new THREE.Vector3(1, 1, 3), () => false, 0, true); assert.deepEqual(seen(), [0]);
  all.look(scene, new THREE.Vector3(60, 1, 3), () => false, 0, true); assert.ok(seen().includes(60));
});

void test('the plants of a batch throw a shade, each copy its own; what is marked as not drawn, or taken out, does not', () => {
  const batch = new THREE.BatchedMesh(8, 200, 400, new THREE.MeshStandardMaterial()), pot = new THREE.BoxGeometry(100, 200, 100), low = new THREE.SphereGeometry(100, 8, 6), unit = 0.002; // as grown plants keep their points: large numbers, small scale
  const kinds = [batch.addGeometry(pot), batch.addGeometry(low)], at = (i: number, x: number, s = 1) => batch.setMatrixAt(i, new THREE.Matrix4().compose(new THREE.Vector3(x, 0.2 * s, 0), new THREE.Quaternion(), new THREE.Vector3(unit * s, unit * s, unit * s)));
  const [a, b, c, hidden] = [kinds[0], kinds[1], kinds[0], kinds[1]].map((k) => batch.addInstance(k)); at(a, 0); at(b, 3); at(c, 6, 2); at(hidden, 9); batch.setVisibleAt(hidden, false); batch.castShadow = true;
  const old = thing(0.4, 0.4, 0.4, [0, 0.2, 0]); old.userData.undrawn = true;
  const scene = sceneOf(old), all = new CastBodies(), seen = () => [...all.now(1e3)].map((h) => [Math.round(h.at.x), +h.wide.toFixed(2), +h.high.toFixed(2)]).sort((p, q) => p[0] - q[0]); scene.add(batch); scene.updateMatrixWorld(true);
  all.look(scene, new THREE.Vector3(0, 1, 3), () => false, 0, true); const [one, two, three, ...more] = seen(); assert.equal(more.length, 0, 'three of them');
  assert.deepEqual([one[0], two[0], three[0]], [0, 3, 6]); assert.ok(Math.abs(one[1] - 0.113) < 0.01 && Math.abs(one[2] - 0.226) < 0.01, `a box: ${one}`); assert.ok(Math.abs(two[1] - 0.2) < 0.03 && Math.abs(two[2] - 0.2) < 0.03, `a ball: ${two}`); assert.ok(Math.abs(three[2] / one[2] - 2) < 0.05, 'twice as large');
  batch.deleteInstance(b); assert.deepEqual(seen().map((h) => h[0]), [0, 6], 'gone before the next search');
});

void test('walking and turning past far more things than may throw a shade at once, none jumps on or off', () => {
  const things = Array.from({ length: 90 }, (_, i) => thing(0.3 + 0.1 * (i % 4), 0.3 + 0.1 * (i % 3), 0.3, [i * 0.45, 0.2, (i % 5) * 0.8 - 1.6])), scene = sceneOf(...things), lamps = [2, 9, 15, 22, 30, 37].map((x, i) => lamp(x, 1, i % 2 ? 2.5 : -2.5, 0.8 + 0.1 * i));
  const cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(55, 16 / 9, 0.1, 100), most = 12, seen = new Map<string, number>(); let step = 0, worst = 0, crowded = 0;
  for (let k = 0; k < 900; k++) {
    camera.position.set(k * 0.03, 1.5, 5); camera.lookAt(camera.position.x + 6 * Math.sin(k / 90), 0.3, -1); camera.updateMatrixWorld(true); camera.updateProjectionMatrix();
    cast.bodies.look(scene, camera.position, () => false, k * 16.7, true); const now = new Map<string, number>();
    assert.ok(cast.plan({ camera, dt: 0.0167, shot: false, groundHeight: () => 0 }, lamps, law, most) <= 3 * (most + 15), 'none is cut off for want of room');
    for (const { at, here, lit } of cast.bodies.now(0)) for (const { lamp: l, much } of lit!.pairs) now.set(`${at.x.toFixed(2)},${at.z.toFixed(2)},${l}`, much * here * lit!.rank * lit!.far);
    if (k > 60) for (const key of new Set([...seen.keys(), ...now.keys()])) { step = Math.abs((now.get(key) ?? 0) - (seen.get(key) ?? 0)); if (step > worst) worst = step; }
    seen.clear(); for (const [key, v] of now) seen.set(key, v); crowded = Math.max(crowded, cast.stats.bodies);
  }
  assert.ok(crowded <= most + 16 && crowded >= most - 2, `${crowded} at once`); assert.ok(worst < 0.05, `a shade changed by ${worst.toFixed(3)} from one picture to the next`);
});

void test('where more stands near lamps than may throw a shade, what walks keeps its own among large still things', () => {
  // trunks of 0.9 x 2.8 m, 5 to 9 m from the eye, and a small thing that walks 6 m from it
  const trunks = Array.from({ length: 40 }, (_, i) => thing(0.9, 2.8, 0.9, [(i % 10) * 1.6 - 7, 1.4, -Math.floor(i / 10) * 1.3])), small = thing(0.35, 0.3, 0.35, [0, 0.15, 1]), scene = sceneOf(...trunks, small);
  const lamps = [-6, -2, 2, 6].map((x) => lamp(x, 1.2, 2.4, 1)), cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(60, 16 / 9, 0.1, 100); camera.position.set(0, 1.5, 6.5); camera.lookAt(0, 0.8, 0); camera.updateMatrixWorld(true);
  const rank = () => [...cast.bodies.now(0)].find((b) => b.high < 0.3)!.lit!.rank, run = (frames: number, walks: boolean) => { for (let k = 0; k < frames; k++) { if (walks) { small.position.x += 0.02; small.updateMatrixWorld(true); } cast.bodies.look(scene, camera.position, () => false, (clock += 33), true); cast.plan({ camera, dt: 0.033, shot: false, groundHeight: () => 0 }, lamps, law, 12); } };
  let clock = 0; run(90, false); const stood = rank(); run(90, true); const walked = rank(); run(150, false); const rests = rank();
  assert.ok(stood < 0.05, `still among 40 trunks: ${stood}`); assert.ok(walked > 0.9, `walking: ${walked}`); assert.ok(rests > 0.9, `it stops for five seconds and keeps its shade: ${rests}`);
});

void test('three lamps on one side of a tree: behind it most of their light is gone, not that of two', () => {
  const lamps = [lamp(-1, 1, 5), lamp(-5, 1, 4.6), lamp(3.4, 1, 6.6), lamp(14, 1, -9, 0.6)], pairs = lampsFor({ x: 0, y: 1, z: 0 }, 0.5, lamps, law); assert.deepEqual(pairs.map((p) => p.lamp).sort(), [0, 1, 2]);
  const taken = pairs.reduce((s, p) => s + p.much * p.part, 0); assert.ok(taken > 0.6, `${taken} of the light`);
});

void test('a lamp that is moved takes its shades along softly; one that comes and one that goes change no other', () => {
  const things = Array.from({ length: 12 }, (_, i) => thing(0.4, 0.4, 0.4, [(i % 4) * 1.2 - 1.8, 0.2, Math.floor(i / 4) * 1.2 - 1])), scene = sceneOf(...things), cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(60, 16 / 9, 0.1, 100); camera.position.set(0, 3, 7); camera.lookAt(0, 0, 0); camera.updateMatrixWorld(true);
  let lamps: VolumeLamp[] = [lamp(-3.5, 1, 0), lamp(3.5, 1, 1), lamp(0, 1.2, -4)], seen = new Map<string, [number, number]>(), turned = 0, stepped = 0;
  for (let k = 0; k < 420; k++) {
    if (k === 120) lamps = lamps.map((l, i) => i ? l : { ...l, x: l.x + 0.6, z: l.z + 1.2 }); if (k === 270) lamps = [...lamps, lamp(20, 1, 20)];
    cast.bodies.look(scene, camera.position, () => false, k * 33, true); const n = cast.plan({ camera, dt: 0.033, shot: false, groundHeight: () => 0 }, lamps, law, 48), now = new Map<string, [number, number]>(), [, balls, from, more] = (cast as unknown as { parts: THREE.InstancedBufferAttribute[] }).parts;
    for (let i = 0; i < n; i++) { const key = `${balls.getX(i).toFixed(1)},${balls.getZ(i).toFixed(1)},${from.getX(i) < -1 ? 'a' : from.getX(i) > 1 ? 'b' : 'c'}`; now.set(key, [Math.atan2(balls.getZ(i) - from.getZ(i), balls.getX(i) - from.getX(i)), more.getW(i)]); }
    if (k > 60) for (const [key, [way, much]] of now) { const was = seen.get(key) ?? [way, 0]; turned = Math.max(turned, Math.abs(way - was[0])); stepped = Math.max(stepped, Math.abs(much - was[1])); }
    seen = now;
  }
  assert.ok(seen.size >= 12, `${seen.size} shades`); assert.ok(turned < 0.04, `a shade turned by ${turned.toFixed(3)} from one picture to the next`); assert.ok(stepped < 0.05, `a shade changed by ${stepped.toFixed(3)}`);
});

void test('a new list of lamps changes nothing but the lamps that changed: near ones do not swap, each keeps its channel, one that comes or goes does so softly', () => {
  const things = Array.from({ length: 12 }, (_, i) => thing(0.4, 0.4, 0.4, [(i % 4) * 1.2 - 1.8, 0.2, Math.floor(i / 4) * 1.2 - 1])), scene = sceneOf(...things), cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(60, 16 / 9, 0.1, 100); camera.position.set(0, 3, 7); camera.lookAt(0, 0, 0); camera.updateMatrixWorld(true);
  const still = [lamp(-3.5, 1, 0), lamp(-3.5, 1, 1.1), lamp(3.5, 1, 1), lamp(4.4, 1, 1.8), lamp(0, 1.2, -4), lamp(9, 1, 9)]; let lamps = still, last = new Map<string, number>(), channel = new Map<string, number>(), stepped = 0, moved = 0;
  for (let k = 0; k < 400; k++) {
    if (k === 100) lamps = [lamp(12, 1, 12), ...[...still].reverse()]; if (k === 180) lamps = [lamp(-1, 1, 4), ...still]; if (k === 290) lamps = still.map((l) => ({ ...l }));
    cast.bodies.look(scene, camera.position, () => false, k * 33, true); const n = cast.plan({ camera, dt: 0.033, shot: false, groundHeight: () => 0 }, lamps, law, 48), now = new Map<string, number>(), [, balls, from, more, to] = (cast as unknown as { parts: THREE.InstancedBufferAttribute[] }).parts;
    for (let i = 0; i < n; i++) { const key = [balls.getX(i), balls.getZ(i), from.getX(i), from.getZ(i)].map((v) => v.toFixed(2)).join(' '), c = [to.getX(i), to.getY(i), to.getZ(i), to.getW(i)].indexOf(1); now.set(key, more.getW(i)); if (channel.has(key) && channel.get(key) !== c) moved++; channel.set(key, c); }
    if (k > 60) for (const key of new Set([...now.keys(), ...last.keys()])) stepped = Math.max(stepped, Math.abs((now.get(key) ?? 0) - (last.get(key) ?? 0)));
    last = now;
  }
  assert.ok(last.size >= 12, `${last.size} shades`); assert.equal(moved, 0, `${moved} shades went over to another channel`); assert.ok(stepped < 0.05, `a shade changed by ${stepped.toFixed(3)} from one picture to the next`);
});

void test('a plant that is drawn finer from near by, or whose copy is given up, hands its shade over softly', () => {
  // two stems in one shape, 5 m high; coarse and fine they stand a little differently and are cut into columns anew
  const stems = (sides: number, off: number) => { const parts = [-0.55, 0.45].map((x, i) => new THREE.CylinderGeometry(0.12, 0.2, 5, sides, 24).translate(x + off, 2.5, 0.3 * i - off).toNonIndexed()), g = new THREE.BufferGeometry(); for (const name of ['position', 'normal', 'uv']) { const all = parts.map((p) => p.attributes[name]); g.setAttribute(name, new THREE.BufferAttribute(Float32Array.from(all.flatMap((a) => [...a.array])), all[0].itemSize)); } return g; };
  const batch = new THREE.BatchedMesh(4, 20000, 0, new THREE.MeshStandardMaterial()), [far, near] = [stems(5, 0), stems(12, 0.12)].map((g) => batch.addGeometry(g)), copy = batch.addInstance(far), scene = sceneOf(new THREE.Group()); batch.setMatrixAt(copy, new THREE.Matrix4()); batch.castShadow = true; scene.add(batch); scene.updateMatrixWorld(true);
  const cast = new LampCast('', {}), camera = new THREE.PerspectiveCamera(60, 16 / 9, 0.1, 100), lamps = [lamp(3, 1.4, 1, 1), lamp(-14, 1.4, 2, 1)]; camera.position.set(0, 1.5, 5); camera.lookAt(0, 0.5, 0); camera.updateMatrixWorld(true);
  // what falls on spots of the ground beside the stems: of each lamp the darkest shade
  const spots = Array.from({ length: 60 }, (_, i) => new THREE.Vector3(-0.8 - 0.25 * (i % 10), 0, -1.6 + 0.4 * Math.floor(i / 10))), ray = new THREE.Vector3(), to = new THREE.Vector3();
  const shade = () => { const held = [...cast.bodies.now(0)]; return spots.map((p) => lamps.reduce((sum, l, i) => sum + Math.max(0, ...held.map(({ at, wide, here, lit }) => { const much = lit?.pairs.find((q) => q.lamp === i)?.much ?? 0; ray.set(l.x, l.y, l.z).sub(p); to.copy(at).sub(p); const t = to.dot(ray) / ray.lengthSq(); return t > 0 && t < 1 ? much * here * (lit?.rank ?? 0) * (lit?.far ?? 0) * Math.max(0, 1 - to.addScaledVector(ray, -t).setY(0).length() / (2 * wide)) : 0; })), 0)); };
  let was: number[] | null = null, worst = 0; const run = (from: number, frames: number) => { for (let k = from; k < from + frames; k++) { cast.bodies.look(scene, camera.position, () => false, k * 33, true); cast.plan({ camera, dt: 0.033, shot: false, groundHeight: () => 0 }, lamps, law, 12); const now = shade(); now.forEach((v, i) => { worst = Math.max(worst, Math.abs(v - (was?.[i] ?? v))); }); was = now; } return was!; };
  const before = run(0, 60), all = before.reduce((a, b) => a + b, 0); assert.ok(all > 5, `it throws a shade: ${all}`); worst = 0;
  batch.setGeometryIdAt(copy, near); let least = Infinity; for (let k = 60; k < 130; k++) least = Math.min(least, run(k, 1).reduce((a, b) => a + b, 0));
  assert.ok(worst < 0.09, `another shape: a spot changed by ${worst.toFixed(3)} in one picture`); assert.ok(least > 0.8 * all, `and its shade does not go away for it: ${least} of ${all}`);
  assert.ok(![...cast.bodies.now(0)].some((b) => b.alive), 'nor does it count as something that walks');
  worst = 0; batch.deleteInstance(copy); const last = run(130, 60); assert.ok(worst < 0.09, `given up: ${worst.toFixed(3)}`); assert.equal(last.reduce((a, b) => a + b, 0), 0); assert.equal(cast.bodies.count, 0);
});
