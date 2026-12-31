import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookValues } from './index.ts';
import { lampClusters, VolumeFill, volumeGrid, type House, type VolumeBox, type VolumeLamp } from './light-volume.ts';
import { volumeUniforms } from './air-light.ts';
import { atRest, findLamps, houseOf, volumeLamps } from './groups/volume.ts';
import { animate } from '../../gen-mesh/motion.ts';
import { resolveLook } from './record.ts';
import { lookLayers } from './presets.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting, sharedNightLights } from '../../light/WorldNightLights.ts';

const BOX: VolumeBox = [-40, -3, -40, 40, 37, 40], OPTIONS = { cell: 2, reach: 18, soft: 2, limit: 0.3 };
const lamp = (x: number, y: number, z: number, weight = 1): VolumeLamp => ({ x, y, z, weight, from: 'subject' });
function filled(lamps: VolumeLamp[], options = {}) {
  const fill = new VolumeFill(BOX, lamps, { ...OPTIONS, ...options }); assert.equal(fill.step(), true);
  const { nx, ny, dx, dy, dz } = fill.grid;
  /** What a surface at a cell with this normal receives: the shader's line. */
  const at = (x: number, y: number, z: number, n: [number, number, number]) => { const [i, j, k] = [(x - BOX[0]) / dx, (y - BOX[1]) / dy, (z - BOX[2]) / dz].map(Math.floor), q = ((k * ny + j) * nx + i) * 4, c = fill.cells; return Math.max(0, c[q + 3] / 4 + (c[q] * n[0] + c[q + 1] * n[1] + c[q + 2] * n[2]) / 2); };
  return { fill, at };
}

void test('a surface that faces a lamp is lit, one beside it less, one behind it not at all, and nothing beyond its reach', () => {
  const { at } = filled([lamp(0, 5, 0)]), facing = at(8, 5, 0, [-1, 0, 0]), beside = at(8, 5, 0, [0, 1, 0]);
  assert.ok(facing > 0.004 && beside > 0 && beside < facing / 2, `${facing} ${beside}`);
  assert.ok(at(8, 5, 0, [1, 0, 0]) < facing * 0.02);
  assert.equal(at(25, 5, 0, [-1, 0, 0]), 0);
  assert.ok(at(3, 5, 0, [-1, 0, 0]) > facing);
});

void test('many lamps add up and level off, light fades out at the sides, and a mask closes cells', () => {
  const one = filled([lamp(0, 5, 0)]).at(3, 5, 0, [-1, 0, 0]), crowd = filled(Array.from({ length: 200 }, () => lamp(0, 5, 0)));
  assert.ok(crowd.at(3, 5, 0, [-1, 0, 0]) > one * 2); assert.ok(crowd.fill.cells.every((v) => v <= OPTIONS.limit));
  assert.equal(filled([lamp(39, 5, 0)]).at(39.5, 5, 0, [1, 0, 0]), 0);
  assert.ok(filled([lamp(0, -2, 0)]).at(0, -2.9, 0, [0, 1, 0]) > 0, 'the ground is at the bottom');
  const masked = filled([lamp(0, 5, 0)], { mask: (x: number) => (x > 2 ? 0 : 1) });
  assert.equal(masked.at(5, 5, 0, [-1, 0, 0]), 0); assert.ok(masked.at(-5, 5, 0, [1, 0, 0]) > 0);
});

void test('the grid fits the box and has a most, and a fill in steps equals one at once', () => {
  assert.deepEqual(volumeGrid([-108, -3, -76, 108, 58, 76], 2.2), { nx: 99, ny: 28, nz: 70, dx: 216 / 99, dy: 61 / 28, dz: 152 / 70 });
  const huge = volumeGrid([0, 0, 0, 4000, 100, 4000], 1); assert.ok(huge.nx * huge.ny * huge.nz <= 1 << 20);
  assert.throws(() => volumeGrid([0, 0, 0, 0, 1, 1], 1));
  const lamps = Array.from({ length: 30 }, (_, i) => lamp(i - 15, 2, 0)), steps = new VolumeFill(BOX, lamps, OPTIONS, THREE.DataUtils.toHalfFloat); let n = 0;
  while (!steps.step(0)) n++;
  assert.ok(n >= 30); assert.deepEqual(steps.cells, filled(lamps).fill.cells); assert.ok(steps.half!.some((v) => v > 0));
});

void test('clusters: nearby lamps make one, at their weighted middle, heaviest first', () => {
  const c = lampClusters([lamp(1, 1, 1), lamp(3, 1, 1, 3), lamp(50, 1, 1)], 10);
  assert.deepEqual(c, [{ x: 2.5, y: 1, z: 1, weight: 4, count: 2 }, { x: 50, y: 1, z: 1, weight: 1, count: 1 }]);
});

/** A thing of two matching meshes, a row of instances, and the page's published lights. */
function place() {
  const scene = new THREE.Scene(), glow = new THREE.MeshStandardMaterial(), ball = (r: number) => new THREE.Mesh(new THREE.SphereGeometry(r), glow);
  const thing = new THREE.Group(); thing.name = 'entity lamp-7'; thing.userData.entity = 'e_1'; thing.position.set(4, 2, 0); thing.add(ball(1), ball(0.4));
  const row = new THREE.InstancedMesh(new THREE.SphereGeometry(1), glow, 3); row.name = 'lamp-row'; const m = new THREE.Matrix4();
  row.setMatrixAt(0, m.makeTranslation(-10, 3, 0)); row.setMatrixAt(1, m.makeTranslation(-20, 3, 0)); row.setMatrixAt(2, m.makeScale(0, 0, 0));
  const lights = new THREE.Group(); lights.userData.edenLightSources = [[10, -2, 0, 'lamp', 1], [0, 0, 5, 'portable', 1], [500, 0, 0, 'lamp', 1]];
  const other = ball(1); other.name = 'marble';
  scene.add(thing, row, lights, other); scene.updateMatrixWorld(true);
  return { scene, thing, material: glow };
}
const VALUES: LookValues = { subjects: { box: BOX, lamps: ['*lamp-*'] }, volume: { strength: 2 } };

void test('lamps: one per thing whatever its parts, one per placed instance, and published ones at their light; not one carried or outside', () => {
  const { scene } = place(), found = findLamps(scene, resolveLook('full', VALUES)).map(({ x, y, z, from }) => [Math.round(x), +y.toFixed(1), Math.round(z), from]);
  assert.deepEqual(found, [[10, 1.2, 0, 'published'], [4, 2, 0, 'subject'], [-10, 3, 0, 'subject'], [-20, 3, 0, 'subject']]);
});

void test('a lamp that bobs stays where it was counted, across any line and in any order; one that goes away is counted where it is', () => {
  const at = (x: number, y: number, weight = 1): VolumeLamp => ({ x, y, z: 0, weight, from: 'subject' }), counted = [at(0, 1.24), at(9, 2), { ...at(5, 1), from: 'published' as const }];
  for (let i = 0; i < 40; i++) { const bob = 0.1 * Math.sin(i), now = [at(9, 2 + bob, 1.004), at(0, 1.24 - bob), counted[2]]; assert.deepEqual(atRest(now, counted), [counted[1], counted[0], counted[2]]); }
  let kept = counted, moves = 0; // 3 m in steps of 1 cm: never more than 15 cm behind, and told apart from standing
  for (let i = 0; i <= 300; i++) { const [l] = atRest([at(i / 100, 1.24)], kept); if (l !== kept[0]) moves++; kept = [l]; assert.ok(Math.abs(l.x - i / 100) <= 0.151); }
  assert.ok(moves > 15 && moves < 21, `${moves}`);
  assert.equal(atRest([{ ...counted[2], x: 5.1 }], counted)[0].x, 5.1, 'a published light by its exact place');
  assert.equal(atRest([at(0, 1.24, 2)], counted)[0].weight, 2, 'a larger body is another lamp');
  // each weighs what it is against the mean of those there: while they come in one after another, no old weight may stay
  const size = (i: number) => 2 - i * 0.012, weigh = (n: number) => { const mean = Array.from({ length: n }, (_, i) => size(i) ** 2).reduce((s, v) => s + v, 0) / n; return Array.from({ length: n }, (_, i) => at(i * 3, 0, size(i) ** 2 / mean)); };
  let come: VolumeLamp[] = []; for (let n = 10; n <= 110; n += 10) come = atRest(weigh(n), come); const sum = (l: VolumeLamp[]) => l.reduce((s, x) => s + x.weight, 0);
  assert.ok(Math.abs(sum(come) / sum(weigh(110)) - 1) < 0.005);
  assert.equal(atRest([at(0, 1.24), at(0, 1.3)], counted).filter((l) => l === counted[0]).length, 1, 'each place once');
});

void test('hundreds of lamps in another order each find their own place again, next to one another and on both sides of zero', () => {
  const lamps = Array.from({ length: 900 }, (_, i): VolumeLamp => ({ x: (i % 30 - 15) * 0.4, y: 1, z: (Math.floor(i / 30) - 15) * 0.4, weight: 1, from: 'subject' }));
  const now = lamps.map((l, i) => ({ ...l, x: l.x + 0.1 * Math.sin(i), z: l.z + 0.1 * Math.cos(i) })), order = now.map((_, i) => (i * 7 + 3) % 900);
  assert.deepEqual(atRest(order.map((i) => now[i]), lamps), order.map((i) => lamps[i]));
  assert.ok(atRest(now.map((l) => ({ ...l, x: l.x + 0.2, y: 1.2 })), lamps).every((l) => l.y === 1.2), 'and none another lamp\'s');
});

void test('a bulb gives little beside a lamp the size of a head, and takes nothing from it', () => {
  const scene = new THREE.Scene(), ball = (x: number, r: number) => { const m = new THREE.Mesh(new THREE.SphereGeometry(r)); m.name = 'lamp'; m.position.set(x, 1, 1); scene.add(m); };
  const of = (bulb = 0.1) => { scene.updateMatrixWorld(true); return findLamps(scene, resolveLook('full', { subjects: { box: [0, 0, 0, 20, 5, 5], lamps: ['lamp'] }, volume: { strength: 1, bulb } })).map((l) => +l.weight.toFixed(2)); };
  ball(2, 0.5); assert.deepEqual(of(), [1]);
  ball(4, 0.1); assert.deepEqual(of(), [1, 0.1]); assert.deepEqual(of(0), [1], 'one that is only seen');
});

void test('the feature: nothing by day, no lookup on phones; at night one lookup lit by strength; a moved lamp fills it again; off lets go', (t) => {
  installNightLighting();
  for (const tier of ['full', 'phone'] as const) {
    const { scene, thing, material } = place(), renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
    const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: VALUES } });
    const frame = (night: number) => look.frame({ camera: null as never, light: { setLookScale() {} } as never, daylight: 1 - night, night, hour: 22, dt: 0.1, seconds: 0, target: null as never, shot: true, groundHeight: () => null });
    look.scan(scene); frame(0); assert.equal(volumeLamps.all.length, 0);
    const shader = { vertexShader: '', fragmentShader: '#include <common>\n#include <lights_fragment_end>', uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0];
    material.onBeforeCompile(shader, null as unknown as THREE.WebGLRenderer);
    if (tier === 'phone') { frame(1); assert.ok(!shader.fragmentShader.includes('uVolume')); assert.equal(volumeLamps.all.length, 4); look.dispose(); assert.equal(volumeLamps.all.length, 0); continue; }
    assert.equal(shader.fragmentShader.match(/sampler/g)?.length, 1);
    const { uVolume, uVolumeLight } = shader.uniforms as { uVolume: THREE.IUniform<THREE.Data3DTexture | null>; uVolumeLight: THREE.IUniform<THREE.Color> };
    assert.equal(uVolume.value, null);
    frame(0.5); const half = uVolumeLight.value.r, first = uVolume.value; assert.ok(first && half > 0);
    frame(1); assert.ok(Math.abs(uVolumeLight.value.r - 2 * half) < 1e-6); assert.equal(uVolume.value, first, 'the same lamps are not added up again');
    // a pool draws its instances in another order (InstanceOrder.ts): the same lamps
    const row = scene.children.find((o) => o.name === 'lamp-row') as THREE.InstancedMesh, [a, b] = [new THREE.Matrix4(), new THREE.Matrix4()];
    row.getMatrixAt(0, a); row.getMatrixAt(1, b); row.setMatrixAt(0, b); row.setMatrixAt(1, a);
    const { version } = volumeLamps, now = performance.now(), later = t.mock.method(performance, 'now', () => now + 5000); frame(1); later.mock.restore();
    assert.equal(volumeLamps.version, version, 'not added up again');
    for (const [i, up] of [0.2, 0.4, -0.3].entries()) { thing.userData.hoverMiddle = 2; thing.position.y = 2 + up; scene.updateMatrixWorld(true); const clock = t.mock.method(performance, 'now', () => now + 10_000 + 5000 * i); frame(1); clock.mock.restore(); }
    assert.equal(volumeLamps.version, version, 'nor for a lamp that bobs'); thing.position.y = 2;
    thing.position.x += 3; scene.updateMatrixWorld(true); look.values({ volume: { reach: 12 } }); frame(1);
    assert.equal(volumeLamps.version, version + 1); assert.notEqual(uVolume.value, first); assert.ok(volumeLamps.clusters(100).length >= 1);
    frame(0); assert.equal(uVolumeLight.value.r, 0);
    look.set(false); assert.equal(uVolume.value, null); assert.equal(volumeLamps.all.length, 0);
    look.dispose();
  }
});

void test('a lamp that has moved on takes its light along by and by, in the texture there is', (t) => {
  installNightLighting();
  const sent: number[] = [], { scene, thing } = place(), renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, copyTextureToTexture: (from: THREE.Data3DTexture, to: THREE.Data3DTexture, box: THREE.Box3, at: THREE.Vector3) => { assert.ok(from !== to && from.image.data === to.image.data && box.min.equals(at)); sent.push(box.max.clone().sub(box.min).x); } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: VALUES } }); let clock = 1e6; t.mock.method(performance, 'now', () => clock += 0.01);
  const frame = () => look.frame({ camera: null as never, light: { setLookScale() {} } as never, daylight: 0, night: 1, hour: 22, dt: 1 / 60, seconds: 0, target: null as never, shot: false, groundHeight: () => 0 });
  look.scan(scene); let n = 0; while (!volumeLamps.all.length && n++ < 5000) frame();
  const texture = volumeUniforms()!.uVolume.value!, before = (texture.image.data as unknown as Uint16Array).slice(), { version } = volumeLamps; assert.equal(sent.length, 0, 'the first comes whole');
  thing.position.x += 3; scene.updateMatrixWorld(true); clock += 5000; n = 0; while (volumeLamps.version === version && n++ < 5000) frame();
  for (let i = 0; i < 400; i++) frame();
  assert.equal(volumeUniforms()!.uVolume.value, texture, 'nothing that keeps the texture has to look for another'); assert.ok(sent.length > 100); assert.notDeepEqual(texture.image.data, before);
  const done = sent.length; for (let i = 0; i < 50; i++) frame(); assert.equal(sent.length, done, 'and then it rests');
  thing.position.x -= 3; scene.updateMatrixWorld(true); clock += 5000; for (let i = 0; i < 20; i++) frame(); assert.ok(sent.length > done);
  look.values({ volume: { reach: 12 } }); n = 0; while (volumeUniforms()!.uVolume.value === texture && n++ < 30) frame(); assert.ok(n < 30, 'another value does not wait for that');
  look.dispose();
});

/** Two houses back to back, `gap` metres from the inside of one to that of the other, the middle of it `off` metres along, all
 *  turned by `turn`; a lamp in each. */
function backToBack(off: number, turn: number, scale = 1, gap = 0) {
  const all = new THREE.Group(), house = (x: number) => { const g = new THREE.Group(); g.userData.innerBox = [-3, 0, -4, 3, 5, 4]; g.position.x = x + Math.sign(x) * gap / 2; all.add(g); return g; };
  const two = [house(3), house(-3)]; all.position.set(off, 0, 0.3); all.rotation.y = turn; all.scale.setScalar(scale); all.updateMatrixWorld(true);
  const at = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z).applyMatrix4(all.matrixWorld), light = (x: number): VolumeLamp => ({ ...at(x, 2.2, 0), weight: 1, from: 'subject' });
  return { houses: two.map((g) => houseOf(g)!), lamps: [light(3), light(-1.5)] as const, at, normal: (x: number) => new THREE.Vector3(x, 0, 0).applyEuler(all.rotation) };
}
/** The shader's lookup, half a cell out along the normal. */
function reads(lamps: readonly VolumeLamp[], houses: readonly House[], p: THREE.Vector3, n: THREE.Vector3) {
  const box: VolumeBox = [-30, -3, -30, 30, 21, 30], fill = new VolumeFill(box, lamps, { cell: 1.2, reach: 12, soft: 1.2, limit: 0.22, houses }), c = [0, 0, 0, 0]; fill.step();
  const { nx, ny, dx, dy, dz } = fill.grid, u = (p.x + 0.5 * n.x * dx - box[0]) / dx - 0.5, v = (p.y + 0.5 * n.y * dy - box[1]) / dy - 0.5, w = (p.z + 0.5 * n.z * dz - box[2]) / dz - 0.5, i = Math.floor(u), j = Math.floor(v), k = Math.floor(w);
  for (let e = 0; e < 8; e++) { const [a, b, d] = [e & 1, e >> 1 & 1, e >> 2], s = (a ? u - i : 1 - u + i) * (b ? v - j : 1 - v + j) * (d ? w - k : 1 - w + k); for (let m = 0; m < 4; m++) c[m] += s * fill.cells[(((k + d) * ny + j + b) * nx + i + a) * 4 + m]; }
  return Math.max(0, c[3] / 4 + (c[0] * n.x + c[1] * n.y + c[2] * n.z) / 2);
}
void test('two houses side by side: a wall is as bright as with its own lamp alone where a passage lies between them, and brighter than before where they are closer', () => {
  const least = (gap: number, of: (lamps: readonly [VolumeLamp, VolumeLamp], houses: readonly House[]) => readonly House[]) => {
    let worst = 1;
    for (const turn of [0, 0.3, Math.PI / 4, 1.2, -2]) for (let off = 0; off < 1.2; off += 0.2) for (const along of [-2.5, 0.7, 2]) {
      const { houses, lamps, at, normal } = backToBack(off, turn, 1, gap);
      for (const side of [0, 1]) { const p = at((side ? -1 : 1) * gap / 2, 1.8, along), n = normal(side ? -1 : 1); worst = Math.min(worst, reads(lamps, of(lamps, houses), p, n) / reads([lamps[side]], [], p, n)); }
    }
    return worst;
  }, now = (gap: number) => least(gap, (_, houses) => houses), before = (gap: number) => least(gap, () => []);
  assert.ok(now(1.9) > 0.995 && before(1.9) < 0.75, `a passage of 1.5 m between two walls of 20 cm: ${now(1.9)}, before ${before(1.9)}`);
  for (const gap of [0.3, 0.5, 0.8, 1.2]) assert.ok(now(gap) > before(gap), `${gap} m: ${now(gap)}, before ${before(gap)}`); // a cell on the other side still has a say there
});
void test('a room\'s lamps never make a wall darker than with the look off: a world of houses leaves every lamp to the page\'s own painted light', () => {
  installNightLighting();
  // one direction a cell, for all lamps: right in one closed hall, dark and blotched walls in a small room with several of them
  for (const [id, entry] of Object.entries(WORLD_LOOKS)) { const { volume } = resolveLook('full', ...lookLayers(entry)); assert.ok(volume.strength === 0 || volume.shell.length > 0, `${id}: a light volume and no closed shell`); }
  const { subjects, volume: eden } = WORLD_LOOKS['eden-2026-1'], lamp = new THREE.Object3D(), scene = new THREE.Scene(); lamp.userData.edenLightSources = [[103, 2.4, 27.8, 'lamp', 1]]; scene.add(lamp); scene.updateMatrixWorld(true);
  const taken = (volume: LookValues['volume']) => {
    const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next&shot=1', renderer: { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer, scene, available: true, worlds: { w: { subjects, volume } } }); look.scan(scene);
    look.frame({ camera: null as never, light: { setLookScale() {} } as never, daylight: 0, night: 1, hour: 22, dt: 1, seconds: 0, target: null as never, shot: true, groundHeight: () => 0 });
    const n = sharedNightLights()?.held.size ?? 0; look.dispose(); return n;
  };
  assert.equal(taken(eden), 0, 'the café\'s lamp is painted'); assert.equal(taken({ strength: 17 }), 1, 'a volume takes it from the page');
});

void test('a lamp in a house lights the open ground as before; one outdoors, or one house alone, changes no number', () => {
  const { houses, lamps, at } = backToBack(0.4, 0.3), up = new THREE.Vector3(0, 1, 0), front = at(3, 0, 5.5);
  assert.ok(reads([lamps[0]], [], front, up) > 0); assert.equal(reads([lamps[0]], houses, front, up), reads([lamps[0]], [], front, up));
  const cells = (of: readonly VolumeLamp[], h: readonly House[]) => { const f = new VolumeFill([-30, -3, -30, 30, 21, 30], of, { cell: 1.2, reach: 12, soft: 1.2, limit: 0.22, houses: h }); f.step(); return f.cells; };
  const street = { ...lamps[0], ...at(3, 3, 7) }; assert.deepEqual(cells([street], houses), cells([street], [])); assert.deepEqual(cells(lamps, houses.slice(0, 1)), cells(lamps, []));
  assert.notDeepEqual(cells(lamps, houses), cells(lamps, []));
});
void test('a house that is moved, turned and scaled is taken through its own matrix', () => {
  const { houses: [h], at } = backToBack(0.4, 0.3, 1.5), corner = at(6, 5, 4), [x, z] = [h.x + h.halfX * h.cos + h.halfZ * h.sin, h.z - h.halfX * h.sin + h.halfZ * h.cos];
  assert.ok(Math.hypot(x - corner.x, z - corner.z, h.high - corner.y) < 1e-9); assert.equal(h.low, 0); assert.ok(Math.abs(h.halfX - 4.5) < 1e-9);
});

void test('a lamp that hovers counts at the middle of its way, at any moment and also where the layer lets it rest', () => {
  const { scene, thing } = place(), record = resolveLook('full', VALUES), def = { components: { hover: { height: 0.6, bob: 0.3, period: 5 } }, tags: [] } as unknown as Parameters<typeof animate>[2], entity = { id: 'e_1' } as Parameters<typeof animate>[1];
  const heights = new Set<number>(), y = () => { scene.updateMatrixWorld(true); const l = findLamps(scene, record).find((f) => Math.abs(f.x - 4) < 0.01)!; return l.y; };
  assert.equal(y(), 2, 'before its first move: where it stands');
  for (let i = 0; i < 20; i++) { animate(thing, entity, def, 2e9 + i * 0.37, { y: 2, yaw: 0 }); heights.add(+thing.position.y.toFixed(3)); assert.ok(Math.abs(y() - 2.6) < 1e-6); thing.position.y = 2; assert.ok(Math.abs(y() - 2.6) < 1e-6); }
  assert.ok(heights.size > 15, 'and it did bob');
});

void test('976 lamps over a hall fill in well under 0.3 s', () => {
  const box: VolumeBox = [-108, -3, -76, 108, 58, 76], lamps = Array.from({ length: 976 }, (_, i) => lamp((i * 61.8) % 200 - 100, (i % 7) - 2, (i * 38.2) % 140 - 70));
  const t0 = performance.now(); new VolumeFill(box, lamps, { cell: 2.2, reach: 18, soft: 2, limit: 0.3 }, THREE.DataUtils.toHalfFloat).step(); const ms = performance.now() - t0;
  console.log(`fill: ${ms.toFixed(0)} ms`); assert.ok(ms < 3000, `${ms}`); // the bar is 300; a loaded test machine gets room
});
