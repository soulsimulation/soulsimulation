import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { meshFor, type MeshCtx } from '../src/gen-mesh/registry.ts';
import { MaterialLib } from '../src/gen-mesh/materials.ts';
import '../src/gen-mesh/areas.mesh.ts';
import { mergedRealismAttributes, mergedRealismMaterial } from '../src/WorldEdenRealism.ts';
import { WebGLRenderLists } from 'three/src/renderers/webgl/WebGLRenderLists.js';
import { drapeArea, Soup, soupMesh, type RGB } from '../src/gen-mesh/soup.ts';
import { StaticBatchOwner } from '../src/rendering/StaticBatchOwner.ts';

// Painted grounds lie at one height, so where two overlap the one drawn last is the one that is seen. A wide one shares its
// corners and has an index, a small one has none: they still have to become one piece, in the order they were made.
type Ground = { mesh: THREE.Mesh; at: [number, number]; half: number; color: RGB };
const land = (x: number, z: number) => Math.sin(x / 40) * 1.5 + Math.cos(z / 55) * 1.2;
function ground(x: number, z: number, side: number, color: RGB): Ground {
  const h = side / 2, soup = new Soup(); drapeArea(soup, [[x - h, z - h], [x + h, z - h], [x + h, z + h], [x - h, z + h]], 1.5, land, 0.02, () => color);
  return { mesh: soupMesh(soup, `ground ${side} at ${x} ${z}`, { shadow: false })!, at: [x, z], half: h, color };
}
/** Which ground is seen at each point, by three's own order of drawing and a depth test that lets an equal height through. */
function seen(scene: THREE.Scene, eye: THREE.Vector3, points: [number, number][]): RGB[] {
  const camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 5000); camera.position.copy(eye); camera.lookAt(0, 0, 0); camera.updateMatrixWorld(true); scene.updateMatrixWorld(true);
  const toScreen = new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse), list = new WebGLRenderLists().get(scene, 0), middle = new THREE.Vector3(); list.init();
  scene.traverseVisible((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; m.geometry.boundingSphere ?? m.geometry.computeBoundingSphere(); middle.copy(m.geometry.boundingSphere!.center).applyMatrix4(m.matrixWorld).applyMatrix4(toScreen); list.push(m, m.geometry, m.material as THREE.Material, 0, middle.z, null, camera); });
  list.sort(null, null); const top = points.map(() => -Infinity), out = points.map((): RGB => [0, 0, 0]);
  for (const { geometry: g } of list.opaque as { geometry: THREE.BufferGeometry }[]) {
    const p = g.attributes.position.array, c = g.attributes.color, n = g.index?.count ?? g.attributes.position.count, at = (k: number) => (g.index ? g.index.getX(k) : k) * 3;
    for (let t = 0; t < n; t += 3) {
      const a = at(t), b = at(t + 1), d = at(t + 2), ax = p[a], az = p[a + 2], ux = p[b] - ax, uz = p[b + 2] - az, vx = p[d] - ax, vz = p[d + 2] - az, area = ux * vz - uz * vx; if (!area) continue;
      points.forEach(([x, z], i) => {
        const v = ((x - ax) * vz - (z - az) * vx) / area, w = (ux * (z - az) - uz * (x - ax)) / area; if (v < 0 || w < 0 || v + w > 1) return;
        const y = p[a + 1] + (p[b + 1] - p[a + 1]) * v + (p[d + 1] - p[a + 1]) * w; if (y < top[i] - 1e-4) return; top[i] = Math.max(top[i], y); out[i] = [c.getX(a / 3), c.getY(a / 3), c.getZ(a / 3)];
      });
    }
  }
  return out;
}
const EYES: Record<string, THREE.Vector3> = { 'north-east': new THREE.Vector3(600, 200, -600), 'south-east': new THREE.Vector3(600, 200, 600), 'south-west': new THREE.Vector3(-600, 200, 600), 'north-west': new THREE.Vector3(-600, 200, -600) };

test('grounds with and without an index merge into one piece, and the last made lies on top seen from every side', async () => {
  const made = [ground(-120, 60, 250, [1, 0, 0]), ground(120, -60, 250, [0, 1, 0]), ground(-100, 75, 50, [0, 0, 1]), ground(90, -40, 50, [1, 1, 0])];
  assert.deepEqual(made.map((g) => !!g.mesh.geometry.index), [true, true, false, false]);
  const scene = new THREE.Scene(), roots = made.map((g) => { const r = new THREE.Group(); r.add(g.mesh); scene.add(r); return r; });
  const owner = new StaticBatchOwner(scene, { cellSize: 512, maxMergedBytes: 64 * 1024 * 1024, maxWorkingBytes: 128 * 1024 * 1024 });
  await owner.prepare(roots, { generation: 1, sharePlainMaterials: true, incremental: true, hideWholeRoots: true });
  assert.equal(owner.inspection().batches, 1); assert.equal(owner.inspection().batchedMeshes, 4);
  const points: [number, number][] = [], last: RGB[] = [];
  for (const g of made) for (const [u, v] of [[0.05, 0.03], [0.9, 0.86], [-0.88, 0.93], [0.4, -0.9]]) {
    const x = g.at[0] + u * g.half, z = g.at[1] + v * g.half; points.push([x, z]);
    last.push(made.findLast((o) => Math.abs(x - o.at[0]) < o.half && Math.abs(z - o.at[1]) < o.half)!.color);
  }
  for (const [side, eye] of Object.entries(EYES)) owner.withRender(() => assert.deepEqual(seen(scene, eye, points), last, `seen from the ${side}`));
  // the piece holds every triangle of every ground, one after the other, whatever its index is made of
  const g = (owner.group.children[0] as THREE.Mesh).geometry; let corner = 0, first = 0;
  for (const { mesh } of made) {
    const own = mesh.geometry, n = own.index?.count ?? own.attributes.position.count, p = own.attributes.position, q = g.attributes.position;
    for (let k = 0; k < n; k += 97) { const i = own.index ? own.index.getX(k) : k, j = g.index!.getX(corner + k); assert.equal(j, first + i); assert.ok(q.getX(j) === p.getX(i) && q.getY(j) === p.getY(i) && q.getZ(j) === p.getZ(i)); }
    corner += n; first += p.count;
  }
  assert.equal(g.index!.count, corner); assert.ok(g.index!.array instanceof Uint32Array); assert.ok(g.attributes.position.count > 65535);
  assert.ok(owner.inspection().mergedBytes <= made.reduce((n, { mesh: { geometry: o } }) => n + o.attributes.position.count * 36 + (o.index?.count ?? o.attributes.position.count) * 4, 0));
  owner.dispose();
});

test('plain things without any index stay without one, and a few small ones with and without share a 16-bit one', async () => {
  const material = new THREE.MeshStandardMaterial({ color: 0x884422 }), box = (x: number, plain: boolean) => { const g = new THREE.BoxGeometry(), m = new THREE.Mesh(plain ? g.toNonIndexed() : g, material); m.position.x = x; return m; };
  for (const [kinds, index] of [[[true, true], null], [[true, false, true], Uint16Array]] as const) {
    const scene = new THREE.Scene(), root = new THREE.Group(); root.add(...kinds.map((plain, i) => box(i * 3, plain))); scene.add(root);
    const owner = new StaticBatchOwner(scene); await owner.prepare([root], { generation: 1, sharePlainMaterials: true }); assert.equal(owner.inspection().batches, 1);
    const g = (owner.group.children[0] as THREE.Mesh).geometry; assert.equal(g.index?.array.constructor ?? null, index); assert.equal(g.index?.count ?? g.attributes.position.count, kinds.length * 36);
    // unchanged: the next preparation keeps the piece
    await owner.prepare([root], { generation: 2, sharePlainMaterials: true, incremental: true }); assert.equal(owner.inspection().reusedBatches, 1); owner.dispose();
  }
  // a material that is not plain (here a picture on it) keeps its own copy of everything: its things get the same index
  const own = Object.assign(new THREE.MeshStandardMaterial(), { map: new THREE.Texture() }), scene = new THREE.Scene(), root = new THREE.Group(); scene.add(root);
  root.add(...[false, false, true, true].map((plain, i) => { const m = box(i * 3, plain); m.material = own; return m; }));
  const owner = new StaticBatchOwner(scene); await owner.prepare([root], { generation: 1, sharePlainMaterials: true }); assert.equal(owner.inspection().batches, 1);
  const g = (owner.group.children[0] as THREE.Mesh).geometry; assert.equal(g.index!.count, 4 * 36); assert.equal(g.attributes.position.count, 2 * 24 + 2 * 36); assert.ok(g.attributes.uv); owner.dispose();
});

// Eden's meadow: grass and moss there have a shader of their own, merged through a copy of it that carries more per corner.
const kit = () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'meadow' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  (w.state as { ground?: { palette?: string } }).ground = { palette: 'meadow' }; return w;
};
const lib = new MaterialLib();
function lawn(w: WorldModel, name: string, x: number, z: number, side: number, material: string, color: string): Ground {
  const h = side / 2, r = applyBatch(w, { ops: [{ op: 'place', def: 'core/lawn@1', name, shape: { area: [[x - h, z - h], [x + h, z - h], [x + h, z + h], [x - h, z + h]] }, params: { material, color, edge: 0 } as never }] }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const e = w.get(name)!, def = w.resolvedDef(e.def)!, ctx: MeshCtx = { def, entity: e, params: { ...(e.params ?? {}) } as never, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: lib, tint: (_k, f) => f };
  const mesh = meshFor(def)!.build(ctx) as THREE.Mesh; return { mesh, at: [x, z], half: h, color: [+(color === '#ff0000'), +(color === '#00ff00'), +(color === '#0000ff')] };
}
const shaderMerge = { material: mergedRealismMaterial, attributes: (copy: THREE.BufferGeometry, mesh: THREE.Mesh, to: THREE.Matrix4) => mergedRealismAttributes(copy, mesh, to) };

for (const material of ['grass', 'moss']) test(`a small ${material} ground on a wide one lies on top from every side on Eden's meadow too`, async () => {
  // two of 40,000 m² with an index, two small ones on them without; 37,500 m² is where the index begins
  const w = kit(), made = [lawn(w, 'west', -110, 60, 200, material, '#ff0000'), lawn(w, 'east', 110, -60, 200, material, '#00ff00'), lawn(w, 'small-west', -95, 75, 40, material, '#0000ff'), lawn(w, 'small-east', 80, -40, 40, material, '#0000ff')];
  assert.deepEqual(made.map((g) => !!g.mesh.geometry.index), [true, true, false, false]); assert.ok(made.every((g) => /^meadow lawn turf/.test((g.mesh.material as THREE.Material).name)));
  const scene = new THREE.Scene(), roots = made.map((g) => { const r = new THREE.Group(); r.add(g.mesh); scene.add(r); return r; }), room = 64 * 1024 * 1024;
  const prepare = async (owner: StaticBatchOwner, generation = 1) => { await owner.prepare(roots, { generation, sharePlainMaterials: true, shaderMerge, incremental: true, hideWholeRoots: true, budgetPolicy: 'partial-cells/1' }); return owner.inspection(); };
  const owner = new StaticBatchOwner(scene, { cellSize: 512, maxMergedBytes: room, maxWorkingBytes: 2 * room }), kept = await prepare(owner);
  assert.equal(kept.batches, 1); assert.equal(kept.batchedMeshes, 4);
  const points: [number, number][] = [], last: RGB[] = [];
  for (const g of made) for (const [u, v] of [[0.05, 0.03], [0.9, 0.86], [-0.88, 0.93], [0.4, -0.9]]) {
    const x = g.at[0] + u * g.half, z = g.at[1] + v * g.half; points.push([x, z]);
    last.push(made.findLast((o) => Math.abs(x - o.at[0]) < o.half && Math.abs(z - o.at[1]) < o.half)!.color);
  }
  const hue = (c: RGB): RGB => { const most = Math.max(...c); return c.map((v) => +(v > 0 && v === most)) as RGB; };
  for (const [side, eye] of Object.entries(EYES)) owner.withRender(() => assert.deepEqual(seen(scene, eye, points).map(hue), last, `seen from the ${side}`));
  const g = (owner.group.children[0] as THREE.Mesh).geometry, corners = made.reduce((n, { mesh: { geometry: o } }) => n + (o.index?.count ?? o.attributes.position.count), 0);
  assert.equal(g.index!.count, corners); assert.ok(g.attributes.edenMerged && g.attributes.edenMergedS);
  // unchanged: the next preparation keeps the piece
  assert.equal((await prepare(owner, 2)).reusedBatches, 1); owner.dispose();
  // The bytes of the new index are known before anything is copied: room for the grounds as they are is too little.
  const own = made.reduce((n, { mesh: { geometry: o } }) => n + Object.values(o.attributes).reduce((m, a) => m + a.array.byteLength, 0) + (o.index?.array.byteLength ?? 0), 0);
  const tight = new StaticBatchOwner(scene, { cellSize: 512, maxMergedBytes: own, maxWorkingBytes: 2 * room }), none = await prepare(tight);
  assert.equal(none.batches, 0); assert.equal(none.workingGeometryPeakBytes, 0); tight.dispose();
});
