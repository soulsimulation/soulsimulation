// What things give off, as it is written for the card (fx/given-off.ts): which thing, how much, where, for how long.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GivenOffLayer, MOST, ROUND, lifeOf, mostOf, pointsOf, secondsOf, type GivesOffDef } from './given-off.ts';
import { GivenOffBelow } from './given-off-below.ts';
import { kindDef } from '../v2-engine/creator-kinds.ts';

const ROW = 8 * 4;
const said = (gives_off: unknown, state: unknown = {}, looks: object = { shape: { shapes: [{ kind: 'box', at: [0, 100, 0], size: [200, 200, 200], color: '#888888' }] } }) =>
  kindDef('mine:thing@0123456789ab', new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'thing', geometry: { bounds_mm: [200, 200, 200] }, state, looks: { ...looks, gives_off } })))!;
const steam = { like: 'steam', from: [180, 240, 0] };
function world(now: { us: number | null } = { us: 0 }, extra: { phone?: boolean; still?: boolean } = {}) {
  const layer = new GivenOffLayer({ clock: () => now.us, phone: () => !!extra.phone, still: () => !!extra.still }), scene = new THREE.Scene(); scene.add(layer.points);
  const thing = (p: [number, number, number] = [0, 0, 0], yaw = 0) => { const o = new THREE.Object3D(); o.position.set(...p); o.rotation.y = yaw; scene.add(o); return o; };
  const row = (i: number) => Array.from(layer.data.subarray(i * ROW, (i + 1) * ROW)).map((x) => Math.round(x * 1000) / 1000);
  return { layer, thing, row, now };
}

test('it leaves the thing at the spot said, wherever that stands and however it is turned', () => {
  const w = world(), o = w.thing([10, 2, 5], Math.PI / 2), { def } = said([steam]);
  w.layer.put('a', def as GivesOffDef, {}, () => o); w.layer.step();
  assert.deepEqual(w.row(0).slice(0, 4), [10, 2.24, 4.82, 1]); assert.equal(w.layer.points.visible, true);
  o.position.x = 20; w.layer.step(); assert.equal(w.row(0)[0], 20, 'it goes with a thing that moves');
  o.visible = false; w.layer.step(); assert.equal(w.layer.points.visible, false, 'a hidden thing gives nothing off');
});
test('how much follows the state, for a thing of shapes and for one with a model of its own', () => {
  const heat = { heat: { n: 1, type: 'int', min: 0, max: 100000, default: 20000 } }, row = { ...steam, field: 'heat', range: [80000, 100000], to: [0, 1000] };
  for (const looks of [undefined, { model: `upload:1220${'a'.repeat(64)}` }]) {
    const k = said([row], heat, looks), w = world(), o = w.thing();
    assert.ok((k.def as GivesOffDef).gives_off, 'its record says so'); assert.ok(k.fields?.heat, 'and the page keeps the field for it');
    for (const [v, amount] of [[undefined, 0], [90000, 0.5], [100000, 1], [20000, 0]] as const) {
      w.layer.put('a', k.def as GivesOffDef, v === undefined ? undefined : { heat: v }, () => o); w.layer.step();
      assert.equal(w.row(0)[3], amount); assert.equal(w.layer.points.visible, amount > 0);
    }
  }
});
test('a part of 1000 the page keeps as a share is read as its record has it', () => {
  const k = said([{ ...steam, field: 'full', range: [0, 1000], to: [0, 1000] }], { full: { n: 1, type: 'int', min: 0, max: 1000, unit: 'permille', default: 0 } }), w = world(), o = w.thing();
  w.layer.put('a', k.def as GivesOffDef, { full: 0.25 }, () => o); w.layer.step(); assert.equal(w.row(0)[3], 0.25);
});
test('a kettle that heats by itself steams once it is hot, with nothing told', () => {
  const k = said([{ ...steam, field: 'heat', range: [80, 100], to: [0, 1000] }], { heat: { n: 1, type: 'timed', min: 0, max: 100, default: 0 } }), now = { us: 0 as number | null }, w = world(now), o = w.thing();
  w.layer.put('a', k.def as GivesOffDef, { heat: { value: 0, per_s: 1, set_us: 0 } }, () => o);
  const at = (s: number) => { now.us = s * 1e6; w.layer.step(); return w.row(0)[3]; };
  assert.deepEqual([at(10), at(90), at(300), at(90)], [0, 0.5, 1, 0.5], 'and a look back shows it as it was');
});
test('nothing is drawn while the page does not know the world\'s time', () => {
  const now = { us: null as number | null }, w = world(now), o = w.thing();
  w.layer.put('a', said([steam]).def as GivesOffDef, {}, () => o); w.layer.step(); assert.equal(w.layer.points.visible, false);
  now.us = 5e6; w.layer.step(); assert.equal(w.layer.points.visible, true); assert.equal(w.layer.points.material.uniforms.uSecs.value, 5);
});
test('with less motion asked for it stands still', () => {
  const w = world({ us: 7e6 }, { still: true }), o = w.thing();
  w.layer.put('a', said([steam]).def as GivesOffDef, {}, () => o); w.layer.step(); assert.equal(w.layer.points.material.uniforms.uSecs.value, 0);
});
test('a world\'s hour comes round without a jump', () => {
  assert.equal(secondsOf(BigInt(ROUND * 1e6) * 500_000n + 1_500_000n), 1.5); assert.equal(secondsOf(3_600_250_000), 0.25);
  for (const like of ['steam', 'smoke', 'sparks', 'drops'] as const) for (const lasts_ms of [100, 1700, 2400, 7777]) {
    const lives = ROUND / lifeOf({ like, lasts_ms, falls: false, out_mm_s: [0, 0, 0] }, 0); assert.ok(Math.abs(lives - Math.round(lives)) < 1e-6);
  }
});
test('what drips is looked under once, again when it moves or something comes under it, and never by what is over it', () => {
  const things = new THREE.Group(), mat = () => new THREE.MeshStandardMaterial(), box = (w: number, h: number, d: number, at: [number, number, number], of = mat()) => { const b = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), of); b.position.set(...at); things.add(b); b.updateMatrixWorld(true); return b; };
  box(2, 0.1, 2, [3, 7, 0]); box(1, 1, 1, [3, 3, 0], new THREE.MeshStandardMaterial({ transparent: true, depthWrite: false })); box(1, 1, 4, [2.6, 0.5, 0]);   // a roof over it, glass, a table
  const o = new THREE.Object3D(); o.position.set(3, 4, 0); const asked: number[] = [], stirred = { n: 0, at: [] as [number, number, number][] };
  const layer = new GivenOffLayer({ clock: () => 5e6, things: (x) => { asked.push(x); return [things]; }, stirred: () => stirred, floor: () => -1 }); things.add(layer.points);
  const rain = { like: 'drops', from: [0, 2000, 0], over: [2000, 1000] }, row = (i: number) => Array.from(layer.data.subarray(i * ROW, (i + 1) * ROW)).map((x) => Math.round(x * 100) / 100), pictures = (n: number) => { for (let i = 0; i < n; i++) layer.step(); };
  layer.put('cloud', said([steam, rain]).def as GivesOffDef, {}, () => o); layer.step(); assert.equal(row(1)[23], 4, 'not looked at yet: down to its own foot');
  assert.deepEqual([row(0)[3], row(1)[3]], [1, 0], 'and no drop is seen before that, so no picture shows one fall through a roof');
  pictures(400); assert.deepEqual([asked.length, row(1)[3]], [1, 1], 'then it drips, and it is not looked at again'); assert.equal(row(1)[23], -1, 'down to the open ground'); assert.equal(row(0)[28], 0, 'steam is not looked under');
  // what the card reads at (x, z)
  const under = (i: number, x: number, z: number) => { const [t, half, cx, cz] = row(i).slice(28, 32), px = Math.floor(((x - cx) / (2 * half) + 0.5) * 16), pz = Math.floor(((z - cz) / (2 * half) + 0.5) * 16), v = layer.points.material.uniforms.uBelow.value.image.data[(Math.floor((t - 1) / 8) * 16 + pz) * 128 + ((t - 1) % 8) * 16 + px]; return Math.round(v * 100) / 100; };
  assert.deepEqual([under(1, 2.6, 0.2), under(1, 3.6, 0.2)], [5, -1], 'on the table 5 m below, and past it');
  o.position.x = 3.08; pictures(400); assert.equal(asked.length, 1, 'less than 10 cm is the same place'); o.position.x = 9; pictures(400); assert.deepEqual(asked, [3, 9]); assert.deepEqual([row(1)[30], under(1, 9, 0)], [9, -1]);
  stirred.at[stirred.n++] = [40, 0, 2]; pictures(400); assert.equal(asked.length, 2, 'something came to rest far off'); box(3, 0.2, 3, [9, 2.9, 0]); stirred.at[stirred.n++] = [9, 0, 2.2]; pictures(400); assert.deepEqual([asked.length, under(1, 9, 0)], [3, 3], 'a roof put up under it');
  // another comes that is laid before it: what was looked under stays, and it goes on dripping
  layer.put('attic', said([rain]).def as GivesOffDef, {}, () => o); layer.step(); assert.deepEqual([row(0)[3], row(2)[3], row(2)[28]], [0, 1, 1]); pictures(400); assert.deepEqual([row(0)[3], row(0)[28], asked.length], [1, 2, 4]);
  layer.dispose();
});
test('while it is looked the old depths stay; one picture does no more than its share; copies drawn as one count each', () => {
  const below = new GivenOffBelow(), many = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial(), 3), m = new THREE.Matrix4(); [0, 30, 60].forEach((x, i) => many.setMatrixAt(i, m.makeTranslation(x, 1, 0)));
  many.computeBoundingSphere(); many.updateMatrixWorld(true); const data = below.texture.image.data as Float32Array, spot = { tile: 0, x: 0, y: 5, z: 0, half: 0.4, a: [0, 0], b: [0, 0], aside: 0.4 } as const;
  below.begin(spot, [many]); let pictures = 1; while (!below.run(0)) { pictures++; assert.equal(data[5 * 128 + 5], -1); } assert.ok(pictures > 1, String(pictures)); assert.ok(Math.abs(data[5 * 128 + 5] - 3.5) < 1e-4); assert.equal(below.last.things, 1);
  // a large model packed small (whole numbers), turned over by a mirror, is gone through in shares as well, and seen from above alone
  const knot = new THREE.SphereGeometry(1, 200, 100), at = knot.attributes.position, small = new Int16Array(at.count * 3); for (let i = 0; i < small.length; i++) small[i] = Math.round(at.array[i] * 32767);
  knot.setAttribute('position', new THREE.BufferAttribute(small, 3, true)); const ball = new THREE.Mesh(knot, new THREE.MeshStandardMaterial()); ball.scale.x = -1; ball.updateMatrixWorld(true);
  below.begin(spot, [ball]); pictures = 1; while (!below.run(0)) pictures++; assert.ok(pictures >= knot.index!.count / 3 / 256, String(pictures)); assert.ok(Math.abs(data[8 * 128 + 8] - 4) < 0.01, String(data[8 * 128 + 8]));
  const inside = { ...spot, y: 0 }; below.begin(inside, [ball]); while (!below.run()); assert.equal(data[8 * 128 + 8], -1, 'from within it, its far side is seen from behind: no ground');
  // a long eave along a slant: only the cells the drops come over are kept
  below.begin({ ...spot, half: 3, a: [2.5, 2.5], aside: 0.2 }, [many]); while (!below.run()); assert.equal(data[0], -1, 'far off the line nothing is kept'); assert.ok(Math.abs(data[8 * 128 + 8] - 3.5) < 1e-4); assert.equal(below.run(), false);
  below.dispose();
});
test('a drop is seen until it is on the ground', () => {
  const life = (high: number) => lifeOf({ like: 'drops', lasts_ms: 500, falls: true, out_mm_s: [0, 0, 0] }, high);
  assert.ok(life(4.9) > 1 && life(4.9) < 1.3, String(life(4.9))); assert.ok(life(0) < 0.6);
});
test('it moves with the part it is on', () => {
  const w = world(), o = w.thing([1, 0, 0]), built = new THREE.Group(), lid = new THREE.Group(); lid.userData.role = 'lid'; lid.position.y = 1; built.add(lid);
  o.add(built); w.layer.put('a', said([{ like: 'steam', from: [0, 1200, 0], part: 'lid' }]).def as GivesOffDef, {}, () => o, built); w.layer.step();
  assert.deepEqual(w.row(0).slice(0, 3), [1, 1.2, 0]);
  lid.position.y = 2; w.layer.step(); assert.deepEqual(w.row(0).slice(0, 3), [1, 2.2, 0]);
});
test('many share one draw and one number of points, fewer on a phone; one that goes frees its own', () => {
  const all = (n: number, phone = false) => { const w = world({ us: 0 }, { phone }); for (let i = 0; i < n; i++) { const o = w.thing([i, 0, 0]); w.layer.put(`t${i}`, said([steam, { like: 'smoke', from: [0, 0, 0] }]).def as GivesOffDef, {}, () => o); } w.layer.step(); return w.layer; };
  assert.equal(all(20).counts.points, 20 * (90 + 36)); assert.ok(all(50, true).counts.points <= MOST.phonePoints); assert.equal(all(3, true).counts.points, 3 * 63, 'a phone draws half of each');
  const l = all(3); l.drop('t1'); l.step(); assert.equal(l.counts.points, 2 * 126); l.clear(); l.step(); assert.equal(l.points.visible, false);
  const many = all(400); assert.equal(many.counts.rows, 800); assert.ok(many.counts.points > MOST.points * 0.95 && many.counts.points <= MOST.points, 'each has fewer, none has nothing');
  assert.equal(many.data[799 * ROW + 3], 1, 'the last row is told to the card too');
  assert.deepEqual(pointsOf([{ like: 'steam', over: [0, 0] }, { like: 'steam', over: [2000, 2000] }], 1e6), [90, 200]);
});
test('one thing\'s thick smoke can\'t paint the picture over and over, and takes nothing from the others', () => {
  const eye = new THREE.PerspectiveCamera(50, 16 / 9, 0.1, 1000); eye.position.set(0, 3, 20); eye.updateMatrixWorld(); eye.updateProjectionMatrix();
  const smoke = (size_mm?: number) => ({ like: 'smoke', from: [0, 200, 0], ...(size_mm ? { size_mm } : {}) });
  const of = (n: number, rows: object[], phone = false) => { const w = world({ us: 0 }, { phone }); for (let i = 0; i < n; i++) { const o = w.thing([(i % 10) - 5, 0, -Math.floor(i / 10)]); w.layer.put(`t${i}`, said(rows).def as GivesOffDef, {}, () => o); } w.layer.step(); return w.layer; };
  const most = (l: GivenOffLayer) => l.points.material.uniforms.uMost.value as number;
  const fifty = of(50, [smoke()]), usual = fifty.fit(eye, 1920, 1080); assert.ok(usual > 0.5 && usual < 10, `fifty chimneys paint ${usual} screens`); assert.equal(most(fifty), 1e30, 'and show all their puffs');
  const heavy = of(60, Array(8).fill(smoke(5000))), all = heavy.fit(eye, 1920, 1080); assert.ok(all <= MOST.screens + 1e-6 && all > MOST.screens * 0.9, String(all));
  assert.ok(of(60, Array(8).fill(smoke(5000)), true).fit(eye, 1170, 2532) <= MOST.phoneScreens + 1e-6);
  // a chimney beside three of them: what it paints is less than a row may, so it shows all of it
  const three = of(3, Array(8).fill(smoke(5000))); assert.ok(Math.abs(three.fit(eye, 1920, 1080) - MOST.screens) < 1e-6);
  const one = of(1, [smoke()]), its = one.fit(eye, 1920, 1080) * 1920 * 1080; assert.ok(its < most(three), `${its} of ${most(three)}`);
  assert.deepEqual([mostOf([1, 1, 1], 5), mostOf([1, 1, 100], 5), mostOf([10, 10], 5), mostOf([], 5), mostOf([0, 9], 5)], [Infinity, 3, 2.5, Infinity, 5]);
});
test('thousands of rows fit the smallest phone\'s textures', () => {
  const w = world(), o = w.thing(), def = said(Array(8).fill(steam)).def as GivesOffDef; for (let i = 0; i < 700; i++) w.layer.put(`t${i}`, def, {}, () => o); w.layer.step();
  const { width, height } = w.layer.points.material.uniforms.uSources.value.image; assert.ok(width <= 4096 && height <= 4096, `${width} x ${height}`); assert.equal(w.row(5599)[3], 1);
});
test('a part of a model that comes later is found then', () => {
  const w = world(), o = w.thing(), built = new THREE.Group(), lid = new THREE.Group(); o.add(built); lid.userData.role = 'lid';
  w.layer.put('a', said([{ like: 'steam', from: [0, 1200, 0], part: 'lid' }]).def as GivesOffDef, {}, () => o, built); w.layer.step(); assert.equal(w.row(0)[1], 1.2);
  built.add(lid); for (let i = 0; i < 40; i++) w.layer.step(); lid.position.y = 1; w.layer.step(); assert.equal(w.row(0)[1], 2.2);
});
test('it hides nothing from the camera, the pointer, the shadows or the rain', () => {
  const p = world().layer.points; assert.equal(p.userData.cameraTransparent, true); assert.equal(p.castShadow, false); assert.equal(p.material.depthWrite, false);
  const hits: THREE.Intersection[] = []; p.raycast(new THREE.Raycaster(), hits); assert.equal(hits.length, 0);
});
test('a row that is wrong leaves the thing and its other rows as they are', () => {
  const k = said([{ like: 'fog', from: [0, 0, 0] }, steam]); assert.equal((k.def as GivesOffDef).gives_off!.rows.length, 1);
  assert.equal((said('steam').def as GivesOffDef).gives_off, undefined);
  assert.notEqual(said([steam]).def.hash, said([{ ...steam, color: '#ff0000' }]).def.hash, 'a changed row is a new picture');
});
