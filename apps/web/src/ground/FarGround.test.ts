// #10191: the simple ground of a large world (FarGround.ts). `node --test apps/web/src/ground/FarGround.test.ts`
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { FAR_CELLS, FarGround, KEEP_RATIO, REAL_WITHIN_M, type Colourer, type GroundCells } from './FarGround.ts';
import { BLOCK_M, WHOLE_GROUND_BLOCKS, blocksOf, largeGround, type Extent } from './ground-size.ts';

const square = (side: number): Extent => [-side / 2, -side / 2, side / 2, side / 2];
const grey: Colourer = (at, done) => done(new Float32Array(at.length / 4 * 3).fill(0.5));
/** A ground from a height rule, a metre apart, edges shared, as the page's tiles are. */
function ground(extent: Extent, height: (x: number, z: number) => number, colours = grey) {
  const made = new Map<string, Float32Array>(), tile = (tx: number, tz: number) => {
    let t = made.get(`${tx},${tz}`); if (t) return t;
    t = new Float32Array(65 * 65); for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) t[j * 65 + i] = height(tx * 64 + i, tz * 64 + j); made.set(`${tx},${tz}`, t); return t;
  };
  const far = new FarGround({ extent, tile }, new THREE.MeshStandardMaterial()); for (const _ of far.lay(colours)) { /* all of it */ }
  return { far, forget: () => made.clear() };
}
const hills = (x: number, z: number) => 6 * Math.sin(x / 70) * Math.cos(z / 90) + 0.4 * Math.sin(x / 9);
const down = (far: FarGround, x: number, z: number) => { far.mesh.updateMatrixWorld(true); return new THREE.Raycaster(new THREE.Vector3(x, 500, z), new THREE.Vector3(0, -1, 0)).intersectObject(far.mesh, false); };
const triangles = (far: FarGround) => { const ix = far.mesh.geometry.index!.array; let n = 0; for (let i = 0; i < ix.length; i += 3) if (ix[i] !== ix[i + 1]) n++; return n; };

test('large is a fact of the ground alone: worlds up to 1.5 km are drawn whole, as they were', () => {
  for (const side of [100, 500, 1000, 1200, 1500]) assert.equal(largeGround(square(side)), false, `${side} m`);
  for (const side of [1800, 2450, 4000, 8000]) assert.equal(largeGround(square(side)), true, `${side} m`);
  assert.deepEqual(blocksOf(square(1200)), { x: -3, z: -3, nx: 6, nz: 6 }); assert.ok(36 <= WHOLE_GROUND_BLOCKS);
  assert.deepEqual(blocksOf([-1950, -650, 500, 1800]), { x: -8, z: -3, nx: 10, nz: 11 });
});

test('the simple ground covers the whole world, exact at its corners and along the outer edge, and nothing outside it', () => {
  const { far } = ground([-1984, -640, 512, 1856], hills), { nx, nz } = far.blocks;
  for (const [x, z] of [[-1983.9, -639.9], [511.9, 1855.9], [0.1, 0.1], [-1000.3, 700.7], [300.2, -500.1]]) assert.ok(down(far, x, z).length > 0, `ground at ${x}, ${z}`);
  for (const [x, z] of [[-1990, 0], [520, 0], [0, -650], [0, 1870]]) assert.equal(down(far, x, z).length, 0, `none at ${x}, ${z}`);
  const p = far.mesh.geometry.attributes.position.array, top = (FAR_CELLS + 1) ** 2, each = p.length / 3 / (nx * nz); let seen = 0;
  for (let k = 0; k < nx * nz; k++) for (let c = 0; c < top; c++) {
    const o = (k * each + c) * 3, x = p[o], z = p[o + 2]; if (x < -1984 || x > 512 || z < -640 || z > 1856) continue;
    seen++; assert.ok(Math.abs(p[o + 1] - hills(x, z)) < 1e-4, `corner ${x}, ${z}: ${p[o + 1]}`);
  }
  assert.ok(seen > 5000);
});

test('the miss of a square is the largest height between its simple form and the real ground', () => {
  const { far } = ground(square(2048), hills); let worst = 0;
  for (let z = 1; z < BLOCK_M; z += 7) for (let x = 1; x < BLOCK_M; x += 7) worst = Math.max(worst, Math.abs(down(far, x, z)[0].point.y - hills(x, z)));
  const miss = far.missOf('0,0'); assert.ok(worst <= miss + 1e-3 && worst > miss * 0.6, `${worst} of ${miss}`);
  assert.equal(ground(square(2048), () => 3).far.missOf('0,0'), 0);
});

test('a square is either simple or real: its triangles leave the index in place and come back', () => {
  const { far } = ground(square(2048), hills), g = far.mesh.geometry, index = g.index!, all = triangles(far), changes = far.mesh.userData.changes as FarGround['changes'];
  index.clearUpdateRanges();
  far.hide('1,-2', true); assert.equal(far.isHidden('1,-2'), true); assert.equal(down(far, 1.5 * BLOCK_M, -1.5 * BLOCK_M).length, 0); assert.ok(down(far, 0.5 * BLOCK_M, -1.5 * BLOCK_M).length);
  assert.equal(far.mesh.geometry, g); assert.equal(g.index, index); assert.equal(triangles(far), all - (FAR_CELLS ** 2 * 2 + FAR_CELLS * 8));
  assert.equal(index.updateRanges.length, 1, 'only that stretch is sent'); assert.equal(index.updateRanges[0].count, index.array.length / 64);
  const said = changes.list.at(-1)!; assert.deepEqual([said.x0, said.z0, said.x1, said.z1, said.real], [256, -512, 512, -256, true]); assert.ok(said.low < said.high); assert.equal(changes.count, 1);
  far.hide('1,-2', false); assert.equal(triangles(far), all); assert.ok(down(far, 1.5 * BLOCK_M, -1.5 * BLOCK_M).length); assert.equal(changes.count, 2);
  far.hide('99,0', true); assert.equal(changes.count, 2, 'a square outside the world is nothing');
});

test('no gap to look through beside a square whose real ground lies lower', () => {
  const { far } = ground(square(2048), hills); far.hide('0,0', true); far.mesh.updateMatrixWorld(true);
  // from inside the empty square, just under the simple edge between two corners: the wall that hangs from it is hit
  for (const [x, z, dx, dz] of [[250, 80, 1, 0], [6, 80, -1, 0], [80, 250, 0, 1], [80, 6, 0, -1]]) {
    const ex = dx ? (dx > 0 ? 256 : 0) : x, ez = dz ? (dz > 0 ? 256 : 0) : z, edge = down(far, ex + dx * 0.01, ez + dz * 0.01)[0].point.y;
    const hit = new THREE.Raycaster(new THREE.Vector3(x, edge - far.missOf('0,0') * 0.5 - 0.01, z), new THREE.Vector3(dx, 0, dz), 0, 20).intersectObject(far.mesh, false);
    assert.ok(hit.length, `wall towards ${dx}, ${dz}`);
  }
});

test('real ground is wanted near the eye, farther where the miss would be seen, less from high up; it stays a little longer', () => {
  const pit = (x: number, z: number) => (x > 1030 && x < 1260 && z > 10 && z < 240 ? -3 * Math.sin((x - 1030) / 230 * Math.PI * 9) ** 2 : 0);
  const { far } = ground(square(4096), pit), per = 1300, low = far.wanted({ x: 0, y: 2, z: 0 }, per);
  assert.ok(low.includes('0,0') && low.includes('-1,-1') && low.includes('1,0')); assert.ok(!low.includes('3,3'), 'flat ground far away stays simple');
  assert.ok(low.includes('4,0'), 'the square with the pits, 1,030 m away, is real'); assert.ok(low.length < 26, `${low.length} squares`);
  const order = low.map((k) => { const [x, z] = k.split(',').map(Number), out = (v: number) => Math.max(v * BLOCK_M, 0, -(v + 1) * BLOCK_M); return Math.hypot(out(x), out(z)); });
  assert.deepEqual(order, [...order].sort((p, q) => p - q), 'nearest first'); assert.ok(low.slice(0, 4).includes('0,0'));
  const edge = far.wanted({ x: 2040, y: 2, z: 2040 }, per).filter((k) => k !== '4,0'); assert.ok(edge.length && edge.every((k) => k.split(',').every((v) => +v >= -8 && +v <= 7)), 'none outside the ground');
  assert.deepEqual(far.wanted({ x: 0, y: 1400, z: 0 }, per).filter((k) => k !== '4,0'), [], 'from 1,400 m up only what misses by metres');
  const at = REAL_WITHIN_M * 1.1, had = new Set(['0,0']); assert.ok(at < REAL_WITHIN_M * KEEP_RATIO);
  assert.ok(!far.wanted({ x: -at, y: 0, z: 100 }, per).includes('0,0')); assert.ok(far.wanted({ x: -at, y: 0, z: 100 }, per, had).includes('0,0')); assert.ok(!far.wanted({ x: -at * 1.3, y: 0, z: 100 }, per, had).includes('0,0'));
});

test('its light and colour are the mean of the real ground round a corner; steepness and raw cells are there to read', () => {
  const slope = (x: number) => 0.25 * x, rows: number[] = [];
  const { far } = ground(square(2048), slope, (at, done) => { rows.push(at.length / 4); const rgb = new Float32Array(at.length / 4 * 3); for (let i = 0; i < at.length / 4; i++) rgb[i * 3] = at[i * 4] > 0 ? 1 : 0; done(rgb); });
  const g = far.mesh.geometry, n = g.attributes.normal, p = g.attributes.position, c = g.attributes.color, l = Math.hypot(0.25, 1);
  for (let i = 0; i < p.count; i += 97) { assert.ok(Math.abs(n.getX(i) + 0.25 / l) < 1e-3 && Math.abs(n.getY(i) - 1 / l) < 1e-3); assert.ok(Math.abs(g.attributes._steep.getX(i) - 0.25) < 0.01); assert.equal(c.getX(i), p.getX(i) > 0 ? 1 : p.getX(i) < 0 ? 0 : 0.5); }
  const cells = far.mesh.userData.cells as GroundCells; assert.deepEqual([cells.x, cells.z, cells.step, cells.nx, cells.nz], [-1024, -1024, 32, 64, 64]);
  assert.ok(Math.abs(cells.low[0] + 256) < 1e-3 && Math.abs(cells.high[0] + 248) < 1e-3); assert.equal(far.mesh.name, 'far ground'); assert.equal(far.mesh.userData.farGround, true); assert.ok(rows.length > 1);
});

test('an edit of the land changes the squares it touches and says so', () => {
  let bump = 0; const { far, forget } = ground(square(2048), (x, z) => (Math.hypot(x - 128, z - 128) < 40 ? bump : 0)), changes = far.changes;
  assert.equal(far.missOf('0,0'), 0); bump = 5; forget(); for (const _ of far.lay(grey, ['1,1', '2,2'])) { /* all */ }
  assert.ok(far.missOf('0,0') > 1); assert.equal(far.missOf('1,0'), 0); assert.ok(Math.abs(down(far, 128.01, 128.01)[0].point.y - 5) < 0.01); assert.deepEqual(changes.list.map((c) => [c.x0, c.z0, c.high]), [[0, 0, 5]]);
});

test('the picture shows what is a few metres wide: every place its own colour, each 8 m from the first, each 4 m once sharpened', () => {
  // a dark vein 4 m wide along x = 100, on light ground that darkens to the south
  const rule = (x: number, z: number) => x >= 100 && x < 104 ? 0.05 : 0.4 + z / 10000, colours: Colourer = (at, done) => { const out = new Float32Array(at.length / 4 * 3); for (let i = 0; i < at.length / 4; i++) out.fill(rule(at[i * 4], at[i * 4 + 2]), i * 3, i * 3 + 3); done(out); };
  const { far } = ground([-1984, -640, 512, 1856], () => 0, colours), { image } = far.picture, b = far.blocks;
  assert.deepEqual([image.width, image.height], [b.nx * 64, b.nz * 64]);
  // what is seen: the corners' colour there (a ray finds its triangle) times the picture's point
  const colour = far.mesh.geometry.getAttribute('color'), at = (px: number, pz: number) => {
    const i = Math.floor((px - b.x * BLOCK_M) / 4), j = Math.floor((pz - b.z * BLOCK_M) / 4), hit = down(far, b.x * BLOCK_M + i * 4 + 2, b.z * BLOCK_M + j * 4 + 2).find((h) => h.point.y > -0.01)!, { a, b: v, c } = hit.face!, w = hit.barycoord!;
    return (colour.getX(a) * w.x + colour.getX(v) * w.y + colour.getX(c) * w.z) * THREE.DataUtils.fromHalfFloat((image.data as unknown as Uint16Array)[(j * image.width + i) * 4]);
  };
  const near = (x: number, z: number, want: number, why: string) => assert.ok(Math.abs(at(x, z) / want - 1) < 0.01, `${why} at ${x}, ${z}: ${at(x, z)}, not ${want}`);
  for (const [x, z] of [[-1500, -300], [300, 1200], [-1984 + 6, 1856 - 6]]) near(x, z, rule(x, z), 'at first');
  // a corner's place in the picture is its place in the world
  const uv = far.mesh.geometry.getAttribute('uv'), p = far.mesh.geometry.getAttribute('position');
  for (let i = 0; i < uv.count; i += 97) { assert.ok(Math.abs(b.x * BLOCK_M + uv.getX(i) * image.width * 4 - p.getX(i)) < 0.01); assert.ok(Math.abs(b.z * BLOCK_M + uv.getY(i) * image.height * 4 - p.getZ(i)) < 0.01); }
  let steps = 0; while (far.sharpen({ x: 0, y: 2, z: 0 }, colours)) steps++;
  assert.equal(steps, b.nx * b.nz); assert.equal(far.stats.sharp, steps);
  for (const z of [-500, 10, 1500]) { near(102, z, 0.05, 'the vein'); near(98, z, rule(98, z), 'beside it'); near(106, z, rule(106, z), 'beside it'); }
});
