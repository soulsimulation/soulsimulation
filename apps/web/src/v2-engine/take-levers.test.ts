// #11068: whoever drives a thing by two levers (a boat's oars) has a hand on each while it goes, from the stream to the drawn
// parts; a second thing with two hand levers, which is no boat, by the same rule.
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { leverHands, swungLevers } from '../../../../mars/viewer/app/engine-view/levers.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../../tools/entry/look.mjs';
import { buildKit, parseKitArgs } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { roll } from '../gen-mesh/rolling.ts';
import { mergeStatic } from '../gen-mesh/static-merge.ts';
import { keptApart, setOnPivots, type ModelPart } from '../gen-mesh/model-parts.ts';
import { hangRoles } from '../gen-mesh/hanging.ts';
import { hangers } from '../../../../mars/viewer/app/engine-view/hanging.ts';
import { kindDef } from './creator-kinds.ts';
import transport from '../../../../packages/world-compiler/src/core-kit/transport.json' with { type: 'json' };
import { V2Bridge, type CourseAt } from './bridge.ts';
import { coursePlaces, goesAt } from './course-samples.ts';
import { steeringHands } from '../../../../mars/viewer/app/engine-view/recorded-games.ts';
import { bodySlotsOf, defaultLookOf, entityWithLook } from './take-bodies.ts';
import { DT, TICK_US } from './takes.ts';

(globalThis as { location?: unknown }).location ??= { pathname: '/', search: '', href: 'http://souls.test/', origin: 'http://souls.test' };
const { instantiate } = await import('../gen-mesh/gltf-assets.ts');
const Q = 2 ** 30, T0 = 1_000_000_000_000, E = entityWithLook('v2_b_7', defaultLookOf('b.7')), OUT = T0 + 2_000_000, STOP = T0 + 7_000_000;
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], at: null };
const boat = JSON.parse(readFileSync(new URL('../../../../content/kinds/vehicles/rowing_boat.json', import.meta.url), 'utf8'));
// two upright bars pumped to and fro on a small car: no boat, no oar, another place to drive from
const bar = (s: number) => ({ kind: 'cyl', at: [120 * s, 1000, 150], r: 20, h: 300, segments: 5, tint: 'bar', roll: 90000, role: 'lever', pivot: [300 * s, 700, 300] });
const car = { ...boat, kind: 'eden:pump_car', slots: { deck: { ...boat.slots.oars, at_mm: [0, 390, -200], yaw_mdeg: 0 } }, vehicle: { ...boat.vehicle, drive: 'deck' },
  points: { landing: boat.points.landing, one: { role: 'contact', at_mm: [120, 1000, 150] }, two: { role: 'contact', at_mm: [-120, 1000, 150] } },
  looks: { ...boat.looks, shape: { ...boat.looks.shape, palette: { ...boat.looks.shape.palette, bar: '#888888' }, shapes: [{ kind: 'box', at: [0, 300, 0], size: [900, 100, 1600], round: 0, tint: 'hull' }, bar(1), bar(-1)] } } };

/** What the takes have of a body that sits in `slot` of the thing, which goes along z from OUT to STOP, `s` seconds in. */
function rowed(entry: { kind: string }, slot = 1, { rows = null as number[][] | null, to = 1 } = {}) {
  const home: [number, number, number] = [16_000_000, 0, 166_000_000], kind = entry.kind + '@1';
  const goes: CourseAt = (_f, t) => [BigInt(home[0]), 0n, BigInt(home[2] + to * Math.round(Math.min(STOP - OUT, Math.max(0, Number(t) - OUT)) * 1.5)), 0n, 0n, 0n];
  const thing = { ...world, id: 'w.5', kind, parent: 'w.0', pos: home, origin: 'e_thing', ...(rows ? { slots: rows } : {}), course: new Uint8Array([4]) };
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: kind, entry: Buffer.from(JSON.stringify(entry)) }, thing, { ...world, id: 'b.7', kind: 'souls:body@1', parent: 'w.5', slot, at: T0, soul: 'soul-abc-7', name: 'Ada' }], removed: [] } } as never);
  for (let n = 0; n < 24; n++) { const p = { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [] }; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(goes, [thing], p.from, p.to) } } as never); }
  return (s: number) => {
    const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!, f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities;
    swungLevers.clear();
    return { steers: steeringHands(f[E].state, tick * TICK_US, f[E].p, f[E].yaw), who: f[E], thing: f.e_thing, hands: leverHands(f[E].state, tick * TICK_US, f[E].p, f[E].yaw) };
  };
}
const lib = new MaterialLib();
const drawn = (entry: { looks: { shape: { palette: Record<string, string> } } }) => {
  const args = parseKitArgs({ shapes: shapeInMetres(entry.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const o = buildKit(args.data, { materials: lib, tint: (k, f) => (k && entry.looks.shape.palette[k]) || f }); o.userData.entity = 'e_thing'; return o;
};

test('a driver\'s hands are on both levers, where these are drawn, while the thing goes; before and after, the hands are free and the levers lie as built', () => {
  // Eden's boats came with seats of their own, turned as the entry's; one is rowed the other way
  const own3 = [[1, 0, 390, 100, 180_000, 1], [2, 0, 390, 900, 180_000, 1], [3, 0, 390, -600, 0, 1]];
  for (const [entry, how] of [[boat, {}], [car, {}], [boat, { rows: own3, to: -1 }]] as const) {
    const at = rowed(entry, 1, how), obj = drawn(entry), levers = obj.children.filter((o) => o.userData.role === 'lever'), grips = Object.values(entry.points as Record<string, { role: string; at_mm: number[] }>).filter((p) => p.role === 'contact' && p.at_mm[0] !== 0).map((p) => new THREE.Vector3(...p.at_mm.map((x) => x / 1000)));
    assert.equal(levers.length, 2, 'each is a part of its own');
    const own = grips.map((g) => { const o = levers.find((l) => l.position.x * g.x > 0)!; return { o, local: g.clone().sub(o.position) }; });
    for (const s of [1, 1.9, 9.2]) { const f = at(s); assert.equal(f.hands, null, `${entry.kind} stands at ${s} s`); roll(obj, null); for (const l of levers) assert.ok(l.quaternion.angleTo(new THREE.Quaternion()) < 1e-6); }
    let most = 0;
    for (const s of [3.5, 4, 4.5, 5, 5.5, 6.9]) {
      const f = at(s); assert.equal(f.hands!.carryWeight, 1, `${entry.kind} goes at ${s} s`);
      for (const h of [f.hands!.hands.left, f.hands!.hands.right]) assert.ok((h[0] - f.who.p[0]) * Math.cos(f.who.yaw) + (h[2] - f.who.p[2]) * Math.sin(f.who.yaw) > .12, 'before the driver, not behind');
      obj.position.set(...f.thing.p); roll(obj, null); obj.updateMatrixWorld(true);
      for (const { o, local } of own) { const g = o.localToWorld(local.clone()); most = Math.max(most, Math.min(...[f.hands!.hands.left, f.hands!.hands.right].map((h) => g.distanceTo(new THREE.Vector3(...h))))); assert.ok(o.quaternion.angleTo(new THREE.Quaternion()) > .05, 'it is swung');
        // #11076: and the hand is told which way the lever runs there, as it is drawn, and how thick it is
        const round = [f.hands!.rounds!.left, f.hands!.rounds!.right].sort((a, b2) => g.distanceTo(new THREE.Vector3(...a.at)) - g.distanceTo(new THREE.Vector3(...b2.at)))[0], arm = g.clone().sub(o.getWorldPosition(new THREE.Vector3())).normalize();
        assert.ok(Math.abs(arm.dot(new THREE.Vector3(...round.along))) > .9999, `${entry.kind}: the lever runs ${arm.toArray()}, not ${round.along}`); assert.equal(round.r, entry === boat ? .025 : .02); }
    }
    assert.ok(most < 0.003, `${entry.kind}: a hand ${most} m from its lever`);
  }
});

test('#11076: a driver\'s hands are on the rim of the wheel its entry draws, and are told which way it runs; the thing may go or stand', () => {
  const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/vehicles/open_car.json', import.meta.url), 'utf8')), at = rowed(entry, Object.keys(entry.slots).indexOf(entry.vehicle.drive) + 1);
  const rim = entry.looks.shape.shapes.find((x: { kind: string; at: number[] }) => x.kind === 'torus' && x.at.join() === entry.points.wheel.at_mm.join()), tilt = rim.pitch / 180_000 * Math.PI;
  for (const s of [1, 4, 9]) {
    const f = at(s), hands = f.steers!; assert.ok(hands?.rounds, `at ${s} s`); assert.equal(f.hands, null);
    for (const side of ['left', 'right'] as const) {
      const r: { at: number[]; along: number[]; r: number } = hands.rounds![side]!, to = side === 'left' ? 1 : -1, want = [f.thing.p[0] + (rim.at[0] + to * rim.r) / 1000, rim.at[1] / 1000, f.thing.p[2] + rim.at[2] / 1000];
      assert.deepEqual(hands.hands[side], r.at); assert.ok(Math.hypot(...want.map((x, i) => x - r.at[i])) < .003, `${side} at ${s} s: ${r.at}, not ${want}`);
      assert.ok(Math.abs(r.along[1] * Math.cos(tilt) + r.along[2] * Math.sin(tilt)) > .999, `it runs ${r.along}`); assert.equal(r.r, .018);
    }
  }
});

test('whoever sits with their back to the levers does not reach behind it: a boat placed before its seat was turned', () => {
  const at = rowed(boat, 1, { rows: [[1, 0, 390, 100, 0, 1]] }); for (const s of [1, 4, 6]) assert.equal(at(s).hands, null);
});

test('who only rides along in it swings nothing', () => {
  const at = rowed(boat, 2); for (const s of [1, 4, 9]) assert.equal(at(s).hands, null);
  assert.deepEqual(bodySlotsOf(boat).map((p) => !!p.levers), [true, false, false]);
  for (const file of ['bicycle', 'open_car', 'open_bus']) assert.ok(bodySlotsOf(JSON.parse(readFileSync(new URL(`../../../../content/kinds/vehicles/${file}.json`, import.meta.url), 'utf8'))).every((p) => !p.levers), file);
});

test('when a thing set out and stopped is read from its posted places, the same from any of them that hold it', () => {
  const S = 100_000, x = [0, 0, 0, 1, 2, 3, 3, 3, 4, 5], flat = x.flatMap((v, i) => [i * S, v * 1e6, 0, 0]);
  assert.equal(goesAt(undefined, 0), null); assert.equal(goesAt(flat, 1.5 * S), null);
  assert.deepEqual(goesAt(flat, 2.5 * S), { from: 2 * S }); assert.deepEqual(goesAt(flat, 4.9 * S), { from: 2 * S });
  assert.deepEqual(goesAt(flat, 6.5 * S), { from: 2 * S, to: 5 * S }); assert.deepEqual(goesAt(flat, 7.5 * S), { from: 7 * S });
  assert.deepEqual(goesAt(flat, 12 * S), { from: 7 * S, to: 9 * S });
  assert.deepEqual(goesAt(flat.slice(12), 4.5 * S), { from: 0 }, 'it went before the first of them');
});

test('the page\'s library boat has the oars of its entry, and no bench comes out through its hull', () => {
  const def = (transport as unknown as { name: string; make: { args: { shapes: { role?: string; tint?: string }[] } } }[]).find((d) => d.name === 'core-rowing-boat')!, own = (l: { role?: string }[]) => l.filter((s) => s.role === 'lever');
  assert.equal(own(def.make.args.shapes).length, 6);
  assert.deepEqual(own(def.make.args.shapes), own(shapeInMetres(boat.looks.shape).shapes), 'run node packages/world-compiler/src/core-kit/authoring/build.mjs');
  const part = (pick: (s: { tint?: string; role?: string }) => boolean) => { const a = parseKitArgs({ ...def.make.args, shapes: def.make.args.shapes.filter(pick) }); assert.ok(a.success); const o = buildKit(a.data, { materials: lib, tint: (_k, f) => f }); o.updateMatrixWorld(true); return o; };
  const hull = part((s) => s.tint === 'hull'), v = new THREE.Vector3(), out: number[][] = []; let seen = 0;
  part((s) => s.tint === 'seat' && s.role !== 'lever').traverse((m) => { const g = (m as THREE.Mesh).isMesh && (m as THREE.Mesh).geometry.getAttribute('position'); if (!g) return;
    for (let i = 0; i < g.count; i++) { v.fromBufferAttribute(g as THREE.BufferAttribute, i).applyMatrix4(m.matrixWorld); if (Math.abs(v.x) < .3) continue; seen++;
      const side = Math.sign(v.x), wall = new THREE.Raycaster(new THREE.Vector3(3 * side, v.y, v.z), new THREE.Vector3(-side, 0, 0)).intersectObject(hull, true)[0]; if (!wall || Math.abs(wall.point.x) < Math.abs(v.x)) out.push(v.toArray().map((x) => +x.toFixed(3))); } });
  assert.ok(seen >= 24); assert.deepEqual(out, []);
});

// #11169: a creator's own things, each brought as one file (`looks.model`), whose entry says which of its pieces move
const UPLOAD = `upload:1220${'ab'.repeat(32)}`;
const defOf = (entry: unknown) => (kindDef('yard:own@' + '0'.repeat(64), new TextEncoder().encode(JSON.stringify(entry)))!.def as unknown as { make: { kind: string; parts?: ModelPart[] } }).make;
/** A file as the loader gives it, `pieces` of it (name, colour, middle and size in metres) under one node, 0.4 m off the middle; and the picture of a thing of it. */
function brought(entry: unknown, pieces: [string, number, number[], number[]][], box: [number, number, number]) {
  const scene = new THREE.Group(), under = new THREE.Group(); under.position.set(.4, 0, 0); scene.add(under);
  for (const [name, color, at, size] of pieces) { const m = new THREE.Mesh(new THREE.BoxGeometry(...size as [number, number, number]), new THREE.MeshStandardMaterial({ color })); m.position.set(at[0], at[1], at[2]); m.name = THREE.PropertyBinding.sanitizeNodeName(name); m.userData.name = name; under.add(m); }
  const make = defOf(entry), names = make.parts?.map((p) => p.name) ?? []; let merged: unknown;
  keptApart(scene, names, () => { merged = mergeStatic(scene, false); }); assert.ok(merged, 'what stands still is drawn as few');
  const thing = new THREE.Group(), model = instantiate({ scene, animations: [], userData: { bounds: new THREE.Box3().setFromObject(scene, true) } } as never, { box, apart: true });
  // it is asked to roll before its file is in, as a thing somebody sits in is
  thing.userData.entity = 'e_thing'; thing.userData.fills = Promise.resolve(); roll(thing, null); delete thing.userData.fills;
  thing.add(model.object); setOnPivots(thing, model.object, make.parts ?? []); thing.updateMatrixWorld(true);
  return { thing, make };
}
const oar = (s: number) => ({ piece: s > 0 ? 'Oar.L' : 'Oar R', role: 'lever', at: [425 * s, 620, -407], pivot: [612 * s, 540, -40] });
const own = { ...boat, kind: 'yard:own', looks: { model: UPLOAD, shape: { tags: ['boat'], shapes: [oar(1), oar(-1)] } }, points: { ...boat.points, oar_left: { role: 'contact', at_mm: oar(1).at }, oar_right: { role: 'contact', at_mm: oar(-1).at } } };

test('#11169: the oars of a boat brought as one file, named by its entry, are pulled by whoever rows it, a hand on each; the rest of the file stays as it is', () => {
  const { thing, make } = brought(own, [['hull', 0x224433, [0, .2, 0], [1.3, .4, 3]], ['seat', 0xaa8855, [0, .35, 0], [1, .05, .4]], ['rim', 0x553311, [0, .42, 0], [1.3, .04, 3]],
    ['Oar.L', 0xccaa66, [.8, .5, .3], [1, .04, 1.6]], ['Oar R', 0xccaa66, [-.8, .5, .3], [1, .04, 1.6]]], [2.6, .52, 3]);
  assert.deepEqual(make.parts, [{ name: 'Oar.L', role: 'lever', pivot: [.612, .54, -.04] }, { name: 'Oar R', role: 'lever', pivot: [-.612, .54, -.04] }]);
  const levers = thing.children.filter((o) => o.userData.role === 'lever'), middle = (o: THREE.Object3D) => new THREE.Box3().setFromObject(o, true).getCenter(new THREE.Vector3());
  assert.equal(levers.length, 2); levers.forEach((l, i) => assert.ok(middle(l).distanceTo(new THREE.Vector3(i ? -.8 : .8, .5, .3)) < 1e-6, 'it lies where the file has it'));
  const at = rowed(own), grips = [oar(1), oar(-1)].map((o, i) => { const g = new THREE.Vector3(...o.at.map((x) => x / 1000)); return { o: levers[i], local: g.sub(levers[i].position) }; });
  for (const s of [1, 9.2]) { assert.equal(at(s).hands, null); roll(thing, null); for (const l of levers) assert.ok(l.quaternion.angleTo(new THREE.Quaternion()) < 1e-6); }
  for (const s of [3.5, 4.5, 5.5, 6.9]) {
    const f = at(s); thing.position.set(...f.thing.p); roll(thing, null); thing.updateMatrixWorld(true);
    for (const { o, local } of grips) { const g = o.localToWorld(local.clone()); assert.ok(Math.min(...[f.hands!.hands.left, f.hands!.hands.right].map((h) => g.distanceTo(new THREE.Vector3(...h)))) < .003, `a hand is on its oar at ${s} s`); assert.ok(o.quaternion.angleTo(new THREE.Quaternion()) > .05); }
  }
});

test('#11169: who rows a boat that is one closed model rests a hand on its rim at either side, while it goes and while it lies; a name the file has not moves nothing', () => {
  const rim = (s: number) => [600 * s, 520, -150], closed = { ...own, looks: { model: UPLOAD, shape: { tags: ['boat'] } }, points: { ...own.points, oar_left: { role: 'contact', at_mm: rim(1) }, oar_right: { role: 'contact', at_mm: rim(-1) } } }, at = rowed(closed);
  for (const s of [1, 4, 9]) {
    const f = at(s); assert.equal(f.hands, null); assert.ok(f.steers, `at ${s} s`);
    // it faces the boat's back: its left hand is on the boat's right side
    for (const [hand, side] of [['left', -1], ['right', 1]] as const) { const want = [f.thing.p[0] + rim(side)[0] / 1000, rim(side)[1] / 1000, f.thing.p[2] + rim(side)[2] / 1000], got = f.steers!.hands[hand], round = f.steers!.rounds![hand]!; assert.ok(Math.hypot(...want.map((x, i) => x - got[i])) < .003, `${hand} at ${got}, not ${want}`); assert.ok(Math.abs(round.along[2]) > .999, 'it runs along the boat'); }
  }
  assert.equal(at(4).steers!.hands.left.length, 3); assert.equal(rowed(closed, 2)(4).steers, null, 'who rides along holds nothing');
  const { thing } = brought({ ...own, looks: { ...own.looks, shape: { shapes: [{ ...oar(1), piece: 'no such' }] } } }, [['a', 1, [0, .2, 0], [1, .4, 3]], ['b', 2, [0, .4, 0], [1, .1, 3]], ['c', 3, [0, .5, 0], [1, .1, 3]]], [1, .55, 3]);
  assert.equal(thing.children.length, 1);
});

test('#11169: a wheel of a brought cart rolls by the way it goes, and the seat of a brought swing hangs from its bar: the same rows, no boat', () => {
  const wheel = (s: number) => ({ piece: `wheel ${s}`, role: 'wheel', at: [500 * s, 300, 0], pivot: [500 * s, 300, 0] }), cart = { ...boat, kind: 'yard:cart', looks: { model: UPLOAD, shape: { shapes: [wheel(1), wheel(-1)] } } };
  const c = brought(cart, [['bed', 1, [0, .5, 0], [.8, .1, 1.6]], ['rail', 2, [0, .6, .7], [.8, .1, .1]], ['bar', 3, [0, .45, -.7], [.8, .1, .1]], ['wheel 1', 4, [.5, .3, 0], [.08, .6, .6]], ['wheel -1', 4, [-.5, .3, 0], [.08, .6, .6]]], [1.08, .65, 1.6]).thing;
  const was = roll(c, null); c.position.z += .15; roll(c, was);
  for (const w of c.children.filter((o) => o.userData.role === 'wheel')) assert.ok(Math.abs(w.rotation.x - .5) < 1e-6, `${w.rotation.x}`);
  const swing = { ...boat, kind: 'yard:swing', vehicle: undefined, forms: {}, slots: { seat: { admits: 'body', posture: 'sit', most: 1, at_mm: [0, 450, 0], stand: 'landing' } }, points: { landing: boat.points.landing }, looks: { model: UPLOAD, shape: { shapes: [{ piece: 'seat and ropes', role: 'hang', at: [0, 1300, 0], pivot: [0, 2000, 0] }] } } };
  const w = brought(swing, [['post', 1, [.8, 1, 0], [.1, 2, .1]], ['post2', 1, [-.8, 1, 0], [.1, 2, .1]], ['beam', 2, [0, 2, 0], [1.7, .1, .1]], ['seat and ropes', 3, [0, 1.2, 0], [.5, 1.6, .2]]], [1.7, 2.05, .2]).thing;
  hangRoles(w, 'e_swing'); hangers.get('e_swing')!.deref()!([{ pivot: [0, 2, 0], axis: 'x', angle: .3 }] as never);
  assert.ok(Math.abs(w.children.find((o) => o.userData.role === 'hang')!.rotation.x - .3) < 1e-9); assert.ok(bodySlotsOf(swing)[0].hang, 'and its seat goes with it');
});

test('#11169: of the library\'s kinds only what has a grip there, or hangs, is held by hand: a rowing boat\'s oars, a shared meal\'s bowls and the rest are as before', () => {
  const root = new URL('../../../../content/kinds/', import.meta.url); let held = 0, seen = 0;
  for (const dir of readdirSync(root, { withFileTypes: true })) if (dir.isDirectory()) for (const f of readdirSync(new URL(`${dir.name}/`, root))) {
    if (!f.endsWith('.json')) continue; const e = JSON.parse(readFileSync(new URL(`${dir.name}/${f}`, root), 'utf8')) as { points?: Record<string, { role: string; at_mm?: number[] }> }; seen++;
    for (const p of bodySlotsOf(e)) if (p.holds && !p.hang) { held++; assert.ok(Object.values(e.points ?? {}).some((x) => x.role === 'grip' && String(x.at_mm) === String(p.holds)), `${f}: ${p.holds}`); }
  }
  assert.ok(seen > 100 && held >= 3, `${seen} kinds, ${held} held`);
});
