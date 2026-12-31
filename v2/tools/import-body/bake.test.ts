// What the importer measures and writes a body with (bake.ts, lod.ts): the clustering, the mesh file, the merge of a body's
// materials, and the creatures' bakes against fingerprints recorded on #2750 (B15). `prepare.mjs --test` runs it.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import * as THREE from '../../../mars/viewer/node_modules/three/build/three.module.js';
import type { BodyMotion } from '../../../packages/protocol/src/body-motion.ts';
import { floaterPose } from '../../../apps/web/src/people/bodies/pose.ts';
import { bakeCreature, geometry, merge } from './bake.ts';
import { cluster, decodeMesh, encodeMesh, simplify, type LodMesh } from './lod.ts';

/** A strip of `n` quads along x, 1 cm wide and 5 cm high, two triangles each. */
function strip(n: number): LodMesh {
  const v = (n + 1) * 2, pos = new Float32Array(v * 3), index: number[] = [];
  for (let i = 0; i <= n; i++) pos.set([i * 0.01, 0, 0, i * 0.01, 0.05, 0], i * 6);
  for (let i = 0; i < n; i++) index.push(i * 2, i * 2 + 2, i * 2 + 1, i * 2 + 1, i * 2 + 2, i * 2 + 3);
  return {
    position: pos, normal: new Float32Array(v * 3), color: new Float32Array(v * 3),
    skinIndex: new Uint16Array(v * 4).map((_, k) => (k % 4 === 0 ? Math.floor(k / 8) : 0)), skinWeight: new Float32Array(v * 4).map((_, k) => (k % 4 === 0 ? 1 : 0)),
    index: new Uint32Array(index),
  };
}

test('clustering merges the vertices of a cell, drops collapsed triangles and keeps a vertex its skin', () => {
  const m = strip(10);
  assert.deepEqual(cluster(m, 0.001).index.length, m.index.length, 'a cell smaller than any edge changes nothing');
  const c = cluster(m, 0.035);
  assert.ok(c.index.length < m.index.length && c.index.length > 0);
  assert.equal(c.position.length / 3, Math.max(...c.index) + 1, 'only used vertices kept');
  for (let v = 0; v < c.position.length / 3; v++) {
    assert.ok([...Array(m.position.length / 3).keys()].some((from) =>
      m.skinIndex.slice(from * 4, from * 4 + 4).every((value, k) => value === c.skinIndex[v * 4 + k]) &&
      m.skinWeight.slice(from * 4, from * 4 + 4).every((value, k) => value === c.skinWeight[v * 4 + k])));
  }
});

test('a merged body keeps its UV seams, its maps and one group per material', () => {
  const root = new THREE.Group(), map = new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1);
  const red = new THREE.MeshStandardMaterial({ color: 0xff0000, map }), blue = new THREE.MeshStandardMaterial({ color: 0x0000ff });
  root.add(new THREE.Mesh(new THREE.BoxGeometry(), [red, blue, red, blue, red, blue]));
  const scalarBox = new THREE.BoxGeometry();
  assert.ok(scalarBox.groups.some((group) => group.materialIndex! > 0));
  const scalar = merge({ scene: new THREE.Group().add(new THREE.Mesh(scalarBox, red)) } as any);
  assert.equal(scalar.mesh.index.length, scalarBox.index!.count);
  assert.ok(scalar.mesh.material!.every((material) => material === 0));
  assert.deepEqual(scalar.sourceMaterials, [red]);
  const invalid = new THREE.Group().add(new THREE.Mesh(new THREE.BoxGeometry(), [red]));
  assert.throws(() => merge({ scene: invalid } as any), /body.material-missing/);
  const merged = merge({ scene: root } as any);
  assert.equal(merged.sourceMaterials[0], red); assert.equal(merged.sourceMaterials[1], blue); assert.ok(merged.mesh.uv?.some((v) => v === 1));
  const large = { ...strip(1), material: new Uint16Array(4), index: Uint32Array.from({ length: 300_000 }, (_, i) => i % 3) };
  const complete = geometry(large);
  assert.equal(complete.index!.count, large.index.length);
  assert.deepEqual(complete.groups, [{ start: 0, count: large.index.length, materialIndex: 0 }]);
  for (let i = 0; i < large.index.length; i++) assert.equal(complete.index!.getX(i), large.index[i]);
});

test('CMESH2 retains textured material seams and legacy CMESH1 remains byte-compatible', () => {
  const original = strip(4), legacy = encodeMesh(original); assert.equal(new TextDecoder().decode(legacy.slice(0, 6)), 'CMESH1');
  assert.deepEqual(encodeMesh(decodeMesh(legacy)), legacy);
  const textured = { ...original, uv: new Float32Array(original.position.length / 3 * 2).map((_, i) => i % 2), material: new Uint16Array(original.position.length / 3).fill(1) };
  const encoded = encodeMesh(textured); assert.equal(new TextDecoder().decode(encoded.slice(0, 6)), 'CMESH2');
  assert.deepEqual(decodeMesh(encoded), textured); assert.ok(cluster(textured, 0.015).uv); assert.ok(cluster(textured, 0.015).material?.every((m) => m === 1));
  for (const bytes of [legacy, encoded]) {
    assert.deepEqual(encodeMesh(decodeMesh(Buffer.from(bytes))), bytes);
    const backing = Buffer.alloc(bytes.length + 14); backing.set(bytes, 7);
    const offset = backing.subarray(7, 7 + bytes.length);
    assert.deepEqual(encodeMesh(decodeMesh(offset)), bytes);
    assert.deepEqual(encodeMesh(decodeMesh(new Uint8Array(backing.buffer, backing.byteOffset + 7, bytes.length))), bytes);
  }
  const seam: LodMesh = {
    position: Float32Array.of(0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, -1, 0, 0, 0, -1, 0),
    normal: new Float32Array(18).fill(1), color: new Float32Array(18).fill(0.5),
    uv: Float32Array.of(0, 0, 1, 0, 0, 1, 0.8, 0.7, 0, 0, 1, 1), material: Uint16Array.of(0, 0, 0, 1, 1, 1),
    skinIndex: new Uint16Array(24), skinWeight: new Float32Array(24).map((_, i) => i % 4 === 0 ? 1 : 0),
    index: Uint32Array.of(0, 1, 2, 3, 4, 5),
  };
  const clustered = cluster(seam, 0.001);
  const at = [...Array(clustered.position.length / 3).keys()].filter((i) => clustered.position[i * 3] === 0 && clustered.position[i * 3 + 1] === 0);
  assert.equal(clustered.index.length, 6, 'both seam triangles survive geometrically');
  assert.equal(at.length, 2); assert.notDeepEqual([...clustered.uv!.slice(at[0] * 2, at[0] * 2 + 2)], [...clustered.uv!.slice(at[1] * 2, at[1] * 2 + 2)]);
  assert.notEqual(clustered.material![at[0]], clustered.material![at[1]]);

  // Independent corners on every textured grid triangle must not prevent geometric simplification.
  const points: number[] = [], uv: number[] = [], material: number[] = [], skin: number[] = [], weight: number[] = [];
  for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) {
    for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [1, 0], [1, 1], [0, 1]]) {
      points.push((x + dx) / 32, (y + dy) / 32, 0); uv.push(dx, dy); material.push(x < 16 ? 0 : 1);
      skin.push(0, 1, 0, 0); weight.push((x + 1) / 33, 1 - (x + 1) / 33, 0, 0);
    }
  }
  const dense: LodMesh = { position: Float32Array.from(points), normal: new Float32Array(points.length).fill(1), color: new Float32Array(points.length).fill(0.5),
    uv: Float32Array.from(uv), material: Uint16Array.from(material), skinIndex: Uint16Array.from(skin), skinWeight: Float32Array.from(weight),
    index: Uint32Array.from({ length: points.length / 3 }, (_, i) => i) };
  const before = encodeMesh(dense), low = simplify(dense, 600);
  assert.ok(low.index.length > 0 && low.index.length / 3 <= 600);
  assert.deepEqual(encodeMesh(dense), before, 'full source input is unchanged');
  const tuple = (mesh: LodMesh, v: number) => JSON.stringify([mesh.material![v], ...mesh.uv!.slice(v * 2, v * 2 + 2),
    ...mesh.normal.slice(v * 3, v * 3 + 3), ...mesh.color.slice(v * 3, v * 3 + 3),
    ...mesh.skinIndex.slice(v * 4, v * 4 + 4), ...mesh.skinWeight.slice(v * 4, v * 4 + 4)]);
  const sourceCorners = new Set([...Array(dense.position.length / 3).keys()].map((v) => tuple(dense, v)));
  for (let v = 0; v < low.position.length / 3; v++) assert.ok(sourceCorners.has(tuple(low, v)));
  for (let i = 0; i < low.index.length; i += 3) {
    const [a, b, c] = [...low.index.slice(i, i + 3)];
    assert.equal(low.material![a], low.material![b]); assert.equal(low.material![b], low.material![c]);
    const cross = (low.position[b * 3] - low.position[a * 3]) * (low.position[c * 3 + 1] - low.position[a * 3 + 1]) -
      (low.position[b * 3 + 1] - low.position[a * 3 + 1]) * (low.position[c * 3] - low.position[a * 3]);
    assert.notEqual(cross, 0, 'no geometrically degenerate triangles survive');
  }
});

const hash = (...arrays: ArrayLike<number>[]) => {
  const h = createHash('sha256');
  for (const a of arrays as unknown as ArrayBufferView[]) h.update(Buffer.from(a.buffer, a.byteOffset, a.byteLength));
  return h.digest('hex').slice(0, 16);
};

// Geometry is exact on every engine; the animation texture is compared by its sums and samples, since the rig's
// trig may differ in the last bit between Node versions (bit-identical on one machine).
const RECORDED = {
  duck: { geometry: '41eebf9308f73195', height: 0.722471801822207, length: 18720, sum: 4615.675, sq: 4694.2182, weighted: 226219.1, picks: [0, 0, 0, 0, 0, 0, 0, 0, -0.201088, 0.024919, -0.290457, -0.005434, 0.521762, -0.019757, -0.343446, 0.026013] },
  snail: { geometry: '1930d9ca0835d720', height: 0.5644856960452764, length: 14400, sum: 3585.889, sq: 3605.082, weighted: 175519.849, picks: [0, 0.050051, 0, 0.109327, 0, 0.150196, 0, 0.167181, 0, 0.0381, 0, 0.155347, 0, 0.120438, 0, 0.148849] },
  dog: { geometry: '7c3bd7d5c956b5f0', height: 0.6582908492417704, length: 33120, sum: 8159.239, sq: 8328.7011, weighted: 399477.218, picks: [0, 0, 0, 0, 0, 0, 0, 0, 0, -0.028085, 0, 0.04936, 0, -0.04238, 0, 0.013807] },
} as const;

const near = (a: number, b: number, tolerance: number, what: string) => assert.ok(Math.abs(a - b) <= tolerance, `${what}: ${a} vs ${b}`);

test('each creature bakes the same meshes and animation texture as when they were recorded', () => {
  for (const [species, want] of Object.entries(RECORDED)) {
    const m = bakeCreature(species as keyof typeof RECORDED);
    const geometry = m.lods.flatMap((g) => [g.getAttribute('position').array, g.index!.array]);
    assert.equal(hash(...geometry), want.geometry, `${species} geometry`);
    assert.equal(m.height, want.height, `${species} height`);
    assert.deepEqual(m.clips.map((c) => `${c.name}:${c.frames}`), ['Idle:60', 'Walk:60'], `${species} clips`);
    const d = m.bake.image.data as Float32Array;
    assert.equal(d.length, want.length, `${species} bake size`);
    let sum = 0, sq = 0, weighted = 0;
    for (let i = 0; i < d.length; i++) { sum += d[i]; sq += d[i] * d[i]; weighted += d[i] * ((i % 97) + 1); }
    near(sum, want.sum, 1e-3, `${species} bake sum`);
    near(sq, want.sq, 1e-3, `${species} bake squares`);
    near(weighted, want.weighted, 1e-2, `${species} bake order`);
    want.picks.forEach((v, i) => near(d[Math.floor((i + 0.5) * d.length / 16)], v, 1e-5, `${species} bake sample ${i}`));
  }
});

test('the floater pose, plain and authored, gives the recorded places', () => {
  const motion: BodyMotion = { contract: 'body-motion/1', idle: { period: 3, bob: 0.02, pitch: 0.05, roll: 0.03, yaw: 0.04 }, move: { period: 1, bob: 0.04, pitch: 0.1, roll: 0.05, yaw: 0.02 }, rest: { period: 5, bob: 0.01, pitch: 0.02, roll: 0.01, yaw: 0.01 } };
  const poses = [];
  for (const f of [0, 7, 33]) for (const m of [undefined, motion]) poses.push(floaterPose('pip', { p: [0, 0, 0], yaw: 0 }, { family: 'floater', type: 'ceramic', radius: 0.35, hoverHeight: 0, motion: m }, f, 1 / 30, 0.4));
  assert.equal(createHash('sha256').update(JSON.stringify(poses)).digest('hex').slice(0, 16), '7bbbbabc8f08db40');
});
