import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SunShadowCache } from '../SunShadowCache.ts';
import { castersOf, fitSun, StillSun, SUN_STEP } from './still-sun.ts';

const BOX = [-108, -3, -76, 108, 58, 76] as const, WIDE = 3840, HIGH = 2880;
const sunAt = (up: number, round = 20): [number, number, number] => { const u = up * Math.PI / 180, r = round * Math.PI / 180; return [Math.cos(u) * Math.sin(r), Math.sin(u), -Math.cos(u) * Math.cos(r)]; };

/** A renderer that only notes which shadow map is cleared and what is drawn into it. */
function rig() {
  const passes: { light: string; cleared: boolean; drawn: string[] }[] = [], names = new Map<THREE.Light, string>();
  const renderer = { capabilities: { maxTextureSize: 8192 }, clear() { passes.at(-1)!.cleared = true; } } as unknown as THREE.WebGLRenderer;
  const map = { autoUpdate: false, needsUpdate: false, render(lights: THREE.DirectionalLight[], root: THREE.Object3D) {
    if (!this.autoUpdate && !this.needsUpdate) return;
    for (const l of lights) {
      if (!l.shadow.autoUpdate && !l.shadow.needsUpdate) continue;
      const drawn: string[] = []; passes.push({ light: names.get(l) ?? 'still', cleared: false, drawn }); renderer.clear(); l.shadow.updateMatrices(l); l.shadow.needsUpdate = false;
      const walk = (o: THREE.Object3D) => { if (!o.visible) return; const m = o as THREE.Mesh; if (m.isMesh && m.castShadow) drawn.push(Number.isFinite(m.geometry.drawRange.count) ? `${m.name} ${m.geometry.drawRange.start}+${m.geometry.drawRange.count}` : m.name); o.children.forEach(walk); };
      walk(root);
    }
    this.needsUpdate = false;
  } };
  Object.assign(renderer, { shadowMap: map });
  const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(), baked = new THREE.DirectionalLight(); names.set(sun, 'sun'); names.set(baked, 'page'); baked.shadow.autoUpdate = false; baked.shadow.needsUpdate = true;   // as daylight.ts leaves it
  Object.assign(sun.shadow.camera, { left: -48, right: 48, top: 48, bottom: -48 }); scene.add(sun, sun.target, baked, baked.target);
  const mesh = (name: string, triangles = 2) => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(9 * triangles), 3)); const m = new THREE.Mesh(g); m.name = name; m.castShadow = true; scene.add(m); return m; };
  const tree = mesh('tree'), still = [mesh('house', 400_000), tree], state = { revision: 1, up: 60 }; mesh('Soul');
  const cache = new SunShadowCache(renderer, scene, sun, baked, { enabled: () => true, statics: () => still, revision: () => state.revision });
  const keeper = new StillSun(renderer, baked), was = baked.shadow.map;
  const frame = (now: number, shadows = true) => {
    passes.length = 0; sun.position.set(...sunAt(state.up)).multiplyScalar(80); keeper.aim(BOX, sun, now);
    tree.visible = false; tree.castShadow = false;   // as the page does for a draw, for what is far from the camera
    map.needsUpdate = shadows; cache.prepare(shadows, now); map.render([sun, baked], scene); tree.visible = tree.castShadow = true;
    return passes.map((p) => ({ ...p }));
  };
  return { frame, keeper, state, still, scene, baked, was, mesh, passes, cache, map };
}

void test('the whole box is in the map from every side, and its grid keeps its size as the sun turns', () => {
  for (const up of [4, 11.5, 40, 66.6, 89]) for (const round of [0, 35, 90, 200]) {
    const dir = sunAt(up, round), { texel, up: top, deep, far } = fitSun(BOX, dir), light = new THREE.DirectionalLight(), cam = light.shadow.camera; cam.up.set(...top);
    light.target.position.set(0, 27.5, 0); light.position.copy(light.target.position).addScaledVector(new THREE.Vector3(...dir), deep);
    Object.assign(cam, { left: -WIDE / 2 * texel, right: WIDE / 2 * texel, top: HIGH / 2 * texel, bottom: -HIGH / 2 * texel, near: 0, far }); cam.updateProjectionMatrix(); light.updateMatrixWorld(); light.target.updateMatrixWorld(); light.shadow.updateMatrices(light);
    for (let i = 0; i < 8; i++) {
      const p = new THREE.Vector3(BOX[i & 1 ? 3 : 0], BOX[i & 2 ? 4 : 1], BOX[i & 4 ? 5 : 2]).applyMatrix4(light.shadow.matrix);
      assert.ok(Math.min(p.x, p.y, 1 - p.x, 1 - p.y) * HIGH > 5 && p.z > 0 && p.z < 1, `corner ${i} at ${up}°, ${round}°: ${p.toArray()}`);
    }
    // the longest shadow, from the top of the box to its floor
    assert.ok(far >= 2 * deep + Math.min(400, 61 / dir[1]) - 1e-6);
    assert.ok(texel < 0.077, `${texel} m a texel`);
  }
  assert.equal(new Set([0, 0.03, 0.06, 0.09].map((d) => fitSun(BOX, sunAt(60 + d)).texel)).size, 1);
});

void test('all still things at first, then nothing until the sun has turned or one of them changed; the camera has no say', () => {
  const { frame, keeper, state, baked } = rig();
  const first = frame(0), still = first.filter((p) => p.light === 'still');
  assert.deepEqual(still.map((p) => p.cleared), [true, false, false, false], 'cleared once, however many draws it takes');
  assert.deepEqual(still.flatMap((p) => p.drawn), ['house 0+450000', 'house 450000+450000', 'house 900000+300000', 'tree'], 'in full, also what the page hides for this camera');
  assert.deepEqual(first.at(-1), { light: 'sun', cleared: true, drawn: ['Soul'] });
  assert.equal(baked.shadow.mapSize.x, WIDE); assert.equal(keeper.stats.rounds, 1);
  assert.deepEqual(frame(16, false), [], 'no shadow frame of the page: nothing is due');
  state.up += SUN_STEP / 2; assert.deepEqual(frame(33).map((p) => p.light), ['sun']);
});

void test('a small turn of the sun is drawn a portion a frame, and shown when it is complete', () => {
  const { frame, keeper, state, baked } = rig(); frame(0);
  const shown = baked.shadow.map, matrix = baked.shadow.matrix.clone(); state.up += SUN_STEP * 1.2;
  assert.deepEqual(frame(16, false), [{ light: 'still', cleared: true, drawn: ['house 0+450000'] }]);
  assert.deepEqual(frame(33, false), [{ light: 'still', cleared: false, drawn: ['house 450000+450000'] }]);
  assert.equal(baked.shadow.map, shown); assert.ok(baked.shadow.matrix.equals(matrix), 'the old one stays until then');
  frame(50, false);
  assert.equal(keeper.stats.rounds, 2); assert.notEqual(baked.shadow.map, shown); assert.ok(!baked.shadow.matrix.equals(matrix));
  assert.deepEqual(frame(66, false), []);
});

void test('a still thing that comes or goes in between begins the round again; one that keeps changing does not hold it up', () => {
  const { frame, keeper, state, still, mesh } = rig(); frame(0); state.up += SUN_STEP * 1.2; frame(16, false);
  still.push(mesh('stone')); state.revision++;
  assert.deepEqual(frame(33, false), [{ light: 'still', cleared: true, drawn: ['house 0+450000'] }]);
  for (let t = 50; t <= 1000; t += 50) { state.revision++; frame(t, false); }
  assert.equal(keeper.stats.rounds, 1);
  state.revision++; assert.ok(frame(1050, false).flatMap((p) => p.drawn).includes('stone')); assert.equal(keeper.stats.rounds, 2, 'all at once after a second');
});

/** A model of so many triangles, by its own word: nothing here reads its corners. */
const heavy = (mesh: ReturnType<typeof rig>['mesh'], name: string, triangles: number) => { const m = mesh(name); Object.assign(m.geometry.attributes.position, { count: triangles * 3 }); return m; };

void test('until its first map is complete the page goes on with its own; from then on nobody else draws into it', () => {
  const { frame, keeper, still, mesh, baked, cache } = rig(); still.push(heavy(mesh, 'hill', 900_000)); const into = (all: ReturnType<typeof frame>, light: string) => all.filter((p) => p.light === light);
  const first = frame(0); assert.equal(keeper.ready, false); assert.equal(into(first, 'page').length, 1); assert.ok(into(first, 'page')[0].drawn.includes('hill')); assert.deepEqual(into(first, 'sun').map((p) => p.drawn), [['Soul']]);
  assert.ok(into(first, 'still').length > 1 && baked.shadow.mapSize.x !== WIDE, 'under way, and not shown');
  const second = frame(16), matrix = baked.shadow.matrix.clone(); assert.equal(keeper.ready, true); assert.equal(baked.shadow.mapSize.x, WIDE); assert.deepEqual(into(second, 'page'), []);
  for (let i = 2; i < 40; i++) assert.deepEqual(frame(i * 16).map((p) => [p.light, p.drawn]), [['sun', ['Soul']]]);
  assert.ok(baked.shadow.matrix.equals(matrix)); assert.equal(cache.stats.bakes, 1);
});

void test('complete in the very first frame, it is not drawn over by the pass the page asked for at its start', () => {
  const { frame, keeper, baked } = rig(), first = frame(0); assert.equal(keeper.ready, true); assert.deepEqual(first.filter((p) => p.light === 'page'), []); assert.equal(baked.shadow.needsUpdate, false);
});

void test('the clock set to another hour: a few large portions, the old map meanwhile, and a clock that runs on does not hold it up', () => {
  const { frame, keeper, state, still, mesh, baked } = rig(); still.push(heavy(mesh, 'hill', 900_000)); frame(0); frame(16); const shown = baked.shadow.map;
  state.up = 11.5; frame(33, false); assert.equal(keeper.stats.rounds, 1); assert.equal(baked.shadow.map, shown); frame(50, false); assert.equal(keeper.stats.rounds, 2); assert.notEqual(baked.shadow.map, shown);
  for (let t = 66; t < 3000; t += 16) { state.up += 0.5; frame(t, false); } assert.ok(keeper.stats.rounds >= 4, String(keeper.stats.rounds));
});

void test('a large model that begins to move leaves the still ones, and its shadow goes with it; at rest it comes back', () => {
  const { frame, scene, mesh } = rig(), ship = heavy(mesh, 'ship', 120_000); scene.updateMatrixWorld(true);
  const into = (all: ReturnType<typeof frame>, light: string) => all.filter((p) => p.light === light).flatMap((p) => p.drawn), sails = (t: number) => { ship.position.x += 1; scene.updateMatrixWorld(true); return frame(t); };
  assert.ok(into(frame(0), 'still').includes('ship')); assert.deepEqual(into(frame(16), 'sun'), ['Soul']);
  let t = 16; for (let i = 0; i < 30; i++) sails(t += 16); assert.ok(into(sails(t += 16), 'sun').includes('ship'), 'drawn every frame, where it is');
  for (let i = 0; i < 120; i++) frame(t += 16); assert.deepEqual(into(frame(t += 16), 'sun'), ['Soul']);
});

void test('a large model the page takes out of its still things for a moment keeps its shadow', () => {
  const { frame, state, still, keeper } = rig(); frame(0); const [house] = still.splice(0, 1); state.revision++;
  const all = [16, 33, 50, 66].flatMap((t) => frame(t)); assert.equal(keeper.stats.rounds, 2);
  assert.equal(all.filter((p) => p.light === 'still').flatMap((p) => p.drawn).filter((n) => n.startsWith(house.name)).length, 3);
  assert.ok(all.filter((p) => p.light === 'sun').every((p) => !p.drawn.some((n) => n.startsWith(house.name))), 'and is not drawn into the square as well');
});

void test('given back, the page keeps its own map again', () => {
  const { frame, keeper, baked, was, map } = rig(); frame(0); keeper.dispose();
  assert.equal(baked.shadow.map, was); assert.equal(baked.userData.stillShadow, undefined);
  baked.shadow.map = null; assert.equal(map.autoUpdate, false);
});

void test('casters: what is hidden or throws none is left out, copies are drawn at once', () => {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(90), 3)); g.setDrawRange(6, 12);
  const root = new THREE.Group(), a = new THREE.Mesh(g), hidden = new THREE.Mesh(g), none = new THREE.Mesh(g), many = new THREE.InstancedMesh(g, new THREE.Material(), 100); a.castShadow = hidden.castShadow = many.castShadow = true; hidden.visible = false; root.add(a, hidden, none, many);
  assert.deepEqual(castersOf([root], 2).map((p) => [p.mesh === a, p.start, p.count, p.triangles]), [[true, 6, 6, 2], [true, 12, 6, 2], [false, -1, 12, 400]]);
});

void test('copies the page draws together throw their shadow in the whole box too, and keep it while one of them is exchanged', () => {
  const { frame, keeper, scene } = rig(), shape = new THREE.BufferGeometry(); shape.setAttribute('position', new THREE.BufferAttribute(new Float32Array(18), 3));
  const trees = new THREE.InstancedMesh(shape, new THREE.MeshBasicMaterial(), 2); trees.name = 'trees'; trees.castShadow = true; scene.add(trees);
  const into = (all: ReturnType<typeof frame>, light: string) => all.filter((p) => p.light === light).flatMap((p) => p.drawn);
  let all = frame(0); assert.ok(into(all, 'still').includes('trees')); assert.deepEqual(into(all, 'sun'), ['Soul'], 'and not in the square as well');
  // one tree gives its place to a nearer model: until the new map is complete, the old one stands
  trees.setMatrixAt(0, new THREE.Matrix4().makeScale(0, 0, 0)); trees.instanceMatrix.needsUpdate = true; all = [];
  for (let i = 1; i <= 4; i++) { const now = frame(i * 16); assert.deepEqual(into(now, 'sun'), ['Soul']); all.push(...now); }
  assert.equal(keeper.stats.rounds, 2); assert.ok(into(all, 'still').includes('trees')); assert.ok(trees.castShadow && trees.visible);
});
