import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookValues } from './index.ts';
import { volumeGrid, type VolumeBox } from './light-volume.ts';
import { ShellMask, type ShellPart } from './shell-mask.ts';
import { lampPools, shellKey, volumeLamps, volumeShell } from './groups/volume.ts';
import { resolveLook } from './record.ts';
import { chooseSubjects } from './groups/reflections.ts';
import { sortScene } from './ground-light.ts';
import { placeModel, type PlacedModel } from '../../gen-mesh/placed-models.ts';
import { lightKey, publishedLights, sharedNightLights } from '../../WorldNightLights.ts';
import { GodWorldLiving } from '../../world-env.ts';

const BOX: VolumeBox = [-40, -3, -40, 40, 37, 40], GRID = volumeGrid(BOX, 2);
/** A half ball over the ground, with an arch `open` radians wide cut out of its foot, and a flat roof far out over the sand. */
function hall(open: number, fine = 1) {
  const from = open / 2, ball = new THREE.SphereGeometry(25, 48 * fine, 24 * fine, 0, Math.PI * 2, 0, Math.PI / 2 - 0.35);
  const foot = new THREE.SphereGeometry(25, 48 * fine, 6 * fine, from, Math.PI * 2 - open, Math.PI / 2 - 0.35, 0.47), roof = new THREE.PlaneGeometry(14, 14).rotateX(Math.PI / 2).translate(-30, 20, 0);
  return [ball, foot, roof];
}
const part = ({ index, attributes: { position } }: THREE.BufferGeometry): ShellPart => ({ triangles: index!.count / 3, corner: (i) => index!.getX(i), vertices: position.count, at: (v, out) => { out[0] = position.getX(v); out[1] = position.getY(v); out[2] = position.getZ(v); } });
const mask = (open: number, seal = 10, fine = 1) => { const m = new ShellMask(BOX, GRID, hall(open, fine).map(part), seal); assert.equal(m.step(), true); return m; };

void test('inside a shell is inside, the sand at its foot and under its overhang is not, and a wall counts as neither', () => {
  const m = mask(0); assert.equal(m.closed, true);
  for (const [x, y, z] of [[0, 1, 0], [18, 1, 0], [0, 20, 0]]) assert.equal(m.at(x, y, z), 1, `${x},${y},${z}`);
  for (const [x, y, z] of [[-30, 0, 0], [30, 0, 0], [0, 0, 29], [0, 34, 0], [-31, 10, 0]]) { assert.equal(m.at(x, y, z), 0, `${x},${y},${z}`); assert.equal(m.outside(x, y, z), true, `${x},${y},${z}`); }
  assert.equal(m.at(24.5, 1, 0), 0); assert.equal(m.outside(24.5, 1, 0), false);
  assert.ok(m.share(24.5, 1, 0) > 0.2 && m.share(24.5, 1, 0) < 0.8, `${m.share(24.5, 1, 0)}`); assert.equal(m.share(0, 1, 0), 1); assert.equal(m.share(-30, 0, 0), 0); // the wall itself: some of both
  assert.equal(m.outside(500, 0, 0), true);
});

void test('an arch narrower than the seal is closed; one much wider lets the outside in; no shell closes nothing', () => {
  assert.equal(mask(0.3).at(0, 1, 0), 1); // about 7 m
  assert.equal(mask(1.6, 6).closed, false); // about 36 m wide and 9 high, against 6: the ball rolls in, and there is no inside
  const none = new ShellMask(BOX, GRID, [], 10); none.step(); assert.equal(none.closed, false);
});

void test('the same shell in finer triangles gives the same inside, and a slice at a time the same as at once', () => {
  const a = mask(0.3), b = mask(0.3, 10, 4), c = new ShellMask(BOX, GRID, hall(0.3).map(part), 10); let n = 0, differ = 0, all = 0;
  while (!c.step(0)) n++;
  assert.ok(n > 20, `${n}`);
  for (let x = -39; x < 40; x += 2) for (let y = -2; y < 37; y += 2) for (let z = -39; z < 40; z += 2) { all++; if (a.at(x, y, z) !== b.at(x, y, z)) differ++; assert.equal(a.at(x, y, z), c.at(x, y, z)); }
  assert.ok(differ < all * 0.02, `${differ} of ${all}`);
});

/** A world with a tree lamp inside, one outside, a flickering fire and a lantern in a hand; and three orbs nobody publishes, the last one outside. */
function world() {
  const defs: Record<string, unknown> = { lamp: { components: { light: {} } }, campfire: { components: { light: {} } }, lantern: { tags: ['recorded-item'], components: { light: { at: [0, 1, 0] } } } };
  const things: Record<string, [string, string, number, number]> = { in: ['in', 'lamp', 5, 5], out: ['out', 'lamp', 34, 34], fire: ['fire', 'campfire', -8, 0], held: ['held', 'lantern', 0, 8] }, held = new THREE.Object3D(); held.position.set(0, 1, 8);
  const model = { entities: new Map(Object.values(things).map(([id, def]) => [id, { id, def }])), resolvedDef: (d: string) => defs[d], worldPose: (e: { id: string }) => { const [, , x, z] = things[e.id]; return { x, y: 0, z }; }, state: { sky: { palette: 'clear-day' } }, constants: { extent: 200 } };
  const living = new GodWorldLiving({ active: true, seq: 1, group: new THREE.Group(), model, groundAt: () => 0, movingLights: () => ['held'], lightObject: () => held } as never);
  const scene = new THREE.Scene(), glass = new THREE.MeshStandardMaterial({ name: 'shell' });
  for (const g of hall(0.3)) scene.add(new THREE.Mesh(g, glass));
  for (const [x, z] of [[3, 0], [-3, 0], [-34, -34]]) { const orb = new THREE.Mesh(new THREE.SphereGeometry(1), new THREE.MeshStandardMaterial()); orb.name = 'orb'; orb.position.set(x, 1, z); scene.add(orb); }
  scene.add(living.group); scene.updateMatrixWorld(true);
  /** What the painted map was last given, by place. */
  const painted = () => { const { paintedAt, sourcePools } = living as unknown as { paintedAt: number[]; sourcePools: { x: number; z: number }[] }; return sourcePools.filter((_, i) => paintedAt[i] >= 0).map((s) => `${s.x},${s.z}`); };
  return { living, scene, painted, things };
}
const VALUES: LookValues = { subjects: { box: BOX, lamps: ['orb'] }, volume: { strength: 2, shell: ['shell'] } };
const renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
const looking = (scene: THREE.Scene, tier: 'full' | 'phone') => { const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: VALUES } });
  return { look, frame: (shot = true) => look.frame({ camera: null as never, light: { setLookScale() {} } as never, daylight: 0, night: 1, hour: 22, dt: 0.1, seconds: 0, target: null as never, shot, groundHeight: () => null }) }; };
const ALL = ['5,5', '34,34', '-8,0', '0,8'];

void test('full: every light lands in exactly one of the volume and the painted map; the look off gives them all back', () => {
  const { living, scene, painted, things } = world(); living.update(1000, 0); assert.deepEqual(painted(), ALL);
  const { look, frame } = looking(scene, 'full'); frame(); living.update(1016, 0);
  const lights = publishedLights(living.group), volume = new Set(volumeLamps.all.filter((l) => l.from === 'published').map(lightKey)); assert.equal(lights.length, 4);
  for (const l of lights) assert.equal(Number(volume.has(lightKey(l))) + Number(painted().includes(`${l.x},${l.z}`)), 1, `${l.kind} ${l.x},${l.z}`);
  assert.deepEqual(painted(), ['34,34', '-8,0', '0,8'], 'outside the shell, flickering and carried ones stay painted');
  assert.equal(volumeLamps.all.filter((l) => l.from === 'subject').length, 2); assert.deepEqual(sharedNightLights()?.pools.map((p) => p.x), [-34], 'the orb outside is painted, and only that one');
  things.in[2] += 0.1; living.update(20_000, 0); assert.deepEqual(painted(), ['5.1,5', '34,34', '-8,0', '0,8'], 'a light that moved a little is painted');
  look.values({}); frame(); living.update(20_016, 0); assert.deepEqual(painted(), ['34,34', '-8,0', '0,8'], 'until the volume has it again'); things.in[2] = 5; living.update(40_000, 0);
  look.set(false); assert.equal(sharedNightLights(), null); living.update(40_016, 0); assert.deepEqual(painted(), ALL); look.dispose();
});

void test('a light stays painted until the volume really shows it, however many frames the filling takes', () => {
  const { living, scene, painted } = world(); living.update(1000, 0);
  const { look, frame } = looking(scene, 'full'); let frames = 0;
  do { frame(false); living.update(1016 + 16 * ++frames, 0); assert.equal(painted().includes('5,5'), !volumeLamps.all.length); } while (!volumeLamps.all.length && frames < 5000);
  assert.ok(volumeLamps.all.length); look.dispose();
});

void test('phone: the published lights stay painted, and each lamp nobody publishes gets one painted pool', () => {
  const { living, scene, painted } = world(); living.update(1000, 0);
  const { look, frame } = looking(scene, 'phone'); frame(); living.update(1016, 0);
  assert.deepEqual(painted(), ALL); const pools = sharedNightLights()!.pools; assert.deepEqual(pools.map((p) => p.x), [3, -3, -34]); assert.ok(pools.every((p) => p.intensity > 0));
  assert.deepEqual(lampPools(volumeLamps.all, resolveLook('phone', VALUES, { volume: { pool: 0 } }).volume), []);
  look.dispose(); assert.equal(sharedNightLights(), null);
});

void test('a lamp too small for the volume is painted on every tier, brighter by its surface, and changes no other lamp', () => {
  for (const tier of ['full', 'phone'] as const) {
    const { scene } = world(), { look, frame } = looking(scene, tier); frame(); const before = JSON.stringify(volumeLamps.all), pools = sharedNightLights()!.pools.length;
    const spark = (x: number, r: number) => { const m = new THREE.Mesh(new THREE.SphereGeometry(r), new THREE.MeshStandardMaterial()); m.name = 'spark'; m.position.set(x, 1, 2); scene.add(m); m.updateMatrixWorld(true); };
    spark(1, 0.1); spark(2, 0.2); look.values({ subjects: { smallLamps: ['spark'] } }); frame();
    assert.equal(JSON.stringify(volumeLamps.all), before, tier); const small = sharedNightLights()!.pools.slice(pools); assert.deepEqual(small.map((p) => p.x), [1, 2]);
    assert.ok(Math.abs(small[1].intensity / small[0].intensity - 4) < 1e-6); assert.ok(small.every((p) => p.radius < 2)); look.dispose();
  }
});

/** A placed file with the hall's shell in it, and another level of detail of it to draw instead (./detail-levels.ts). */
function placedHall(scene: THREE.Scene) {
  const glass = new THREE.MeshStandardMaterial({ name: 'shell' }), level = (fine: number) => { const g = new THREE.Group(); for (const x of hall(0.3, fine)) g.add(new THREE.Mesh(x, glass)); return g; };
  const thing = new THREE.Group(), object = new THREE.Group(), model = level(1), near = level(2); object.add(model); thing.add(object); scene.add(thing);
  placeModel({ gltf: {}, object, model } as unknown as PlacedModel);
  const draw = (o: THREE.Object3D) => { object.clear(); object.add(o); scene.updateMatrixWorld(true); }; draw(model);
  return { thing, model, near, draw, glass };
}

void test('another level of detail of a placed file is the same shell, scene and mirror picture; a moved, added or taken part is not', () => {
  const scene = new THREE.Scene(), h = placedHall(scene), record = resolveLook('full', { subjects: { box: BOX } });
  const names = () => { const meshes: THREE.Mesh[] = []; scene.traverseVisible((o) => { if ((o as THREE.Mesh).isMesh) meshes.push(o as THREE.Mesh); }); return [shellKey(meshes), String(sortScene(scene).key), chooseSubjects(scene, record, new THREE.Vector3(0, 1, 0)).key]; };
  const was = names(); assert.ok(was.every((n) => n && n !== '0'));
  h.draw(h.near); assert.deepEqual(names(), was); h.draw(h.model); assert.deepEqual(names(), was);
  h.thing.position.x = 3; h.draw(h.near); assert.notEqual(names()[0], was[0], 'moved'); h.thing.position.x = 0; h.draw(h.near); assert.deepEqual(names(), was);
  const more = placedHall(scene); names().forEach((n, i) => assert.notEqual(n, was[i], 'a part more')); more.thing.removeFromParent(); assert.deepEqual(names(), was);
  h.thing.removeFromParent(); names().forEach((n, i) => assert.notEqual(n, was[i], 'gone'));
});

void test('a level of detail keeps the shell; one that moved is worked out again, and the old one holds until it is ready', (t) => {
  const scene = new THREE.Scene(), h = placedHall(scene), { look, frame } = looking(scene, 'full'); let now = performance.now(); t.mock.method(performance, 'now', () => now += 0.05);
  const until = (done: () => boolean) => { let n = 0; while (!done() && n < 20_000) { frame(false); n++; } return n; }, later = () => { now += 3000; frame(false); };
  until(() => !!volumeShell.now); const first = volumeShell.now; assert.ok(first?.closed);
  h.draw(h.near); later(); for (let i = 0; i < 50; i++) { frame(false); assert.equal(volumeShell.now, first); }
  h.thing.position.x = 4; h.draw(h.near); later(); const took = until(() => { assert.ok(volumeShell.now, 'never without'); return volumeShell.now !== first; });
  assert.ok(took >= 1 && took < 20_000, `${took}`); assert.ok(volumeShell.now!.closed);
  h.thing.removeFromParent(); later(); until(() => { now += 100; return !volumeShell.now; }); assert.ok(!volumeShell.now); look.dispose();
});
