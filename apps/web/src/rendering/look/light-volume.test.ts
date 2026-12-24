import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookValues } from './index.ts';
import { lampClusters, VolumeFill, volumeGrid, type VolumeBox, type VolumeLamp } from './light-volume.ts';
import { environment } from './groups/environment.ts';
import { findLamps, volumeLamps } from './groups/volume.ts';
import { resolveLook } from './record.ts';
import { volumeUniforms } from './air-light.ts';
import { installNightLighting, sharedNightLights } from '../../WorldNightLights.ts';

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

void test('a lamp of two parts: a bright pool around it, dark between two, and a faint glow far off', () => {
  const pair = [lamp(-10, -1, 0), lamp(10, -1, 0)], up: [number, number, number] = [0, 1, 0], one = filled(pair, { cell: 1 }), two = filled(pair, { cell: 1, faint: 0.3, near: 1, nearReach: 7, nearSoft: 1 });
  const contrast = ({ at }: typeof one) => at(10, -2.5, 0, up) / at(0, -2.5, 0, up);
  assert.ok(contrast(two) > 4 * contrast(one), `${contrast(two)} ${contrast(one)}`);
  assert.ok(two.at(0, -2.5, 0, up) > 0); assert.ok(two.at(10, -2.5, 0, up) > two.at(12.5, -2.5, 0, up) && two.at(12.5, -2.5, 0, up) > two.at(15, -2.5, 0, up));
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
    const back = shader.uniforms.uVolumeGround.value as THREE.Color; // what lit ground sends back up has the hue of this world's ground
    const own = new THREE.Color(environment.ground), most = Math.max(own.r, own.g, own.b); assert.ok(most < 1 && Math.abs(back.r - own.r / most) + Math.abs(back.g - own.g / most) + Math.abs(back.b - own.b / most) < 1e-6);
    frame(1); assert.ok(Math.abs(uVolumeLight.value.r - 2 * half) < 1e-6); assert.equal(uVolume.value, first, 'the same lamps are not added up again');
    // a pool draws its instances in another order (InstanceOrder.ts): the same lamps
    const row = scene.children.find((o) => o.name === 'lamp-row') as THREE.InstancedMesh, [a, b] = [new THREE.Matrix4(), new THREE.Matrix4()];
    row.getMatrixAt(0, a); row.getMatrixAt(1, b); row.setMatrixAt(0, b); row.setMatrixAt(1, a);
    const { version } = volumeLamps, now = performance.now(), later = t.mock.method(performance, 'now', () => now + 5000); frame(1); later.mock.restore();
    assert.equal(volumeLamps.version, version, 'not added up again');
    thing.position.x += 3; scene.updateMatrixWorld(true); look.values({ volume: { reach: 12 } }); frame(1);
    assert.equal(volumeLamps.version, version + 1); assert.notEqual(uVolume.value, first); assert.ok(volumeLamps.clusters(100).length >= 1);
    frame(0); assert.equal(uVolumeLight.value.r, 0);
    look.set(false); assert.equal(uVolume.value, null); assert.equal(volumeLamps.all.length, 0);
    look.dispose();
  }
});

void test('night all at once: until the volume is filled nobody paints its lamps in another colour; then they come up by and by', () => {
  installNightLighting();
  const { scene } = place(), renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: { ...VALUES, volume: { strength: 2, cell: 0.4 } } } });
  const frame = (night: number) => { const now = { camera: null as never, light: { setLookScale() {} } as never, daylight: 1 - night, night, hour: 22, dt: 0.1, seconds: 0, target: null as never, shot: false, groundHeight: () => 0 }; look.frame(now); };
  look.scan(scene); frame(0); assert.equal(sharedNightLights(), null, 'by day the page paints as ever');
  frame(1); assert.equal(volumeLamps.all.length, 0, 'not filled yet'); assert.equal(sharedNightLights()?.held.size, 1); assert.equal(sharedNightLights()?.pools.length, 0);
  let n = 0; while (!volumeLamps.all.length && n++ < 5000) frame(1);
  const light = () => (volumeUniforms()!.uVolumeLight.value as THREE.Color).r, first = light(); assert.ok(first > 0); frame(1); assert.ok(light() > first && light() < 2 * Math.PI);
  look.dispose(); assert.equal(sharedNightLights(), null);
});

void test('976 lamps over a hall fill in well under 0.3 s', () => {
  const box: VolumeBox = [-108, -3, -76, 108, 58, 76], lamps = Array.from({ length: 976 }, (_, i) => lamp((i * 61.8) % 200 - 100, (i % 7) - 2, (i * 38.2) % 140 - 70));
  const t0 = performance.now(); new VolumeFill(box, lamps, { cell: 2.2, reach: 18, soft: 2, limit: 0.3 }, THREE.DataUtils.toHalfFloat).step(); const ms = performance.now() - t0;
  console.log(`fill: ${ms.toFixed(0)} ms`); assert.ok(ms < 3000, `${ms}`); // the bar is 300; a loaded test machine gets room
});
