import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WebGLRenderLists } from 'three/src/renderers/webgl/WebGLRenderLists.js';
import { drapeArea, layerOf, Soup, soupMesh, type RGB } from '../src/gen-mesh/soup.ts';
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
    const p = g.attributes.position.array, c = g.attributes.color.array, n = g.index?.count ?? g.attributes.position.count, at = (k: number) => (g.index ? g.index.getX(k) : k) * 3;
    for (let t = 0; t < n; t += 3) {
      const a = at(t), b = at(t + 1), d = at(t + 2), ax = p[a], az = p[a + 2], ux = p[b] - ax, uz = p[b + 2] - az, vx = p[d] - ax, vz = p[d + 2] - az, area = ux * vz - uz * vx; if (!area) continue;
      points.forEach(([x, z], i) => {
        const v = ((x - ax) * vz - (z - az) * vx) / area, w = (ux * (z - az) - uz * (x - ax)) / area; if (v < 0 || w < 0 || v + w > 1) return;
        const y = p[a + 1] + (p[b + 1] - p[a + 1]) * v + (p[d + 1] - p[a + 1]) * w; if (y < top[i] - 1e-4) return; top[i] = Math.max(top[i], y); out[i] = [c[a], c[a + 1], c[a + 2]];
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

/** A ground whose layer comes from when it was laid, then from its size. */
function layer(born: number, x: number, z: number, wide: number, deep: number, color: RGB): Ground & { born: number; m2: number; over: (x: number, z: number) => boolean } {
  const soup = new Soup(), poly: [number, number][] = [[x - wide, z - deep], [x + wide * 0.8, z - deep * 0.9], [x + wide, z + deep], [x - wide * 0.7, z + deep * 0.8]]; drapeArea(soup, poly, 1.5, (a, b) => land(a, b) + Math.sin(a * 2.1) * Math.cos(b * 1.7) * 0.05, 0.02, () => color);
  const inside = (px: number, pz: number) => { let c = false; for (let i = 0, k = 3; i < 4; k = i++) if ((poly[i][1] > pz) !== (poly[k][1] > pz) && px < (poly[k][0] - poly[i][0]) * (pz - poly[i][1]) / (poly[k][1] - poly[i][1]) + poly[i][0]) c = !c; return c; };
  return { born, m2: wide * deep, mesh: soupMesh(soup, `laid at ${born}`, { shadow: false, layer: layerOf(poly, born) })!, at: [x, z], half: wide, color, over: inside };
}
test('grounds whose outlines cross: the later laid lies on the earlier, of one step the smaller on the wider, drawn alone or as one piece', async () => {
  const base = layer(16_661, 0, 0, 130, 90, [1, 0, 0]), dark = (x = 60) => layer(4_881_848, x, 10, 120, 70, [0, 1, 0]), heart = layer(4_881_848, 70, 15, 40, 60, [0, 0, 1]), tile = layer(48_157, 95, 60, 50, 60, [1, 1, 0]);
  // in no order at all, as a world lists its things; then the dark one is moved (made anew), then taken away
  for (const now of [[heart, dark(), tile, base], [tile, dark(-40), base, heart], [heart, base, tile]]) {
    const scene = new THREE.Scene(), roots = now.map((g) => { const r = new THREE.Group(); r.add(g.mesh); scene.add(r); return r; }), points: [number, number][] = [], top: RGB[] = [];
    for (let i = 0; i < 400; i++) { const x = -150 + (i * 137.31) % 320, z = -110 + (i * 61.77) % 240, on = now.filter((g) => g.over(x, z)).sort((a, b) => b.born - a.born || a.m2 - b.m2); if (on.length < 2) continue; points.push([x, z]); top.push(on[0].color); }
    assert.ok(points.length > 20, `${points.length} places with two or more`);
    for (const [side, eye] of Object.entries(EYES)) assert.deepEqual(seen(scene, eye, points), top, `each drawn alone, from the ${side}`);
    const owner = new StaticBatchOwner(scene, { cellSize: 512, maxMergedBytes: 64 * 1024 * 1024, maxWorkingBytes: 128 * 1024 * 1024 }); await owner.prepare(roots, { generation: 1, sharePlainMaterials: true, incremental: true, hideWholeRoots: true });
    assert.equal(owner.inspection().batches, 1); assert.equal(owner.inspection().batchedMeshes, now.length); for (const [side, eye] of Object.entries(EYES)) owner.withRender(() => assert.deepEqual(seen(scene, eye, points), top, `as one piece, from the ${side}`)); owner.dispose();
  }
});
test('the layer of a ground: between 0 and 1, a step later always over, in one step a ten-thousandth smaller already over', () => {
  const square = (side: number): [number, number][] => [[0, 0], [side, 0], [side, side], [0, side]];
  for (const born of [0, 1, 48_157, 4_881_848, 2 ** 31]) { const o = layerOf(square(300), born); assert.ok(o > 0 && o < 1); assert.ok(layerOf(square(4000), born + 1) > layerOf(square(0.5), born)); assert.ok(layerOf(square(299.98), born) > o, `${born}`); }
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
  // a material with a shader of its own is never plain: there the index still divides
  const own = Object.assign(new THREE.MeshStandardMaterial(), { map: new THREE.Texture() }), scene = new THREE.Scene(), root = new THREE.Group(); scene.add(root);
  root.add(...[false, false, true, true].map((plain, i) => { const m = box(i * 3, plain); m.material = own; return m; }));
  const owner = new StaticBatchOwner(scene); await owner.prepare([root], { generation: 1, sharePlainMaterials: true }); assert.equal(owner.inspection().batches, 2); owner.dispose();
});
