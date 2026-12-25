import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { regionFor } from './ground/map.ts';
import { GroundMap } from './ground/map.ts';
import { AT_WALL, driftGeometry, driftTile, UNDERFOOT } from './ground/drift.ts';
import { patience, Still } from './ground/still.ts';
import { CLASSES, footShade, hash, STEP, stoneGeometry, thickness } from './ground/stones.ts';
import { bodiesOf, chip, cleft, faceOf, farTriangles, restone, Strewn } from './ground/strewn.ts';
import { massif, sunlit } from './ground/massif.ts';
import { bedsOf, layeredWork } from './ground/layered.ts';
import { finish, FOOT, lumpGeometry, rockGeometry, rockTriangles, rockWork } from './ground/rock.ts';
import { AROUND, CUTS, RockFeet, rockFeet } from './ground/rock-foot.ts';
import { FarDesk, farBy } from './ground/far-desk.ts';
import { SEATS, seat } from './worker-seats.ts';
import { farBuffers, farShape, plainShape, risesAt, shadowOver, walkedOf, type FarAsk, type PlainAsk } from './ground/far-shapes.ts';
import { airBefore, DOUBLINGS, farAir, farGround, farUniforms, plainGeometry, rangesOf, Skyline, SLICE, SLICE_LONG, worn } from './ground/skyline.ts';
import { BEFORE_SKY, SKY_DEPTH, skyDepth, viewPast } from '../../atmosphere/sky-depth.ts';
const whole = <T>(work: Generator<unknown, T, void>): T => { let r = work.next(); while (!r.done) r = work.next(); return r.value; };
const plainOf = (ask: Partial<PlainAsk>) => plainGeometry(whole(plainShape({ cx: 500, cz: 0, level: 0, inner: 1800, ranges: [], sectors: 90, land: [0, 0], ...ask })));
import { GROUND_LIT, GROUND_MAIN, GROUND_PARS, groundUniforms } from './ground/surface.ts';
import { DUSTY, dustyAt, dustyBy, dustyFits } from './ground/dusty.ts';
import { findGround, ground, laidOn, overPicture, stoneShade } from './groups/ground.ts';
import { chooseSubjects } from './groups/reflections.ts';
import { lookFrames, lookPatches, type LookPatchContext, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

const mesh = (name: string, material: THREE.Material = new THREE.MeshStandardMaterial()) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), material); m.name = name; return m; };

void test('the square seen from above lies around what is looked at, and stays put for small moves', () => {
  const eye = new THREE.Vector3(0, 2, 0), ahead = new THREE.Vector3(0, -0.05, -1).normalize(), first = regionFor(eye, ahead, 0, 256, null);
  assert.ok(Math.abs(first.x) < 9 && first.z < 0 && first.z > -80);
  assert.equal(regionFor(eye.clone().add(new THREE.Vector3(20, 0, 20)), ahead, 0, 256, first), first);
  assert.notEqual(regionFor(eye.clone().add(new THREE.Vector3(120, 0, 0)), ahead, 0, 256, first), first);
  // from high up: the place looked at, not the place under the camera
  const wide = regionFor(new THREE.Vector3(-190, 70, 170), new THREE.Vector3(190, -52, -170).normalize(), 0, 256, null); assert.ok(Math.hypot(wide.x, wide.z) < 90);
  // straight down and at the sky: still a finite square
  for (const f of [new THREE.Vector3(0, -1, 0), new THREE.Vector3(0, 1, 0)]) assert.ok(Object.values(regionFor(eye, f, 0, 256, null)).every(Number.isFinite));
});

void test('a stone is a closed round body with normals that point out, and the same one every time', () => {
  for (let s = 0; s < 6; s++) {
    const g = stoneGeometry(s, 2), p = g.attributes.position, n = g.attributes.normal, a = new THREE.Vector3(), b = new THREE.Vector3();
    for (let i = 0; i < p.count; i++) { a.fromBufferAttribute(p, i); b.fromBufferAttribute(n, i); assert.ok(a.length() > 0.3 && a.length() < 1.3); assert.ok(a.dot(b) > 0, `stone ${s}, corner ${i}`); assert.ok(Math.abs(b.length() - 1) < 1e-3); }
    assert.deepEqual(stoneGeometry(s, 2).attributes.position.array, p.array);
  }
});

void test('no stone is longer than 30 cm', () => { assert.ok(CLASSES.every((c) => c.most <= 0.15 && c.least < c.most)); });

void test('stones lie thicker beside things, never thicker than one, by the place alone', () => {
  let open = 0, beside = 0;
  for (let i = 0; i < 400; i++) { const x = hash(i, 1, 1) * 300, z = hash(i, 2, 1) * 300, a = thickness(x, z, 0), b = thickness(x, z, 0.4); assert.ok(a >= 0 && b <= 1 && b >= a); open += a; beside += b; }
  assert.ok(beside > open * 1.5); assert.equal(thickness(3, 4, 0.4, 0), thickness(3, 4, 0), 'at 0 their fields keep their gaps beside a wall too'); assert.equal(thickness(3, 4, 0), thickness(3, 4, 0));
});

void test('ground is what the record names; glass, bodies that walk and its own shapes do not stand on it', () => {
  const scene = new THREE.Scene(), plain = mesh('lawn plain'), wall = mesh('wall'), fern = mesh('fern'), pane = mesh('pane', new THREE.MeshStandardMaterial({ transparent: true })), own = mesh('drift'), gone = mesh('gone');
  own.userData.lookGround = true; gone.visible = false; const body = new THREE.SkinnedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); scene.add(plain, wall, fern, pane, own, gone, body);
  const found = findGround(scene, ['lawn *'], ['fern']);
  assert.deepEqual(found.ground, [plain]); assert.deepEqual(found.standing.map((t) => [t.object.name, t.plant]), [['wall', false], ['fern', true]]);
});

void test('nothing is drawn by default, nor on phones; the shader text it edits is there', () => {
  assert.deepEqual(ground.of, []); installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'ground')!, record = resolveLook('phone', { ground: { of: ['*'] } });
  assert.ok(lookFrames().some((x) => x.id === 'ground')); assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'phone'), false);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false, 'only the copies the feature made');
  const lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, {} as LookPatchContext), false);
  for (const name of Object.keys(groundUniforms)) assert.ok(shader.fragmentShader.includes(name), name);
  assert.equal(patch.patch!({ vertexShader: '', fragmentShader: 'void main() {}', uniforms: {} } as unknown as LookShader, {} as LookPatchContext), false);
});

/** A map of flat ground, 32 squares of a quarter metre, on which these squares hold something. */
function flatMap(solid: (i: number, j: number) => boolean, gathered = 1, wind = 0): GroundMap {
  const side = 32, size = 8, cell = (v: number) => Math.floor((v / size + 0.5) * side);
  return { region: { x: 0, z: 0, size, base: 0 }, ready: true, side, height: () => 0, mark: (_x: number, _z: number, c: number) => c === 1 ? gathered : 0, stands: solid, wind: { x: 0, y: wind }, cell } as unknown as GroundMap;
}
const highest = (g: THREE.BufferGeometry | null, where: (i: number, j: number) => boolean) => { let top = -1; const p = g?.attributes.position; for (let k = 0; p && k < p.count; k++) if (where(Math.round((p.getX(k) / 8 + 0.5) * 32 - 0.5), Math.round((p.getZ(k) / 8 + 0.5) * 32 - 0.5))) top = Math.max(top, p.getY(k)); return top; };

void test('heaped sand hides no foot: high only at the wall itself, low where a body can stand, none in a doorway', () => {
  const wall = (_i: number, j: number) => j > 13 && j < 17, along = driftGeometry(flatMap(wall), 0.42);
  assert.ok(highest(along, wall) > 0.1 && highest(along, wall) <= AT_WALL); assert.ok(highest(along, (_i, j) => j < 12 || j > 18) <= UNDERFOOT, 'a body stands no nearer than 30 cm'); assert.ok(highest(along, (_i, j) => j === 18) > 0.02);
  const blown = driftGeometry(flatMap(wall, 1, 1), 0.42), sand = new THREE.Mesh(blown!, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide })), ray = new THREE.Raycaster();
  // at the very face: squares 14 to 16 stand
  const side = (z: number) => { let top = 0; for (let x = -3; x <= 3; x += 0.1) { ray.set(new THREE.Vector3(x, 5, z), new THREE.Vector3(0, -1, 0)); top = Math.max(top, ray.intersectObject(sand)[0]?.point.y ?? 0); } return top; };
  assert.ok(side(0.25) > 0.07 && side(0.25) > side(-0.5) * 1.3, `a bank before the face, higher behind the wind: ${side(0.25)}, ${side(-0.5)}`);
  // a gap of a metre and a half in that wall
  const door = (i: number, j: number) => j === 16 && (i < 13 || i > 18), through = driftGeometry(flatMap(door), 0.42);
  assert.ok(highest(through, (i, j) => j === 16 && i > 12 && i < 19) <= 0); assert.ok(highest(through, (i, j) => j === 17 && i < 6) > 0.02);
  // a bay between two ribs is no doorway: a wall closes it
  const bay = (i: number, j: number) => j === 16 || (j > 16 && j < 20 && (i === 10 || i === 16)); assert.ok(highest(driftGeometry(flatMap(bay), 0.42), (i, j) => j === 18 && i === 13) > 0.02);
});

void test('one small thing in a way through gets no tent of sand', () => {
  const door = (i: number, j: number) => j === 16 && (i < 13 || i > 18), post = (i: number, j: number) => door(i, j) || i === 15 && j === 16;
  assert.ok(highest(driftGeometry(flatMap(post), 0.42), (i, j) => i === 15 && j === 16) <= 0);
});

void test('whoever walks along a wall does not sink in: 5 cm at most from 30 cm out, whatever way the wall runs and the wind blows', () => {
  const ray = new THREE.Raycaster(), down = new THREE.Vector3(0, -1, 0);
  for (const wind of [-1, 0, 1]) for (const thick of [0.25, 3]) for (let turn = 0; turn < 3.2; turn += 0.4) {
    const nx = Math.cos(turn), nz = Math.sin(turn), at = (k: number) => ((k + 0.5) / 32 - 0.5) * 8, off = (i: number, j: number) => at(i) * nx + at(j) * nz, sand = new THREE.Mesh(driftGeometry(flatMap((i, j) => off(i, j) < 0 && off(i, j) > -thick, 1, wind), 0.42)!, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }));
    for (let t = -2; t <= 2; t += 0.25) for (const d of [0.3, 0.5, -thick - 0.3, -thick - 0.5]) { ray.set(new THREE.Vector3(nx * d - nz * t, 5, nz * d + nx * t), down); const y = ray.intersectObject(sand)[0]?.point.y ?? 0; assert.ok(y <= UNDERFOOT + 0.002, `turn ${turn.toFixed(1)}, wind ${wind}, ${d} m out: ${(y * 100).toFixed(1)} cm`); }
  }
});

void test('sand meets a wall that runs across the squares in a calm line, not in teeth', () => {
  for (const turn of [0.3, 0.6, 0.785, 1.2]) {
    const nx = Math.cos(turn), nz = Math.sin(turn), at = (k: number) => ((k + 0.5) / 32 - 0.5) * 8, g = driftGeometry(flatMap((i, j) => at(i) * nx + at(j) * nz < 0), 0.42)!;
    const ray = new THREE.Raycaster(), sand = new THREE.Mesh(g, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide })), line: number[] = [];
    for (let t = -2; t <= 2; t += 0.02) { ray.set(new THREE.Vector3(-nz * t, 5, nx * t), new THREE.Vector3(0, -1, 0)); const hit = ray.intersectObject(sand)[0]; if (hit) line.push(hit.point.y); }
    assert.equal(line.length > 190, true); const calm = line.map((y, k) => { const w = line.slice(Math.max(0, k - 25), k + 26); return y - w.reduce((a, b) => a + b, 0) / w.length; }).slice(25, -25), spread = Math.max(...calm) - Math.min(...calm); assert.ok(spread < 0.035, `${turn}: ${(spread * 100).toFixed(1)} cm between the peaks and the dips`);
  }
});

void test('a rock the world has placed singly lies: its reach each way stays, it is about half as high as long, a third of it is in the ground, and no two break alike', () => {
  const g = new THREE.IcosahedronGeometry(1, 1).scale(1.2, 0.8, 0.9).rotateY(0.4).translate(0.1, 0.7, 0), reach = (of: THREE.BufferGeometry, way: number) => { const p = of.attributes.position; let far = 0; for (let i = 0; i < p.count; i++) if (p.getY(i) > 0) far = Math.max(far, p.getX(i) * Math.cos(way) + p.getZ(i) * Math.sin(way)); return far; };
  const a = restone(g, [], 4000, 3), b = restone(g, [], 4000, 4); g.computeBoundingBox();
  for (const now of [a, b]) { const { min, max } = now.boundingBox!, long = g.boundingBox!.max.x - g.boundingBox!.min.x; assert.ok(max.y <= g.boundingBox!.max.y && max.y > 0.3 * long && max.y < 0.5 * long, `${max.y} high, ${long} long`); assert.ok(-min.y > 0.4 * max.y, 'deep in the sand'); for (let w = 0; w < 6.28; w += 0.2) { const more = reach(now, w) - reach(g, w); assert.ok(more < 0.04 && more > -0.32, `${w.toFixed(1)}: ${(more * 100).toFixed(0)} cm; no farther out than it was, and less only where a corner broke off`); } }
  assert.notDeepEqual(Array.from(a.attributes.position.array.slice(0, 90)), Array.from(b.attributes.position.array.slice(0, 90)));
});
void test('a thin plate at the foot of a rock that stands alone is left out, and the sand line goes by height above the ground', () => {
  const rock = new THREE.IcosahedronGeometry(1, 1).scale(1, 0.8, 0.9).translate(0, 0.7, 0), plate = new THREE.CylinderGeometry(0.4, 0.4, 0.18, 7).toNonIndexed().translate(0.2, 0.05, 1.6), both = new THREE.BufferGeometry();
  both.setAttribute('position', new THREE.Float32BufferAttribute([...rock.attributes.position.array, ...plate.attributes.position.array], 3)); both.computeBoundingBox(); assert.ok(both.boundingBox!.max.z > 1.9);
  const now = restone(both, [], 4000, 3); assert.ok(now.boundingBox!.max.z < 1.0, `${now.boundingBox!.max.z}`);
  const y = now.attributes.position, kind = now.attributes.stoneKind; assert.equal(kind.itemSize, 4); for (let i = 0; i < y.count; i++) assert.ok(Math.abs(kind.getZ(i) - (y.getY(i) + 0.1)) < 0.002, 'metres above the lowest point of what stood here');
  assert.ok(restone(both, [], 4000).boundingBox!.max.z > 1.5, 'in a field of stones what lies on the ground stays');
  const on = new THREE.BufferGeometry(), low = rock.clone(); on.setAttribute('position', new THREE.Float32BufferAttribute([...low.attributes.position.array, ...plate.clone().scale(1, 0.4, 1).translate(0, 1.5, -1.6).attributes.position.array], 3));
  assert.equal(bodiesOf(on).length, 2); assert.equal(restone(on, [], 4000).boundingBox!.max.y, restone(low.toNonIndexed(), [], 4000).boundingBox!.max.y, 'a plate that lies on another body is left out everywhere: broken anew it would hang there');
});
void test('a rock that lies singly is a pile of broad beds of its own: closed below, wider than high, no side of it like a trunk, and its two pieces have the same beds', () => {
  let steps = 0; for (const seed of [3, 88, 401, 717]) {
    const reach = Array.from({ length: 32 }, (_, k) => 1.1 - 0.2 * Math.abs(Math.sin(k / 32 * Math.PI * 2))), whole = 0.8, ends = bedsOf(seed, whole); assert.ok(ends.length > 1 && ends.length < 5 && Math.abs(ends[ends.length - 1] - whole) < 1e-9);
    const g = finish(layeredWork(seed, { reach, top: 0.6, ground: -0.2, deep: 0.55, whole }, 5000)), p = g.attributes.position, q = g.attributes.normal, i = g.index!, a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(); assert.ok(i.count / 3 > 2500 && i.count / 3 < 6500, `${i.count / 3}`);
    let holds = 0; for (let t = 0; t < i.count; t += 3) { a.fromBufferAttribute(p, i.getX(t)); b.fromBufferAttribute(p, i.getX(t + 1)); c.fromBufferAttribute(p, i.getX(t + 2)); holds += a.dot(b.cross(c)) / 6; } assert.ok(holds > 0.5, `its outside is outside: ${holds}`);
    for (let v = 0; v < p.count; v++) { a.fromBufferAttribute(p, v); assert.ok(Number.isFinite(a.x + a.y + a.z) && Math.abs(b.fromBufferAttribute(q, v).length() - 1) < 1e-3); for (let k = 0; k < 32; k++) assert.ok(a.x * Math.cos(k / 16 * Math.PI) + a.z * Math.sin(k / 16 * Math.PI) <= reach[k] + 1e-6, 'nobody meets what was not there'); }
    // at half its height some side lies back a hand or more from the ground's outline: the beds end in different places
    const at = (y: number) => { let far = 0; const out: number[] = []; for (let k = 0; k < 32; k++) { far = 0; for (let v = 0; v < p.count; v++) if (Math.abs(p.getY(v) - y) < 0.1) far = Math.max(far, p.getX(v) * Math.cos(k / 16 * Math.PI) + p.getZ(v) * Math.sin(k / 16 * Math.PI)); out.push(far); } return out; }, low = at(-0.2), high = at(0.55); if (Math.max(...low.map((v, k) => v - high[k])) > 0.12) steps++;
  }
  assert.ok(steps > 2, `${steps} of 4`);
});
void test('a rock is one sheet without a fold: seen from the middle of its foot, no part hides another; and its foot goes straight down', () => {
  for (const [seed, size] of [[3, [2.2, 2, 1.8]], [15, [1.75, 1.9, 0.94]], [22, [3, 0.6, 2.2]]] as const) {
    const n = 40, g = rockGeometry(seed, new THREE.Vector3(...size), n, seed === 22), p = g.attributes.position, q = g.attributes.normal, a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), i = g.index!, foot = FOOT * size[1] / 2;
    assert.equal(i.count / 3, rockTriangles(n)); let folded = 0; for (let t = 0; t < i.count; t += 3) { const [x, y, z] = [0, 1, 2].map((k) => i.getX(t + k)); a.fromBufferAttribute(p, x); b.fromBufferAttribute(p, y); c.fromBufferAttribute(p, z); if (Math.min(a.y, b.y, c.y) <= foot + 0.02) continue; for (const v of [a, b, c]) v.y -= foot; if (a.dot(b.cross(c)) < -1e-7) folded++; }
    assert.equal(folded, 0); for (let v = 0; v < p.count; v++) assert.ok(Math.abs(a.fromBufferAttribute(q, v).length() - 1) < 1e-3);
  }
  for (const plain of [false, true]) { const g = lumpGeometry(31, plain ? 6 : 16, plain), s = g.boundingBox!.getSize(new THREE.Vector3()); assert.ok(Math.abs(Math.max(s.x, s.z) - 2) < 1e-3, 'as long as the other stones are'); }
});
void test('two blocks side by side with a narrow gap are one rock that has split: together no wider than they were, and less far apart', () => {
  const block = (x: number, long: number, high: number) => new THREE.CylinderGeometry(0.8, 0.9, 1, 7).toNonIndexed().scale(0.5, high, long).translate(x, high / 2, 0), pair = (gap: number) => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute([block(-0.45 - gap / 2, 1, 1.3), block(0.45 + gap / 2, 0.95, 1.2)].flatMap((b) => Array.from(b.attributes.position.array)), 3)); g.computeBoundingBox(); return g; };
  const near = pair(0.2), parts = bodiesOf(near); cleft(parts); assert.ok(parts.every((p) => p.split)); const g = restone(near, [], 6000, 3), was = near.boundingBox!, now = g.boundingBox!;
  assert.ok(now.min.x > was.min.x - 0.05 && now.max.x < was.max.x + 0.05 && now.min.z > was.min.z - 0.05 && now.max.z < was.max.z + 0.05 && now.max.y <= was.max.y && now.max.y > 0.35 * (was.max.x - was.min.x), JSON.stringify([was, now]));
  const far = bodiesOf(pair(0.9)); cleft(far); assert.ok(far.every((p) => !p.split), 'farther apart they are two');
});
void test('a low block at the side of a large one is what came off it: it lies before the break, and together they reach no farther out than they did', () => {
  const big = new THREE.IcosahedronGeometry(1, 1).scale(1, 0.75, 0.9).translate(0, 0.7, 0), low = new THREE.IcosahedronGeometry(0.5, 1).scale(1.1, 0.7, 0.8).translate(0.62, 0.35, 0.5), g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute([...big.attributes.position.array, ...low.attributes.position.array], 3)); const parts = bodiesOf(g); assert.equal(parts.length, 2); chip(parts); const [a, b] = parts, tall = (p: typeof a) => p.box.max.y - p.box.min.y;
  assert.deepEqual([a.split, b.split], [[1, 0], [-1, 0]]); assert.ok(b.box.min.x - a.box.max.x > 0.05 && b.box.min.x - a.box.max.x < 0.2, 'a gap a hand goes into'); assert.ok(tall(b) < 0.7 * tall(a)); assert.ok(Math.abs(a.share! + b.share! - 1) < 0.1);
  const now = restone(g, [], 5000, 7).attributes.position; for (let w = 0; w < 6.28; w += 0.2) { let was = 0, is = 0; for (let i = 0; i < g.attributes.position.count; i++) was = Math.max(was, g.attributes.position.getX(i) * Math.cos(w) + g.attributes.position.getZ(i) * Math.sin(w)); for (let i = 0; i < now.count; i++) if (now.getY(i) > 0) is = Math.max(is, now.getX(i) * Math.cos(w) + now.getZ(i) * Math.sin(w)); assert.ok(is < was + 0.06, `${w.toFixed(1)}: ${((is - was) * 100).toFixed(0)} cm farther`); }
});
void test('sand lies at the feet of rocks: on the ground wherever that is, never higher than a hand, and out at nothing', () => {
  const g = new THREE.IcosahedronGeometry(1, 1).scale(1.2, 0.8, 0.9).translate(0, 0.7, 0), rock = restone(g, [], 4000, 3), feet = rock.userData.feet; assert.equal(feet.length, 1); assert.equal(feet[0].reach.length, AROUND);
  const slope = (x: number, z: number) => 5 + 0.1 * x - 0.05 * z, sand = rockFeet([{ feet, matrix: new THREE.Matrix4().makeTranslation(40, 5, -7) }], { height: slope }, 0.4)!, p = sand.attributes.position, n = sand.attributes.normal; let most = 0;
  for (let i = 0; i < p.count; i++) { const over = p.getY(i) - slope(p.getX(i), p.getZ(i)); most = Math.max(most, over); assert.ok(over > -0.0121 && over < 0.22); if (i % 7 === 6) assert.ok(over < 0); assert.ok(n.getY(i) > 0.3, 'its upper side is the outside'); } assert.ok(most > 0.04);
  assert.equal(rockFeet([{ feet, matrix: new THREE.Matrix4() }], { height: () => null }, 0), null);
  const shade = sand.attributes.shade; let deep = 0; for (let i = 0; i < p.count; i++) { const out = i % 7; deep = Math.max(deep, shade.getW(i)); if (out > 3) assert.equal(shade.getW(i), 0, 'dark only in the crevice'); } assert.ok(deep > 0.3 && deep < 0.8, `${deep}`);
  // the crevice's dark runs out: nowhere does it end in an edge, as a drawn line would
  for (let i = 0; i < p.count; i++) if (i % 7 > 1 && i % 7 < 4) { const away = Math.hypot(p.getX(i) - p.getX(i + 1), p.getZ(i) - p.getZ(i + 1)); assert.ok(away > 0.005 && (shade.getW(i) - shade.getW(i + 1)) / away < 50, `${shade.getW(i)} to ${shade.getW(i + 1)} over ${away} m`); }
  // where two bodies meet sand is heaped into the angle; on the far sides nothing changes
  const round = (x: number) => ({ x, z: 0, reach: Array(AROUND).fill(0.6) }), top = (list: ReturnType<typeof round>[], way: number) => { const p = rockFeet([{ feet: list, matrix: new THREE.Matrix4() }], { height: () => 0 }, 0.4)!.attributes.position; return p.getY(way * (p.count / list.length / AROUND)); };
  assert.ok(top([round(0), round(1.25)], 0) > top([round(0)], 0) + 0.08); assert.equal(top([round(0), round(1.25)], AROUND / 2), top([round(0)], AROUND / 2));
  // it is heaped higher, not wider: the edge stays within a hand, or sand would come out beyond a small neighbour
  const edge = (list: ReturnType<typeof round>[]) => rockFeet([{ feet: list, matrix: new THREE.Matrix4() }], { height: () => 0 }, 0.4)!.attributes.position.getX(6);
  assert.ok(edge([round(0), round(1.25)]) < edge([round(0)]) + 0.1, `${edge([round(0), round(1.25)])} ${edge([round(0)])}`);
  const bare = rockFeet([{ feet: feet.map((f: object) => ({ ...f, open: true })), matrix: new THREE.Matrix4() }], { height: () => 0 }, 0.4)!.attributes.shade; for (let i = 0; i < bare.count; i++) assert.equal(bare.getW(i), 0, 'none at a rock that lies in the open');
});
void test('sand meets a leaning side at the height it lies there, and leaves no trench', () => {
  const cone = new THREE.CylinderGeometry(0.4, 1.2, 1.6, 48, 8).translate(0, 0.4, 0), at = (y: number) => faceOf(cone.attributes.position.array, cone.index!.array, 0, 0, y, 0)!; // 5 cm nearer for every 10 cm up
  for (const y of CUTS) for (const r of at(y)) assert.ok(Math.abs(r - (1 - y / 2)) < 0.02, `${y}: ${r}`);
  assert.equal(faceOf(cone.attributes.position.array, cone.index!.array, 0, 0, 3, 0), null); const feet = [{ x: 0, z: 0, reach: at(0), rings: CUTS.map((y) => ({ y, reach: at(y) })) }];
  for (const sunk of [0, 0.15]) { const p = rockFeet([{ feet, matrix: new THREE.Matrix4().makeTranslation(3, -sunk, 2) }], { height: () => 0 }, 0.4)!.attributes.position; for (let i = 2; i < p.count; i += 7) { const off = Math.hypot(p.getX(i) - 3, p.getZ(i) - 2) - (1 - (p.getY(i) + sunk) / 2); assert.ok(off > 0 && off < 0.05, `${off}`); } }
});
void test('a rock is the same on every visit, whether it was drawn before it got its shape or not', () => {
  const shape = (drawn: boolean) => { const g = new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0), mesh = new THREE.Mesh(g), at = new THREE.Group(), strewn = new Strewn(); at.position.set(31, 0, -7); at.add(mesh); if (drawn) at.updateMatrixWorld(true); strewn.dress([mesh], [], ['#6b5c55']); const p = Array.from(mesh.geometry.attributes.position.array); assert.notEqual(mesh.geometry, g); strewn.undress(); return p; };
  assert.deepEqual(shape(false), shape(true));
});
void test('a rock in the open is tipped to one side; one that people stand before is not', () => {
  const box = new THREE.Vector3(1.6, 1.2, 1.4), over = (hard: boolean) => { let most = 0; for (let seed = 1; seed < 9; seed++) { const g = finish(rockWork(seed, box, 40, false, 0.3, undefined, hard)), p = g.attributes.position, out = (low: number, high: number) => { const far = Array(12).fill(0); for (let i = 0; i < p.count; i++) if (p.getY(i) > low && p.getY(i) < high) { const k = Math.floor((Math.atan2(p.getZ(i), p.getX(i)) / (Math.PI * 2) + 1) * 12) % 12; far[k] = Math.max(far[k], Math.hypot(p.getX(i), p.getZ(i))); } return far; }, foot = out(-0.1, 0), up = out(0.2, 0.3); most += Math.max(...up.map((r, k) => r - foot[k])); } return most / 8; };
  assert.ok(over(true) > over(false) + 0.02, `${over(true)} ${over(false)}`);
});
void test('a stone that the world moves takes its finer copy along in the same frame, and its sand', () => {
  const pool = new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0), new THREE.MeshStandardMaterial(), 3), eye = new THREE.Vector3(0, 1.6, 0), m = new THREE.Matrix4(), strewn = new Strewn(); [2, 5, 200].forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 0)));
  new THREE.Group().add(pool); while (strewn.dress([pool], [], ['#6b5c55'])); strewn.nearest(eye, true); const near = strewn.group.children[0] as THREE.InstancedMesh, at = (i: number) => { near.getMatrixAt(i, m); return m.elements[12]; }; assert.equal(near.count, 2); assert.equal(at(0), 2);
  strewn.nearest(eye, false); const kept = near.instanceMatrix.version; strewn.nearest(eye, false); assert.equal(near.instanceMatrix.version, kept, 'nothing moved: no work');
  pool.setMatrixAt(0, m.makeTranslation(3, 1, 0)); pool.instanceMatrix.needsUpdate = true; strewn.nearest(eye, false); assert.equal(at(0), 3);
  pool.setMatrixAt(0, m.makeTranslation(300, 0, 0)); pool.instanceMatrix.needsUpdate = true; strewn.nearest(eye, false); assert.equal(near.count, 1); assert.equal(at(0), 5); strewn.dispose();
});
void test('the shade behind a small stone is as light as other shade: the sky still shines there', () => {
  const noon = stoneShade(3, 1.2); assert.ok(noon > 0.5 && noon < 0.75, `${noon}`); assert.ok(stoneShade(0.6, 1) < noon); assert.equal(stoneShade(0, 1), 0); assert.ok(stoneShade(100, 0) <= 0.9);
});
void test('the far land stands behind the last of the land and before the sky, in a usual view and in a long one', () => {
  const m = new THREE.MeshStandardMaterial(), shader = { uniforms: {} as Record<string, THREE.IUniform>, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; farGround(m); m.onBeforeCompile(shader as never, null as never);
  assert.equal(shader.uniforms.uSkyDepth, SKY_DEPTH, 'the page moves both at once'); assert.ok(shader.vertexShader.includes('uniform float uSkyDepth;'));
  const near = 0.1, depth = (away: number, end: number) => (end + near) / (end - near) - 2 * end * near / ((end - near) * away), STEP = 2 / 2 ** 24;
  for (const [end, land, slice] of [[2400, 1700, SLICE], [viewPast(4600), 4600, SLICE_LONG], [viewPast(5500), 5500, SLICE_LONG]]) {
    const sky = skyDepth(end), first = sky - BEFORE_SKY, last = first - DOUBLINGS * slice; assert.ok(sky - first > 10 * STEP); assert.ok(slice > 6 * STEP); assert.ok(last > depth(land, end), `${land} m of land`);
  }
});
void test('sand at rocks is laid a few a frame, the nearest first, and what lies there stays while the ground is made anew', () => {
  const feet = [{ x: 0, z: 0, reach: Array(AROUND).fill(0.6) }], at = (x: number) => ({ feet, matrix: new THREE.Matrix4().makeTranslation(x, 0, 0) }), laid = new RockFeet(), group = new THREE.Group(), sand = new THREE.MeshStandardMaterial(); let high = 0;
  let known = false; const map = { version: 1, ready: true, height: () => known ? high : null, knows: () => known } as unknown as GroundMap, one = AROUND * 7, points = () => laid.mesh?.geometry.attributes.position.count ?? 0, many = [at(1), at(4), at(8)];
  laid.update(group, many, map, 0, sand); assert.equal(points(), 0); known = true; // the ground there was not known yet: it is asked again
  laid.update(group, many, map, 0, sand, 0); assert.equal(points(), one, 'the first is there at once'); assert.ok(laid.mesh!.geometry.boundingSphere!.center.x < 2); laid.update(group, many, map, 0, sand, 0); laid.update(group, many, map, 0, sand, 0); assert.equal(points(), 3 * one);
  high = 5; (map as unknown as { version: number }).version = 2; laid.update(group, many, map, 0, sand, 0); assert.equal(points(), 3 * one, 'none is taken away'); laid.update(group, many, map, 0, sand); let low = Infinity; const p = laid.mesh!.geometry.attributes.position; for (let i = 0; i < p.count; i++) low = Math.min(low, p.getY(i)); assert.ok(low > 4.9, 'and then all lie on the new ground');
  laid.update(group, [at(8)], map, 0, sand); assert.equal(points(), one); laid.dispose(); assert.equal(group.children.length, 0);
});
void test('strewn rocks become stone where they lay: as many, as large, and given back as they were', () => {
  const a = new THREE.BoxGeometry(1.2, 0.3, 0.8).rotateY(0.5).translate(2, 0.1, 0), b = new THREE.BoxGeometry(0.2, 0.18, 0.2).translate(-1, 0.05, 1), was = new THREE.BufferGeometry();
  was.setAttribute('position', new THREE.Float32BufferAttribute([...a.toNonIndexed().attributes.position.array, ...b.toNonIndexed().attributes.position.array], 3)); was.computeBoundingBox();
  assert.equal(bodiesOf(was).length, 2);
  const now = restone(was, [new THREE.Color('#5b5049')], 900), x = was.boundingBox!, y = now.boundingBox!; assert.ok(bodiesOf(now).length > 2, 'the slab is a pile of beds');
  for (const k of ['x', 'z'] as const) { assert.ok(Math.abs(x.min[k] - y.min[k]) < 0.4, k); assert.ok(Math.abs(x.max[k] - y.max[k]) < 0.4, k); }
  assert.ok(Math.abs(y.max.y - x.max.y) < 0.01 && y.min.y < x.min.y - 0.05, 'as high as it was, and deeper in the ground');
  assert.ok(now.index!.count / 3 <= 1200, `${now.index!.count / 3}`); for (const body of bodiesOf(now)) assert.ok(body.box.min.y < 0, 'no plate hangs in the air');
  const own = new THREE.MeshStandardMaterial(), field = new THREE.InstancedMesh(was, own, 3), drawn = mesh('ripples', own), shape = drawn.geometry, scene = new THREE.Scene(), strewn = new Strewn(); scene.add(field, drawn);
  strewn.dress([field], [drawn], ['#5b5049']); strewn.dress([field], [drawn], ['#5b5049']); assert.notEqual(field.geometry, was); assert.equal((drawn.material as THREE.Material).visible, false);
  const pool = new THREE.InstancedMesh(field.geometry, field.material, 3); scene.add(pool);
  strewn.dispose(scene); for (const m of [field, pool]) { assert.equal(m.geometry, was); assert.equal(m.material, own); } assert.equal(drawn.geometry, shape); assert.equal(drawn.material, own);
});

void test('no stone it adds stands higher than a foot steps over', () => {
  for (const c of CLASSES) for (let k = 0; k < 40; k++) { const size = c.least + (c.most - c.least) * (k / 39), sunk = Math.max(0.06, 1.3 - STEP / size); assert.ok(size * (0.42 - sunk + 0.95) <= STEP + 0.02, `${size}`); }
});

void test('the ground is drawn again for what was built or moved, not for what moves by itself or is only sorted', () => {
  const box = (x: number) => { const m = mesh('thing'); m.position.x = x; m.updateMatrixWorld(true); return m; };
  const wall = box(0), fan = box(100), pool = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 4), m = new THREE.Matrix4();
  [1, 2, 3, 40].forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 1))); const all = [wall, fan, pool], still = new Still();
  still.look(all, 0, 0); assert.ok(still.changed().length > 0); still.drew(); assert.deepEqual(still.changed(), []);
  [40, 3, 1, 2].forEach((x, i) => pool.setMatrixAt(i, m.makeTranslation(x, 0, 1))); pool.instanceMatrix.needsUpdate = true;
  still.look(all, 0, 2000); assert.deepEqual(still.changed(), [], 'the same places in another order');
  pool.setMatrixAt(0, m.makeTranslation(50, 0, 1)); pool.instanceMatrix.needsUpdate = true;
  still.look(all, 0, 4000); assert.ok(still.changed().length > 0 && still.changed().every((c) => c.x0 === 32), 'one copy moved: only its own square'); still.drew();
  let redrawn = 0; for (let t = 0; t < 300; t++) { fan.position.x += 1; fan.updateMatrixWorld(true); still.look(all, 0, 6000 + t * 2000); if (still.changed().length) { redrawn++; still.drew(); } }
  assert.ok(redrawn <= 1, `drawn ${redrawn} times for a thing that never rests`); assert.ok(still.restless(fan) && !still.restless(wall));
  still.look(all, 0, 6000 + 299 * 2000 + patience(300)); assert.ok(still.changed().length > 0, 'and once more when it rests');
  still.drew(); wall.position.x = 5; wall.updateMatrixWorld(true); still.look(all, 0, 2e6); assert.equal(still.changed().length, 2, 'a wall moved once counts at once: where it was and where it is');
});
void test('sand worked out in tiles is the sand worked out at once, without a seam', () => {
  const map = flatMap((_i, j) => j === 16), run = (w: Generator<void, THREE.BufferGeometry | null>) => { for (;;) { const s = w.next(); if (s.done) return s.value!; } };
  const points = (g: THREE.BufferGeometry) => { const p = g.attributes.position, n = g.attributes.normal, out = new Set<string>(); for (let i = 0; i < p.count; i++) out.add([p.getX(i), p.getY(i), p.getZ(i), n.getX(i), n.getY(i), n.getZ(i)].map((v) => v.toFixed(5)).join()); return out; };
  const whole = points(driftGeometry(map, 0.42)!), tiles = new Set([...points(run(driftTile(map, 0.42, 0, 0, 16, 32))), ...points(run(driftTile(map, 0.42, 16, 0, 32, 32)))]);
  assert.deepEqual([...tiles].sort(), [...whole].sort());
});

void test('a plant the page grows itself is a plant to the ground: its published drawing says where, the grown mesh beside it that it is one', () => {
  const scene = new THREE.Scene(), kinds = new THREE.Group(), pot = (undrawn: boolean) => { const m = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial(), 2); m.name = 'instances:kit/2|0123:{}::0'; m.userData.undrawn = undrawn; return m; };
  const grown = new THREE.BatchedMesh(4, 100, 100, new THREE.MeshStandardMaterial()); grown.name = 'grown forms'; const hidden = pot(true), drawn = pot(false); kinds.add(hidden, drawn, grown); scene.add(kinds);
  const plant = (o: THREE.Object3D) => findGround(scene, [], (WORLD_LOOKS['verdelis-eden-1'].ground as { plants: string[] }).plants).standing.find((s) => s.object === o)?.plant;
  assert.equal(plant(hidden), true); assert.equal(plant(drawn), false); assert.equal(plant(grown), undefined);
});

void test('what the ground lays round the camera is not in the picture glass mirrors, and does not ask for a new one', () => {
  const scene = new THREE.Scene(), wall = mesh('wall'), record = resolveLook('full', { subjects: { box: [-20, 0, -20, 20, 10, 20] } }), at = new THREE.Vector3(0, 2, 0); wall.scale.setScalar(9); wall.position.x = 12; scene.add(wall); scene.updateMatrixWorld(true);
  const before = chooseSubjects(scene, record, at); assert.notEqual(before.key, '');
  const sand = new THREE.Group(), tile = mesh('look ground drift'); sand.userData.lookGround = true; tile.scale.setScalar(30); tile.position.x = 25; sand.add(tile); scene.add(sand); scene.updateMatrixWorld(true);
  const after = chooseSubjects(scene, record, at); assert.equal(after.key, before.key); assert.ok(after.left.includes(tile));
});

/** The page's far picture in small: a flat skirt and two ranges, one 30 degrees wide in the north, a nearer one beside it. */
function farPicture(water = 0): THREE.Mesh {
  const position: number[] = [], far: number[] = [], colour: number[] = [], put = (b: number, y: number, layer: number, away: number) => { const r = b * Math.PI / 180; position.push(Math.sin(r), y, -Math.cos(r)); far.push(away, 0, layer); colour.push(0.37, 0.18, 0.06); };
  for (let b = 0; b < 360; b += 10) put(b, 0, -(0.5 + water), -0.5);
  for (const [layer, away, from, high] of [[1, 60000, -15, 6000], [2, 40000, 11, 5000]]) for (let b = from; b <= from + 30; b += 0.3) { put(b, 0, layer, away); put(b, high + 300 * Math.sin(b), layer, away); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(position, 3)); g.setAttribute('far', new THREE.Float32BufferAttribute(far, 3)); g.setAttribute('color', new THREE.Float32BufferAttribute(colour, 3));
  const m = new THREE.Mesh(g, new THREE.ShaderMaterial({ uniforms: { uBase: { value: 0 }, uVis: { value: 45000 } } })); m.name = 'panorama'; return m;
}

void test('the ranges are read from the page\'s picture, over north too; one end stands free, the other behind its neighbour', () => {
  const [a, b] = rangesOf(farPicture().geometry)!; assert.equal(a.away, 60000); assert.equal(b.away, 40000);
  assert.ok(Math.abs(a.from - 345) < 0.7 && Math.abs(a.to - a.from - 30) < 1, `${a.from} ${a.to}`);
  const middle = a.crest[Math.round(a.crest.length / 2)]; assert.ok(Math.abs(middle - 6000) < 330, `${middle}`);
  assert.ok(a.crest[0] < 100, 'the free end comes down to the plain'); assert.ok(a.crest.at(-1)! > 5000, 'the covered one does not');
  assert.equal(rangesOf(farPicture(1).geometry), null, 'a world with a sea keeps the page\'s picture');
});
void test('a flank is veiled where near land cuts it off and clear at its crest; the plain has no such veil', () => {
  const text = (rock: boolean) => { const s = { uniforms: {}, vertexShader: '', fragmentShader: '#include <fog_fragment>' } as unknown as LookShader; assert.ok(farAir(s, rock)); return s.fragmentShader; };
  const m = /farLeft = min\( farLeft, mix\( ([\d.]+), 1\.0, smoothstep\( ([\d.]+), ([\d.]+), farUp \) \) \);/.exec(text(true)); assert.ok(m); assert.ok(!text(false).includes('farLeft = min( farLeft, mix('));
  const [least, from, top] = m.slice(1).map(Number), left = (metres: number) => { const t = Math.min(1, Math.max(0, (metres / 3200 - from) / (top - from))); return least + (1 - least) * t * t * (3 - 2 * t); };
  assert.ok(left(3500) < 0.75, 'half way up, where a near slope hides the rest'); assert.ok(left(8500) > 0.95, 'the crest'); assert.ok(left(0) >= 0.5, 'thin: rock still shows through');
});
void test('a tooth of the crest stays up there and does not run down to the foot as a fold', () => {
  const crest = (tooth: number) => Float32Array.from({ length: 300 }, (_, x) => 5000 * (1 - tooth * (x % 14 < 7 ? 1 : 0))), of = (tooth: number) => whole(massif({ heights: crest(tooth), step: 40, rows: 90, seed: 5 }));
  const even = of(0), toothed = of(0.06), low = (s: typeof even) => { let sum = 0, n = 0; for (let row = 9; row < 40; row++) for (let x = 20; x < 280; x++) { sum += Math.abs(s.along[row * 300 + x]); n++; } return sum / n; };
  assert.ok(Math.abs(toothed.crest[101] - toothed.crest[108]) > 60, 'the teeth are there'); assert.ok(low(toothed) < 1.15 * low(even), `below, the side is no more folded than without them: ${low(toothed)} against ${low(even)}`);
});
void test('a far wall is broken up and down as well: its ribs do not run straight from the top to the foot like a comb', () => {
  const W = 600, rows = 200, step = 21, s = whole(massif({ heights: new Float32Array(W).fill(4200), step, rows, seed: 17 })), gap = Math.round(300 / (4200 / rows)); let a = 0, b = 0, c = 0, n = 0;
  const lean = (i: number) => s.along[i] / Math.hypot(s.along[i], s.into[i], 1);
  for (let r = 0; r + gap < rows; r++) for (let x = 0; x < W; x++) { const i = r * W + x, j = i + gap * W; if (s.into[i] < 1.5 || s.into[j] < 1.5 || Math.abs(s.deep[i] - s.deep[j]) > 300) continue; const p = lean(i), q = lean(j); a += p * p; b += q * q; c += p * q; n++; }
  assert.ok(n > 2000, `${n} places on a wall`); assert.ok(c / Math.sqrt(a * b) < 0.65, `300 m apart they are alike by ${c / Math.sqrt(a * b)}`);
});
void test('no bed runs level and equally strong through a whole range', () => {
  const W = 1200, rows = 90, side = whole(massif({ heights: new Float32Array(W).fill(5000), step: 40, rows, seed: 5 })); let level = 0, all = 0, mean = 0;
  for (let i = 30 * W; i < 75 * W; i++) mean += side.bed[i] / (45 * W);
  for (let row = 30; row < 75; row++) { let own = 0; for (let x = 0; x < W; x++) { own += side.bed[row * W + x] / W; all += (side.bed[row * W + x] - mean) ** 2; } level += W * (own - mean) ** 2; }
  assert.ok(level < 0.3 * all, `share of what one sees of the beds that lies in level bands: ${level / all}`);
});
void test('a crest has a few notches, far apart and close together, and is rough on some stretches only', () => {
  for (const layer of [1, 6]) {
    const line = Float64Array.from({ length: 9000 }, (_, i) => worn(i / 50, layer)); assert.ok(line.every((v) => v > 0.8 && v <= 1));
    const calm = line.map((_, i) => { let s = 0, n = 0; for (let k = Math.max(0, i - 25); k <= Math.min(8999, i + 25); k++) { s += line[k]; n++; } return s / n; }), lows: number[] = [];
    for (let i = 40; i < 8960; i++) if (calm[i] < 0.975 && calm.slice(i - 40, i + 41).every((v) => v >= calm[i])) lows.push(i / 50);
    const gaps = lows.slice(1).map((v, i) => v - lows[i]).sort((a, b) => a - b); assert.ok(gaps[Math.floor(gaps.length * 0.9)] > 2.5 * gaps[Math.floor(gaps.length * 0.1)], `degrees between notches: ${gaps.map((v) => v.toFixed(1))}`);
    const teeth: number[] = []; for (let at = 0; at < 9000; at += 300) { let s = 0; for (let i = at + 1; i < at + 300; i++) s += Math.abs(line[i] - line[i - 1] - calm[i] + calm[i - 1]); teeth.push(s); } assert.ok(Math.max(...teeth) > 2 * Math.min(...teeth), `${teeth.map((v) => v.toFixed(3))}`);
  }
});
void test('a range seen from the front: beds, gullies and rubble under the outline the world gave it, and the sun knows its sides', () => {
  const heights = Float32Array.from({ length: 300 }, (_, x) => 5000 + 600 * Math.sin(x / 40)), side = whole(massif({ heights, step: 40, rows: 90, seed: 5 }));
  for (let x = 20; x < 280; x++) assert.ok(Math.abs(side.crest[x] - heights[x]) < 0.05 * heights[x], `outline at ${x}: ${side.crest[x]} for ${heights[x]}`);
  for (const k of ['along', 'into', 'deep', 'open', 'bed', 'rubble'] as const) assert.ok(side[k].every(Number.isFinite), k);
  const mean = (a: Float32Array, from: number, to: number) => { let s = 0; for (let i = from * 300; i < to * 300; i++) s += a[i]; return s / ((to - from) * 300); };
  assert.ok(mean(side.rubble, 0, 12) > 0.6 && mean(side.rubble, 0, 12) > 2 * mean(side.rubble, 60, 90), 'rubble lies at the foot'); assert.ok(mean(side.into, 60, 80) > 1.3 * mean(side.into, 2, 12), 'and it is steeper above');
  const lit = (sun: [number, number, number]) => { const out = new Uint8Array(300 * 90); whole(sunlit(side, () => sun, out)); return out.reduce((s, v) => s + v, 0) / out.length / 255; };
  assert.ok(lit([0, 0.9, -0.43]) > 0.85, 'a high sun before it reaches nearly all'); const low = lit([0.95, 0.3, -0.05]); assert.ok(low > 0.15 && low < 0.8, `a low one from the side throws shadows: ${low}`); assert.equal(lit([0, -0.1, -1]), 0);
});
void test('the plain is flat where feet are, and rises beyond by what a ruled horizon lacks', () => {
  const g = plainOf({}), p = g.attributes.position; let most = 0;
  for (let i = 0; i < p.count; i++) { const away = Math.hypot(p.getX(i) - 500, p.getZ(i)); if (away < 1240) assert.ok(Math.abs(p.getY(i)) < 0.5); else most = Math.max(most, p.getY(i)); }
  assert.ok(most > 40 && most < 400, `${most}`); const seen = new Set<number>(); for (let b = 0; b < 360; b += 3) { let up = -1; for (let r = 1300; r < 40000; r *= 1.05) { const x = r * Math.sin(b / 57.3), z = -r * Math.cos(b / 57.3); up = Math.max(up, (risesAt(x, z, r) - 3) / r - r * 6.8e-8); } seen.add(Math.round(up / 0.0007)); }
  assert.ok(seen.size >= 4, `the horizon keeps to ${seen.size} pixel rows`);
});
void test('a worker works the far land out as the page would; where none starts or it fails, the page does', () => {
  const ask: FarAsk = { side: { heights: Float32Array.from({ length: 60 }, (_, i) => 900 + 300 * Math.sin(i / 7)), step: 60, rows: 20, seed: 5 } }, own = whole(farShape(ask)); let asked = 0, ended = 0;
  const real = globalThis.Worker; class Told { onmessage: ((ev: unknown) => void) | null = null; onerror: (() => void) | null = null; terminate() { ended++; } postMessage(m: { id: number; ask: FarAsk }) { asked++; queue.push(() => this.reply(m)); } reply(m: { id: number; ask: FarAsk }) { this.onmessage?.({ data: { id: m.id, out: whole(farShape(m.ask)) } }); } }
  class Broken extends Told { override reply() { this.onerror?.(); } } const queue: (() => void)[] = []; globalThis.Worker = Told as unknown as typeof Worker;
  try {
    const run = (desk: FarDesk) => { const work = desk.ask(ask).get(); let waits = 0, r = work.next(); while (!r.done) { if (r.value) waits++; queue.shift()?.(); r = work.next(); } return { out: r.value, waits }; };
    farBy.value = ''; const told = run(new FarDesk(() => new Told() as unknown as Worker)); assert.equal(told.waits, 1); assert.equal(farBy.value, 'worker'); assert.deepEqual(told.out, own); assert.deepEqual([asked, ended], [1, 1], 'it goes with its last answer, and its seat is free');
    const broken = run(new FarDesk(() => new Broken() as unknown as Worker)); assert.deepEqual(broken.out, own); assert.equal(farBy.value, 'page', 'the probe says who did it'); assert.equal(ended, 2, 'a worker that fails is ended');
    assert.deepEqual(run(new FarDesk(() => { throw Error('no'); })).out, own); const now = new FarDesk(() => { throw Error('asked for one'); }); now.hurry = true; assert.deepEqual(run(now), { out: own, waits: 0 });
  } finally { globalThis.Worker = real; }
});
void test('of those who wait for a worker\'s seat, what is seen first goes first', () => {
  const free: (() => void)[] = [], sat: string[] = [], sit = (name: string, rank?: number) => seat((leave) => { sat.push(name); free.push(leave); }, rank); for (let i = 0; i < SEATS; i++) sit('a'); const full = sat.length;
  sit('b'); sit('c'); const gone = sit('d', 0); sit('e', 0); sit('f', 0); gone(); while (free.length) free.shift()!(); assert.deepEqual(sat.filter((n) => n !== 'a'), ['e', 'f', 'b', 'c']); assert.ok(full >= 1);
});
void test('asked for behind the cover, the far land stands in the first frame: the fine ranges where they are ready, the rough ones where not', () => {
  const picture = farPicture(), ranges = rangesOf(picture.geometry)!.map((r) => ({ ...r, crest: r.crest.map((y) => y / 20) })), sun = new THREE.Vector3(0.3, 0.8, 0.2).normalize(), real = globalThis.Worker, asked: { id: number; ask: FarAsk; by: Quiet }[] = []; const hands: Quiet[] = [];
  class Quiet { onmessage: ((ev: unknown) => void) | null = null; onerror: (() => void) | null = null; constructor() { hands.push(this); } terminate() {} postMessage(m: { id: number; ask: FarAsk }) { asked.push({ ...m, by: this }); } } const answer = (n: number) => { for (const m of asked.splice(0, n)) m.by.onmessage?.({ data: { id: m.id, out: whole(farShape(m.ask)) } }); };
  globalThis.Worker = Quiet as unknown as typeof Worker; try {
    const s = new Skyline(picture, ranges, new THREE.MeshStandardMaterial(), null, new FarDesk(() => new Quiet() as unknown as Worker)); s.linked(); s.ask(sun); assert.equal(asked.length, 5, 'the plain, two rough ranges, two fine ones: all at once'); assert.equal(hands.length, 2); assert.ok(asked.slice(0, 3).every((m) => m.by === hands[0]) && asked.slice(3).every((m) => m.by === hands[1]), 'what is seen first has a worker of its own');
    const wide = () => s.rocks.map((m) => m.userData.rock.uRockSide.value?.image.width ?? 0), frame = () => s.step(sun, performance.now() + 1e4, false), full = asked.slice(3).map((m) => 'side' in m.ask ? m.ask.side.heights.length : 0);
    answer(4); frame(); frame(); assert.ok(s.ready && !s.done && s.plainReady); assert.deepEqual([wide()[0], wide()[1] < full[1] / 2], [full[0], true]);
    answer(1); frame(); assert.ok(s.done); assert.deepEqual(wide(), full); s.dispose();
  } finally { globalThis.Worker = real; }
});
void test('the land itself takes the place of the page\'s picture only once all of it is there, and gives it back', () => {
  const scene = new THREE.Scene(), picture = farPicture(), plain = new THREE.MeshStandardMaterial(), s = new Skyline(picture, rangesOf(picture.geometry)!.map((r) => ({ ...r, crest: r.crest.map((y) => y / 20) })), plain, null), sun = new THREE.Vector3(0.3, 0.8, 0.2).normalize(); scene.add(s.group);
  // without a frame drawn it is never shown: it would come bare
  assert.equal(s.group.children.length, 3, 'all of it stands there from the start, so that its programs are linked with the scene\'s'); for (let i = 0; i < 9; i++) s.step(sun, 0); assert.ok(!s.ready && !s.plainReady && s.group.children.every((m) => !((m as THREE.Mesh).material as THREE.Material).colorWrite)); const draw = () => { for (const m of s.group.children) (m.onBeforeRender as () => void)(); };
  let plainFirst = 0, bare = 0; for (let i = 0; i < 1e5 && !s.ready; i++) { const were = new Set(s.group.children); if (i % 3) draw(); s.step(sun, performance.now() + 1); if (s.plainReady && !s.ready) plainFirst++; for (const m of s.group.children) if (!were.has(m) && ((m as THREE.Mesh).material as THREE.Material).colorWrite) bare++; } assert.ok(s.ready); assert.equal(s.rocks.length, 2);
  assert.ok(plainFirst > 0, 'the plain is there before the ranges'); assert.equal(bare, 0, 'nothing new is seen before it wears the look'); assert.ok(plain.colorWrite && s.rocks.every((m) => !m.colorWrite), 'the ranges come in over the picture, together'); for (let i = 0; i < 1e5 && !s.done; i++) { draw(); s.step(sun, performance.now() + 5); } assert.ok(s.done);
  for (const m of s.group.children) assert.ok(m.userData.cameraTransparent && !m.frustumCulled);
  assert.ok(!findGround(scene, [''], []).ground.length && !findGround(scene, [], []).standing.length, 'the far land is neither ground to be dressed nor a thing sand gathers at');
  s.dispose(); assert.equal(picture.visible, true); assert.equal(s.group.parent, null);
});
test('the first pictures of the ground are laid on over a second and more, never in one step, and a still picture has them at once', () => {
  const frames = Array.from({ length: 101 }, (_, k) => laidOn(k * 1000 / 60, false)), steps = frames.slice(1).map((w, k) => w - frames[k]);
  assert.equal(frames[0], 0); assert.equal(frames.at(-1), 1); assert.ok(Math.min(...steps) >= 0 && Math.max(...steps) < 0.02, `${Math.max(...steps)}`); assert.equal(laidOn(0, true), 1);
  // by the clock, not by frames: a slow page is as far on as a quick one, and whoever comes back to a hidden tab finds it done
  assert.equal(laidOn(1500, false), 1); assert.equal(laidOn(60_000, false), 1);
});

test('the air before a range changes along it, towards the range that goes on from its end', () => {
  const crest = new Float32Array(4).fill(1000), near = { from: 88, to: 122, away: 42600, layer: 7, crest }, far = { from: 58, to: 92, away: 63400, layer: 5, crest }, both = [near, far];
  const a = airBefore(near, both), b = airBefore(far, both);
  assert.equal(Math.round(a(105)), 42600); assert.ok(a(88) > a(105) + 5000 && a(122) > a(105) + 5000); // alone at an end: it draws back
  assert.ok(b(92) < b(75) && b(58) > b(75)); assert.ok(b(92) > a(88), 'the farther one stays the paler one'); assert.ok(b(92) - a(88) < 0.4 * (far.away - near.away), 'and the step between them is small');
});
test('a range throws its shadow away from the sun, the farther the lower the sun stands', () => {
  const range = { from: 80, to: 100, away: 40000, layer: 1, crest: new Float32Array(68).fill(8000) }, east = (degrees: number) => new THREE.Vector3(Math.cos(degrees * Math.PI / 180), Math.sin(degrees * Math.PI / 180), 0);
  assert.ok(Math.abs(shadowOver(0, 0, [range], east(11.31)) - 0) < 20); // 8 km high, 40 km away: its shadow ends just here
  assert.ok(shadowOver(20000, 0, [range], east(11.31)) > 3900 && shadowOver(-20000, 0, [range], east(11.31)) < 0); assert.ok(shadowOver(0, 0, [range], east(5)) > 4000);
  assert.equal(shadowOver(0, 0, [range], east(-3)), -Infinity); assert.ok(shadowOver(20000, 0, [range], new THREE.Vector3(-1, 0.2, 0)) === -Infinity, 'none towards the sun'); assert.equal(shadowOver(20000, 0, [range], east(5), range), -Infinity);
});
test('the plain keeps clear of the land one walks on, whatever its size, and a small one keeps the plain it had', () => {
  /** A ring of land as the page makes it: spokes from the land's edge outward, but never a point at the very corner. */
  const ring = (hx: number, hz: number, out: number) => { const points: [number, number][] = []; for (let s = 0; s < 300; s++) { const a = s / 300 * Math.PI * 2, c = Math.cos(a), n = Math.sin(a), d = Math.min(hx / Math.max(1e-9, Math.abs(c)), hz / Math.max(1e-9, Math.abs(n))); for (let k = 0; k <= 10; k++) { const r = d + k / 10 * Math.max(50, out - d); points.push([500 + c * r, n * r]); } } return points; };
  const small = walkedOf(ring(1024, 512, 2400), 500, 0); assert.ok(Math.abs(small[0] - 1024) < 1 && Math.abs(small[1] - 512) < 1, `${small}`);
  for (let b = 0; b < 360; b += 3) for (let r = 900; r < 6000; r *= 1.03) { const x = r * Math.sin(b / 57.3), z = r * Math.cos(b / 57.3); assert.equal(risesAt(x, z, r, small), risesAt(x, z, r), 'as without a word about its size'); }
  for (const half of [1600, 2000]) {
    const land = walkedOf(ring(half, half, 2300), 500, 0); assert.ok(Math.abs(land[0] - half) < 1 && Math.abs(land[1] - half) < 1, `${land}`);
    for (const inner of [half + 100, half * 0.9]) {
      const p = plainOf({ inner, sectors: 360, land }).attributes.position; let side = 0, corner = 0;
      for (let i = 0; i < p.count; i++) {
        const x = Math.abs(p.getX(i) - 500), z = Math.abs(p.getZ(i)), off = Math.hypot(Math.max(x - half, 0), Math.max(z - half, 0)), y = p.getY(i);
        if (off < 100) assert.ok(y <= 0, `${half}: ${y} m high ${off.toFixed(0)} m from the land`); else if (off > 1100 && off < 2500) { if (Math.min(x, z) < half * 0.5) side = Math.max(side, y); else if (Math.abs(x - z) < half * 0.2) corner = Math.max(corner, y); }
      }
      assert.ok(side > 8 && corner > 8, `it rises beyond the sides and the corners alike: ${side}, ${corner}`);
    }
  }
});
test('while the pictures from above are made anew, the wide one stays in use and keeps its place', async () => {
  const drawn: string[] = [], renderer = { autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, info: { autoReset: true }, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, setRenderTarget(t: THREE.WebGLRenderTarget | null) { if (t === map.far) drawn.push('far'); }, render() {}, readRenderTargetPixelsAsync: () => Promise.resolve() } as unknown as THREE.WebGLRenderer;
  const map = new GroundMap(), scales = { contact: 0.3, gather: 1.25, growth: 0.95, border: 1, wind: 0 }, begin = (x: number) => map.start(renderer, { x, z: 0, size: 256, base: 0 }, [], [], scales, new THREE.Texture()), finish = async (seen: () => void = () => {}) => { for (let i = 0; i < 300 && map.busy; i++) { map.step(); seen(); await Promise.resolve(); } assert.ok(!map.busy); };
  begin(0); await finish(); assert.deepEqual([map.farAt.x, map.version, drawn.length], [0, 1, 1]);
  map.renewFar(); begin(64); await finish(() => assert.ok(Number.isFinite(map.farAt.x), 'the ground beyond the square is read there in every frame')); assert.deepEqual([map.farAt.x, map.version, drawn.length], [64, 2, 2]);
  begin(128); await finish(); assert.deepEqual([map.farAt.x, drawn.length], [64, 2], 'a small step keeps it'); map.dispose();
});

void test('the land far off comes in over the picture of it: first unseen and with the usual blending, then by shares, then alone', () => {
  const land = [new THREE.MeshStandardMaterial(), new THREE.MeshStandardMaterial()], picture = new THREE.Object3D(), was = land.map((m) => m.version); picture.renderOrder = 1e6 - 1;
  overPicture(land, picture, 0); assert.ok(picture.visible && land.every((m) => !m.colorWrite && !m.depthWrite && m.blending === THREE.NormalBlending), 'the look chooses its shader by the blending');
  overPicture(land, picture, 0.25); assert.ok(picture.visible && picture.renderOrder < 1e6 - 2, 'the picture is drawn before the land'); assert.ok(land.every((m, i) => m.colorWrite && !m.transparent && m.blendSrc === THREE.ConstantAlphaFactor && m.blendAlpha === 0.25 && m.version === was[i]), 'no new shader');
  overPicture(land, picture, 1); assert.ok(!picture.visible && picture.renderOrder === 1e6 - 1 && land.every((m) => m.blending === THREE.NormalBlending && m.blendSrc === new THREE.Material().blendSrc && m.blendDst === new THREE.Material().blendDst && m.depthWrite));
});
void test('the ground asks how fast it changes across the screen once, before any branch: within one, the answer is not defined', () => {
  const asks = [...GROUND_MAIN.matchAll(/dFd[xy]|fwidth/g)].map((m) => m.index); assert.equal(asks.length, 2); assert.ok(Math.max(...asks) < GROUND_MAIN.search(/\bif \(/));
});
void test('what the worker hands over is each in memory of its own, so all of it can be handed over', () => {
  for (const ask of [{ plain: { cx: 500, cz: 0, level: 0, inner: 1800, ranges: [], sectors: 90, land: [0, 0] } as PlainAsk }, { side: { heights: new Float32Array(64).fill(20), step: 40, rows: 12, seed: 17 } }] as FarAsk[]) {
    const out = whole(farShape(ask)), give = farBuffers(out); assert.equal(new Set(give).size, give.length); assert.ok(structuredClone(out, { transfer: give as ArrayBuffer[] })); assert.ok(give.every((b) => b.byteLength === 0), 'handed over, not copied');
  }
});

void test('far rocks cost next to nothing: a thousand heaps of small stones take 40 triangles a stone at most', () => {
  const heap = new THREE.BufferGeometry(), pos: number[] = []; for (let k = 0; k < 9; k++) pos.push(...new THREE.IcosahedronGeometry(0.1 + 0.02 * k, 0).translate(k, 0, 0).attributes.position.array); heap.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  const far = restone(heap, [], farTriangles(1200, 0.52), undefined, 0.025); assert.ok(far.index!.count / 3 <= 9 * 40, `${far.index!.count / 3}`);
  const stone = lumpGeometry(31, 4, true); assert.ok(stone.attributes.position.count / 3 <= 40);
});

void test('under a low sun dust sends back more of its light, most with the sun behind one, none against it, and nothing at noon', () => {
  const d = Math.PI / 180, dir = (az: number, up: number) => new THREE.Vector3(Math.cos(up * d) * Math.cos(az * d), Math.sin(up * d), Math.cos(up * d) * Math.sin(az * d));
  const by = (sunUp: number, eyeUp: number, turned: number) => { const s = dir(0, sunUp), e = dir(turned, eyeUp); return dustyBy(s.y, e.y, s.dot(e), dustyAt(1, s.y)); };
  for (let eye = 1; eye < 90; eye += 4) for (let turned = 0; turned <= 180; turned += 15) {
    assert.equal(by(66.6, eye, turned), 1, 'noon'); assert.equal(dustyBy(0.2, Math.sin(eye * d), 0.5, dustyAt(0, 0.2)), 1, 'off');
    for (const sun of [1, 5, 11, 25, 40]) { const f = by(sun, eye, turned); assert.ok(f >= 1 && f <= 2.5, `${sun} ${eye} ${turned}: ${f}`); }
  }
  assert.ok(by(11, 10, 0) > 2 && by(11, 10, 90) > 1.3 && by(11, 10, 180) < 1.01); assert.equal(dustyAt(1, -0.1), 0);
  assert.ok(Math.abs(by(11, 1, 0) - by(11, 6, 0)) < 0.05, 'no bright line at the horizon');
});

void test('that factor is on the sun alone, by its direction, and three still asks for a light as the ground does', () => {
  assert.ok(dustyFits()); assert.ok(GROUND_PARS.includes(DUSTY));
  const names = GROUND_MAIN.indexOf('#define getDirectionalLightInfo( from, light )'); assert.ok(names > 0 && GROUND_MAIN.slice(names).includes('dot( from.direction, groundToSun )') && GROUND_MAIN.endsWith('\n'));
  assert.ok(GROUND_LIT.startsWith('#undef getDirectionalLightInfo\n')); assert.ok(!/texture/.test(DUSTY), 'reads nothing');
});

void test('the air before the far land is given every value it asks for, the glow after sunset among them', () => {
  const s = { uniforms: {}, vertexShader: '', fragmentShader: '#include <fog_fragment>' } as unknown as LookShader; assert.ok(farAir(s, true));
  const asked = [...s.fragmentShader.matchAll(/uniform vec\d ([^;]+);/g)].flatMap(([, names]) => names.split(',').map((n) => n.trim()));
  assert.ok(asked.includes('uAirAfter')); assert.deepEqual(asked.filter((n) => !(n in farUniforms)), []); assert.match(s.fragmentShader, /airAfterglow\( farDir \)/);
});

void test('the ground is darkest at a small stone and softly lighter outwards, without a black ring', () => {
  const small = CLASSES.filter((c) => c.shade && c.most < 0.1); assert.equal(small.length, 2); assert.ok(small[0].foot!.dark > small[1].foot!.dark, 'the smallest have nothing else'); assert.equal(CLASSES.at(-1)!.foot, undefined);
  for (const { foot } of small) {
    const at = new Function('far', `const { min, max, pow } = Math; return ${footShade(foot!)};`) as (far: number) => number;
    assert.ok(Math.abs(at(1) - foot!.dark) < 0.002); assert.equal(at(foot!.out), 0); assert.ok(at(0) < 0.43 && at(foot!.out - 0.1) < 0.01);
    for (let far = 0; far < 2; far += 0.02) { const step = at(far) - at(far + 0.02); assert.ok(step >= 0 && step < 0.02, `${step} at ${far}`); }
  }
});
