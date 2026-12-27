// #11149: whoever sits down on a thing that is drawn moved of its own accord, and gets up from it, comes into that motion and out
// of it without a jump, whatever the thing is: a see-saw's plank (a part its looks table turns) and a raft (the thing whole).
import { readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import type { HumanViews } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../../tools/entry/look.mjs';
import { WorldEntityLayer } from '../WorldEntityLayer.ts';
import { buildKit, parseKitArgs } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { V2Bridge } from './bridge.ts';
import { bodyMove, carry, carryPoint, partMove, rideOf } from './carried-body.ts';
import { defaultLookOf, entityWithLook } from './take-bodies.ts';
import { TICKS, TICK_US } from './takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, E = entityWithLook('v2_b_7', defaultLookOf('b.7')), rot = [Q, 0, 0, 0];
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null };
const seeSaw = JSON.parse(readFileSync(new URL('../../../../content/kinds/play/see_saw.json', import.meta.url), 'utf8'));
type V3 = [number, number, number];
type Move = { name: string; start: number; contact: number; cut?: number };

/** The layer that draws the thing, with nothing in it but the thing: the page's own `drawnMoveAt`. */
function layerOf(obj: THREE.Object3D, whole: THREE.Matrix4 | null) {
  const v = () => new THREE.Vector3(), m = () => new THREE.Matrix4();
  return Object.assign(Object.create(WorldEntityLayer.prototype) as object, { past: new Map(), carriers: new Map([['e_thing', whole]]), drawn: new Map([['e_thing', { obj }]]), thingInv: m(), seatPoint: v(), invMove: m(), partRest: m(), partMove: m(), partBox: new THREE.Box3(), restPos: v(), restQuat: new THREE.Quaternion(), restEuler: new THREE.Euler(), restScale: v() }) as unknown as WorldEntityLayer;
}
const lib = new MaterialLib();
/** The see-saw as built, its plank down at the end of the first place. */
function plankDown() {
  const args = parseKitArgs({ shapes: shapeInMetres(seeSaw.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: lib, tint: (_k, f) => f }), plank = obj.children.filter((o) => o.userData.role === 'boom'); assert.equal(plank.length, 1);
  plank[0].userData.looksRest = { rot: [0, 0, 0], pos: plank[0].position.toArray(), scale: [1, 1, 1] }; plank[0].rotation.x = -9 * Math.PI / 180; obj.updateMatrixWorld(true);
  return layerOf(obj, null);
}
/** A raft that has bobbed up and rolled, whole. */
const raft = () => layerOf(new THREE.Group(), new THREE.Matrix4().makeRotationZ(.12).setPosition(0, .2, 0));

/** Somebody walks up, does `moves` (s after T0) at the first place, and is where the world has them at each time: the page's
 *  windows of it. `past`: read out of the world's history, in windows as history.ts makes them. `handLate`: the record that hands
 *  the body over comes this much after the contact, s. */
function windowsOf(moves: Move[], past = false, handLate = 0) {
  const kind = 'eden:see_saw@1', thing = { ...world, id: 'w.5', kind, parent: 'w.0', origin: 'e_thing' }, stand: V3 = [0, 0, -1_900_000], seat: V3 = [0, 0, -1_600_000];
  const body = (on: boolean, s: number) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at: T0 + s * 1e6, ...(on ? { parent: 'w.5', slot: 1, pos: [0, 0, 0] } : { parent: 'w.0', slot: null, pos: stand }) });
  const b = new V2Bridge({ rulesVersion: 'drawn-seat/1' }, undefined, past ? TICKS : undefined), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: kind, entry: Buffer.from(JSON.stringify(seeSaw)) }, thing, body(false, 0)], removed: [] } } as never);
  const records = moves.map((m) => ({ body: 'b.7', name: m.name, target: 'w.5', run: `${m.name}${m.start}`, start: T0 + m.start * 1e6, ends: [T0 + m.contact * 1e6, T0 + (m.contact + .3) * 1e6], ...(m.name === 'souls:rise' ? { land: { at: T0 + (m.contact + .6) * 1e6, on: 'w.0', position: stand } } : {}) }));
  const whole = moves.filter((m) => m.cut === undefined), samples: [string, string, number | null, number, number, number, number][] = [];
  const last = Math.max(...moves.map((m) => m.contact)) + 2, ease = (u: number) => u * u * (3 - 2 * u);
  // the world's own way: to the seat until the contact of the sit, off it from the contact of the rise
  for (const m of moves) { const up = m.name === 'souls:rise', from = up ? m.contact : m.start, over = up ? .6 : m.contact - m.start;
    if (up && m.cut !== undefined) continue;
    for (let u = .05; u <= over + 1e-6 && (m.cut === undefined || from + u < m.cut); u += .05) if (up || u < over - 1e-6) samples.push(['b.7', 'w.0', null, T0 + Math.round((from + u) * 1e6), 0, 0, Math.round((up ? seat[2] : stand[2]) + (up ? -1 : 1) * 300_000 * ease(u / over))]); }
  for (let n = 0; n < 2 * last + 1; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: samples.filter((x) => here(x[3])), moves: records.filter((r) => here(r.start)), runEnds: moves.flatMap((m) => m.cut !== undefined && here(T0 + m.cut * 1e6) ? [{ body: 'b.7', run: `${m.name}${m.start}`, at: T0 + m.cut * 1e6 }] : []),
      nodes: whole.filter((m) => here(T0 + (m.contact + handLate) * 1e6)).map((m) => body(m.name !== 'souls:rise', m.contact + handLate)) } } as never);
    // a page that is there keeps each window as it was first shown
    for (const c of b.view.takes.chunks) if (past || !got.has(c.fromTick)) got.set(c.fromTick, c);
  }
  return { got, last };
}
/** What the page has of that body, sampled 60 times a second. */
function sits(layer: WorldEntityLayer, moves: Move[], past = false, handLate = 0) {
  const { got, last } = windowsOf(moves, past, handLate), out: { s: number; off: V3; p: V3 }[] = [];
  for (let s = 1.2; s < last - 1; s += 1 / 60) {
    const tick = (T0 + s * 1e6) / TICK_US, c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick); assert.ok(c, `a window at ${s}`);
    const e = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * TICK_US / 1e6).entities[E], p = [...e.p] as V3, r = rideOf(e.state, p, T0 + s * 1e6);
    if (r) { const m = layer.drawnMoveAt(r.thing, r.at); if (m) carryPoint(p, partMove(m, r.at, r.goes)); }
    out.push({ s, p, off: p.map((x, i) => x - e.p[i]) as V3 });
  }
  return out;
}
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(...a.map((x, i) => x - b[i]));
/** The most the drawing moves a body from one picture to the next beyond its own way, m, and when. */
const most = (f: ReturnType<typeof sits>) => f.reduce((top, x, i) => { const d = i ? apart(x.off, f[i - 1].off) : 0; return d > top.d ? { d, s: x.s } : top; }, { d: 0, s: 0 });

for (const [name, layer] of [['a see-saw\'s low end', plankDown], ['a raft that rolls', raft]] as const) for (const past of [false, true]) {
  test(`${name}, ${past ? 'looking back' : 'live'}: sitting down and getting up are without a jump, wherever in a part they fall`, () => {
    for (const by of [0, .1, .25, .4]) for (const handLate of [0, .05]) {
      const f = sits(layer(), [{ name: 'souls:sit', start: 2 + by, contact: 2.6 + by }, { name: 'souls:rise', start: 5 + by, contact: 5.5 + by }], past, handLate), top = most(f);
      assert.ok(Math.max(...f.map((x) => Math.hypot(...x.off))) > .15, 'the thing does move whoever is in it');
      assert.ok(top.d < (handLate ? .05 : .03), `${name} (+${by}, ${handLate} s late): ${(top.d * 1000).toFixed(0)} mm between two pictures at ${top.s.toFixed(2)} s`);
      for (const x of f) if (x.s < 2 + by || x.s > 5.6 + by) assert.ok(Math.hypot(...x.off) < 1e-9, `on its own feet at ${x.s.toFixed(2)} s`);
    }
  });
}

test('lying down is a way in too: no jump of the whole way, though its contact may not be known yet when a window is made', () => {
  for (const past of [false, true]) for (const by of [0, .1, .25, .4]) { const top = most(sits(plankDown(), [{ name: 'souls:lie', start: 2 + by, contact: 2.9 + by }], past)); assert.ok(top.d < .13, `+${by}: ${(top.d * 1000).toFixed(0)} mm at ${top.s.toFixed(2)} s`); }
});

test('whoever moves over to another place of the thing they sit in stays in its motion all the while', () => {
  const kind = 'eden:see_saw@1', body = (slot: number, s: number) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at: T0 + s * 1e6, parent: 'w.5', slot, pos: [0, 0, 0] });
  const b = new V2Bridge({ rulesVersion: 'drawn-seat/1' }), layer = raft(), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), S = T0 + 2e6, C = S + 600_000; let seen = 0;
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: kind, entry: Buffer.from(JSON.stringify(seeSaw)) }, { ...world, id: 'w.5', kind, parent: 'w.0', origin: 'e_thing' }, body(1, 0)], removed: [] } } as never);
  for (let n = 0; n < 10; n++) { const from = T0 + n * PART, to = from + PART, here = (t: number) => t >= from && t < to;
    b.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: [], moves: here(S) ? [{ body: 'b.7', name: 'souls:sit', target: 'w.5', run: 'over', start: S, ends: [C, C + 400_000] }] : [], nodes: here(C) ? [body(2, 2.6)] : [] } } as never);
    for (const c of b.view.takes.chunks) if (!got.has(c.fromTick)) got.set(c.fromTick, c); }
  for (let s = 1.6; s < 3.4; s += 1 / 60) { const tick = (T0 + s * 1e6) / TICK_US, c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick)!, e = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * TICK_US / 1e6).entities[E], r = rideOf(e.state, e.p, T0 + s * 1e6);
    assert.equal(r?.goes, 1, `at ${s.toFixed(2)} s`); assert.ok(layer.drawnMoveAt(r!.thing, r!.at)); seen += (e.state.seatMove as { kind?: string } | null)?.kind === 'sit' ? 1 : 0; }
  assert.ok(seen > 30, 'under the record of a sit');
});

test('one broken off runs out from where it is: a rise back into the seat, a sit back onto the feet', () => {
  for (const cut of [5.1, 5.25, 5.45]) {
    const f = sits(plankDown(), [{ name: 'souls:sit', start: 2, contact: 2.5 }, { name: 'souls:rise', start: 5, contact: 5.5, cut }]), top = most(f);
    assert.ok(top.d < .03, `a rise cut at ${cut} s: ${(top.d * 1000).toFixed(0)} mm at ${top.s.toFixed(2)} s`);
    assert.ok(Math.hypot(...f.at(-1)!.off) > .15, 'it sits as before');
  }
  // from the state alone: a sit cut half way, and a rise whose body is out of the seat at once (picked up, sent away)
  const state = (kind: string, seated: boolean) => ({ seatIn: seated ? 'x' : null, seatMove: { kind, start: 0, contact: 500_000, cut: 250_000, in: 'x', at: [0, .5, 0], up: .5 } });
  for (const kind of ['sit', 'rise']) { let was = rideOf(state(kind, kind === 'rise'), [0, 0, 0], 249_000)!.goes; assert.ok(Math.abs(was - .5) < .01);
    for (let us = 250_000; us < 700_000; us += 16_667) { const now = rideOf(state(kind, false), [0, 0, 0], us)?.goes ?? 0; assert.ok(Math.abs(now - was) < .1, `${kind} at ${us}: ${was} to ${now}`); was = now; }
    assert.equal(was, 0); }
});

test('a body in no thing costs nothing, and an old rise does not hide a later ride that has no record of its own', () => {
  assert.equal(rideOf(undefined, [0, 0, 0], 1), null); assert.equal(rideOf({ seatIn: null, seatMove: null }, [0, 0, 0], 1), null);
  const old = { kind: 'rise', start: 0, contact: 500_000, in: 'x', at: [0, .5, 0], up: .5 };
  assert.equal(rideOf({ seatIn: null, seatMove: old }, [0, 0, 0], 9e6), null);
  assert.deepEqual(rideOf({ seatIn: 'y', seatHeight: .4, seatMove: old }, [1, 0, 2], 9e6), { thing: 'y', at: [1, .4, 2], goes: 1 });
});

const rigs = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'casual' | 'woman', height: number) {
  const read = async (file: string) => { const b = await readFile(rigs + '/' + file), l = new GLTFLoader(); l.register(() => ({ name: 'drawn-seat-material', loadMaterial: async () => new THREE.MeshStandardMaterial() })); return l.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name], mesh = await read(wire.mesh); mesh.animations = (await read(wire.clips)).animations; mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
test('on a low end the feet stay on the ground, from sitting down to getting up, and knees and hips are where they were', async () => {
  for (const [name, height] of [['casual', 1.75], ['casual', 2], ['woman', 1.45]] as const) {
    const layer = plankDown(), chunks = [...windowsOf([{ name: 'souls:sit', start: 2, contact: 2.6 }, { name: 'souls:rise', start: 4, contact: 4.5 }]).got.values()].sort((a, b) => a.fromTick - b.fromTick);
    const people = new TakePeople(chunks[0].take as unknown as Take), points: [THREE.SkinnedMesh, number[]][][] = [[], []], who = `${name}, ${height} m`;
    const views = (people as unknown as { humans: HumanViews }).humans, setFrame = views.setFrame.bind(views); views.setFrame = (f, ...more) => setFrame(f.map(({ bodyModel: _, ...b }) => b as never), ...more); // each rig in turn, whatever look the id picks
    people.setTemplates([await template(name, height)]);
    /** The body as drawn at `s`, its feet on the ground or (`sunk`) taken along with the rest of it. */
    const draw = (s: number, sunk: boolean) => {
      const tick = (T0 + s * 1e6) / TICK_US, c = chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
      people.setTake(c.take as unknown as Take); people.setWaterHistory(chunks.map((x) => x.take as unknown as Take));
      const e = people.show((tick - c.fromTick) * TICK_US / 1e6, s).entities[E], h = people.bodyObject(E)!, r = rideOf(e.state, e.p, T0 + s * 1e6), drawn = r && layer.drawnMoveAt(r.thing, r.at);
      if (r && drawn) carry(h, sunk ? partMove(drawn, r.at, r.goes) : bodyMove(drawn, r, layer.drawnMoveOf(r.thing), layer.lightObject(r.thing)!.position.y));
      h.updateMatrixWorld(true);
      if (!points[0].length) h.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw) return; const { skinIndex: at, skinWeight: w } = m.geometry.attributes;
        ['FootL', 'FootR'].forEach((n, side) => { const bone = m.skeleton.bones.findIndex((b) => b.name === n), own: number[] = []; for (let i = 0; i < at.count; i++) if ([0, 1, 2, 3].some((j) => at.getComponent(i, j) === bone && w.getComponent(i, j) > .5)) own.push(i); if (own.length) points[side].push([m, own]); }); });
      const p = new THREE.Vector3(), at = (n: string) => h.getObjectByName(n)!.getWorldPosition(new THREE.Vector3());
      return { soles: points.map((l) => Math.min(...l.flatMap(([m, own]) => own.map((i) => m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld).y)))), joints: ['Hips', 'Head', 'LowerLegL', 'LowerLegR'].map(at), feet: ['FootL', 'FootR'].map(at) };
    };
    let deep = 0, was: THREE.Vector3[] | null = null, step = 0;
    for (let s = 2.05; s < 5.2; s += 1 / 60) {
      const old = draw(s, true), now = draw(s, false), sits = s > 2.6 && s < 4;
      deep = Math.max(deep, -Math.min(...old.soles));
      assert.ok(Math.min(...now.soles) > -.005, `${who}, ${s.toFixed(2)} s: a sole ${(-Math.min(...now.soles) * 1000).toFixed(0)} mm under the ground`);
      if (sits) { assert.ok(Math.max(...now.soles) < .01, `${who}, ${s.toFixed(2)} s: on the ground`); now.joints.forEach((x, i) => assert.ok(x.distanceTo(old.joints[i]) < .005, `${who}, ${s.toFixed(2)} s: joint ${i} moved`)); }
      if (was) step = Math.max(step, ...now.feet.map((x, i) => x.distanceTo(was![i]))); was = now.feet;
    }
    assert.ok(deep > .1, `${who}: with the rest of the body they went ${(deep * 1000).toFixed(0)} mm under it`);
    assert.ok(step < .1, `${who}: a foot moves ${(step * 1000).toFixed(0)} mm between two pictures`);
  }
});

test('feet keep to the ground only where one part of a thing carries the seat, and never where the seat itself is under it', () => {
  const down = new THREE.Matrix4().makeTranslation(0, -.3, 0), ride = { at: [0, .5, 0], goes: 1 };
  assert.equal(bodyMove(down, ride, null, 0).floor, 0); assert.equal(bodyMove(down, ride, down, 0).floor, undefined, 'a boat takes its floor along');
  assert.equal(bodyMove(down, ride, null, .25).floor, undefined, 'a cabin gone down past its thing\'s foot'); assert.equal(bodyMove(down, ride, null, undefined).floor, undefined);
  assert.ok(Math.abs(bodyMove(down, { ...ride, goes: .5 }, null, 0).elements[13] + .15) < 1e-9);
});

test('a part that is squashed takes its sitter along by the seat, all the way in: its size goes to nobody', () => {
  const at = [1, .47, 2], base = .18, squashed = new THREE.Matrix4().makeTranslation(0, base, 0).multiply(new THREE.Matrix4().makeScale(1, .35, 1)).multiply(new THREE.Matrix4().makeTranslation(0, -base, 0));
  const down = (base - at[1]) * (1 - .35), y = (goes: number, p: number[]) => { carryPoint(p, partMove(squashed, at, goes)); return p[1]; };
  for (const height of [0, at[1], 1.4]) for (const goes of [.5, .999, 1]) assert.ok(Math.abs(y(goes, [1.3, height, 2]) - (height + down * goes)) < 1e-6, `${height} m up, ${goes} of the way`);
});
