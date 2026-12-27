// What things give off, as it is written for the card (fx/given-off.ts): which thing, how much, where, for how long.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GivenOffLayer, MOST, ROUND, lifeOf, pointsOf, secondsOf, type GivesOffDef } from './given-off.ts';
import { kindDef } from '../v2-engine/creator-kinds.ts';

const ROW = 7 * 4;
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
test('it hides nothing from the camera, the pointer, the shadows or the rain', () => {
  const p = world().layer.points; assert.equal(p.userData.cameraTransparent, true); assert.equal(p.castShadow, false); assert.equal(p.material.depthWrite, false);
  const hits: THREE.Intersection[] = []; p.raycast(new THREE.Raycaster(), hits); assert.equal(hits.length, 0);
});
test('a row that is wrong leaves the thing and its other rows as they are', () => {
  const k = said([{ like: 'fog', from: [0, 0, 0] }, steam]); assert.equal((k.def as GivesOffDef).gives_off!.rows.length, 1);
  assert.equal((said('steam').def as GivesOffDef).gives_off, undefined);
  assert.notEqual(said([steam]).def.hash, said([{ ...steam, color: '#ff0000' }]).def.hash, 'a changed row is a new picture');
});
