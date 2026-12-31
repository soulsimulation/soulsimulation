import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SunShadowCache } from '../SunShadowCache.ts';
import type { LookFrameContext } from './registry.ts';
import * as maps from './still-maps.ts';
import { stillSun } from './still-sun.ts';

const { castersOf, fitSun, StillSun, SUN_STEP } = maps;
/** The map's code, there at once. */
const here = () => ({ then: (come: (it: typeof maps) => void) => { come(maps); } }) as unknown as Promise<typeof maps>;

const BOX = [-108, -3, -76, 108, 58, 76] as const, WIDE = 3840, HIGH = 2880;
const sunAt = (up: number, round = 20): [number, number, number] => { const u = up * Math.PI / 180, r = round * Math.PI / 180; return [Math.cos(u) * Math.sin(r), Math.sin(u), -Math.cos(u) * Math.cos(r)]; };

/** The copies drawn in a pass, by its list of names. */
const copiesIn = new WeakMap<string[], string[]>();
/** Where each copy a mesh draws stands, east and north, after its name. */
function copiesOf(m: THREE.Mesh): string[] {
  const at = new THREE.Matrix4(), one = m as THREE.InstancedMesh, many = m as THREE.BatchedMesh, name = () => { const e = at.premultiply(m.matrixWorld).elements; return `${m.name} ${+e[12].toFixed(2)},${+e[14].toFixed(2)}`; };
  if (one.isInstancedMesh) return Array.from({ length: one.count }, (_, i) => { one.getMatrixAt(i, at); return at.elements[0] || at.elements[5] ? name() : ''; }).filter(Boolean);
  if (many.isBatchedMesh) return Array.from({ length: many.instanceCount }, (_, i) => { many.getMatrixAt(i, at); return many.getVisibleAt(i) ? name() : ''; }).filter(Boolean);
  at.identity(); return [name()];
}
/** A renderer that only notes which shadow map is cleared and what is drawn into it. */
function rig() {
  const passes: { light: string; cleared: boolean; drawn: string[] }[] = [], names = new Map<THREE.Light, string>();
  const renderer = { capabilities: { maxTextureSize: 8192 }, clear() { passes.at(-1)!.cleared = true; } } as unknown as THREE.WebGLRenderer;
  const map = { autoUpdate: false, needsUpdate: false, render(lights: THREE.DirectionalLight[], root: THREE.Object3D) {
    if (!this.autoUpdate && !this.needsUpdate) return;
    for (const l of lights) {
      if (!l.shadow.autoUpdate && !l.shadow.needsUpdate) continue;
      const drawn: string[] = [], copies: string[] = []; passes.push({ light: names.get(l) ?? 'still', cleared: false, drawn }); copiesIn.set(drawn, copies); renderer.clear(); l.shadow.updateMatrices(l); l.shadow.needsUpdate = false;
      const walk = (o: THREE.Object3D) => { if (!o.visible) return; const m = o as THREE.Mesh; if (m.isMesh && m.castShadow) copies.push(...copiesOf(m)); if (m.isMesh && m.castShadow) drawn.push(Number.isFinite(m.geometry.drawRange.count) ? `${m.name} ${m.geometry.drawRange.start}+${m.geometry.drawRange.count}` : m.name); o.children.forEach(walk); };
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
    // the page asks for its shadows in every second frame
    if (shadows) map.needsUpdate = true; cache.prepare(map.needsUpdate, now); map.render([sun, baked], scene); tree.visible = tree.castShadow = true;
    return passes.map((p) => ({ ...p }));
  };
  return { frame, keeper, state, still, scene, baked, was, mesh, passes, cache, map, sun, renderer };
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

/** A model of so many triangles, by its own word: nothing here reads its corners. */
const heavy = (mesh: ReturnType<typeof rig>['mesh'], name: string, triangles: number) => { const m = mesh(name); Object.assign(m.geometry.attributes.position, { count: triangles * 3 }); return m; };

const into = (all: { light: string; drawn: string[] }[], light: string) => all.filter((p) => p.light === light).flatMap((p) => p.drawn);

void test('a change in between begins the round again, in large portions; changes without end do not hold it up', () => {
  const { frame, keeper, state, still, mesh } = rig(); still.push(heavy(mesh, 'hill', 900_000), heavy(mesh, 'ridge', 900_000)); for (let t = 0; t < 64; t += 16) frame(t); assert.equal(keeper.stats.rounds, 1);
  still.push(mesh('stone')); state.revision++; const first = frame(80, false); assert.deepEqual(first.map((p) => p.cleared).indexOf(true), 0); assert.ok(into(first, 'still').length > 1);
  let t = 80; while (t + 16 <= 80 + 300) { state.revision++; assert.equal(frame(t += 16, false)[0].cleared, true, 'from the start'); }
  for (let i = 0; i < 3; i++) { state.revision++; frame(t += 16, false); } assert.equal(keeper.stats.rounds, 2, 'then it is finished all the same');
});

void test('what comes is in the sun\'s own map at once, and leaves it when this map has it', () => {
  const { frame, keeper, state, still, mesh } = rig(); still.push(heavy(mesh, 'hill', 900_000)); frame(0); frame(16); assert.deepEqual(into(frame(33), 'sun'), ['Soul']);
  still.push(heavy(mesh, 'tower', 900_000)); state.revision++; let t = 33, frames = 0;
  while (keeper.stats.rounds < 2) { const all = frame(t += 16); assert.deepEqual(into(all, 'sun'), keeper.stats.rounds < 2 ? ['Soul', 'tower'] : ['Soul'], `frame ${++frames}`); }
  assert.ok(frames > 1, 'the round took more than one frame, or this proves nothing');
  assert.deepEqual(into(frame(t += 16), 'sun'), ['Soul']);
});

void test('what comes has its shadow in the same picture, also in one for which the page draws none', () => {
  const { frame, keeper, state, still, mesh } = rig(); still.push(heavy(mesh, 'hill', 900_000)); frame(0); frame(16); frame(33); assert.deepEqual(frame(50, false), []);
  still.push(mesh('stone')); state.revision++; assert.deepEqual(into(frame(66, false), 'sun'), ['Soul', 'stone']); assert.equal(keeper.stats.rounds, 1, 'before this map has it');
  frame(83, false); assert.equal(keeper.stats.rounds, 2); assert.deepEqual(frame(100, false), [], 'and then as before');
});

void test('a still thing that stands elsewhere, or has become more, is drawn in the sun\'s own map until this one has it so', () => {
  const { frame, keeper, state, still, mesh, scene } = rig(), stone = mesh('stone'); still.push(heavy(mesh, 'hill', 900_000), stone); frame(0); frame(16); assert.deepEqual(into(frame(33), 'sun'), ['Soul']);
  const changes: (() => void)[] = [() => { stone.position.x = 3; scene.updateMatrixWorld(true); }, () => { stone.rotation.x = 0.4; scene.updateMatrixWorld(true); }, () => { stone.scale.z = 2; scene.updateMatrixWorld(true); }, () => { const more = mesh('moss'); stone.add(more); }];
  let t = 33; for (const change of changes) { change(); state.revision++; const { rounds } = keeper.stats; assert.ok(into(frame(t += 16), 'sun').includes('stone')); assert.equal(keeper.stats.rounds, rounds); frame(t += 16); assert.equal(keeper.stats.rounds, rounds + 1); assert.deepEqual(into(frame(t += 16), 'sun'), ['Soul']); }
});

void test('one more copy of a model drawn together is in the sun\'s own map at once; one taken out changes nothing there', () => {
  const { frame, keeper, still, mesh, scene } = rig(); still.push(heavy(mesh, 'hill', 900_000)); const shape = new THREE.BufferGeometry(); shape.setAttribute('position', new THREE.BufferAttribute(new Float32Array(18), 3));
  const trees = new THREE.InstancedMesh(shape, new THREE.MeshBasicMaterial(), 3), none = new THREE.Matrix4().makeScale(0, 0, 0), put = (i: number, m: THREE.Matrix4) => { trees.setMatrixAt(i, m); trees.instanceMatrix.needsUpdate = true; }; trees.name = 'trees'; trees.castShadow = true; scene.add(trees); put(2, none);
  frame(0); frame(16); assert.equal(keeper.stats.rounds, 1); assert.deepEqual(into(frame(33), 'sun'), ['Soul']);
  put(2, new THREE.Matrix4().makeTranslation(5, 0, 0)); assert.ok(into(frame(50), 'sun').includes('trees')); assert.equal(keeper.stats.rounds, 1); frame(66); assert.equal(keeper.stats.rounds, 2); assert.deepEqual(into(frame(83), 'sun'), ['Soul']);
  put(0, none); assert.deepEqual(into(frame(100), 'sun'), ['Soul']); assert.equal(keeper.stats.rounds, 2); frame(116); assert.equal(keeper.stats.rounds, 3);
});

void test('a copy that takes the place of another inside a group the page lists is drawn at once, and only its own model with it', () => {
  const { frame, keeper, state, still, mesh, scene } = rig(); still.push(heavy(mesh, 'hill', 900_000)); const shape = new THREE.BufferGeometry(); shape.setAttribute('position', new THREE.BufferAttribute(new Float32Array(18), 3));
  const pools = new THREE.Group(), pool = (name: string) => { const m = new THREE.InstancedMesh(shape, new THREE.MeshBasicMaterial(), 2); m.name = name; m.castShadow = true; pools.add(m); return m; }, stones = pool('stones'); pool('ferns'); scene.add(pools); (still as THREE.Object3D[]).push(pools);
  frame(0); frame(16); assert.equal(keeper.stats.rounds, 1); assert.deepEqual(into(frame(33), 'sun'), ['Soul']);
  stones.setMatrixAt(1, new THREE.Matrix4().makeTranslation(5, 0, 0)); stones.instanceMatrix.needsUpdate = true; state.revision++;   // as many triangles as before
  const now = into(frame(50), 'sun'); assert.ok(now.includes('stones')); assert.ok(!now.includes('ferns') && !now.includes('hill')); assert.equal(keeper.stats.rounds, 1);
  frame(66); assert.equal(keeper.stats.rounds, 2); assert.deepEqual(into(frame(83), 'sun'), ['Soul']);
});

void test('the shadow of what goes is out of the map a few frames later, also while other things keep changing', () => {
  for (const restless of [false, true]) {
    const { frame, keeper, state, still, mesh, scene } = rig(), hill = heavy(mesh, 'hill', 900_000), tower = heavy(mesh, 'tower', 900_000); still.push(hill, tower); for (let t = 0; t < 64; t += 16) frame(t); assert.equal(keeper.stats.rounds, 1);
    let t = 64; if (restless) for (let i = 0; i < 8; i++) { state.revision++; frame(t += 16); }
    scene.remove(tower); still.splice(still.indexOf(tower), 1); state.revision++; const went = t; let clean = false;   // a map begun after it went, and shown
    while (!clean) { const rounds = keeper.stats.rounds, all = frame(t += 16); if (restless) state.revision++; assert.ok(!into(all, 'still').some((n) => n.startsWith('tower')), 'not drawn again'); clean = keeper.stats.rounds > rounds; }
    assert.ok(t - went <= (restless ? 350 : 33), `${restless}: ${t - went} ms`);
  }
});

void test('a world still on its way: no empty map takes the place of the page\'s own', () => {
  const { frame, keeper, state, still, scene, baked } = rig(), late = still.splice(0); for (const m of late) scene.remove(m);
  for (let t = 0; t < 200; t += 16) frame(t); assert.equal(keeper.ready, false); assert.notEqual(baked.shadow.mapSize.x, WIDE);
  for (const m of late) scene.add(m); still.push(...late); state.revision++; const all = frame(216); assert.equal(keeper.ready, true); assert.ok(into(all, 'still').includes('tree')); assert.deepEqual(into(all, 'sun'), ['Soul']);
});

void test('the sun the page puts up until the world has a clock begins no map: what comes after nightfall would be drawn again in every pass', () => {
  const { keeper, state, still, scene, baked, mesh, passes, cache, map, sun, renderer } = rig(), look = stillSun(here); keeper.dispose();
  const frame = (now: number, daylight: number | null) => {
    passes.length = 0; sun.position.set(...sunAt(30)).multiplyScalar(80); sun.intensity = daylight === null ? 2 : 2.6 * daylight; map.needsUpdate = true;
    look.frame!({ renderer, scene, light: { sun, baked }, daylight, tier: 'full', shot: false, record: { light: { wholeShadows: true }, subjects: { box: BOX } } } as unknown as LookFrameContext);
    cache.prepare(true, now); map.render([sun, baked], scene); return passes.map((p) => ({ ...p }));
  };
  for (let t = 0; t < 100; t += 16) assert.deepEqual(into(frame(t, null), 'still'), []);
  still.push(mesh('hall')); state.revision++; let halls = 0; for (let t = 1000; t < 2000; t += 16) { const all = frame(t, 0); assert.deepEqual(into(all, 'sun'), ['Soul']); halls += into(all, 'page').filter((n) => n === 'hall').length; } assert.equal(halls, 1);
  const lit = frame(2000, 0.2); assert.ok(into(lit, 'still').includes('hall')); assert.deepEqual(into(lit, 'sun'), ['Soul']);
});

void test('until its first map is complete the page goes on with its own; from then on nobody else draws into it', () => {
  const { frame, keeper, still, mesh, baked, cache } = rig(); still.push(heavy(mesh, 'hill', 900_000)); const passesInto = (all: ReturnType<typeof frame>, light: string) => all.filter((p) => p.light === light);
  const first = frame(0); assert.equal(keeper.ready, false); assert.equal(passesInto(first, 'page').length, 1); assert.ok(passesInto(first, 'page')[0].drawn.includes('hill')); assert.deepEqual(passesInto(first, 'sun').map((p) => p.drawn), [['Soul']]);
  assert.ok(passesInto(first, 'still').length > 1 && baked.shadow.mapSize.x !== WIDE, 'under way, and not shown');
  const second = frame(16), matrix = baked.shadow.matrix.clone(); assert.equal(keeper.ready, true); assert.equal(baked.shadow.mapSize.x, WIDE); assert.deepEqual(passesInto(second, 'page'), []);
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
  const sails = (t: number) => { ship.position.x += 1; scene.updateMatrixWorld(true); return frame(t); };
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

/** The look as the page runs it: its frame, then its own pictures of the scene, then the page's. `aside` is one of those: another camera, the page's shadows switched off. */
function looked() {
  const r = rig(), { keeper, state, scene, baked, passes, cache, map, sun, renderer } = r, look = stillSun(here), camera = new THREE.PerspectiveCamera(), above = new THREE.OrthographicCamera(); keeper.dispose();
  const render = map.render as unknown as (lights: THREE.Light[], root: THREE.Object3D, camera: THREE.Camera) => void, draw = (by: THREE.Camera) => { passes.length = 0; render.call(map, [sun, baked], scene, by); return passes.map((p) => ({ ...p })); };
  const aside = (hidden?: THREE.Object3D) => { const { needsUpdate } = map; map.needsUpdate = false; if (hidden) hidden.visible = false; try { return draw(above); } finally { map.needsUpdate = needsUpdate; if (hidden) hidden.visible = true; } };
  const frame = (now: number, shadows: boolean, between?: () => void) => {
    sun.position.set(...sunAt(state.up)).multiplyScalar(80); sun.intensity = 2;
    look.frame!({ renderer, scene, camera, light: { sun, baked }, daylight: 1, tier: 'full', shot: false, record: { light: { wholeShadows: true }, subjects: { box: BOX } } } as unknown as LookFrameContext);
    between?.(); if (shadows) map.needsUpdate = true; cache.prepare(map.needsUpdate, now); return draw(camera);
  };
  return { ...r, frame, aside };
}

void test('the look\'s own pictures of the scene, made before the page\'s, begin no map: a round begun where depth is cleared to 0 would hold the whole box in shade', () => {
  const { frame, aside, state, baked } = looked(); for (let t = 0; t < 160; t += 16) frame(t, true);
  assert.equal(baked.shadow.mapSize.x, WIDE); assert.deepEqual(frame(200, false), [], 'the page draws no shadows in this picture');
  state.up += 2 * SUN_STEP; let above: unknown;
  assert.deepEqual(frame(216, false, () => { above = aside(); }), [{ light: 'still', cleared: true, drawn: ['house 0+450000'] }]); assert.deepEqual(above, []);
});

void test('in the middle of a round they draw nothing into it either: what they hide would be without a shadow until the next', () => {
  const { frame, aside, state, still, baked } = looked(), [house] = still; for (let t = 0; t < 160; t += 16) frame(t, true); frame(180, false);
  const shown = baked.shadow.map; state.up += 1.2 * SUN_STEP; const drawn: string[] = [], above: unknown[] = [];
  for (let t = 200; baked.shadow.map === shown; t += 16) { assert.ok(t < 400); drawn.push(...into(frame(t, false, () => above.push(...aside(house))), 'still')); }
  assert.deepEqual(drawn, ['house 0+450000', 'house 450000+450000', 'house 900000+300000', 'tree']); assert.deepEqual(above, []);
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
  let all = frame(0); assert.ok(into(all, 'still').includes('trees')); assert.deepEqual(into(all, 'sun'), ['Soul'], 'and not in the square as well');
  // one tree gives its place to a nearer model: until the new map is complete, the old one stands
  trees.setMatrixAt(0, new THREE.Matrix4().makeScale(0, 0, 0)); trees.instanceMatrix.needsUpdate = true; all = [];
  for (let i = 1; i <= 4; i++) { const now = frame(i * 16); assert.deepEqual(into(now, 'sun'), ['Soul']); all.push(...now); }
  assert.equal(keeper.stats.rounds, 2); assert.ok(into(all, 'still').includes('trees')); assert.ok(trees.castShadow && trees.visible);
});

/** Once the map is shown: which copies stand in it, and which in the page's square, in the same picture. */
function thrown({ frame, keeper, state }: ReturnType<typeof rig>, from: number) {
  let t = from, map: string[] = []; const { rounds } = keeper.stats; state.revision++;
  while (keeper.stats.rounds === rounds) { const all = frame(t += 16); if (all.some((p) => p.light === 'still' && p.cleared)) map = []; map.push(...all.filter((p) => p.light === 'still').flatMap((p) => copiesIn.get(p.drawn)!)); assert.ok(t < from + 1000); }
  return { map, square: frame(t += 16).filter((p) => p.light === 'sun').flatMap((p) => copiesIn.get(p.drawn)!), t };
}
const EDGE = { inside: [0, 0], 'just inside': [106.9, 0], 'half in, half out': [108, 20], 'just outside': [109.1, 0], 'before the door': [-25, -93], 'far off': [400, 300] } as const;

void test('a thing throws one shadow: inside the box from the whole map, outside it or on its line in the page\'s square', () => {
  const r = rig(), { still, mesh, scene } = r;
  for (const [name, [x, z]] of Object.entries(EDGE)) { const m = mesh(name); m.geometry = new THREE.SphereGeometry(1); m.position.set(x, 0, z); still.push(m); } scene.updateMatrixWorld(true);
  const { map, square } = thrown(r, 0), has = (all: string[], name: string) => all.filter((n) => n.startsWith(`${name} `)).length;
  for (const name of Object.keys(EDGE)) { const inside = name === 'inside' || name === 'just inside'; assert.deepEqual([has(map, name), has(square, name)], inside ? [1, 0] : [0, 1], name); }
  assert.deepEqual([has(map, 'house'), has(square, 'house')], [3, 0], 'in three portions');
});

for (const kind of ['one model', 'several models'] as const) void test(`copies drawn together (${kind}) on both sides of the walls: each throws one shadow, also after one was carried in`, () => {
  const r = rig(), { scene } = r, shape = new THREE.SphereGeometry(1, 8, 6), places = Object.values(EDGE), at = ([x, z]: readonly [number, number]) => new THREE.Matrix4().makeTranslation(x, 0, z);
  const one = new THREE.InstancedMesh(shape, new THREE.MeshBasicMaterial(), places.length + 1), many = new THREE.BatchedMesh(16, 200, 1000), stones = kind === 'one model' ? one : many; stones.name = 'stones'; stones.castShadow = true; scene.add(stones); scene.updateMatrixWorld(true);
  const id = many.addGeometry(shape); places.forEach((p, i) => { one.setMatrixAt(i, at(p)); many.setMatrixAt(many.addInstance(id), at(p)); }); one.setMatrixAt(places.length, new THREE.Matrix4().makeScale(0, 0, 0)); one.instanceMatrix.needsUpdate = true;
  const only = (all: string[]) => all.filter((n) => n.startsWith('stones')).sort(), names = (...at: (readonly [number, number])[]) => at.map(([x, z]) => `stones ${x},${z}`).sort();
  const first = thrown(r, 0); assert.deepEqual(only(first.map), names(EDGE.inside, EDGE['just inside'])); assert.deepEqual(only(first.square), names(EDGE['half in, half out'], EDGE['just outside'], EDGE['before the door'], EDGE['far off']));
  assert.ok(stones.visible && stones.castShadow); if (stones === many) for (let i = 0; i < places.length; i++) assert.ok(many.getVisibleAt(i), 'all are seen by the camera again'); assert.ok(!scene.children.some((c) => c !== stones && c.name === 'stones'), 'no stand-in stays in the scene');
  stones.setMatrixAt(4, at([10, 10])); one.instanceMatrix.needsUpdate = true; const now = r.frame(first.t + 16).flatMap((p) => copiesIn.get(p.drawn)!); assert.ok(only(now).includes('stones 10,10'), 'at once');
  // while it is on its way it has its shadow in the square, and no map is drawn for its steps; a while after it was put down it is in the map
  const way = thrown(r, first.t + 32), out = [EDGE['half in, half out'], EDGE['just outside'], EDGE['far off']]; assert.deepEqual(only(way.map), names(EDGE.inside, EDGE['just inside'])); assert.deepEqual(only(way.square), names([10, 10], ...out));
  const { rounds } = r.keeper.stats; let t = way.t; for (let x = 11; x < 30; x++) { stones.setMatrixAt(4, at([x, 10])); one.instanceMatrix.needsUpdate = true; assert.deepEqual(only(r.frame(t += 16).filter((p) => p.light === 'sun').flatMap((p) => copiesIn.get(p.drawn)!)), names([x, 10], ...out)); }
  assert.equal(r.keeper.stats.rounds, rounds); const then = thrown(r, t + 3100); assert.deepEqual(only(then.map), names(EDGE.inside, EDGE['just inside'], [29, 10])); assert.deepEqual(only(then.square), names(...out));
});

void test('a world\'s stones outside are drawn in blocks, so that the square draws only the ones near it', () => {
  const r = rig(), { scene, keeper } = r, stones = new THREE.InstancedMesh(new THREE.SphereGeometry(0.5, 8, 6), new THREE.MeshBasicMaterial(), 400); stones.name = 'stones'; stones.castShadow = true; scene.add(stones);
  for (let i = 0; i < 400; i++) stones.setMatrixAt(i, new THREE.Matrix4().makeTranslation(120 + (i % 20) * 24, 0, Math.floor(i / 20) * 24));
  thrown(r, 0); const back = keeper.outside(scene); const blocks = scene.children.filter((c) => c !== stones && c.name === 'stones') as THREE.InstancedMesh[]; back();
  assert.equal(blocks.reduce((n, b) => n + b.count, 0), 400); assert.ok(blocks.length >= 100 && blocks.length < 160, `${blocks.length} blocks`); assert.ok(blocks.every((b) => b.frustumCulled && b.boundingSphere!.radius < 40));
  assert.deepEqual({ ...keeper.stats.outside, triangles: 0 }, { things: 0, copies: 400, blocks: blocks.length, triangles: 0 });
});

void test('the map\'s code comes only to a page that draws such a map, is asked for once, and until it is there, or if it never comes, the page goes on with its own', async () => {
  const one = rig(), two = rig(); one.keeper.dispose(); two.keeper.dispose(); let asked = 0, come = () => {}, fail = () => {};
  const coming = () => { asked++; return new Promise<typeof maps>((ok, no) => { come = () => { ok(maps); }; fail = () => { no(new Error('offline')); }; }); }, settle = () => new Promise((r) => { setImmediate(r); });
  const frame = ({ scene, baked, cache, map, sun, renderer }: typeof one, look: ReturnType<typeof stillSun>, now: number, wholeShadows = true) => {
    sun.position.set(...sunAt(30)).multiplyScalar(80); sun.intensity = 2; map.needsUpdate = true;
    look.frame!({ renderer, scene, light: { sun, baked }, daylight: 1, tier: 'full', shot: false, record: { light: { wholeShadows }, subjects: { box: BOX } } } as unknown as LookFrameContext);
    cache.prepare(true, now); map.render([sun, baked], scene);
  };
  const look = stillSun(coming); frame(one, look, 0, false); assert.equal(asked, 0);
  for (let t = 16; t < 100; t += 16) frame(one, look, t); assert.equal(asked, 1); assert.notEqual(one.baked.shadow.mapSize.x, WIDE);
  come(); await settle(); for (let t = 100; t < 300; t += 16) frame(one, look, t); assert.equal(one.baked.shadow.mapSize.x, WIDE); assert.equal(asked, 1);
  const lost = stillSun(coming); frame(two, lost, 0); fail(); await settle(); for (let t = 16; t < 100; t += 16) frame(two, lost, t); assert.equal(asked, 2, 'not again and again'); assert.notEqual(two.baked.shadow.mapSize.x, WIDE); assert.ok(two.cache.stats.bakes > 0);
});
