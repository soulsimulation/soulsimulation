// #11025: a ride drawn from its published entry turns with its seats: each rider keeps its own gondola or horse all the way round.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/ride-parts.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { buildKit, parseKitArgs } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { setOnPivots, type ModelPart } from '../gen-mesh/model-parts.ts';
import { animate, hasMotion } from '../gen-mesh/motion.ts';
import { kindDef } from './creator-kinds.ts';
import { coursePlaces, placeAt, seatKey, type CourseAt } from './course-samples.ts';
import { needsCar, rideFacts, ringTurn, turningParts } from './seat-turns.ts';

type V3 = [number, number, number];
type Entry = NonNullable<Parameters<typeof turningParts>[0]> & { kind: string; slots: Record<string, { at_mm: V3 }>; ride: { seats: string[] }; looks: { table: { do?: string; part?: string }[] } };
const entry = (name: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/rides/${name}.json`, import.meta.url), 'utf8')) as Entry;
const built = (e: Entry) => {
  const def = kindDef(`${e.kind}@1220abcdef`, new TextEncoder().encode(JSON.stringify(e)))!.def;
  const args = parseKitArgs((def.make as { args: Record<string, unknown> }).args); assert.ok(args.success);
  return { def, obj: buildKit(args.data, { materials: new MaterialLib(), tint: (k, f) => (k && def.palette?.[k]) || f }) };
};
const seats = (e: Entry) => e.ride.seats.map((s) => e.slots[s].at_mm.map((v) => v / 1000) as V3);
/** Where the world has the seats when the ring has gone round by `a`. */
const round = (rests: V3[], axis: 'y' | 'z', a: number) => {
  const hub = new THREE.Vector3(); for (const r of rests) hub.add(new THREE.Vector3(...r)); hub.divideScalar(rests.length);
  return rests.map((r) => new THREE.Vector3(...r).sub(hub).applyAxisAngle(new THREE.Vector3(0, +(axis === 'y'), +(axis === 'z')), a).add(hub).toArray() as V3);
};
const step = (b: ReturnType<typeof built>, rests: V3[], now: V3[]) => {
  b.obj.userData.seatTurn = ringTurn(rests, now) ?? undefined;
  animate(b.obj, { id: 'ride', def: 'x', p: [0, 0, 0] } as never, b.def, 1e9, { y: 0, yaw: 0 }); b.obj.updateMatrixWorld(true);
};

test('#11025: a placed wheel\'s gondolas go all the way round under their riders and hang upright', () => {
  const e = entry('big_wheel'), rests = seats(e), b = built(e);
  assert.ok(hasMotion(b.def)); step(b, rests, rests);
  const cars = b.obj.children.filter((o) => o.userData.role === 'gondola'), [wheel] = b.obj.children.filter((o) => o.userData.role === 'wheel'); assert.equal(cars.length, 16);
  const under = rests.map((r) => cars.reduce((x, y) => (Math.hypot(x.position.x - r[0], x.position.y - r[1]) < Math.hypot(y.position.x - r[0], y.position.y - r[1]) ? x : y)));
  assert.equal(new Set(under).size, 16, 'one gondola each'); const from = rests.map((r, i) => under[i].position.clone().sub(new THREE.Vector3(...r)));
  for (let k = 0; k <= 48; k++) {
    const a = k / 48 * Math.PI * 2, now = round(rests, 'z', a); step(b, rests, now);
    now.forEach((p, i) => { assert.ok(under[i].position.clone().sub(new THREE.Vector3(...p)).distanceTo(from[i]) < 0.02, `seat ${i + 1} at step ${k}`); assert.equal(under[i].rotation.z, 0); });
    assert.ok(Math.abs(Math.sin((wheel.rotation.z - a) / 2)) < 1e-3, `the wheel at step ${k}`);
  }
});

test('#11025: a placed merry-go-round turns with its riders, past the quarter its table says', () => {
  const e = entry('carousel'), rests = seats(e), b = built(e), [wheel] = b.obj.children.filter((o) => o.userData.role === 'wheel');
  const mark = new THREE.Object3D(); mark.position.set(...rests[0]).sub(wheel.position); wheel.add(mark);
  for (let k = 0; k <= 48; k++) {
    const now = round(rests, 'y', k / 48 * Math.PI * 2); step(b, rests, now);
    assert.ok(mark.getWorldPosition(new THREE.Vector3()).distanceTo(new THREE.Vector3(...now[0])) < 0.01, `step ${k}`);
  }
});

test('#11025: the page draws no second car where a ride has its own; a cable car keeps its cabins, and a ride with no turning part says so', () => {
  const car = (e: Entry) => needsCar(rideFacts(e), Object.values(e.slots).map((s) => s.at_mm?.[1]).filter(Number.isFinite));
  assert.deepEqual(['big_wheel', 'carousel', 'cable_car'].map((k) => car(entry(k))), [false, false, true]);
  assert.equal(turningParts(entry('cable_car')), null);
  // its gondolas hang whether or not the table names them; with none of its own, riders on a ring that turns over need a car, as before
  const bare = entry('big_wheel'); (bare.looks as unknown as { shape: { shapes: { role?: string }[] } }).shape.shapes = (bare.looks as unknown as { shape: { shapes: { role?: string }[] } }).shape.shapes.filter((s) => s.role !== 'gondola'); assert.equal(car(bare), true);
  const still = entry('big_wheel'); still.looks.table = []; assert.deepEqual([turningParts(still)?.role, turningParts(still)?.hung, car(still)], ['wheel', true, false]);
});

test('#11606: the platform of a creator\'s own carousel goes round with its riders, though no row of its looks table says so; a wheel at its edge does not', () => {
  const e = entry('carousel'); e.kind = 'yard:whirl'; delete (e.looks as { table?: unknown; model?: unknown }).table; delete (e.looks as { model?: unknown }).model;
  assert.equal(turningParts(e)?.role, 'wheel');
  assert.ok(hasMotion(kindDef('yard:whirl@1220abcdef', new TextEncoder().encode(JSON.stringify(e)))!.def));
  const edge = structuredClone(e) as unknown as { looks: { shape: { shapes: { role?: string; pivot?: number[] }[] } } };
  for (const p of edge.looks.shape.shapes) if (p.role === 'wheel') p.pivot = [4000, 0, 0];
  assert.equal(turningParts(edge as never), null);
});

test('#11025: a hinged door or gate is no turning ring: not on a ride that runs there and back, nor beside one that goes round', () => {
  const hinged = (e: Entry) => { // a gate at the ring's edge that opens about the same axis, named first
    (e.looks as unknown as { shape: { shapes: object[] } }).shape.shapes.push({ kind: 'box', at: [4000, 500, 0], size: [600, 1000, 40], role: 'gate_leaf', pivot: [3700, 500, 0], tint: 'oak' });
    e.looks.table.unshift({ do: 'rotate', part: 'gate_leaf', axis: 'y', when: 'under_way' } as never); return e; };
  assert.equal(turningParts(hinged(entry('carousel')))?.role, turningParts(entry('carousel'))!.role, 'the platform goes round, not the gate');
  const [there, once] = [hinged(entry('carousel')), hinged(entry('carousel'))] as unknown as { ride: { returns: boolean; stops: string[] } }[];
  there.ride.returns = true; once.ride.stops = ['gate', 'gate'];
  assert.deepEqual([there, once].map((e) => turningParts(e as never)), [null, null], 'its seats go there and back, or stay in it');
});

test('#11025: a seat that stands is posted by where it stands, not ten times a second, and is where the world has it all the way', () => {
  const T = 1_000_000_000_000, S = 1_000_000; let asked = 0; // stands, goes 3 m in 2.5 s from 41.3 s on, stands again
  const x = (s: number) => Math.min(3, Math.max(0, (s - 41.3) / 2.5 * 3)), at: CourseAt = (_f, t) => { asked++; const s = (Number(t) - T) / S, goes = s > 41.3 && s < 43.8; return [BigInt(Math.round(x(s) * S)), 0n, 0n, goes ? 1_200_000n : 0n, 0n, 0n]; };
  const seat = coursePlaces(at, [{ id: 'r', seats: { 1: new Uint8Array([1]) } }], T, T + 60 * S)[seatKey('r', 1)]!;
  for (let s = 0; s <= 60; s += 0.05) assert.ok(Math.abs(placeAt(seat, T + s * S)![0] / S - x(s)) < 0.12, `at ${s.toFixed(2)} s`);
  assert.ok(seat.length / 4 < 120 && asked < 260, `${seat.length / 4} places from ${asked} asks, not 601`);
  assert.equal(coursePlaces(at, [{ id: 'r', course: new Uint8Array([1]) }], T, T + 60 * S).r!.length / 4, 601, 'a thing on its own way as before');
});

test('#11169: a merry-go-round of a creator\'s own, drawn by one uploaded file, turns the piece its entry names with its riders; without the row the file stands as it is', () => {
  const e = entry('carousel') as Entry & { looks: { model?: string; shape: unknown } }, rests = seats(e), hub = [0, 1, 2].map((i) => rests.reduce((n, p) => n + p[i], 0) / rests.length * 1000);
  e.kind = 'yard:whirl'; e.looks.model = `upload:1220${'a'.repeat(64)}`; e.looks.shape = { shapes: [{ piece: 'Platform', role: 'wheel', pivot: hub }] };
  const read = (x: Entry) => kindDef(`${x.kind}@1220abcdef`, new TextEncoder().encode(JSON.stringify(x)))!.def, def = read(e);
  assert.equal(def.make.kind, 'mesh'); assert.ok(hasMotion(def));
  const file = new THREE.Group(), deck = new THREE.Object3D(), roof = new THREE.Object3D(), obj = new THREE.Group(); deck.name = 'Platform'; file.add(deck, roof); obj.add(file);
  const mark = new THREE.Object3D(); mark.position.set(...rests[0]); deck.add(mark);
  setOnPivots(obj, file, (def.make as unknown as { parts: ModelPart[] }).parts);
  for (let k = 0; k <= 24; k++) {
    const now = round(rests, 'y', k / 24 * Math.PI * 2); step({ def, obj: obj as never }, rests, now);
    assert.ok(mark.getWorldPosition(new THREE.Vector3()).distanceTo(new THREE.Vector3(...now[0])) < 0.01, `step ${k}`); assert.equal(roof.getWorldQuaternion(new THREE.Quaternion()).y, 0);
  }
  const { shape: _s, ...plain } = e.looks; assert.equal(hasMotion(read({ ...e, looks: plain } as never)), false);
  // its turning piece may have any name a shape's may, also one that is no role of the kit
  for (const role of ['big_deck', 'Platform']) { const own = structuredClone(e); own.looks.shape = { shapes: [{ piece: 'Platform', role, pivot: hub }] }; Object.assign(own, JSON.parse(JSON.stringify(own).replaceAll('"wheel"', `"${role}"`))); const d = read(own); assert.equal(d.make.kind, 'mesh', role); assert.equal((d.make as unknown as { parts: ModelPart[] }).parts[0].role, role); assert.ok(hasMotion(d), role); }
});
