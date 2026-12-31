import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { regionFor } from './ground/map.ts';
import { EARTH_IS, landColour, landColours, likeLand, ofEarth } from './ground/earth.ts';
import { GroundMap } from './ground/map.ts';
import { AT_WALL, driftGeometry, driftTile, UNDERFOOT } from './ground/drift.ts';
import { patience, Still } from './ground/still.ts';
import { CLASSES, hash, shadeMaterial, STEP, stoneGeometry, stoneMaterial, tailGeometry, thickness } from './ground/stones.ts';
import { bodiesOf, restone, Strewn } from './ground/strewn.ts';
import { boulder, Boulders, faceOf } from './ground/boulders.ts';
import { finish, lumpWork, rockTriangles } from './ground/lump.ts';
import { AROUND, CUTS, RockFeet, rockFeet } from './ground/rock-foot.ts';
import { boulderMaterial } from './ground/rock-skin.ts';
import { massif, sunlit } from './ground/massif.ts';
import { FarDesk, farBy } from './ground/far-desk.ts';
import { SEATS, seat } from './worker-seats.ts';
import { farBuffers, farShape, plainShape, risesAt, shadowOver, walkedOf, type FarAsk, type PlainAsk } from './ground/far-shapes.ts';
import { airBefore, plainGeometry, rangesOf, Skyline } from './ground/skyline.ts';
import { GROUND_MAIN, groundUniforms } from './ground/surface.ts';
import { dressing } from './first-load.ts';
import { dress, findGround, laidByHand, ground, laidOn, overPicture, undress } from './groups/ground.ts';
const whole = <T>(work: Generator<unknown, T, void>): T => { let r = work.next(); while (!r.done) r = work.next(); return r.value; };
const plainOf = (ask: Partial<PlainAsk>) => plainGeometry(whole(plainShape({ cx: 500, cz: 0, level: 0, inner: 1800, ranges: [], sectors: 90, land: [0, 0], ...ask })));
import './groups/bounce.ts';
import { chooseSubjects } from './groups/reflections.ts';
import { lookFrames, lookPatches, type LookFrameContext, type LookPatchContext, type LookShader } from './registry.ts';
import { entryFor, resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../light/WorldNightLights.ts';
import { GroundDetail, LAYER } from './ground/detail.ts';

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

void test('no stone is longer than 30 cm, and the sand behind one faces up and runs out at its end', () => {
  assert.ok(CLASSES.every((c) => c.most <= 0.15 && c.least < c.most));
  const g = tailGeometry(), p = g.attributes.position, n = g.attributes.normal;
  for (let i = 0; i < p.count; i++) { assert.ok(n.getY(i) > 0, `corner ${i}`); assert.ok(p.getX(i) >= 0 && p.getX(i) <= 1); if (p.getX(i) === 1) assert.ok(p.getY(i) <= 0); }
});

void test('stones lie thicker beside things, never thicker than one, by the place alone', () => {
  let open = 0, beside = 0;
  for (let i = 0; i < 400; i++) { const x = hash(i, 1, 1) * 300, z = hash(i, 2, 1) * 300, a = thickness(x, z, 0), b = thickness(x, z, 0.4); assert.ok(a >= 0 && b <= 1 && b >= a); open += a; beside += b; }
  assert.ok(beside > open * 1.5); assert.equal(thickness(3, 4, 0), thickness(3, 4, 0));
});

void test('ground is what the record names; glass, bodies that walk and its own shapes do not stand on it', () => {
  const scene = new THREE.Scene(), plain = mesh('lawn plain'), wall = mesh('wall'), fern = mesh('fern'), pane = mesh('pane', new THREE.MeshStandardMaterial({ transparent: true })), own = mesh('drift'), gone = mesh('gone');
  own.userData.lookGround = true; gone.visible = false; const body = new THREE.SkinnedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); scene.add(plain, wall, fern, pane, own, gone, body);
  const found = findGround(scene, ['lawn *'], ['fern']);
  assert.deepEqual(found.ground, [plain]); assert.deepEqual(found.standing.map((t) => [t.object.name, t.plant]), [['wall', false], ['fern', true]]);
});

void test('a stone path beside pale ground tiles has the colour of a land and is no earth all the same: people laid it', () => {
  const tile = new THREE.Color('#dbd4c2'), of = (name: string) => mesh(name, new THREE.MeshStandardMaterial({ color: '#bdb5a5', roughness: 0.95 })); // roads.mesh.ts: stone flags
  for (const name of ['road beacon-walk', 'plaza court', 'bridge b1']) { assert.ok(ofEarth(of(name), [tile]), 'by its colour it would be'); assert.ok(laidByHand(of(name)), name); }
  for (const name of ['mesh mound', 'broadway home', '']) assert.equal(laidByHand(of(name)), false, name);
});

void test('a mound in the colour of the land is told as earth, by no name; a slab, wood, clay, brick, skin and glass are not', () => {
  const land = new THREE.Color('#a57747'), grey = new THREE.Color('#5c6066'), painted = (...colours: string[]) => { const g = new THREE.SphereGeometry(1, 24, 16), n = g.attributes.position.count, c = new Float32Array(n * 3); for (let i = 0; i < n; i++) new THREE.Color(colours[Math.floor(i / n * colours.length)]).toArray(c, i * 3); g.setAttribute('color', new THREE.BufferAttribute(c, 3)); return g; };
  const kind = (over: object = {}) => new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92, ...over }), made = (g: THREE.BufferGeometry, m = kind()) => new THREE.Mesh(g, m);
  assert.ok(ofEarth(made(painted('#a57747', '#26282a', '#26282a')), [grey, land]), 'with a dark slab on top it is a mound all the same'); assert.ok(ofEarth(made(painted('#aa7a4b', '#9d7048', '#bf8d58', '#b58450')), [grey, land]), 'light and dark sand');
  for (const colour of ['#26282a', '#8b8f92', '#4f6b3a', '#f1e4cf', /* oak, a plank, leather, skin */ '#a0703c', '#b08a5a', '#7d5230', '#c68642', /* clay, brick, a brown roof */ '#a65e3a', '#8a3f2c', '#7a4a30']) assert.equal(ofEarth(made(painted(colour)), [grey, land]), false, colour);
  for (const over of [{ roughness: 0.85 }, { metalness: 0.5 }, { transparent: true }, { map: new THREE.Texture() }, { name: 'look ground strewn' }]) assert.equal(ofEarth(made(painted('#a57747'), kind(over)), [grey, land]), false, JSON.stringify(over).slice(0, 40));
  assert.equal(likeLand(land, land), 1); assert.equal(landColour(made(painted('#a57747')), new THREE.Color()).getHexString(), 'a57747');
  const into = Array.from({ length: 4 }, () => new THREE.Color()); landColours([made(painted('#5c6066')), made(painted('#a57747')), made(painted('#a67847'))], into); assert.deepEqual(into.map((c) => c.getHexString()), ['5c6066', 'a57747', '5c6066', '5c6066']);
  // the shader asks the same, and only where a thing of earth wears the ground: all other ground keeps its text
  assert.ok(GROUND_MAIN.includes(`#ifdef GROUND_EARTH\n${EARTH_IS}`)); assert.equal(GROUND_MAIN.split('#ifdef GROUND_EARTH').length, GROUND_MAIN.split('#endif').length - (GROUND_MAIN.split('#ifdef GROUND_TAIL').length - 1));
});

void test('the page is told to merge anew once when something is dressed or undressed, and not when nothing changed', () => {
  // a mound merged before it is dressed is drawn in its old colour until the page's revision, which counts this, goes up
  const group = new THREE.Group(), own = new THREE.MeshStandardMaterial(), make = () => { const m = new THREE.Mesh(new THREE.BoxGeometry(), own); group.add(m); return m; }, land = make(), mounds = [make(), make()];
  const rises = (what: () => void) => { const before = dressing.count; what(); return dressing.count - before; };
  assert.equal(rises(() => dress([land], [], [])), 1); assert.equal(rises(() => dress([land], [], [])), 0, 'every two seconds, with nothing new');
  assert.equal(rises(() => dress([land], [], mounds)), 1, 'once for two mounds'); assert.notEqual(mounds[0].material, own); assert.equal(rises(() => dress([land], [], mounds)), 0);
  assert.equal(rises(() => undress(true)), 1, 'the value goes off'); assert.equal(mounds[1].material, own); assert.notEqual(land.material, own, 'the land keeps its dress'); assert.equal(rises(() => undress(true)), 0);
  assert.equal(rises(() => dress([land], [], mounds)), 1); assert.equal(rises(() => undress()), 1, 'the look goes off'); assert.equal(land.material, own); assert.equal(mounds[0].material, own); assert.equal(rises(() => undress()), 0);
});

void test('nothing is drawn by default, nor on phones; the shader text it edits is there', () => {
  assert.deepEqual(ground.of, []); installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'ground')!, record = resolveLook('phone', { ground: { of: ['*'] } });
  const order = lookFrames().map((x) => x.id); assert.ok(order.includes('ground')); assert.ok(order.indexOf('ground') < order.indexOf('bounce'), 'after the cover the ground has the first turn'); assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'phone'), false);
  assert.equal(patch.applies(new THREE.MeshStandardMaterial(), null, record, 'full'), false, 'only the copies the feature made');
  const lib = THREE.ShaderLib.standard, shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} } as unknown as LookShader;
  assert.notEqual(patch.patch!(shader, {} as LookPatchContext), false);
  for (const name of Object.keys(groundUniforms)) assert.ok(shader.fragmentShader.includes(name), name);
  assert.equal(patch.patch!({ vertexShader: '', fragmentShader: 'void main() {}', uniforms: {} } as unknown as LookShader, {} as LookPatchContext), false);
});

void test('on a phone tended ground, laid over the land at the very same height, is drawn a hair nearer, and nothing else of the ground changes', () => {
  // two sheets that share a material, as the world's painted grounds do
  const own = new THREE.MeshStandardMaterial(), scene = new THREE.Scene(), sheet = (name: string) => { const m = mesh(name, own); scene.add(m); return m; }, soil = sheet('lawn garden-soil'), sand = sheet('lawn regolith-5'), land = sheet('entity-terrain 0,0');
  const frame = lookFrames().find((f) => f.id === 'ground')!, world = WORLD_LOOKS['verdelis-eden-1'], record = resolveLook('phone', entryFor('phone', world)), rises = (what: () => void) => { const before = dressing.count; what(); return dressing.count - before; };
  const ctx = { scene, record, tier: 'phone', changed: true, renderer: {} } as unknown as LookFrameContext, height = soil.position.y;
  let early: (() => void) | void; assert.equal(rises(() => { early = frame.beforeLink!(ctx); }), 1, 'before the first picture');
  const worn = soil.material as THREE.MeshStandardMaterial; assert.notEqual(worn, own); assert.deepEqual([worn.polygonOffset, worn.polygonOffsetFactor, worn.polygonOffsetUnits], [true, -1, -4]);
  assert.deepEqual([sand.material, land.material, own.polygonOffset, soil.position.y], [own, own, false, height]); assert.equal(scene.children.length, 3, 'no stones, no gathered sand');
  assert.equal(lookPatches().find((p) => p.id === 'ground')!.applies(worn, soil, record, 'phone'), false, 'no sand is drawn on it');
  const undo = frame.start!(ctx) as () => void; assert.equal(rises(() => frame.frame!(ctx)), 0, 'it has it already');
  const later = sheet('lawn garden-soil'); frame.frame!(ctx); assert.equal(later.material, worn, 'laid while the page is open');
  assert.equal(rises(() => frame.frame!({ ...ctx, record: resolveLook('phone') })), 1); assert.deepEqual([soil.material, later.material], [own, own], 'a world that names none');
  frame.frame!(ctx); assert.notEqual(soil.material, own); undo(); early!(); assert.deepEqual([soil.material, later.material], [own, own], 'the look goes off');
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

void test('a rock the world has placed singly lies: its reach each way stays, it is at most two thirds as high as long, a third of it is in the ground, and no two break alike', () => {
  const g = new THREE.IcosahedronGeometry(1, 1).scale(1.2, 0.8, 0.9).rotateY(0.4).translate(0.1, 0.7, 0), reach = (of: THREE.BufferGeometry, way: number) => { const p = of.attributes.position; let far = 0; for (let i = 0; i < p.count; i++) if (p.getY(i) > 0) far = Math.max(far, p.getX(i) * Math.cos(way) + p.getZ(i) * Math.sin(way)); return far; };
  const a = boulder(g, [], 4000, 3), b = boulder(g, [], 4000, 4); g.computeBoundingBox();
  for (const now of [a, b]) { const { min, max } = now.boundingBox!, long = g.boundingBox!.max.x - g.boundingBox!.min.x; assert.ok(max.y <= g.boundingBox!.max.y && max.y > 0.38 * long && max.y < 0.68 * long, `${max.y} high, ${long} long`); assert.ok(-min.y > 0.4 * max.y, 'deep in the sand'); for (let w = 0; w < 6.28; w += 0.2) { const more = reach(now, w) - reach(g, w); assert.ok(more < 0.04 && more > -0.32, `${w.toFixed(1)}: ${(more * 100).toFixed(0)} cm; no farther out than it was, and less only where a corner broke off`); } }
  assert.notDeepEqual(Array.from(a.attributes.position.array.slice(0, 90)), Array.from(b.attributes.position.array.slice(0, 90)));
  // one that stood as high as it was long: the number decides alone
  const ball = new THREE.IcosahedronGeometry(1, 2), high = Array.from({ length: 40 }, (_, n) => (boulder(ball, [], 1500, n + 1).boundingBox!.max.y + 1) / 2); assert.ok(Math.max(...high) <= 2 / 3 && Math.max(...high) > 0.56 && Math.min(...high) > 0.38, `${Math.min(...high)} to ${Math.max(...high)} of its length`);
});
void test('a rock that comes while another is being made, and stands before it in the list, holds nothing up', () => {
  const rock = () => new THREE.Mesh(new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0)), first = rock(), later = rock(), rocks = new Boulders(); assert.equal(rocks.dress([first], [], 0), true, 'one row a time');
  let n = 0; while (rocks.dress([later, first], [], 0) && n < 5000) n++; assert.ok(n < 5000 && [first, later].every((m) => m.geometry.userData.feet), `${n}`); rocks.dispose();
});
void test('a thin plate at the foot of a rock that stands alone is left out, and the sand line goes by height above the ground', () => {
  const rock = new THREE.IcosahedronGeometry(1, 1).scale(1, 0.8, 0.9).translate(0, 0.7, 0), plate = new THREE.CylinderGeometry(0.4, 0.4, 0.18, 7).toNonIndexed().translate(0.2, 0.05, 1.6), both = new THREE.BufferGeometry();
  both.setAttribute('position', new THREE.Float32BufferAttribute([...rock.attributes.position.array, ...plate.attributes.position.array], 3)); both.computeBoundingBox(); assert.ok(both.boundingBox!.max.z > 1.9);
  const now = boulder(both, [], 4000, 3); assert.ok(now.boundingBox!.max.z < 1.0, `${now.boundingBox!.max.z}`);
  const y = now.attributes.position, kind = now.attributes.stoneKind; assert.equal(kind.itemSize, 4); for (let i = 0; i < y.count; i++) assert.ok(Math.abs(kind.getZ(i) - (y.getY(i) + 0.1)) < 0.002, 'metres above the lowest point of what stood here');
});
void test('a rock that lies singly is one round body, folded: closed, inside its outline everywhere, with creases that lie back a hand, and no two alike', () => {
  const far = (way: number) => 1.1 - 0.2 * Math.abs(Math.sin(way)); let last = '';
  for (const seed of [3, 88, 401, 717]) {
    const n = 44, g = finish(lumpWork(seed, { far, top: 0.8, ground: -0.2, deep: 0.55 }, n)), p = g.attributes.position, q = g.attributes.normal, h = g.attributes.hollow, i = g.index!, a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(); assert.equal(i.count / 3, rockTriangles(n));
    let holds = 0; for (let t = 0; t < i.count; t += 3) { a.fromBufferAttribute(p, i.getX(t)); b.fromBufferAttribute(p, i.getX(t + 1)); c.fromBufferAttribute(p, i.getX(t + 2)); holds += a.dot(b.cross(c)) / 6; } assert.ok(holds > 0.5, `its outside is outside: ${holds}`);
    let top = -1, low = 1, back = 0, folds = 0; for (let v = 0; v < p.count; v++) {
      a.fromBufferAttribute(p, v); assert.ok(Number.isFinite(a.x + a.y + a.z) && Math.abs(b.fromBufferAttribute(q, v).length() - 1) < 1e-3); const out = far(Math.atan2(a.z, a.x)) - Math.hypot(a.x, a.z); assert.ok(out >= 0, 'nobody meets what was not there');
      top = Math.max(top, a.y); low = Math.min(low, a.y); if (Math.abs(a.y) < 0.15) back = Math.max(back, out); if (h.getX(v) > 0.2) folds++;
    }
    assert.ok(top > 0.35 && top <= 0.8 && Math.abs(low + 0.55) < 1e-6, `${top} ${low}`); assert.ok(back > 0.1, `${back}`); assert.ok(folds > 20, `${folds}`);
    const now = Array.from(p.array.slice(0, 60)).join(); assert.notEqual(now, last); last = now;
  }
});
void test('two stones the world has laid side by side stay two, each where it was, and what lies at their foot is small and no more than a hand and a half off', () => {
  const two = [new THREE.IcosahedronGeometry(0.8, 1).scale(1, 0.85, 0.95).translate(0, 0.62, 0), new THREE.IcosahedronGeometry(0.38, 1).translate(0.95, 0.3, 0.35)], g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(two.flatMap((b) => Array.from(b.attributes.position.array)), 3));
  const now = boulder(g, [], 6000, 7), all = bodiesOf(now).map((b) => ({ x: b.middle.x, z: b.middle.y, long: Math.max(b.box.max.x - b.box.min.x, b.box.max.z - b.box.min.z) })).sort((a, b) => b.long - a.long);
  assert.ok(all.length > 8 && all.length < 16, `${all.length}`); assert.ok(Math.hypot(all[0].x, all[0].z) < 0.2 && all[0].long > 1.1 && all[0].long < 1.6); assert.ok(Math.hypot(all[1].x - 0.95, all[1].z - 0.35) < 0.15 && all[1].long > 0.45 && all[1].long < 0.77);
  for (const s of all.slice(2)) assert.ok(s.long < 0.5 && Math.hypot(s.x, s.z) < 1.2, `${s.long} ${Math.hypot(s.x, s.z)}`); assert.ok(now.index!.count / 3 < 9000);
});
void test('sand lies at the feet of rocks: on the ground wherever that is, never higher than a hand, and out at nothing', () => {
  const g = new THREE.IcosahedronGeometry(1, 1).scale(1.2, 0.8, 0.9).translate(0, 0.7, 0), rock = boulder(g, [], 4000, 3), feet = rock.userData.feet; assert.ok(feet.length > 0 && feet.length < 4); assert.equal(feet[0].reach.length, AROUND);
  const slope = (x: number, z: number) => 5 + 0.1 * x - 0.05 * z, sand = rockFeet([{ feet, matrix: new THREE.Matrix4().makeTranslation(40, 5, -7) }], { height: slope }, 0.4)!, p = sand.attributes.position, n = sand.attributes.normal; let most = 0;
  for (let i = 0; i < p.count; i++) { const over = p.getY(i) - slope(p.getX(i), p.getZ(i)); most = Math.max(most, over); assert.ok(over > -0.0121 && over < 0.22); if (i % 7 === 6) assert.ok(over < 0); assert.ok(n.getY(i) > 0.3, 'its upper side is the outside'); } assert.ok(most > 0.04);
  assert.equal(rockFeet([{ feet, matrix: new THREE.Matrix4() }], { height: () => null }, 0), null);
  const shade = sand.attributes.shade; let deep = 0; for (let i = 0; i < p.count; i++) { const out = i % 7; deep = Math.max(deep, shade.getW(i)); if (out === 6) assert.equal(shade.getW(i), 0, 'it runs out to nothing'); else assert.ok(shade.getW(i) >= shade.getW(i + 1) && shade.getW(i) > 0, 'less light the nearer to the rock'); if (out < 6) assert.ok(shade.getW(i) - shade.getW(i + 1) < 0.2, 'no hard edge'); } assert.ok(deep > 0.3 && deep < 0.7, `${deep}`);
  const over = sand.attributes.over; for (let i = 2; i < p.count; i += 7) { assert.ok(over.getY(i) > p.getY(i) + 0.005, 'on the sand'); const wide = Math.hypot(over.getX(i + 4) - over.getX(i), over.getZ(i + 4) - over.getZ(i)); assert.ok(wide > 0.2 && wide < 1, `${wide}`); 
    const foot = feet[Math.floor(i / 7 / AROUND)], far = (a: typeof p, k: number) => Math.hypot(a.getX(k) - 40 - foot.x, a.getZ(k) + 7 - foot.z), lies = (d: number, x: number, z: number) => { for (let r = 1; r < 5; r++) if (d <= far(p, i + r)) { const t = (d - far(p, i + r - 1)) / (far(p, i + r) - far(p, i + r - 1)); return p.getY(i + r - 1) + (p.getY(i + r) - p.getY(i + r - 1)) * t; } return slope(x, z); };
    for (let r = 0; r < 5; r++) assert.ok(over.getY(i + r) > lies(far(over, i + r), over.getX(i + r), over.getZ(i + r)), `ring ${r + 2} lies on the sand`); }
});
void test('sand meets a leaning side at the height it lies there, and leaves no trench', () => {
  const cone = new THREE.CylinderGeometry(0.4, 1.2, 1.6, 48, 8).translate(0, 0.4, 0), at = (y: number) => faceOf(cone.attributes.position.array, cone.index!.array, 0, 0, y, 0)!; // 5 cm nearer for every 10 cm up
  for (const y of CUTS) for (const r of at(y)) assert.ok(Math.abs(r - (1 - y / 2)) < 0.02, `${y}: ${r}`);
  assert.equal(faceOf(cone.attributes.position.array, cone.index!.array, 0, 0, 3, 0), null); const feet = [{ x: 0, z: 0, reach: at(0), rings: CUTS.map((y) => ({ y, reach: at(y) })) }];
  for (const sunk of [0, 0.15]) { const p = rockFeet([{ feet, matrix: new THREE.Matrix4().makeTranslation(3, -sunk, 2) }], { height: () => 0 }, 0.4)!.attributes.position; for (let i = 2; i < p.count; i += 7) { const off = Math.hypot(p.getX(i) - 3, p.getZ(i) - 2) - (1 - (p.getY(i) + sunk) / 2); assert.ok(off > 0 && off < 0.05, `${off}`); } }
});
void test('a rock is the same on every visit, whether it was drawn before it got its shape or not', () => {
  const shape = (drawn: boolean) => { const g = new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0), mesh = new THREE.Mesh(g), at = new THREE.Group(), rocks = new Boulders(); at.position.set(31, 0, -7); at.add(mesh); if (drawn) at.updateMatrixWorld(true); rocks.dress([mesh], ['#6b5c55']); const p = Array.from(mesh.geometry.attributes.position.array); assert.notEqual(mesh.geometry, g); rocks.undress(); return p; };
  assert.deepEqual(shape(false), shape(true));
});
void test('a rock whose group the page takes away leaves no sand behind, and wears its own shape again', () => {
  const scene = new THREE.Scene(), lying = new Boulders(), eye = new THREE.Vector3(), put = (x: number) => { const thing = new THREE.Group(), body = new THREE.Group(), mesh = new THREE.Mesh(new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0)); thing.position.x = x; thing.add(body.add(mesh)); scene.add(thing); return { thing, mesh, was: mesh.geometry }; };
  const look = () => { scene.updateMatrixWorld(true); const rocks: THREE.Mesh[] = []; scene.traverse((o) => { if ((o as THREE.Mesh).isMesh && o.parent !== lying.group) rocks.push(o as THREE.Mesh); }); while (lying.dress(rocks, ['#6b5c55'])); if (!lying.group.parent) scene.add(lying.group); lying.nearest(eye, true); return (lying as unknown as { placed: { matrix: THREE.Matrix4 }[] }).placed.map((p) => p.matrix.elements[12]); };
  const a = put(2), b = put(5); assert.deepEqual(look(), [2, 5]);
  scene.remove(a.thing); assert.deepEqual(look(), [5]); assert.equal(a.mesh.geometry, a.was);
  scene.add(a.thing); assert.deepEqual(look(), [2, 5]); assert.notEqual(a.mesh.geometry, a.was);
  scene.remove(b.thing); put(8); assert.deepEqual(look(), [2, 8]); lying.dispose(scene);
});
void test('where the world moves a rock, its sand is asked for anew in the same frame', () => {
  const mesh = new THREE.Mesh(new THREE.IcosahedronGeometry(1, 1).translate(0, 0.7, 0)), eye = new THREE.Vector3(0, 1.6, 0), rocks = new Boulders(), placed = () => (rocks as unknown as { placed: { matrix: THREE.Matrix4 }[] }).placed; mesh.position.x = 2; mesh.updateMatrixWorld(true);
  while (rocks.dress([mesh], ['#6b5c55'])); rocks.nearest(eye, true); const was = placed(); assert.equal(was.length, 1); rocks.nearest(eye, false); assert.equal(placed(), was, 'nothing moved: no work');
  mesh.position.x = 6; mesh.updateMatrixWorld(true); rocks.nearest(eye, false); assert.equal(placed()[0].matrix.elements[12], 6); mesh.position.x = 300; mesh.updateMatrixWorld(true); rocks.nearest(eye, false); assert.equal(placed().length, 0); rocks.dispose();
});
void test('sand at rocks is laid a few a frame, the nearest first, and what lies there stays while the ground is made anew', () => {
  const feet = [{ x: 0, z: 0, reach: Array(AROUND).fill(0.6) }], at = (x: number) => ({ feet, matrix: new THREE.Matrix4().makeTranslation(x, 0, 0) }), laid = new RockFeet(), group = new THREE.Group(), sand = new THREE.MeshStandardMaterial(); let high = 0;
  let known = false; const map = { version: 1, ready: true, height: () => known ? high : null, knows: () => known } as unknown as GroundMap, one = AROUND * 7, points = () => laid.mesh?.geometry.attributes.position.count ?? 0, many = [at(1), at(4), at(8)];
  laid.update(group, many, map, 0, sand); assert.equal(points(), 0); known = true; // the ground there was not known yet: it is asked again
  laid.update(group, many, map, 0, sand, 0); assert.equal(points(), one, 'the first is there at once'); assert.ok(laid.mesh!.geometry.boundingSphere!.center.x < 2); laid.update(group, many, map, 0, sand, 0); laid.update(group, many, map, 0, sand, 0); assert.equal(points(), 3 * one); const drawn = group.children.map((o) => (o as THREE.Mesh).geometry); assert.equal(drawn.length, 2, 'the sand and its shade'); assert.ok(drawn.every((g) => g.attributes.position.count === 3 * one)); assert.equal(drawn[1].attributes.color.itemSize, 4);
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
  assert.ok(now.attributes.position.count / 3 <= 900);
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
void test('a tooth of the crest stays up there and does not run down to the foot as a fold', () => {
  const crest = (tooth: number) => Float32Array.from({ length: 300 }, (_, x) => 5000 * (1 - tooth * (x % 14 < 7 ? 1 : 0))), of = (tooth: number) => whole(massif({ heights: crest(tooth), step: 40, rows: 90, seed: 5 }));
  const even = of(0), toothed = of(0.06), low = (s: typeof even) => { let sum = 0, n = 0; for (let row = 9; row < 40; row++) for (let x = 20; x < 280; x++) { sum += Math.abs(s.along[row * 300 + x]); n++; } return sum / n; };
  assert.ok(Math.abs(toothed.crest[101] - toothed.crest[108]) > 60, 'the teeth are there'); assert.ok(low(toothed) < 1.15 * low(even), `below, the side is no more folded than without them: ${low(toothed)} against ${low(even)}`);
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

test('grounds painted one over the other are drawn into the map in the order the picture draws them', async () => {
  const seen: number[][] = [], renderer = { autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, info: { autoReset: true }, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, setRenderTarget() {}, render(s: THREE.Scene) { const l = (s.children as THREE.Mesh[]).filter((m) => m.geometry.name); if (l.length) seen.push(l.map((m) => m.renderOrder)); }, readRenderTargetPixelsAsync: () => Promise.resolve() } as unknown as THREE.WebGLRenderer;
  const ground = (order: number) => { const g = new THREE.PlaneGeometry(40, 40).rotateX(-Math.PI / 2); g.name = 'ground'; const mesh = new THREE.Mesh(g, new THREE.MeshStandardMaterial()); mesh.renderOrder = order; mesh.updateMatrixWorld(true); return { mesh, tended: false }; };
  const map = new GroundMap(); map.start(renderer, { x: 0, z: 0, size: 256, base: 0 }, [0.02, 0.004, 0, 10, 0.01].map(ground), [], { contact: 0.3, gather: 1.25, growth: 0.95, border: 1, wind: 0 }, new THREE.Texture());
  for (let i = 0; i < 300 && map.busy; i++) { map.step(); await Promise.resolve(); } assert.ok(!map.busy); assert.deepEqual(seen[0], [0, 0, 0.004, 0.01, 0.02]); map.dispose();
});

test('a picture from above that lacked a program is drawn again before the next begins, and the map changes only when all are whole', async () => {
  const run = async (fails: number) => {
    const drawn: unknown[] = []; let to: unknown = null, turn = 0;
    const renderer = { autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, info: { autoReset: true }, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, setRenderTarget(t: unknown) { if (t) to = t; }, render() { drawn.push(to); }, readRenderTargetPixelsAsync: () => Promise.resolve() } as unknown as THREE.WebGLRenderer;
    const map = new GroundMap(), whole = (draw: () => void) => { draw(); return turn++ % (fails + 1) === fails; }; map.start(renderer, { x: 0, z: 0, size: 256, base: 0 }, [], [], { contact: 0.3, gather: 1.25, growth: 0.95, border: 1, wind: 0 }, new THREE.Texture());
    for (let i = 0; i < 900 && map.busy; i++) { assert.equal(map.version, 0); map.step(Infinity, whole); await Promise.resolve(); } assert.equal(map.version, 1); map.dispose();
    const names = new Map<unknown, number>(); return drawn.map((t) => { if (!names.has(t)) names.set(t, names.size); return names.get(t); });
  };
  const once = await run(0), again = await run(2); assert.ok(once.length > 8); assert.deepEqual(again, once.flatMap((t) => [t, t, t]), 'each three times, in the same order');
});

/** A renderer that only counts what is drawn into a target. */
const counting = () => {
  const seen = { drawn: 0 }; let to: unknown = null;
  const renderer = { capabilities: { getMaxAnisotropy: () => 1 }, extensions: { has: () => true }, autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, info: { autoReset: true }, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {}, setRenderTarget(t: unknown) { to = t; }, render() { if (to) seen.drawn++; } } as unknown as THREE.WebGLRenderer;
  return { seen, renderer };
};
void test('after a cut the pictures from above are made in one step, up to one that lacks a program; what was being made is given up, the wide one with it', () => {
  const { seen, renderer } = counting(), map = new GroundMap(), scales = { contact: 0.3, gather: 1.25, growth: 0.95, border: 1, wind: 0 }, begin = (x: number, atOnce: boolean) => map.start(renderer, { x, z: 0, size: 256, base: 0 }, [], [], scales, new THREE.Texture(), undefined, undefined, atOnce);
  begin(0, false); let steps = 0; for (; steps < 99 && map.drawing; steps++) map.step(); assert.ok(steps > 8, `${steps}`); assert.equal(map.version, 1); const all = seen.drawn;
  begin(2000, true); map.step(); assert.deepEqual([map.drawing, map.version, map.region?.x, map.farAt.x, seen.drawn], [false, 2, 2000, 2000, all * 2], 'all of them, once each');
  begin(2064, false); map.step(); assert.deepEqual([map.version, map.drawing], [2, true], 'one who walks on gets them a piece a frame'); const before = seen.drawn;
  begin(2300, true); map.step(); assert.deepEqual([map.version, map.region?.x, map.farAt.x, seen.drawn], [3, 2300, 2300, before + all]);
  begin(5000, true); let turn = 0; map.step(Infinity, (draw) => { draw(); return ++turn !== 3; }); assert.deepEqual([turn, map.drawing, map.version], [3, true, 3], 'the driver has not got a program: not asked again in the same frame');
  map.step(); assert.deepEqual([map.version, map.region?.x], [4, 5000]); map.dispose();
});
void test('the ground is there in the first picture after a cut from far away, and where a fast flight ends; one who walks gets the next square a piece a frame', () => {
  const frame = lookFrames().find((f) => f.id === 'ground')!, { seen, renderer } = counting(), scene = new THREE.Scene(), land = new THREE.Mesh(new THREE.PlaneGeometry(4000, 4000).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ name: 'land' })); land.name = 'land'; scene.add(land); scene.updateMatrixWorld(true);
  const record = resolveLook('full', { ground: { of: ['land'], own: 1 } }), camera = new THREE.PerspectiveCamera(), sun = new THREE.DirectionalLight(); sun.position.set(0, 10, 0); let changed = true;
  const draw = () => { camera.updateMatrixWorld(true); frame.frame!({ renderer, scene, camera, record, tier: 'full', changed, light: { sun, hemi: new THREE.HemisphereLight() }, target: new THREE.Vector3(), shot: false, whole: (work: () => void) => { work(); return true; } } as unknown as LookFrameContext); changed = false; };
  const shown = () => groundUniforms.uGroundRegion.value.x, over = () => Math.abs(shown() - camera.position.x) <= 72; camera.position.set(0, 1.7, 0); let n = 0; for (; n < 60 && !groundUniforms.uGroundColour.value; n++) draw(); assert.ok(n > 8 && n < 60, `${n}`); assert.ok(over());
  camera.position.x = 1500; draw(); assert.ok(over(), `the first picture after it: ${shown()}`);
  camera.position.x = 0; draw(); assert.ok(over(), 'and back at once, while the page is still at its notes');
  // a flight so fast that each frame comes far: all at once in its first two frames and where it ends
  for (let i = 0; i < 60; i++) draw(); let whole = 0; for (let i = 0; i < 12; i++) { camera.position.x += 100; const n = seen.drawn; draw(); if (seen.drawn - n > 8) whole++; } assert.equal(whole, 2); draw(); assert.ok(over(), `where it ended: ${shown()}`);
  camera.position.x = 0; draw(); assert.ok(over());
  // a cut to where they are shown leaves nothing behind for the walk after it
  for (let i = 0; i < 400; i++) { draw(); } camera.position.x = -40; draw(); camera.position.x = 30; draw(); const was = shown();
  let late = 0; for (; camera.position.x < 90; camera.position.x += 0.5) { const at = shown(); draw(); if (shown() !== at) late = camera.position.x; }
  assert.ok(late > 60 && shown() !== was, `on foot some frames after the 56 m: ${late}`);
  const undo = frame.start!({ scene } as unknown as LookFrameContext); if (undo) undo(); assert.equal(groundUniforms.uGroundColour.value, null);
});

void test('the ground waits for the rocks placed singly, also when the camera is put elsewhere meanwhile; sand lies at them then, and with the end of the look they are as they were', () => {
  const frame = lookFrames().find((f) => f.id === 'ground')!, { renderer } = counting(), scene = new THREE.Scene(), land = new THREE.Mesh(new THREE.PlaneGeometry(4000, 4000).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ name: 'land' })); land.name = 'land'; scene.add(land);
  const rocks = [0, 1, 2].map((k) => { const m = new THREE.Mesh(new THREE.IcosahedronGeometry(1 + k / 10, 1).translate(0, 0.7, 0), new THREE.MeshStandardMaterial()); m.name = 'garden-boulder-1'; m.position.set(1500 + 4 * k, 0, 0); scene.add(m); return { m, was: m.geometry }; }); scene.updateMatrixWorld(true);
  const record = resolveLook('full', { ground: { of: ['land'], own: 1, boulders: ['garden-boulder-*'] } }), camera = new THREE.PerspectiveCamera(), sun = new THREE.DirectionalLight(); sun.position.set(0, 10, 0); let changed = true;
  const draw = () => { camera.updateMatrixWorld(true); frame.frame!({ renderer, scene, camera, record, tier: 'full', changed, light: { sun, hemi: new THREE.HemisphereLight() }, target: new THREE.Vector3(), shot: false, whole: (work: () => void) => { work(); return true; } } as unknown as LookFrameContext); changed = false; };
  camera.position.set(0, 1.7, 0); draw(); camera.position.x = 1500; let n = 0; const there = () => !!groundUniforms.uGroundColour.value && Math.abs(groundUniforms.uGroundRegion.value.x - 1500) <= 72; for (; n < 200 && !there(); n++) draw();
  assert.ok(n < 200, `${n}`); assert.ok(rocks.every(({ m, was }) => m.geometry !== was && m.geometry.userData.feet), 'no picture from above before all of them are made');
  const lies = () => scene.getObjectByName('look ground at rocks'); for (n = 0; n < 200 && !lies(); n++) draw(); assert.ok(lies(), 'sand lies at them');
  const undo = frame.start!({ scene } as unknown as LookFrameContext); if (undo) undo(); assert.ok(rocks.every(({ m, was }) => m.geometry === was)); assert.equal(lies(), undefined);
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

test('the classes of stones share one program, and their shades one: how far they reach is a value', () => {
  for (const [make, lib] of [[stoneMaterial, THREE.ShaderLib.standard], [shadeMaterial, THREE.ShaderLib.shadow]] as const) {
    const all = CLASSES.map(({ reach }) => { const m = make(reach), shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: {} as Record<string, THREE.IUniform> }; m.onBeforeCompile(shader as never, null as never); return { text: shader.vertexShader + shader.fragmentShader, key: m.customProgramCacheKey(), reach, value: (shader.uniforms.uStoneReach.value as THREE.Vector2).toArray() }; });
    assert.equal(new Set(all.map((x) => x.text)).size, 1); assert.equal(new Set(all.map((x) => x.key)).size, 1); assert.ok(all[0].text.includes('smoothstep( uStoneReach.x, uStoneReach.y'));
    for (const { reach, value } of all) assert.deepEqual(value, [+(reach * 0.72).toFixed(2), +reach.toFixed(2)]);
  }
  const eye = { value: new THREE.Vector4() }, keys = [stoneMaterial(CLASSES[0].reach), stoneMaterial(0), stoneMaterial(0, { eye, fine: true }), stoneMaterial(0, { eye, fine: false }), boulderMaterial()].map((m) => m.customProgramCacheKey()); assert.equal(new Set(keys).size, 5);
});

test('a rock looks the same on every visit, whatever became of the others of its drawing; it is pale and warm, and no wider than it was', () => {
  const drawn = (size: number) => new THREE.DodecahedronGeometry(size, 1), g = drawn(1), lie = (x: number, of = g) => { const m = new THREE.Mesh(of, new THREE.MeshStandardMaterial()); m.position.set(x, 0.4, 0); return m; };
  const visit = (rocks: THREE.Mesh[]) => { const s = new Boulders(); for (const n of rocks.keys()) while (s.dress(rocks.slice(0, n + 1), ['#6b5c55'])); return rocks.at(-1)!.geometry; }, at = (of: THREE.BufferGeometry) => [...of.attributes.position.array];
  const first = visit([lie(3), lie(20), lie(40)]), p = first.attributes.position, c = first.attributes.color;
  for (const others of [[lie(20)], [lie(4), lie(20)], [lie(20), lie(3)], []]) assert.deepEqual(at(visit([...others, lie(40)])), at(first));
  assert.notDeepEqual(at(visit([lie(40, drawn(1.1))])), at(first), 'another drawing is another rock');
  for (let i = 0; i < c.count; i++) assert.ok(c.getX(i) > 0.45 && c.getX(i) > 1.25 * c.getY(i) && c.getY(i) > 1.4 * c.getZ(i), 'pale clay, though the stones of the ground are grey');
  for (let i = 0; i < p.count; i++) if (p.getY(i) > -0.7) assert.ok(Math.hypot(p.getX(i), p.getZ(i)) < 1, 'above the crumbs it stays inside its outline');
});

test('no comment in the shaders of stones hides what stands behind it on its line', () => {
  for (const m of [stoneMaterial(CLASSES[0].reach), stoneMaterial(0), boulderMaterial()]) {
    const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} }; m.onBeforeCompile(shader as never, null as never);
    for (const line of (shader.vertexShader + shader.fragmentShader).split('\n')) { const at = line.indexOf('//'); if (at >= 0) assert.doesNotMatch(line.slice(at), /;\s*$|\b(float|int|vec[234]|mat3) \w+ =/, line); }
  }
});

/** What GroundDetail draws, one after another, on a card that can draw to 32-bit numbers or not. */
function tilesDrawn(exact: boolean) {
  const seen: { text: string; layer: number; to: THREE.RenderTarget; into: number; once: boolean }[] = []; let to: THREE.RenderTarget | null = null, into = 0;
  const renderer = { extensions: { has: (name: string) => name !== 'EXT_color_buffer_float' || exact }, shadowMap: {}, info: {}, autoClear: true, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearColor: (c: THREE.Color) => c, getClearAlpha: () => 1, setClearColor() {},
    setRenderTarget: (t: THREE.RenderTarget | null, layer = 0) => { to = t; into = layer; },
    render: (scene: THREE.Scene) => { const m = (scene.children[0] as THREE.Mesh).material as THREE.ShaderMaterial; seen.push({ text: m.fragmentShader, layer: m.uniforms.uLayer.value as number, to: to!, into, once: 'AT_ONCE' in m.defines }); } } as unknown as THREE.WebGLRenderer;
  const tiles = new GroundDetail(16, 1); assert.equal(tiles.draw(renderer), true); const { length } = seen; assert.equal(tiles.draw(renderer), true); assert.equal(seen.length, length, 'once'); return { seen, tiles };
}
void test('the tiles of the ground: heights once, then the slope from them, layer by layer; a card without 32-bit targets takes the way in one program', () => {
  const { seen, tiles } = tilesDrawn(true), slopes = seen[1].text, relief = seen[0].text; assert.equal(seen.length, 11);
  for (let i = 0; i < LAYER.soft; i++) { const [a, b] = seen.slice(2 * i, 2 * i + 2); assert.deepEqual([a.text === relief, a.layer, b.text === slopes, b.layer, b.into], [true, i, true, i, i]); assert.ok(a.to !== tiles.target && (a.to.texture.type === THREE.FloatType) && b.to === tiles.target); }
  assert.deepEqual([seen[10].text === relief, seen[10].layer, seen[10].into, seen[10].to === tiles.target], [true, LAYER.soft, LAYER.soft, true]);
  const main = relief.slice(relief.indexOf('#else')); assert.equal(main.split('relief( at').length - 1, 1, 'a driver works each relief out once'); assert.ok(!slopes.includes('fbm(') && slopes.includes('& ( textureSize( uRelief, 0 ) - 1 )'), 'and the tile closes at its edge');
  assert.ok(!/\( p % n/.test(relief) && relief.includes('( p + 8 * n ) % n'), 'no % of a number below zero: GLSL leaves open what that is');
  const old = tilesDrawn(false); assert.deepEqual(old.seen.map((d) => [d.layer, d.into, d.once, d.to === old.tiles.target]), [0, 1, 2, 3, 4, 5].map((i) => [i, i, true, true]));
});
