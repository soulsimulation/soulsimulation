import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GroundNotes } from './ground/notes.ts';
import type { MapGround, MapThing } from './ground/map.ts';

const SIDE = 1024, SCALES = { contact: 0.3, gather: 1.25, growth: 0.95, border: 4, wind: 0.7 }, CELL = 0.25, EVERYWHERE = { x0: -Infinity, z0: -Infinity, x1: Infinity, z1: Infinity };
const skin = new THREE.MeshStandardMaterial({ side: THREE.DoubleSide }), put = (g: THREE.BufferGeometry, x: number, y: number, z: number, turn = 0) => { const m = new THREE.Mesh(g, skin); m.position.set(x, y, z); m.rotation.y = turn; m.updateMatrixWorld(true); return m; };
/** Rolling land with a bed of tended soil on it, a wall, an open ring, a mat, a plant, stones in one mesh and a thing seen in a mirror. */
function place() {
  const land = new THREE.PlaneGeometry(90, 90, 36, 36).rotateX(-Math.PI / 2), p = land.attributes.position; for (let i = 0; i < p.count; i++) p.setY(i, 0.4 * Math.sin(p.getX(i) / 9) + 0.3 * Math.cos(p.getZ(i) / 7));
  const colour = new Float32Array(p.count * 3); for (let i = 0; i < p.count; i++) colour.set([0.5 + p.getX(i) / 1000, 0.3, 0.2], i * 3); land.setAttribute('color', new THREE.BufferAttribute(colour, 3));
  const soil = new THREE.MeshStandardMaterial({ vertexColors: true, color: new THREE.Color(0.5, 1, 1) }), ground: MapGround[] = [{ mesh: new THREE.Mesh(land, soil), tended: false }, { mesh: put(new THREE.PlaneGeometry(5, 4).rotateX(-Math.PI / 2), 6, 0.6, -5), tended: true }];
  const rocks = new THREE.InstancedMesh(new THREE.DodecahedronGeometry(0.5), skin, 5); for (let i = 0; i < 5; i++) rocks.setMatrixAt(i, new THREE.Matrix4().makeTranslation(-8 + i * 1.3, 0.3, 5 + i % 2)); rocks.updateMatrixWorld(true);
  const mirrored = put(new THREE.CylinderGeometry(0.6, 1.1, 1.4, 9), -7, 0.4, -6); mirrored.scale.x = -1; mirrored.updateMatrixWorld(true);
  const wall = put(new THREE.BoxGeometry(8, 3, 0.6), 0, 1, 0, 0.4), standing: MapThing[] = [{ object: wall, plant: false }, { object: put(new THREE.CylinderGeometry(2.5, 2.7, 2, 24, 1, true), 8, 0.8, 7), plant: false }, { object: put(new THREE.BoxGeometry(3, 0.1, 2), -3, 0.4, 7), plant: false }, { object: put(new THREE.ConeGeometry(0.8, 2, 7), 1, 0.9, -7), plant: true }, { object: rocks, plant: false }, { object: mirrored, plant: false }];
  return { ground, standing, wall };
}
const finish = (n: GroundNotes) => { for (let i = 0; i < 1e6 && n.busy; i++) n.step(-Infinity); assert.ok(!n.busy); n.turn(); };
/** The card's rule, word for word (GROUND, THINGS, TENDED, SPLIT and BLUR of ground/map.ts), by looking down with a ray. */
function card({ ground, standing }: ReturnType<typeof place>, half: number) {
  const n = half * 2 / CELL, ray = new THREE.Raycaster(), down = new THREE.Vector3(0, -1, 0), from = new THREE.Vector3(), look = (list: THREE.Object3D[], x: number, z: number) => { ray.set(from.set(x, 500, z), down); return ray.intersectObjects(list, false); };
  const height = new Map<string, number>(), high = (i: number, j: number) => { const k = `${i},${j}`; let y = height.get(k); if (y === undefined) height.set(k, y = look(ground.map((g) => g.mesh), -half + (i + 0.5) * CELL, -half + (j + 0.5) * CELL)[0].point.y); return y; };
  const split = new Float32Array(n * n * 5), tended = ground.filter((g) => g.tended).map((g) => g.mesh), things = standing.map((s) => s.object);
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    let s = 0, l = 0, p = 0, t = 0;
    for (const v of [0.25, 0.75]) for (const u of [0.25, 0.75]) {
      const x = -half + (i + u) * CELL, z = -half + (j + v) * CELL, a = u < 0.5 ? i - 1 : i, b = v < 0.5 ? j - 1 : j, f = u < 0.5 ? 0.75 : 0.25, g = v < 0.5 ? 0.75 : 0.25, y = (high(a, b) * (1 - f) + high(a + 1, b) * f) * (1 - g) + (high(a, b + 1) * (1 - f) + high(a + 1, b + 1) * f) * g;
      const raked = look(tended, x, z)[0]; if (raked && raked.point.y >= y - 0.04) t++;
      for (const hit of look(things, x, z)) {
        const over = hit.point.y - y; if (over > 0.5 || over < -1.5) continue; const top = (hit.face!.normal.y > 0) , stands = !top || over > 0.10;
        if (stands) s++; if (top && over >= -0.03) l++; if (stands && standing.find((q) => q.object === hit.object)!.plant) p++; break;
      }
    }
    split.set([Math.max(s, l) / 4, s / 4 * (1 - 0.7 * p / 4), p / 4, t / 4, l / 4 * (1 - s / 4)], (j * n + i) * 5);
  }
  const at = (d: Float32Array, i: number, j: number, c: number) => i < 0 || j < 0 || i >= n || j >= n ? 0 : d[(j * n + i) * 5 + c], between = (d: Float32Array, x: number, z: number, c: number) => { const i = Math.floor(x), j = Math.floor(z), u = x - i, v = z - j; return (at(d, i, j, c) * (1 - u) + at(d, i + 1, j, c) * u) * (1 - v) + (at(d, i, j + 1, c) * (1 - u) + at(d, i + 1, j + 1, c) * u) * v; };
  const blur = (d: Float32Array, across: boolean) => { const out = new Float32Array(n * n * 5), wide = [SCALES.contact, SCALES.gather, SCALES.growth, SCALES.border * 0.4].map((w) => w / CELL), way = across ? [0, 0] : [-Math.cos(SCALES.wind), -Math.sin(SCALES.wind)].map((w) => w * SCALES.gather * 0.45 / CELL);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const sum = [0, 0, 0, 0], all = [0, 0, 0, 0]; for (let k = -20; k <= 20; k++) { const x = i + (across ? k : 0), z = j + (across ? 0 : k); for (let c = 0; c < 4; c++) { const w = Math.exp(-0.5 * k * k / wide[c] ** 2); all[c] += w; sum[c] += w * (c === 1 ? between(d, x + way[0], z + way[1], 1) : at(d, x, z, c)); } } out.set([sum[0] / all[0], sum[1] / all[1], sum[2] / all[2], sum[3] / all[3], 0], (j * n + i) * 5); } return out; };
  const marks = blur(blur(split, true), false); for (let k = 0; k < n * n; k++) marks[k * 5 + 1] = (1 - Math.exp(-7 * marks[k * 5 + 1])) * (1 - 0.8 * split[k * 5 + 4]);
  return { n, high, split, marks };
}

void test('the page works out for itself what the card draws: heights, what stands where, and how near it is', () => {
  const half = 15, scene = place(), seen = card(scene, half), notes = new GroundNotes(); notes.start({ x: 16, z: 0, size: 256, base: 0 }, SIDE, scene.ground, scene.standing, SCALES, [EVERYWHERE], { x: 0, z: 0 }); finish(notes);
  const off = [0, 0, 0, 0], tint = new THREE.Color(); let stands = 0, other = 0, level = 0;
  for (let j = 24; j < seen.n - 24; j++) for (let i = 24; i < seen.n - 24; i++) {
    const x = -half + (i + 0.5) * CELL, z = -half + (j + 0.5) * CELL; level = Math.max(level, Math.abs(notes.height(x, z)! - seen.high(i, j))); for (const c of [0, 1, 2, 3] as const) off[c] = Math.max(off[c], Math.abs(notes.mark(x, z, c) - seen.marks[(j * seen.n + i) * 5 + c]));
    const solid = seen.split[(j * seen.n + i) * 5 + 1] > 80 / 255; if (solid) stands++; if (solid !== notes.stands(x, z)) other++;
  }
  assert.ok(level < 0.001, `heights are ${level} m apart`); assert.ok(stands > 60); assert.ok(other <= stands * 0.02, `${other} of ${stands} squares differ`); off.forEach((v, c) => assert.ok(v < 0.03, `channel ${c}: ${v}`));
  notes.tint(-15, -12, tint); assert.ok(Math.abs(tint.r - 0.5 * 0.485) < 0.002 && Math.abs(tint.g - 0.3) < 0.002);
});

void test('whoever walks on keeps what is known, and gets the strip ahead and what changed as if all were made anew', () => {
  const { ground, standing, wall } = place(), walked = new GroundNotes(), region = (x: number) => ({ x, z: 0, size: 256, base: 0 }), begin = (n: GroundNotes, x: number, changed = [] as { x0: number; z0: number; x1: number; z1: number }[]) => n.start(region(x), SIDE, ground, standing, SCALES, changed, { x, z: 0 });
  const steps = (n: GroundNotes) => { let k = 0; while (n.busy) { n.step(-Infinity); k++; } n.turn(); return k; };
  const same = (a: GroundNotes, b: GroundNotes) => { for (let z = -30; z < 30; z += 0.7) for (let x = -30; x < 30; x += 0.7) { assert.equal(a.height(x, z), b.height(x, z)); assert.equal(a.stands(x, z), b.stands(x, z)); for (const c of [0, 1, 2, 3] as const) assert.equal(a.mark(x, z, c), b.mark(x, z, c), `${x}, ${z}, ${c}`); } };
  // a square whose edge runs through the things, then one further on: what was made at the edge is made whole
  begin(walked, 128); const all = steps(walked); begin(walked, 64); steps(walked); const anew = new GroundNotes(); begin(anew, 64, [EVERYWHERE]); steps(anew); same(walked, anew);
  begin(walked, 64); assert.ok(steps(walked) < all / 4, 'nothing new, hardly any work');
  wall.position.x += 3; wall.updateMatrixWorld(true); begin(walked, 64, [{ x0: -4, z0: -2, x1: 7, z1: 2 }]); steps(walked); const moved = new GroundNotes(); begin(moved, 64, [EVERYWHERE]); steps(moved); same(walked, moved); assert.ok(moved.mark(0, 0, 0) !== anew.mark(0, 0, 0));
});
void test('what is near the camera comes first, and what is not there yet is said to be missing', () => {
  const { ground, standing } = place(), notes = new GroundNotes(); notes.start({ x: 0, z: 0, size: 256, base: 0 }, SIDE, ground, standing, SCALES, [EVERYWHERE], { x: 5, z: 5 }); assert.equal(notes.knows(5, 5, 8), false);
  while (!notes.knows(5, 5, 8)) notes.step(-Infinity); assert.ok(notes.busy && !notes.knows(5, 5, 100) && notes.height(5, 5) !== null, 'the first square answers before it is in use');
  notes.turn(); while (!notes.knows(5, 5, 18)) notes.step(-Infinity); assert.ok(notes.busy && !notes.knows(5, 5, 100)); assert.notEqual(notes.height(5, 5), null);
  while (notes.busy) notes.step(-Infinity); assert.ok(notes.knows(5, 5, 1000));
  // a coarser one, for a wide square, in larger tiles
  const wide = new GroundNotes(); wide.start({ x: 0, z: 0, size: 640, base: 0 }, 512, ground, standing, SCALES, [EVERYWHERE], { x: 5, z: 5 }); finish(wide); assert.ok(Math.abs(wide.height(-20, 11)! - notes.height(-20, 11)!) < 0.02 && Math.max(...[-3, -2, -1, 0, 1, 2, 3].map((x) => wide.mark(x, -0.42 * x, 0))) > 0.4 && wide.knows(0, 0, 400));
  // given up half way: nothing half made stays
  notes.start({ x: 64, z: 0, size: 256, base: 0 }, SIDE, ground, standing, SCALES, [], { x: 5, z: 5 }); notes.step(-Infinity); notes.stop(); assert.ok(!notes.busy && notes.knows(5, 5, 40)); notes.dispose(); assert.equal(notes.height(5, 5), null);
});

void test('one large slab is no longer piece of work than small things, and a mesh whose numbers were let go is named', () => {
  const { ground, standing } = place(), notes = new GroundNotes(), slab = new THREE.Mesh(new THREE.BoxGeometry(200, 0.2, 200), new THREE.MeshStandardMaterial()); slab.updateMatrixWorld(true);
  const pieces = (things: MapThing[]) => { const n = new GroundNotes(); n.start({ x: 0, z: 0, size: 256, base: 0 }, SIDE, ground, things, SCALES, [EVERYWHERE], { x: 0, z: 0 }); let k = 0; while (n.busy) { n.step(-Infinity); k++; } return k; };
  const few = pieces(standing), more = pieces([...standing, { object: slab, plant: false }]);
  assert.ok(more > few * 2, 'the slab is cut into many pieces');
  const copy = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); copy.name = 'copy'; (copy.geometry.attributes.position as THREE.BufferAttribute).array = new Float32Array(0);
  notes.start({ x: 0, z: 0, size: 256, base: 0 }, SIDE, ground, [...standing, { object: copy, plant: false }], SCALES, [EVERYWHERE], { x: 0, z: 0 }); finish(notes); assert.deepEqual(notes.missed, ['copy']); assert.equal(notes.looked, ground.length + standing.length + 1);
});
