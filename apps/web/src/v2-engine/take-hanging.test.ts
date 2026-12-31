// #11134: a place that hangs goes to and fro with whoever is in it, from the stream to the drawn part: a swing's two seats, and a
// hammock, which is no swing and goes to the sides. The body is where the drawn seat is, and the hands where the drawn ropes are.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { Hanging, STAYS, SWUNG, hangAngle, hangBeat } from '../../../../mars/viewer/app/engine-view/hanging.ts';
import { steeringHands } from '../../../../mars/viewer/app/engine-view/recorded-games.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../../tools/entry/look.mjs';
import { WorldEntityLayer } from '../WorldEntityLayer.ts';
import { hangRoles } from '../gen-mesh/hanging.ts';
import { buildKit, parseKitArgs } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import play from '../../../../packages/world-compiler/src/core-kit/play.json' with { type: 'json' };
import vocab from '../../../../packages/world-compiler/src/core-kit/vocab-w1.json' with { type: 'json' };
import { V2Bridge } from './bridge.ts';
import { carryPoint, partMove, rideOf } from './carried-body.ts';
import { defaultLookOf, entityWithLook } from './take-bodies.ts';
import { TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, rot = [Q, 0, 0, 0], ent = (b: string) => entityWithLook(`v2_${b.replace('.', '_')}`, defaultLookOf(b));
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null };
const read = (f: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${f}.json`, import.meta.url), 'utf8'));
const swings = read('play/swings'), hammock = read('rest/hammock'), sea = read('scenery/sea_swing'), lib = new MaterialLib();
type V3 = [number, number, number];

/** The thing as the page builds it, and the page's own look-up of what a body on it is moved by. */
function drawn(entry: { looks: { shape: object } }) {
  const args = parseKitArgs({ shapes: shapeInMetres(entry.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: lib, tint: (_k, f) => f }); obj.updateMatrixWorld(true); hangRoles(obj, 'e_thing');
  const v = () => new THREE.Vector3(), m = () => new THREE.Matrix4();
  const layer = Object.assign(Object.create(WorldEntityLayer.prototype) as object, { past: new Map(), carriers: new Map([['e_thing', null]]), drawn: new Map([['e_thing', { obj }]]), thingInv: m(), seatPoint: v(), invMove: m(), partRest: m(), partMove: m(), partBox: new THREE.Box3(), restPos: v(), restQuat: new THREE.Quaternion(), restEuler: new THREE.Euler(), restScale: v() }) as unknown as WorldEntityLayer;
  return { obj, layer, hung: obj.children.filter((o) => o.userData.role === 'hang') };
}
/** What the takes have of bodies that sit down (at s) and get up again (at s) in a place each, contact half a second later; `more`: what else
 *  stands about. `from`: a page opened then, which is told only who sits where. */
function page(entry: { kind: string }, sitters: { id: string; slot: number; sit: number; up?: number }[], { more = [] as object[], defs = [] as { kind: string }[], from = 0, last = 20, then = {} as Record<number, object[]>, thing = {} as object } = {}) {
  const kind = entry.kind + '@1', b = new V2Bridge({ rulesVersion: 'hanging/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
  const body = (s: (typeof sitters)[number], on: boolean, at: number | null) => ({ ...world, id: s.id, kind: 'souls:body@1', soul: `soul-${s.id}`, name: s.id, at, ...(on ? { parent: 'w.5', slot: s.slot } : { parent: 'w.0', pos: [s.slot * 1_400_000 - 2_100_000, 0, 700_000] }) });
  const def = (e: { kind: string }, i: number) => ({ ...world, id: `w.k${i}`, kind: 'souls:kind', defines: e.kind + '@1', entry: Buffer.from(JSON.stringify(e)) });
  const on = (s: (typeof sitters)[number], t: number) => t >= s.sit + .5 && t < (s.up ?? Infinity) + .5;
  b.receive({ t: 'snapshot', s: { nodes: [world, ...[entry, ...defs].map(def), { ...world, id: 'w.5', kind, parent: 'w.0', origin: 'e_thing', ...thing }, ...more, ...sitters.map((s) => body(s, on(s, from), null))], removed: [] } } as never);
  const us = (s: number) => T0 + Math.round(s * 1e6);
  for (let n = from * 2; n < 2 * last; n++) {
    const here = (s: number) => us(s) >= T0 + n * PART && us(s) < T0 + (n + 1) * PART, ends = sitters.flatMap((s) => [[s, 'souls:sit', s.sit], ...(s.up === undefined ? [] : [[s, 'souls:rise', s.up]])] as [typeof s, string, number][]);
    b.receive({ t: 'part', p: { number: n, from: T0 + n * PART, to: T0 + (n + 1) * PART, removed: [], samples: [],
      moves: ends.filter(([, , t]) => here(t)).map(([s, name, t]) => ({ body: s.id, name, target: 'w.5', run: name + s.id, start: us(t), ends: [us(t + .5), us(t + .8)], ...(name === 'souls:rise' ? { land: { at: us(t + 1.1), on: 'w.0', position: [0, 0, 700_000] } } : {}) })),
      nodes: [...(then[n / 2] ?? []), ...ends.filter(([, , t]) => here(t + .5)).map(([s, name, t]) => body(s, name === 'souls:sit', us(t + .5)))] } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return (s: number) => { const tick = (T0 + s * 1e6) / TICK_US, c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick); assert.ok(c, `a window at ${s} s`); return sampleTake(c.take as unknown as Take, (tick - c.fromTick) * TICK_US / 1e6).entities; };
}
/** Where a page puts it all at `s`: each part's angle, and each body's own point as it is carried. */
function draw(d: ReturnType<typeof drawn>, all: ReturnType<ReturnType<typeof page>>, hanging: Hanging, s: number, ids: string[]) {
  const us = T0 + s * 1e6; hanging.update(all as never, us);
  return ids.map((id) => { const e = all[ent(id)], p = [...e.p] as V3, r = rideOf(e.state, p, us), whole = r && d.layer.drawnMoveAt(r.thing, r.at), m = whole ? partMove(whole, r!.at, r!.goes).clone() : new THREE.Matrix4(); carryPoint(p, m);
    const st = steeringHands(e.state, us, e.p, e.yaw); return { e, p, m, off: p.map((x, i) => x - e.p[i]) as V3, hands: st && Object.values(st.hands).map((h) => new THREE.Vector3(...h).applyMatrix4(m)), rounds: st?.rounds }; });
}
const turn = (o: THREE.Object3D) => o.rotation.x + o.rotation.z;

test('a swing goes to and fro with its sitter, from rest to rest, without a jump; the body is on the drawn seat, both hands on the drawn ropes, and no foot in the ground', () => {
  const d = drawn(swings), at = page(swings, [{ id: 'b.7', slot: 1, sit: 2, up: 15.3 }]), hanging = new Hanging(); assert.equal(d.hung.length, 2, 'each seat hangs by itself');
  const mine = d.hung.find((o) => o.position.x < 0)!, other = d.hung.find((o) => o.position.x > 0)!;
  const ropes = ['ropes_1_left', 'ropes_1_right'].map((n) => new THREE.Vector3(...swings.points[n].at_mm.map((x: number) => x / 1000) as V3)), seat = new THREE.Vector3(...swings.slots.swing_1.at_mm.map((x: number) => x / 1000) as V3);
  let was: { off: V3; a: number; step: number } | null = null, most = 0, gone = 0, hands = 0, low = 1;
  for (let s = 1.2; s < 18; s += 1 / 60) {
    const [f] = draw(d, at(s), hanging, s, ['b.7']), a = turn(mine), onPart = (v: THREE.Vector3) => mine.localToWorld(v.clone().sub(mine.position));
    assert.equal(turn(other), 0, 'the empty one hangs still'); most = Math.max(most, Math.abs(a));
    if (s < 2.5 || s > 15.81) { assert.ok(Math.abs(a) < 1e-9 && Math.hypot(...f.off) < 1e-6, `at rest at ${s.toFixed(2)} s`); }
    // no jump: from one picture to the next it goes hardly further or less far than from the one before
    const step: number = was ? Math.hypot(...f.off.map((x, i) => x - was!.off[i])) : 0;
    if (was) { assert.ok(Math.abs(a - was.a) < .035, `the swing jumps ${Math.abs(a - was.a)} at ${s.toFixed(2)} s`); assert.ok(Math.abs(step - was.step) < .015, `the body jumps ${step} after ${was.step} at ${s.toFixed(2)} s`); }
    was = { off: f.off, a, step };
    if (s > 3 && s < 15.2) {
      const up = f.e.state.seatHeight as number, body = new THREE.Vector3(f.e.p[0], f.e.p[1] + up, f.e.p[2]).applyMatrix4(f.m); gone = Math.max(gone, body.distanceTo(onPart(seat)));
      for (const r of ropes) hands = Math.max(hands, Math.min(...f.hands!.map((h) => h.distanceTo(onPart(r))))); assert.ok(f.rounds!.left && f.rounds!.right, 'and close on them');
      for (const ahead of [0, .2, .4, .55]) low = Math.min(low, new THREE.Vector3(f.e.p[0], f.e.p[1], f.e.p[2] + ahead).applyMatrix4(f.m).y);
    }
  }
  assert.ok(most > .9 * SWUNG && most <= SWUNG, `it goes ${most} rad`); assert.ok(gone < .003, `the body ${gone} m off the seat`); assert.ok(hands < .003, `a hand ${hands} m off its rope`); assert.ok(low > 0, `a foot ${low} m over the ground`);
});

test('#11544: on a swing made larger or smaller too the body is on the drawn seat and its hands on the drawn ropes', () => {
  for (const k of [.8, 1.25]) {
    const slots = Object.values(swings.slots as Record<string, { at_mm: number[]; yaw_mdeg?: number; most?: number }>).map((x, i) => [i + 1, ...x.at_mm.map((v) => Math.round(v * k)), x.yaw_mdeg ?? 0, x.most ?? 1]);
    const d = drawn(swings); d.obj.scale.setScalar(k); d.obj.updateMatrixWorld(true);
    const at = page(swings, [{ id: 'b.7', slot: 1, sit: 2 }], { thing: { scale: k * 1e6, slots } }), hanging = new Hanging(), mine = d.hung.find((o) => o.position.x < 0)!;
    const local = (v: number[]) => new THREE.Vector3(...v.map((x) => x / 1000) as V3), ropes = ['ropes_1_left', 'ropes_1_right'].map((n) => local(swings.points[n].at_mm)), seat = local(swings.slots.swing_1.at_mm);
    let gone = 0, hands = 0, most = 0;
    for (let s = 3; s < 15; s += 1 / 30) {
      const [f] = draw(d, at(s), hanging, s, ['b.7']), onPart = (v: THREE.Vector3) => mine.localToWorld(v.clone().sub(mine.position)); d.obj.updateMatrixWorld(true); most = Math.max(most, Math.abs(turn(mine)));
      gone = Math.max(gone, new THREE.Vector3(f.e.p[0], f.e.p[1] + (f.e.state.seatHeight as number), f.e.p[2]).applyMatrix4(f.m).distanceTo(onPart(seat)));
      for (const r of ropes) hands = Math.max(hands, Math.min(...f.hands!.map((h) => h.distanceTo(onPart(r)))));
    }
    assert.ok(most > .5 * SWUNG, `${k}: it goes ${most} rad`); assert.ok(gone < .003, `${k}: the body ${gone} m off the seat`); assert.ok(hands < .003, `${k}: a hand ${hands} m off its rope`);
  }
});

test('#11544: a sized thing with no rows of its own (a balloon on its course) has its entry\'s places as they are, as the world boards it', () => {
  const sat = (thing: object) => { const e = page(swings, [{ id: 'b.7', slot: 1, sit: 2 }], { thing })(8)[ent('b.7')]; return [e.p, e.state.seatHeight, (e.state.hangs as { pivot: number[] }).pivot]; };
  assert.deepEqual(sat({ scale: 1_300_000 }), sat({}));
});

test('two on it keep a beat each, and a page opened late has the same angles as one that saw them sit down', () => {
  const both = [{ id: 'b.7', slot: 1, sit: 1 }, { id: 'b.8', slot: 2, sit: 3 }], seen = page(swings, both), late = page(swings, both, { from: 13 }), d = drawn(swings), e = drawn(swings);
  const angles = (at: typeof seen, s: number, x: typeof d) => { hangRoles(x.obj, 'e_thing'); draw(x, at(s), new Hanging(), s, ['b.7', 'b.8']); return x.hung.map(turn); };
  let apart = 0;
  for (let s = 13.5; s < 18; s += .1) { const [a, b] = [angles(seen, s, d), angles(late, s, e)]; for (const i of [0, 1]) assert.ok(Math.abs(a[i] - b[i]) < 1e-9, `${a} and ${b} at ${s.toFixed(1)} s`); apart = Math.max(apart, Math.abs(a[0] - a[1])); }
  assert.ok(apart > .1, 'not in step');
});

test('a hammock, by the same rule, rocks a little to the sides with whoever lies in it', () => {
  const d = drawn(hammock), at = page(hammock, [{ id: 'b.7', slot: 1, sit: 1 }]), hanging = new Hanging(); assert.equal(d.hung.length, 1); let side = 0, along = 0;
  for (let s = 8; s < 14; s += 1 / 30) { const [f] = draw(d, at(s), hanging, s, ['b.7']); const bed = new THREE.Vector3(f.e.p[0], f.e.p[1] + (f.e.state.seatHeight as number), f.e.p[2]), to = bed.clone().applyMatrix4(f.m).sub(bed); side = Math.max(side, Math.abs(to.z)); along = Math.max(along, Math.abs(to.x)); assert.equal(f.hands, null); }
  assert.ok(side > .04 && side < .08, `${side} m to the side`); assert.ok(along < 1e-6);
  assert.ok(hangBeat(.7) < hangBeat(1.82), 'and what hangs shorter goes faster');
});

test('the page draws a swing and a hammock by the library: what hangs there hangs where the entry has it, and every part a looks row moves is there', () => {
  for (const [entry, name, places] of [[swings, 'core-swings', 2], [hammock, 'core-hammock', 1]] as const) {
    const def = ([...play, ...vocab] as unknown as { name: string; make: { args: Record<string, unknown> } }[]).find((d) => d.name === name)!, args = parseKitArgs(def.make.args); assert.ok(args.success);
    const obj = buildKit(args.data, { materials: lib, tint: (_k, f) => f }), at = (o: THREE.Object3D) => o.position.toArray().map((x) => +x.toFixed(3)), hung = obj.children.filter((o) => o.userData.role === 'hang' && o.userData.pivoted);
    assert.equal(hung.length, places, name); assert.deepEqual(hung.map(at), drawn(entry).hung.map(at), name);
    const roles = new Set(entry.looks.shape.shapes.map((x: { role?: string }) => x.role)); for (const row of entry.looks.table ?? []) assert.ok(roles.has(row.part), `${name}: a row moves ${row.part}`);
  }
});

test('nothing jumps when a thing is put in its way, nor when getting up is broken off', () => {
  const jump = (f: (s: number) => number, from: number, to: number) => { let most = 0; for (let s = from; s < to; s += 1 / 60) most = Math.max(most, Math.abs(f(s) - f(s - 1 / 60))); return most; };
  const crate = { kind: 'eden:some_crate', owner: 'thing', geometry: { bounds_mm: [800, 800, 800] } }, d = drawn(swings);
  const at = page(swings, [{ id: 'b.7', slot: 1, sit: 1 }], { defs: [crate], then: { 12: [{ ...world, id: 'w.6', kind: 'eden:some_crate@1', parent: 'w.0', pos: [-700_000, 0, 1_100_000] }] } });
  const swung = (s: number) => { draw(d, at(s), new Hanging(), s, ['b.7']); return turn(d.hung.find((o) => o.position.x < 0)!); };
  assert.ok(jump(swung, 9, 16) < .035, `${jump(swung, 9, 16)}`); assert.ok(Math.max(...[14, 14.5, 15, 15.5].map((s) => Math.abs(swung(s)))) < .1, 'and it goes less far');
  const h = { pivot: [0, 2.4, 0] as V3, axis: 'x' as const, under: 1.82, phase: 0, held: true as const, since: 0, until: 20e6, off: 20.5e6 };
  for (const cut of [20.1, 20.25, 20.45]) { const angle = (s: number) => hangAngle(s < cut ? h : s < cut + STAYS / 1e6 ? { ...h, back: cut * 1e6 } : { ...h, until: undefined, off: undefined }, s * 1e6); assert.ok(jump(angle, 19.9, 22.5) < .035, `broken off at ${cut}: ${jump(angle, 19.9, 22.5)}`); }
});

test('it swings smaller where a wall, another swing or somebody is in its way, and never into them', () => {
  const box = (id: string, kind: string, size: V3, pos: V3, extra = {}) => [{ kind, owner: 'thing', geometry: { bounds_mm: size } }, { ...world, id, kind: kind + '@1', parent: 'w.0', pos: pos.map((x) => x * 1e6), ...extra }] as const;
  const far = (opts: Parameters<typeof page>[2], extra: Record<string, unknown> = {}) => { const d = drawn(swings), at = page(swings, [{ id: 'b.7', slot: 1, sit: 1 }], opts), hanging = new Hanging(); let most = 0;
    for (let s = 10; s < 16; s += 1 / 30) { draw(d, { ...at(s), ...extra } as never, hanging, s, ['b.7']); most = Math.max(most, Math.abs(turn(d.hung.find((o) => o.position.x < 0)!))); } return most; };
  const free = far({}), feet = (a: number) => 1.82 * Math.sin(a) + .6; assert.ok(free > .9 * SWUNG);
  const wall = (z: number, x = 0) => { const [e, n] = box('w.6', 'eden:some_wall', [4000, 2500, 200], [x, 0, z]); return far({ more: [n], defs: [e] }); };
  assert.ok(Math.abs(wall(3) - free) < 1e-6, 'far enough'); for (const z of [1.2, -1.2]) { const a = wall(z); assert.ok(a > .1 && a < free && feet(a) <= 1.1 + 1e-3, `a wall at ${z} m: ${a}`); }
  assert.ok(wall(.6) < 1e-6, 'no room at all'); assert.ok(Math.abs(wall(1.2, 5) - free) < 1e-6, 'one beside it is not in its way');
  const facing = far({ more: [{ ...world, id: 'w.6', kind: swings.kind + '@1', parent: 'w.0', pos: [0, 0, 2_400_000], rot: [0, 0, Q, 0] }] }); assert.ok(feet(facing) <= 1.2 + 1e-3 && facing > .1, `another that faces it: ${facing}`);
  const [e, n] = box('w.6', 'eden:some_roof', [8000, 3000, 8000], [0, 0, 0]); assert.ok(Math.abs(far({ more: [n], defs: [e] }) - free) < 1e-6, 'what it stands in is not in its way');
  const somebody = (z: number, x = -.7) => far({}, { other: { p: [x, 0, z], yaw: 0, state: {} } });
  assert.ok(feet(somebody(1.3)) <= 1.36 - .25 + 1e-3); assert.ok(somebody(.7) < 1e-6); assert.ok(Math.abs(somebody(.7, .7) - free) < 1e-6, 'who walks up to the other seat does not stop it');
  // walking through its way, they slow it and let it go again without a jump
  const h = { pivot: [-.7, 2.4, 0], axis: 'x' as const, under: 1.82, phase: 0, held: true as const, since: 0 }; const d = drawn(swings), mine = d.hung.find((o) => o.position.x < 0)!, hanging = new Hanging(); let was: number | null = null;
  for (let t = 0; t < 6; t += 1 / 60) { hanging.update({ me: { p: [-.7, 0, -.06], yaw: Math.PI / 2, state: { seatIn: 'e_thing', hangs: h } }, other: { p: [-4 + 1.4 * t, 0, 1.2], yaw: 0, state: {} } }, T0 + t * 1e6); const a = turn(mine); if (was !== null) assert.ok(Math.abs(a - was) < .04, `${Math.abs(a - was)} at ${t.toFixed(2)} s`); was = a; }
});

for (const [what, entry, forms] of [['the swings', swings, ['push_red', 'push_blue']], ['#11612: the swing in the sea', sea, ['push_right', 'push_left']]] as const) test(`#11213: whoever pushes a friend on ${what} stands behind them, clear of the way: it swings its full way on, and comes to their hands`, () => {
  const push = (n: number) => { const [walk, move] = entry.forms[forms[n - 1]].steps; return { stand: entry.points[walk.point].at_mm.map((x: number) => x / 1000) as V3, hands: entry.points[move.at].at_mm.map((x: number) => x / 1000) as V3 }; };
  const run = (n: number, there: boolean, p = push(n).stand) => { const d = drawn(entry), at = page(entry, [{ id: 'b.7', slot: n, sit: 1 }]), hanging = new Hanging(), seat = d.hung.find((o) => Math.sign(o.position.x) === Math.sign(entry.slots[`swing_${n}`].at_mm[0]))!;
    let most = 0, near = Infinity, reach = Infinity; const back = new THREE.Vector3();
    for (let s = 10; s < 16; s += 1 / 60) { const [f] = draw(d, { ...at(s), ...(there ? { friend: { p, yaw: Math.PI / 2, state: {} } } : {}) } as never, hanging, s, ['b.7']); most = Math.max(most, Math.abs(turn(seat)));
      // the sitter's back, from the seat to their shoulders, 20 cm behind the middle of them
      for (const up of [.6, .8, 1, 1.2]) { back.set(f.e.p[0], f.e.p[1] + up, f.e.p[2] - .2).applyMatrix4(f.m); near = Math.min(near, back.z - p[2]); reach = Math.min(reach, Math.hypot(back.x - push(n).hands[0], back.y - push(n).hands[1], back.z - push(n).hands[2])); } }
    return { most, near, reach }; };
  for (const n of [1, 2]) { const alone = run(n, false), pushed = run(n, true);
    assert.ok(alone.most > .9 * SWUNG && Math.abs(pushed.most - alone.most) < 1e-6, `swing ${n}: ${pushed.most} rad, alone ${alone.most}`);
    assert.ok(pushed.near > .25, `their back comes within ${pushed.near} m of the middle of whoever pushes`); assert.ok(pushed.reach < .15, `and ${pushed.reach} m from where the hands push`); }
  assert.ok(run(1, true, [entry.slots.swing_1.at_mm[0] / 1000, 0, .7]).most < 1e-6, 'before them they would stand in its way');
});
