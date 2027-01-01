// #12300: whoever sits in a place holds on where its entry says, and the hands stay there while the thing goes round or tilts.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/seat-holds.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from '../people/character-wire.ts';
import { templateFromGltf } from '../people/people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from '../people/humans.ts';
import { sampleTake } from '../replay/take/replay.ts';
import type { Take } from '../replay/take/types.ts';
import { steeringHands } from '../things/recorded-games.ts';
import { roundAt, seatHolds } from '../things/round-thing.ts';
import { V2Bridge, type CourseAt } from './bridge.ts';
import { coursePlaces } from './course-samples.ts';
import { bodySlotsOf, defaultLookOf, entityWithLook } from './take-bodies.ts';
import { DT, TICK_US } from './takes.ts';

type P3 = [number, number, number];
type Entry = { kind: string; slots: Record<string, { at_mm: P3; yaw_mdeg?: number; most?: number; posture?: string }>; points: Record<string, { role: string; at_mm: P3; plays?: string }>; looks: { shape: { shapes: Record<string, unknown>[] } } };
const kinds = new URL('../../../../content/kinds/', import.meta.url), read = (f: string) => JSON.parse(readFileSync(new URL(f, kinds), 'utf8')) as Entry;
const Q = 2 ** 30, T0 = 1_000_000_000_000, E = entityWithLook('v2_b_7', defaultLookOf('b.7')), rot = [Q, 0, 0, 0];
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null }, body = { ...world, id: 'b.7', kind: 'souls:body@1', at: T0, soul: 'soul-abc-7', name: 'Ada' };
const carousel = read('rides/carousel.json'), seesaw = read('play/see_saw.json');
/** One turn of the ring, s: as the kind's own speed has it (its seats 3 m from the middle). */
const TURN = 2 * Math.PI * 3000 / 1257;

/** Whoever sits in place `slot` of a thing, at `s` seconds; its seats go round its middle, one turn in `TURN`, when `goes`. */
function sitting(e: Entry, slot: number, goes: boolean, seconds: number) {
  const places = Object.values(e.slots), kind = { ...world, id: 'w.9', kind: 'souls:kind', defines: e.kind + '@1', entry: new TextEncoder().encode(JSON.stringify(e)) };
  const thing = { ...world, id: 'w.10', kind: e.kind + '@1', parent: 'w.0', origin: 'e_thing', pos: [40_000_000, 0, 0], slots: places.map((p, i) => [i + 1, ...p.at_mm, p.yaw_mdeg ?? 0, 1]), ...(goes ? { seats: Object.fromEntries(places.map((_, i) => [i + 1, new Uint8Array([i])])) } : {}) };
  const turn = (t: number) => Math.max(0, (t - T0) / 1e6) / TURN * 2 * Math.PI;
  const run: CourseAt = (f, t) => { const a = turn(Number(t)), [x, y, z] = places[f[0]].at_mm, c = Math.cos(a), n = Math.sin(a), yaw = a / Math.PI * 180_000 % 360_000;
    return [BigInt(Math.round((x * c + z * n) * 1000)), BigInt(y * 1000), BigInt(Math.round((z * c - x * n) * 1000)), 1n, 0n, 0n, BigInt(Math.round(yaw)), 0n]; };
  const b = new V2Bridge({ rulesVersion: 'holds/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
  b.receive({ t: 'snapshot', s: { nodes: [world, kind, thing, { ...body, parent: 'w.10', slot }], removed: [] } } as never);
  for (let n = 0; n < seconds * 2 + 4; n++) {
    const p = { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [] };
    b.receive({ t: 'part', p: goes ? { ...p, courses: coursePlaces(run, [thing] as never, p.from, p.to) } : p } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return (s: number) => {
    const us = T0 + s * 1e6, tick = us / TICK_US, c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick)!; assert.ok(c, `a take at ${s} s`);
    const who = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E]!, a = goes ? turn(us) : 0;
    /** A point of the thing (mm) where the world has it now, m. */
    const at = (p: readonly number[]) => new THREE.Vector3(...p as P3).multiplyScalar(1 / 1000).applyAxisAngle(new THREE.Vector3(0, 1, 0), a).add(new THREE.Vector3(40, 0, 0));
    return { who, at, on: steeringHands(who.state, us, who.p, who.yaw) };
  };
}
/** The entry's contact for each hand of a place. */
const contacts = (e: Entry, slot: string) => { const n = slot.split('_')[1], [l, r] = ['left', 'right'].map((s) => Object.entries(e.points).find(([k, p]) => p.role === 'contact' && k.endsWith(`_${n}_${s}`))![1].at_mm); return { left: l, right: r }; };

async function template(name: 'casual' | 'punk' | 'woman', height: number) {
  const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public-assets/modular/environment/', import.meta.url)), wire = CHARACTER_WIRE[name];
  const load = async (file: string) => { const b = readFileSync(dir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const mesh = await load(wire.mesh); mesh.animations = (await load(wire.clips)).animations; mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
const BODIES = [['casual', 1.45], ['casual', 1.75], ['punk', 2], ['woman', 1.45], ['woman', 1.95]] as const;

test('the rule reads holds only where an entry has a pair of contacts on something round, one to each side of a sitter', () => {
  const held: string[] = [], walk = (dir: string) => { for (const f of readdirSync(new URL(dir, kinds), { withFileTypes: true })) { if (f.isDirectory()) { walk(`${dir}${f.name}/`); continue; } if (!f.name.endsWith('.json')) continue;
    const e = read(dir + f.name); for (const s of Object.values(e.slots ?? {})) if (seatHolds(e, s)) { held.push(e.kind); break; } } };
  walk(''); assert.deepEqual(held.sort(), ['eden:carousel', 'eden:see_saw', 'eden:swings'], 'no table, drum, wheel or oar is held so by chance');
  // a boat's two oars stay its levers'; one contact, two on one side, one on nothing round, or one out of reach is no pair
  const boat = read('vehicles/rowing_boat.json'); for (const s of Object.values(boat.slots)) assert.equal(seatHolds(boat, s), null);
  const own = (at: P3[], yaw = 0) => seatHolds({ points: Object.fromEntries(at.map((p, i) => [`p${i}`, { role: 'contact', at_mm: p }])), looks: { shape: { shapes: [{ kind: 'cyl', at: [0, 1000, 300], r: 20, h: 1000 }] } } }, { posture: 'sit', at_mm: [0, 500, 0], yaw_mdeg: yaw });
  assert.ok(own([[20, 900, 300], [-20, 1000, 300]]));
  for (const none of [[[20, 900, 300]], [[20, 900, 300], [20, 1000, 300]], [[20, 900, 300], [-300, 900, 300]], [[20, 900, 300], [-20, 400, 300]]] as P3[][]) assert.equal(own(none), null, `${none}`);
  assert.equal(own([[20, 900, 300], [-20, 1000, 300]], 180_000), null, 'nobody holds on behind their back');
});

test('part of a rim is round only as far as it is drawn', () => {
  const loop = [{ kind: 'torus', at: [0, 720, 0], r: 150, r2: 25, arc: 180_000 }];
  assert.deepEqual(roundAt(loop, [0, 870, 0])!.at.map(Math.round), [0, 870, 0]); assert.equal(roundAt(loop, [0, 570, 0]), null, 'nothing is drawn below');
  assert.deepEqual(roundAt(loop, [150, 690, 0])!.at.map(Math.round), [150, 720, 0], 'its end is the nearest');
});

test('over a whole turn each hand\'s goal is at the contact the world has there, in every place', () => {
  let worst = 0;
  Object.keys(carousel.slots).forEach((name, i) => { const see = sitting(carousel, i + 1, true, TURN + 1), c = contacts(carousel, name);
    for (let s = .6; s < TURN + .6; s += TURN / 90) { const { at, on } = see(s); assert.ok(on?.rounds?.left && on.rounds.right, `${name} holds on at ${s} s`);
      for (const h of ['left', 'right'] as const) { const r = on.rounds[h]!, p = at(c[h]), d = p.clone().sub(new THREE.Vector3(...r.at)), a = new THREE.Vector3(...r.along);
        worst = Math.max(worst, Math.abs(d.dot(a)), Math.abs(d.addScaledVector(a, -d.dot(a)).length() - r.r)); } } });
  assert.ok(worst < .005, `a goal ${(worst * 100).toFixed(2)} cm from its contact`);
});

test('a hold out of reach stretches nobody: the arm keeps its length and hangs, as without a hold', async () => {
  setHumanGround(() => 0); try { for (const [name, height] of BODIES) {
    const pose = (far: number | null) => { const at = (x: number): P3 => [x, .9, far!], views = new HumanViews(); views.setTemplates([T]);
      for (let s = 0; s < 1; s += 1 / 30) { views.setFrame([{ id: 'rider', p: [0, 0, 0], yaw: Math.PI / 2, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: .5, activityAge: 9 + s, ...(far === null ? {} : { hands: { left: at(.02), right: at(-.02) }, rounds: { left: { at: at(0), along: [0, 1, 0], r: .02 }, right: { at: at(0), along: [0, 1, 0], r: .02 } }, carryWeight: 1 }) } as unknown as SampledHuman], 9 + s); views.render(1); }
      const root = views.bodyObject('rider')!; root.updateMatrixWorld(true); const P = (n: string) => root.getObjectByName(n)!.getWorldPosition(new THREE.Vector3());
      const out = { long: ['L', 'R'].map((x) => P('UpperArm' + x).distanceTo(P('LowerArm' + x)) + P('LowerArm' + x).distanceTo(P('Wrist' + x))), wrists: ['L', 'R'].map((x) => P('Wrist' + x)) }; views.clear(); return out; }, T = await template(name, height);
    const free = pose(null), near = pose(.4), off = pose(2.5);
    for (const i of [0, 1]) { assert.ok(Math.abs(near.long[i] - free.long[i]) < .001 && Math.abs(off.long[i] - free.long[i]) < .001, `${name}, ${height}: an arm is as long as it was`); assert.ok(near.wrists[i].distanceTo(free.wrists[i]) > .1, 'within reach it goes there'); }
    assert.ok(Math.max(...off.wrists.map((w) => w.z)) < .9, `${name}, ${height}: nobody reaches out for it`);
  } } finally { setHumanGround(null); }
});

/** What main had before this rule, from its own reading of the same entries. */
const WERE: [string, string, object][] = [
  ["vehicles/bicycle.json", "saddle", {"holds": [0, 950, 420], "rounds": [[200, 950, 420], [-200, 950, 420]]}],
  ["vehicles/open_car.json", "driver", {"holds": [400, 1140, 600], "rounds": [[570, 1140, 600], [230, 1140, 600]]}],
  ["vehicles/open_bus.json", "seat_4", {"holds": [700, 1290, 4620], "rounds": [[900, 1290, 4620], [500, 1290, 4620]]}],
  ["vehicles/rowing_boat.json", "oars", {"levers": [[425, 623, -407], [-425, 623, -407]]}],
  ["play/swings.json", "swing_1", {"holds": [-700, 1340, 0], "rounds": [[-440, 1340, 0], [-960, 1340, 0]]}],
  ["scenery/sea_swing.json", "swing_2", {"holds": [800, 1340, 0], "rounds": [null, null]}],
];

test('whoever rows, drives, cycles or swings holds on exactly where they did', () => {
  const at = (f: string, slot: string) => { const e = read(f), i = Object.keys(e.slots).indexOf(slot) + 1, p = bodySlotsOf(e).find((x) => x.row[0] === i)!; return { holds: p.holds, levers: p.levers?.map((l) => l[1]), rounds: p.rounds?.map((r) => r && r.at.map(Math.round)) }; };
  for (const [f, slot, was] of WERE) assert.deepEqual(at(f, slot), { holds: undefined, levers: undefined, rounds: undefined, ...was }, `${f} ${slot}`);
});

for (const [what, e, goes, slots] of [['a merry-go-round over a whole turn', carousel, true, [1, 2, 5]], ['a see-saw, whose seats face each other', seesaw, false, [1, 2]]] as const)
  test(`#12300: bodies of several sizes have both hands on what they hold: ${what}`, async (t) => {
    setHumanGround(() => 0); const free = structuredClone(e) as Entry; for (const k of Object.keys(free.points)) if (free.points[k].role === 'contact') delete free.points[k];
    try { for (const [name, height] of BODIES) {
      const far = { before: [] as number[], now: [] as number[] }; let high = -Infinity;
      for (const [when, entry] of [['before', free], ['now', e]] as const) for (const slot of slots) {
        const see = sitting(entry, slot, goes, goes ? TURN + 1 : 4), c = contacts(e, Object.keys(e.slots)[slot - 1]), views = new HumanViews(); views.setTemplates([await template(name, height)]);
        try { for (let s = .6, n = 0; s < (goes ? TURN + .6 : 2); s += 1 / 15, n++) {
          const { who, at, on } = see(s);
          views.setFrame([{ id: 'rider', p: who.p, yaw: who.yaw, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: who.state.seatHeight, activityAge: 9 + s, ...on } as unknown as SampledHuman], 9 + s); views.render(1);
          if (n < 15) continue; // the first second: the hands are on their way
          for (const arm of views.bones('rider').rider.arms) { far[when].push(new THREE.Vector3(...arm.palm as P3).distanceTo(at(c[arm.side]))); if (when === 'now') high = Math.max(high, arm.palm[1] - arm.shoulder[1]); }
        } } finally { views.clear(); }
      }
      const cm = (x: number[]) => `${(Math.min(...x) * 100).toFixed(1)} to ${(Math.max(...x) * 100).toFixed(1)} cm`;
      t.diagnostic(`${name}, ${height} m: the palm's middle from its contact, before ${cm(far.before)}, now ${cm(far.now)}`);
      assert.ok(Math.max(...far.now) < .075, `${name}, ${height}: ${cm(far.now)}`);
      assert.ok(high < -.05, `${name}, ${height}: hands at the chest, not before the face: ${(high * 100).toFixed(1)} cm over the shoulder`);
    } } finally { setHumanGround(null); }
  });

test('a rider far off or out of the view is posed as seldom as anybody seated there, near as often as the page draws', async () => {
  setHumanGround(() => 0); try {
    const T = await template('casual', 1.75), at = (x: number, left: number): P3 => [x + .3, 1, left], view = new THREE.PerspectiveCamera(50, 1, .1, 500); view.position.set(0, 1.5, 0); view.lookAt(1, 1.5, 0); view.updateMatrixWorld(true);
    const frustum = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(view.projectionMatrix, view.matrixWorldInverse));
    const posed = (x: number, rider?: true) => { const views = new HumanViews(); views.setTemplates([T]); views.viewer = { eye: view.position, frustum, nearM: 40, farM: 90 }; let n = 0;
      for (let f = 0; f < 72; f++) { views.setFrame([{ id: 'a', p: [x, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: .5, activityAge: 9 + f / 60, ...(rider === undefined ? {} : { hands: { left: at(x, -.02), right: at(x, .02) }, rounds: { left: { at: at(x, 0), along: [0, 1, 0], r: .02 }, right: { at: at(x, 0), along: [0, 1, 0], r: .02 } }, carryWeight: 1, rider }) } as unknown as SampledHuman], 9 + f / 60); views.render(1); if (f >= 8 && views.posedOnLastDraw('a')) n++; }
      views.clear(); return n; };
    assert.equal(posed(20, true), 64, 'near: in every picture');
    for (const x of [60, 150, -8, -60]) assert.equal(posed(x, true), posed(x), `${x} m: as without a hold`);
    assert.ok(posed(150, true) <= 16 && posed(-60, true) <= 1);
  } finally { setHumanGround(null); }
});
