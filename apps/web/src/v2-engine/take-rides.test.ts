// K4 (0.135): a thing on a course (a balloon) is in the takes, where its course has it, so the camera can follow it and
// the page can frame a ride with it; a Soul in its slot rides with it, standing (bridge.ts, takes.ts).
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import type { HumanViews } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { pedallingFeet, steeringHands } from '../../../../mars/viewer/app/engine-view/recorded-games.ts';
import { recordedTakeChunkSchema } from '@souls/protocol';
import { entityOf, V2Bridge, type CourseAt } from './bridge.ts';
import { drivenThings } from './driven-things.ts';
import { entityId } from './entity-id.ts';
import { setKindEntries } from './kind-entries.ts';
import { DT, TICK_US, TICKS } from './takes.ts';
import type { HistoryTransition, Seeked } from './history-worker.ts';
import { defaultLookOf, entityWithLook } from './take-bodies.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000;
const E = entityWithLook('v2_b_7', defaultLookOf('b.7'));
const rot: [number, number, number, number] = [Q, 0, 0, 0];
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null };
// A balloon at (10, 0, 0) m with a rider's slot 0.3 m forward, 0.1 m up; its course (a stand-in for the replica's) rises
// 1 m a second from T0 and drifts +z 2 m a second.
const balloon = { id: 'w.9', kind: 'eden:balloon@1', parent: 'w.0', slot: null, pos: [10_000_000, 0, 0] as [number, number, number], rot, at: null,
  origin: 'e_festival', slots: [[1, 300, 100, 0, 0, 1]], course: new Uint8Array([1]) };
const courseAt: CourseAt = (_f, t) => { const s = Math.max(0, Number(t) - T0) / 1e6; return [10_000_000n, BigInt(Math.round(s * 1e6)), BigInt(Math.round(s * 2e6)), 0n, 1_000_000n, 2_000_000n]; };
const body = { id: 'b.7', kind: 'souls:body@1', parent: 'w.9', slot: 1, pos: [0, 0, 0] as [number, number, number], rot, at: T0, soul: 'soul-abc-7', name: 'Ada' };
const part = (n: number) => ({ t: 'part' as const, p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [] } });

function ride() {
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  let asked = 0;
  b.onCourse = () => { asked++; b.courseAt = courseAt; };
  b.receive({ t: 'snapshot', s: { nodes: [world, balloon, body], removed: [] } });
  for (let n = 0; n < 12; n++) b.receive(part(n));
  const at = (s: number) => {
    const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
    return { c, f: sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT) };
  };
  return { b, at, asked: () => asked };
}

test('a balloon on its course is a followable thing in the takes, under its old entity id, where the course has it', () => {
  const { at, asked } = ride();
  assert.equal(asked(), 1, 'the course reader is asked for once, when the first node with a course comes');
  for (const s of [1, 2.5, 4]) {
    const { c, f } = at(s), e = f.entities['e_festival'];
    assert.ok(recordedTakeChunkSchema.safeParse(c).success);
    assert.deepEqual(e.p.map((x) => +x.toFixed(3)), [10, s, 2 * s], `at ${s} s`);
    const rec = (c.take as { finalState: { entities: Record<string, { kind: string; carrier?: unknown }> } }).finalState.entities['e_festival'];
    assert.equal(rec.kind, 'vehicle', 'never a stand-in box: the page\'s layers draw it');
    assert.ok(rec.carrier, 'a ride: the page frames its riders with it');
  }
});

test('a Soul in the balloon\'s slot goes up with it, standing at its place and riding, not walking', () => {
  const { at } = ride();
  for (const s of [1, 3]) {
    const r = at(s).f.entities[E];
    assert.deepEqual(r.p.map((x) => +x.toFixed(3)), [10.3, s + 0.1, 2 * s], `at ${s} s: the slot's point on the course`);
    assert.equal(r.activity, 'ride');
    assert.equal((r.state as { seatHeight?: unknown }).seatHeight ?? null, null, 'stands at its place, not sat 0.1 m up');
  }
});

test('before the course reader is in, the balloon and its rider stand where they were placed', () => {
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, balloon, body], removed: [] } });
  for (let n = 0; n < 6; n++) b.receive(part(n));
  const c = b.view.takes.chunks[0], f = sampleTake(c.take as unknown as Take, 0);
  assert.deepEqual(f.entities['e_festival'].p, [10, 0, 0]);
  assert.deepEqual(f.entities[E].p.map((x) => +x.toFixed(3)), [10.3, 0.1, 0]);
});

test('the reader\'s worker posts a course\'s places with each part, and the page reads them without loading the replica', async () => {
  const { coursePlaces } = await import('./course-samples.ts');
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, balloon, body], removed: [] } });
  for (let n = 0; n < 12; n++) {
    const p = part(n).p;
    b.receive({ t: 'part', p: { ...p, courses: coursePlaces(courseAt, [balloon], p.from, p.to) } });
  }
  for (const s of [1, 2.5, 4]) {
    const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
    const f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT);
    assert.deepEqual(f.entities['e_festival'].p.map((x) => +x.toFixed(3)), [10, s, 2 * s], `the balloon at ${s} s`);
    assert.deepEqual(f.entities[E].p.map((x) => +x.toFixed(3)), [10.3, s + 0.1, 2 * s], `its rider at ${s} s`);
  }
});

test('a rowing punt on its course is a `rowing-punt` fixture in the takes, which the take\'s fixture views draw as a punt', () => {
  const punt = { ...balloon, id: 'w.8', kind: 'core:rowing_punt@1220ab', origin: 'e_punt0' };
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.courseAt = courseAt;
  b.receive({ t: 'snapshot', s: { nodes: [world, punt], removed: [] } });
  for (let n = 0; n < 6; n++) b.receive(part(n));
  const rec = (b.view.takes.chunks[0].take as { finalState: { entities: Record<string, { kind: string; def: string; carrier?: unknown }> } }).finalState.entities.e_punt0;
  assert.equal(rec.kind, 'fixture');
  assert.equal(rec.def, 'rowing-punt', 'today\'s def name (mars engine-view fixtures.ts draws it)');
  assert.ok(rec.carrier, 'still a ride');
});

test('two in a ride that has no places of its own and borrows another kind\'s entry stand at its two places, not one inside the other', () => {
  // Eden's launch balloon: a kind drawn its own way, with neither an entry nor places, that names `eden:balloon` (field 27). The world
  // places its riders by that entry
  const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/rides/balloon.json', import.meta.url), 'utf8')) as { slots: Record<string, { at_mm: number[] }> };
  const at = Object.values(entry.slots).map((s) => s.at_mm.map((v) => v / 1000)), own = { ...balloon, kind: 'eden:launch_balloon@1', slots: undefined, fields: { 27: 'eden:balloon' } };
  const two = { ...body, id: 'b.8', slot: 2, soul: 'soul-abc-8', name: 'Bo' }, there = (nodes: object[]) => {
    const b = new V2Bridge({ rulesVersion: 'test/1' }); b.courseAt = courseAt;
    const defined = { ...world, id: 'w.2', kind: 'souls:kind@1', parent: 'w.0', defines: 'eden:balloon', entry: new TextEncoder().encode(JSON.stringify(entry)) };
    b.receive({ t: 'snapshot', s: { nodes: [world, defined, ...nodes] as never, removed: [] } });
    for (let n = 0; n < 6; n++) b.receive(part(n));
    const c = b.view.takes.chunks[0], f = sampleTake(c.take as unknown as Take, 0), y = f.entities['e_festival'].p[1];
    return ['v2_b_7', 'v2_b_8'].map((id) => { const p = f.entities[entityWithLook(id, defaultLookOf(id === 'v2_b_7' ? 'b.7' : 'b.8'))].p; return [p[0] - 10, p[1] - y, p[2]].map((x) => +x.toFixed(3)); });
  };
  assert.deepEqual(there([own, body, two]), [at[0], at[1]], 'each at its own place');
  // a thing with places of its own keeps to them, whatever it borrows
  assert.deepEqual(there([{ ...own, slots: [[1, 400, 300, 0, 0, 1], [2, -400, 300, 0, 0, 1]] }, body, two]), [[0.4, 0.3, 0], [-0.4, 0.3, 0]]);
});

// N14: a cable car at (20, 0, 0) m whose cabin seat (slot 1, declared 0.45 m up) moves with its cabin: its course (a
// stand-in for the replica's) runs +z 1 m a second from T0, 0.45 m up, in the thing's frame.
const cableCar = { id: 'w.6', kind: 'eden:cable_car@1', parent: 'w.0', slot: null, pos: [20_000_000, 0, 0] as [number, number, number], rot, at: null,
  origin: 'e_cablecar', slots: [[1, 0, 450, 0, 0, 1]], seats: { 1: new Uint8Array([2]) } };
const seatAt: CourseAt = (_f, t) => { const s = Math.max(0, Number(t) - T0) / 1e6; return [0n, 450_000n, BigInt(Math.round(s * 1e6)), 0n, 0n, 1_000_000n]; };
const rider = { ...body, parent: 'w.6', slot: 1 };

test('N14: a Soul in a seat that moves with its cabin is carried by the seat, and the page draws a cabin there with it', async () => {
  const { coursePlaces, seatKey } = await import('./course-samples.ts');
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, cableCar, rider], removed: [] } });
  for (let n = 0; n < 12; n++) {
    const p = part(n).p, courses = coursePlaces(seatAt, [cableCar], p.from, p.to);
    assert.ok(courses[seatKey('w.6', 1)], 'the worker posts the seat\'s places');
    b.receive({ t: 'part', p: { ...p, courses } });
  }
  for (const s of [1, 2.5, 4]) {
    const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
    const f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT);
    const cabin = f.entities['e_cablecar#cabin-1'], seated = f.entities[E];
    assert.deepEqual([cabin.p[0], cabin.p[2]].map((x) => +x.toFixed(3)), [20, s], `the cabin at ${s} s`);
    assert.ok(cabin.p[1] < 0.45, 'its floor under the seat');
    assert.deepEqual([seated.p[0], seated.p[2]].map((x) => +x.toFixed(3)), [20, s], `its rider with it at ${s} s`);
    const rec = (c.take as { finalState: { entities: Record<string, { def: string; carrier?: unknown }> } }).finalState.entities['e_cablecar#cabin-1'];
    assert.equal(rec.def, 'ride-cabin', 'drawn as a cabin (WorldRideCars)');
    assert.ok(rec.carrier, 'a ride: the page frames its rider with it');
  }
});

test('#10093: a car is drawn only for a ride that does not have its riders in or on itself', () => {
  // the published entries (vite.test.ts holds that the build hands their `ride` to the page); the seats stand on courses, as a world
  // writes them
  const published = (kind: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/rides/${kind}.json`, import.meta.url), 'utf8')) as object;
  // two seats that go there and back on level ground between `stops`: in an engine's cab, from its one step to its other (Eden's
  // steam engine until #10108), and a creator's tram, whose box is as long as its line
  const cab = (bounds: number[], ...stops: number[][]) => ({ geometry: { bounds_mm: bounds }, points: Object.fromEntries(stops.map((at, i) => [`stop_${i}`, { role: 'stand', at_mm: at }])),
    slots: { one: { admits: 'body', posture: 'sit', at_mm: [500, 980, stops[0][2]], stand: 'stop_0' }, two: { admits: 'body', posture: 'sit', at_mm: [-500, 980, stops[1][2]], stand: 'stop_1' } },
    ride: { seats: ['one', 'two'], stops: ['stop_0', 'stop_1'], returns: true, start: 'ride', speed_mm_s: 2000, ground: 'level' } });
  const rides: Record<string, object> = { cable_car: published('cable_car'), big_wheel: published('big_wheel'), carousel: published('carousel'),
    engine: cab([2240, 5700, 8050], [1900, 0, -2400], [-1900, 0, -2400]), tram: cab([3000, 3200, 41000], [1900, 0, -20000], [1900, 0, 20000]),
    // #11632: built by an older revision, with a ride; the page has today's entry, which names none
    sailboat: JSON.parse(readFileSync(new URL('../../../../content/kinds/vehicles/sailboat.json', import.meta.url), 'utf8')) as object };
  assert.equal('ride' in rides.sailboat, false, "today's sailboat has no ride");
  const b = new V2Bridge({ rulesVersion: 'test/1' }); b.courseAt = seatAt;
  const nodes = Object.entries(rides).map(([kind, e], i) => {
    const slots = Object.values((e as { slots: Record<string, { at_mm: [number, number, number] }> }).slots).map((x, k) => [k + 1, ...x.at_mm, 0, 1]);
    return { ...cableCar, id: `w.${20 + i}`, kind: `test:${kind}@1`, origin: kind, slots, seats: Object.fromEntries(slots.map(([k]) => [k, new Uint8Array([2])])) };
  });
  b.receive({ t: 'snapshot', s: { nodes: [world, ...nodes], removed: [] } });
  let n = 0;
  const drawn = () => {
    for (const to = n + 4; n < to; n++) b.receive(part(n));
    const defs = new Map<string, Set<string>>();
    for (const [id, e] of Object.entries((b.view.takes.chunks.at(-1)!.take as { finalState: { entities: Record<string, { def: string; carrier?: unknown }> } }).finalState.entities)) {
      const [ride, seat] = id.split('#cabin-'); if (!seat) continue;
      assert.ok(e.carrier, `${id}: the page frames its rider with it, car or none`);
      defs.set(ride, (defs.get(ride) ?? new Set()).add(e.def));
    }
    return Object.fromEntries([...defs].map(([ride, d]) => [ride, [...d].join()]));
  };
  const car = 'ride-cabin', own = 'ride-seat';
  assert.deepEqual(drawn(), { cable_car: car, big_wheel: car, carousel: car, engine: car, tram: car, sailboat: car }, 'before the page has the entries, a car');
  setKindEntries(new Map(Object.entries(rides).map(([kind, e]) => [`test:${kind}`, new TextEncoder().encode(JSON.stringify(e))])));
  try {
    // the cable car's cabins and the tram's seats leave the thing, which stays; the wheel's gondolas go round with
    // their riders and hang upright (#11025); the carousel's horses and the engine's cab have theirs.
    // On the same page: that it had no entry a part ago is not remembered as "no ride"
    assert.deepEqual(drawn(), { cable_car: car, big_wheel: own, carousel: own, engine: own, tram: car, sailboat: own });
  } finally { setKindEntries(new Map()); }
});

test('N14: in a still world (no part, only its pointer) the cabin and its rider go on along the course the pointer carries', async () => {
  const { coursePlaces } = await import('./course-samples.ts');
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, cableCar, rider], removed: [] } });
  for (let n = 0; n < 2; n++) {
    const p = part(n).p;
    b.receive({ t: 'part', p: { ...p, courses: coursePlaces(seatAt, [cableCar], p.from, p.to) } });
  }
  // from 1 s on the world writes no part; its pointer says it is quiet up to 6 s, with the courses' places to then
  const to = T0 + 6_000_000;
  const pointer = { newest: 1, newestTo: T0 + 1_000_000, period: 500_000, anchorWorld: to, anchorWallMs: 0, quietUntil: to,
    courses: coursePlaces(seatAt, [cableCar], T0 + 1_000_000, to) };
  b.receive({ t: 'pointer', p: pointer });
  const s = 4, tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
  assert.ok(c, 'the quiet time makes its chunks');
  const f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT);
  assert.deepEqual([f.entities['e_cablecar#cabin-1'].p[2], f.entities[E].p[2]].map((x) => +x.toFixed(3)), [s, s], 'cabin and rider 4 m on, not held at 1 m');
});

// #6812: a ring of three seats that move with their cabins (a ride at (40, 0, 0) m, its seats 13 m round a centre 14.5 m
// up, declared at the bottom and a third of a turn either side): their courses have them a third of a turn on, so the
// seat declared high up (slot 3, 21 m) is at the bottom now.
const R = 13_000, H = 14_500, at3 = (a: number): [number, number] => [Math.round(R * Math.cos(a)), Math.round(H + R * Math.sin(a))];
const rests = [-Math.PI / 2, Math.PI / 6, (5 * Math.PI) / 6].map(at3);
const ringRide = { id: 'w.8', kind: 'eden:round_ride@1', parent: 'w.0', slot: null, pos: [40_000_000, 0, 0] as [number, number, number], rot, at: null,
  origin: 'e_roundride', slots: rests.map(([x, y], i) => [i + 1, x, y, 0, 0, 1]), seats: { 1: new Uint8Array([11]), 2: new Uint8Array([12]), 3: new Uint8Array([13]) } };
const turned: CourseAt = (f) => { const [x, y] = at3([-Math.PI / 2, Math.PI / 6, (5 * Math.PI) / 6][f[0] - 11] + (2 * Math.PI) / 3); return [BigInt(x * 1000), BigInt(y * 1000), 0n, 0n, 0n, 1_000_000n]; };

test('#6812: a rider in a seat carried round its ring sits over its cabin floor wherever the seat is, never under the ground; the ring turns where the world has its seats', async () => {
  const { coursePlaces } = await import('./course-samples.ts');
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, ringRide, { ...body, parent: 'w.8', slot: 3 }], removed: [] } });
  for (let n = 0; n < 4; n++) { const p = part(n).p; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(turned, [ringRide], p.from, p.to) } }); }
  const tick = T0 / TICK_US + Math.round(1 / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
  const f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT), seated = f.entities[E];
  // slot 3 is at the bottom seat's place (0, 1.5 m) now; its cabin floor is the ride's boarding height (1.5 m) under it.
  // The seat is higher than the seated pose reaches from that floor, so the rider sits on the seat's point with its feet
  // 0.3 m over the floor (seat top 1.2 m over its ground point)
  assert.deepEqual([seated.p[0], seated.p[1], seated.p[2], seated.state.seatHeight].map((x) => +(x as number).toFixed(3)), [40, 0.3, 0, 1.2], 'the rider on its seat over its cabin floor at the bottom, not 19.5 m under it');
  const turn = b.seatTurn('e_roundride', T0 + 1_000_000);
  assert.equal(turn?.axis, 'z');
  assert.ok(Math.abs(turn!.angle - (2 * Math.PI) / 3) < 1e-3, `the ring a third of a turn on (${turn?.angle})`);
  assert.equal(b.seatTurn('no-such-thing', T0), null);
});

// #11183: the shipped big wheel stands half a step on, its lowest cars a quarter of a metre up: whoever sits in one has the feet on
// the car's floor, where the entry says they rest, and the seat as high over them as in the car. (They hung out under it.)
test('#11183: a rider on the big wheel has the feet on the floor of its car, in every car', async () => {
  const { coursePlaces } = await import('./course-samples.ts'), kind = said('eden:big_wheel', 'rides/big_wheel.json');
  const e = JSON.parse(new TextDecoder().decode(kind.entry)) as { slots: Record<string, { at_mm: [number, number, number] }>; points: Record<string, { at_mm: number[] }> };
  const seats = Object.values(e.slots).map((x) => x.at_mm), hub = (seats[0][1] + seats[8][1]) / 2, half = Math.PI / 16;
  const on = ([x, y]: readonly number[]): [number, number] => [x * Math.cos(half) - (y - hub) * Math.sin(half), x * Math.sin(half) + (y - hub) * Math.cos(half) + hub];
  const run: CourseAt = (f) => { const [x, y] = on(seats[f[0]]); return [BigInt(Math.round(x * 1000)), BigInt(Math.round(y * 1000)), BigInt(seats[f[0]][2] * 1000), 0n, 0n, 1_000_000n]; };
  const wheel = { id: 'w.11', kind: 'eden:big_wheel@1', parent: 'w.0', slot: null, pos: [40_000_000, 0, 0] as [number, number, number], rot, at: null, origin: 'e_wheel',
    slots: seats.map((p, i) => [i + 1, ...p, 0, 2]), seats: Object.fromEntries(seats.map((_, i) => [i + 1, new Uint8Array([i])])) };
  for (const slot of [1, 5, 9, 16]) {
    const b = new V2Bridge({ rulesVersion: 'test/1' });
    b.receive({ t: 'snapshot', s: { nodes: [world, kind, wheel, { ...body, parent: 'w.11', slot }], removed: [] } } as never);
    for (let n = 0; n < 4; n++) { const p = part(n).p; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(run, [wheel], p.from, p.to) } }); }
    const tick = T0 / TICK_US + Math.round(1 / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!, who = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E];
    const seat = seats[slot - 1], floor = seat[1] - e.points[`floor_${slot}`].at_mm[1];
    assert.equal(+(who.state.seatHeight as number).toFixed(3), floor / 1000, `car ${slot}: the seat over the feet`);
    assert.ok(Math.abs(who.p[1] - (on(seat)[1] - floor) / 1000) < 2e-3, `car ${slot}: the feet at ${who.p[1]} m, the car's floor at ${(on(seat)[1] - floor) / 1000}`);
  }
});

// #11118: a level ring of six (a merry-go-round) turned a quarter as it is placed; each seat declared to face the way it goes
// round, and its course says how far it has turned since. An upright ring's says nothing: a gondola faces as it did.
test('#11118: whoever sits on a ring that says how it turns faces the way it carries them, all the way round', async () => {
  const { coursePlaces } = await import('./course-samples.ts'), six = [0, 1, 2, 3, 4, 5], STEP = Math.PI / 3, S = Math.SQRT1_2 * Q;
  const place = (a: number) => [3_000 * Math.cos(a), 1_500, 3_000 * Math.sin(a)] as const, went = (t: number) => Math.max(0, (t - T0) / 1e6) * 2; // a third of the way round a second
  const ring = { id: 'w.10', kind: 'test:ring@1', parent: 'w.0', slot: null, pos: [40_000_000, 0, 0] as [number, number, number], rot: [Math.round(S), 0, Math.round(S), 0] as typeof rot, at: null,
    slots: six.map((k) => [k + 1, ...place(k * STEP).map(Math.round), (360_000 - 60_000 * k) % 360_000, 1]), seats: Object.fromEntries(six.map((k) => [k + 1, new Uint8Array([k])])) };
  const run = (says: boolean): CourseAt => (f, t) => { const a = went(Number(t)), v = place(f[0] * STEP + a).map((x) => BigInt(Math.round(x * 1000)));
    const yaw = ((-a / Math.PI * 180_000) % 360_000 + 360_000) % 360_000; return [...v, 1n, 0n, 0n, ...(says ? [BigInt(Math.round(yaw)), 0n] : [])]; };
  // one placed by hand before its kind's entry said the turns has rows of its own with none: the entry's count
  const kind = { ...world, id: 'w.9', kind: 'souls:kind@1', parent: 'w.0', defines: ring.kind, entry: new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'test:ring', owner: 'thing', slots: Object.fromEntries(ring.slots.map(([k, x, y, z, yaw]) => [`seat_${k}`, { admits: 'body', posture: 'sit', most: 1, at_mm: [x, y, z], yaw_mdeg: yaw }])) })) };
  const before = { ...ring, slots: ring.slots.map((r) => [...r.slice(0, 4), 0, 1]) };
  for (const [says, nodes] of [[true, [ring]], [false, [ring]], [true, [kind, before]]] as const) for (const slot of [1, 3]) {
    const b = new V2Bridge({ rulesVersion: 'test/1' });
    b.receive({ t: 'snapshot', s: { nodes: [world, ...nodes, { ...body, parent: ring.id, slot }], removed: [] } } as never);
    for (let n = 0; n < 12; n++) { const p = part(n).p; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(run(says), [ring], p.from, p.to) } }); }
    const looks = (s: number) => { const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
      return sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E]; };
    for (const s of [0.5, 1.3, 2.2, 3.1, 4]) {
      const { p, yaw } = looks(s), out = [p[0] - 40, p[2]], r = Math.hypot(...out);
      assert.ok(Math.abs(r - 3) < 0.02, `on the circle at ${s} s: ${r}`);
      const along = (Math.cos(yaw) * -out[1] + Math.sin(yaw) * out[0]) / r;
      if (says) assert.ok(along > 0.999, `seat ${slot} faces the way it goes at ${s} s: ${along}`);
      else if (s > 1) assert.ok(Math.abs(along - Math.cos(2 * s)) < 0.02, `a seat that says nothing faces as it did at ${s} s: ${along}`);
    }
  }
});

// #6812: a body in a thing's slot names that thing in the take (`seatIn`), so the page draws it in the thing's drawn
// frame; and a seat above what the seated pose reaches from the floor is drawn from a raised ground point, so the body
// sits on the world's slot point (a horse), not on the floor under it. A raft here, with a low seat and a high one.
test('a body in a thing\'s slot names the thing; a high seat is sat on at its point, feet off the floor', () => {
  const raft = { id: 'w.5', kind: 'test:raft@1', parent: 'w.0', slot: null, pos: [4_000_000, 0, 2_000_000] as [number, number, number], rot, at: null,
    origin: 'e_raft', slots: [[1, 0, 450, 0, 0, 1], [2, 1000, 1500, 0, 0, 1]], seats: undefined };
  for (const [slot, seatTop, feet] of [[1, 0.45, 0], [2, 1.2, 0.3]] as const) {
    const b = new V2Bridge({ rulesVersion: 'test/1' });
    const sitter = { ...body, parent: 'w.5', slot };
    b.receive({ t: 'snapshot', s: { nodes: [world, raft, sitter], removed: [] } });
    for (let n = 0; n < 6; n++) b.receive(part(n));
    const c = b.view.takes.chunks[0], f = sampleTake(c.take as unknown as Take, 0.5).entities[E]!;
    assert.equal(f.state.seatIn, 'e_raft', `slot ${slot}: in the raft`);
    assert.ok(Math.abs((f.state.seatHeight as number) - seatTop) < 1e-9, `slot ${slot}: seat ${f.state.seatHeight}`);
    // the drawn seat top (ground point + seat height) is the world's slot point
    assert.ok(Math.abs(f.p[1] - feet) < 1e-6 && Math.abs(f.p[1] + seatTop - (slot === 1 ? 0.45 : 1.5)) < 1e-6, `slot ${slot}: ground point ${f.p[1]}`);
  }
});

// #4932: a thing driven over the ground (a bicycle) at (0, 0, 0) m with a Soul in its saddle, 0.8 m up. From T0 + 1 s its
// course (a stand-in for the replica's, a seventh number its yaw) goes +z 2 m a second and turns from ahead (+z) to its
// left hand's side (+x) in 2 s; at T0 + 4 s it is put down at (0, 0, 6) m, turned so.
test('#4932: a Soul in the saddle of a thing that is driven off stays seated, goes and turns with it, and both stay where it is put down', async () => {
  const { coursePlaces, coursesOver } = await import('./course-samples.ts'), { feedBundle } = await import('./history-feed.ts');
  const start = T0 + 1_000_000, end = T0 + 4_000_000;
  const goes: CourseAt = (_f, t) => {
    if (Number(t) < start) throw new Error('before-track-start');
    const s = Math.min(3, (Number(t) - start) / 1e6);
    return [0n, 0n, BigInt(Math.round(s * 2e6)), 0n, 0n, 2_000_000n, BigInt(Math.round(Math.min(1, s / 2) * 90_000))];
  };
  const bicycle = { id: 'w.5', kind: 'eden:bicycle@1', parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null,
    origin: 'e_bicycle', slots: [[1, 0, 800, 0, 0, 1]] };
  const h = Math.round(Math.SQRT1_2 * Q), driven = { ...bicycle, course: new Uint8Array([3]), turns: true as const };
  const put = { ...bicycle, pos: [0, 0, 6_000_000] as [number, number, number], rot: [h, 0, h, 0] as [number, number, number, number], at: end };
  const nodes = [world, bicycle, { ...body, parent: 'w.5', slot: 1 }];
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes, removed: [] } });
  for (let n = 0; n < 16; n++) {
    const p = part(n).p, on = p.to > start && p.from < end;
    b.receive({ t: 'part', p: { ...p, nodes: n === 2 ? [driven] : n === 7 ? [put, nodes[2]] : [], removed: n === 7 ? ['w.5', nodes[2].id] : [], ...(on ? { courses: coursePlaces(goes, [driven], p.from, p.to) } : {}) } });
  }
  // the same looked back at: one bundle of the history, in which it sets out and is put down: the history has it gone and there
  // again in that moment, its rider with it, here a moment after a change of something else
  const past = new V2Bridge({ rulesVersion: 'test/1' }, undefined, TICKS), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
  const rider = nodes[2], change = (at: number, nodes: object[], removed: string[] = []) => ({ at, nodes, removed, samples: [] });
  const transitions = [change(start, [driven]), change(end - 900_000, [world]), change(end, [], [rider.id, 'w.5']), change(end, [put, rider])] as unknown as HistoryTransition[];
  const s = { seq: 1, at: T0, start: T0, length: 8_000_000, next: null, nodes, samples: [], timeline: { from: T0, transitions }, courses: coursesOver(goes, nodes, transitions, T0, T0 + 8_000_000) };
  const take = () => { for (const c of past.view.takes.chunks) got.set(c.fromTick, c); };
  feedBundle(s as unknown as Seeked, past, undefined, take, true, 6 * TICKS * TICK_US);
  for (let t = end; t <= T0 + 8_000_000; t += 500_000) { past.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: t } }); take(); }
  for (const chunks of [b.view.takes.chunks, [...got.values()]]) {
    const at = (s: number) => {
      const tick = T0 / TICK_US + Math.round(s / DT), c = chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
      return sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities;
    };
    for (const [s, z, turned] of [[0.5, 0, 0], [2, 2, 45], [3, 4, 90], [3.9, 5.8, 90], [5, 6, 90]] as const) {
      const e = at(s), who = e[E], thing = e.e_bicycle;
      assert.deepEqual([who.p[0], who.p[2]].map((x) => +x.toFixed(2)), [0, z], `the rider at ${s} s`);
      assert.equal((who.state as { seatHeight?: number }).seatHeight?.toFixed(2), '0.80', `seated at ${s} s`);
      // a body's heading is that of its front from +x toward +z: ahead (+z) is a quarter turn, +x none
      const off = Math.atan2(Math.sin(who.yaw - (90 - turned) * Math.PI / 180), Math.cos(who.yaw - (90 - turned) * Math.PI / 180));
      assert.ok(Math.abs(off) < 0.05, `faces ${turned} degrees round at ${s} s: ${who.yaw}`);
      if (s >= 1 && s < 4) {
        assert.deepEqual([thing.p[0], thing.p[2]].map((x) => +x.toFixed(2)), [0, z], `the thing at ${s} s`);
        assert.ok(Math.abs(thing.yaw + turned * Math.PI / 180) < 0.05, `the thing turned at ${s} s: ${thing.yaw}`);
      }
    }
  }
  assert.deepEqual([...drivenThings()], ['e_bicycle'], 'the layer draws it where the takes have it; a balloon it draws as before');
});

// the past has no layer to ask for a thing by its place: it names each as the layer does
test('#4932: looking back, a creator\'s car and boat and the world\'s own bus go under the names the layer has them by, their riders with them', async () => {
  const { coursesOver } = await import('./course-samples.ts'), { feedBundle } = await import('./history-feed.ts');
  const goes: CourseAt = (f, t) => { const s = (Number(t) - T0) / 1e6; return [BigInt(f[0] * 10_000_000), 0n, BigInt(Math.round(s * 2e6)), 0n, 0n, 2_000_000n, ...(f[0] === 2 ? [] : [0n])]; };
  const thing = (n: number, kind: string, more: { turns?: true; origin?: string } = {}) => ({ id: `w.${40 + n}`, kind, parent: 'w.0', slot: null, pos: [n * 10_000_000, 0, 0] as [number, number, number], rot, at: null, slots: [[1, 0, 800, 0, 0, 1]], course: new Uint8Array([n]), ...more });
  const things = [thing(1, 'eden:open_car@1', { turns: true }), thing(2, 'eden:rowing_boat@1'), thing(3, 'eden:open_bus@1', { turns: true, origin: 'e_fb0fdddd' }), thing(4, 'x:cart@1', { turns: true, origin: 'yard-cart-1' })];
  const nodes = [world, ...things, ...things.map((t, i) => ({ ...body, id: `b.${70 + i}`, soul: `soul-${i}`, parent: t.id, slot: 1 }))];
  const past = new V2Bridge({ rulesVersion: 'test/1' }, undefined, TICKS), got = new Map<number, (typeof past.view.takes.chunks)[number]>();
  const s = { seq: 1, at: T0, start: T0, length: 8_000_000, next: null, nodes, samples: [], timeline: { from: T0, transitions: [] }, courses: coursesOver(goes, nodes, [], T0, T0 + 8_000_000) };
  const take = () => { for (const c of past.view.takes.chunks) got.set(c.fromTick, c); };
  feedBundle(s as unknown as Seeked, past, undefined, take, true, 6 * TICKS * TICK_US);
  for (let t = T0; t <= T0 + 8_000_000; t += 500_000) { past.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: t } }); take(); }
  const tick = T0 / TICK_US + Math.round(3 / DT), c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick)!, e = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities;
  const names = [entityId('w.41'), entityId('w.42'), 'e_fb0fdddd', entityId('w.44')]; // as creator-kinds.ts and the first scene have them
  for (const [i, t] of things.entries()) {
    assert.deepEqual(e[names[i]]?.p.map((x) => +x.toFixed(2)), [(i + 1) * 10, 0, 6], t.kind);
    const rider = e[entityWithLook(`v2_b_${70 + i}`, defaultLookOf(`b.${70 + i}`))];
    assert.deepEqual([rider.p[0], rider.p[2]].map((x) => +x.toFixed(2)), [(i + 1) * 10, 6], `the rider of ${t.kind}`);
  }
  for (const i of [0, 2, 3]) assert.ok(drivenThings().has(names[i]), `the layer is told that ${things[i].kind} is driven`);
});

test('#11015: what stands in a driven thing\'s basket goes and turns with it; what its rider holds is not told as a thing on its way', async () => {
  const { coursePlaces } = await import('./course-samples.ts'), h = BigInt(Math.round(Math.SQRT1_2 * Q));
  // it goes along z at 2 m/s, a quarter turned; the basket is 0.96 m up and 0.62 m before its middle
  const goes: CourseAt = (_f, t) => { const s = (Number(t) - T0) / 1e6; return [0n, 0n, BigInt(Math.round(s * 2e6)), 0n, 0n, 2_000_000n, h]; };
  const at = (id: string, kind: string, parent: string, slot: number | null, more = {}) => ({ id, kind, parent, slot, pos: [0, 0, 0] as [number, number, number], rot, at: null, ...more });
  const driven = at('w.60', 'eden:bicycle@1', 'w.0', null, { slots: [[1, 0, 850, -200, 0, 1], [2, 0, 960, 620, 0, 3]], course: new Uint8Array([3]), turns: true as const });
  const nodes = [world, driven, at('w.61', 'eden:loaf@1', 'w.60', 2), { ...body, parent: 'w.60', slot: 1 }, at('w.62', 'eden:cup@1', body.id, 1), at('w.63', 'eden:bench@1', 'w.0', null)];
  const b = new V2Bridge({ rulesVersion: 'test/1' }); b.receive({ t: 'snapshot', s: { nodes, removed: [] } } as never);
  for (let n = 0; n < 6; n++) { const p = part(n); b.receive({ ...p, p: { ...p.p, courses: coursePlaces(goes, [driven], p.p.from, p.p.to) } } as never); }
  const last = b.view.takes.chunks.at(-1)!, us = last.fromTick * TICK_US, s = (us - T0) / 1e6, e = sampleTake(last.take as unknown as Take, 0).entities;
  const bike = e[entityId('w.60')], loaf = e[entityId('w.61')];
  assert.deepEqual([Math.hypot(loaf.p[0] - bike.p[0], loaf.p[2] - bike.p[2]), loaf.p[1], loaf.yaw - bike.yaw].map((x) => +x.toFixed(3)), [0.62, 0.96, 0], 'in its basket, turned as it is');
  assert.ok(Math.abs(bike.p[2] - 2 * s) < 0.02 && bike.p[2] > 1, 'and the bicycle is well under way');
  assert.deepEqual(['w.62', 'w.63'].map((id) => e[entityId(id)]), [undefined, undefined], 'a cup in the rider\'s hand, a bench beside the road');
  assert.ok(drivenThings().has(entityId('w.61')), 'the layer draws it where the take has it');
  const carriers = (last.take as unknown as { finalState: { entities: Record<string, { carrier?: unknown }> } }).finalState.entities;
  assert.deepEqual(['w.60', 'w.61'].map((id) => !!carriers[entityId(id)].carrier), [true, false], 'nobody rides in a loaf');
});

// The page frames a rider with what the take marks as a carrier, and with nothing else (LiveWorld.tsx, ride-carriers.ts): so every kind that
// carries somebody has the mark, live and looking back, under the name the page looks it up by; what lies in one has not.
test('#11015: every ride of the library is marked as a carrier in the takes, live and looking back, and no load is', async () => {
  const { coursePlaces, coursesOver } = await import('./course-samples.ts'), { feedBundle } = await import('./history-feed.ts'), { isRecordedCarrier, recordedCarriers } = await import('../ride-carriers.ts');
  const dir = new URL('../../../../content/kinds/', import.meta.url), rides: { kind: string; vehicle?: object; ride?: { stops?: string[] } }[] = [];
  for (const f of readdirSync(dir, { recursive: true }) as string[]) if (f.endsWith('.json')) { const e = JSON.parse(readFileSync(new URL(f, dir), 'utf8')); if (e.ride || e.vehicle) rides.push(e); }
  const names = rides.map((e) => e.kind.slice(5));
  for (const k of ['balloon', 'rowing_boat', 'open_car', 'open_bus', 'bicycle', 'cable_car', 'big_wheel', 'carousel']) assert.ok(names.includes(k), k);
  const goes: CourseAt = (_f, t) => [0n, 1_000_000n, BigInt(Math.round((Number(t) - T0) * 2)), 0n, 0n, 2_000_000n];
  const things = rides.flatMap((e, i) => { const own = new Set(e.ride?.stops).size < 2 /* as the engine: between two stops the seats move, else the thing */, id = `w.${100 + 2 * i}`;
    const at = { parent: 'w.0', slot: null, pos: [i * 1e7, 0, 0] as [number, number, number], rot, at: null };
    return [{ ...at, id, kind: `${e.kind}@1`, slots: [[1, 0, 450, 0, 0, 1], [2, 0, 900, 500, 0, 3]], ...(own ? { course: new Uint8Array([1]) } : { seats: { 1: new Uint8Array([1]) } }) },
      ...(own ? [{ ...at, id: `w.${101 + 2 * i}`, kind: 'eden:loaf@1', parent: id, slot: 2, pos: [0, 0, 0] as [number, number, number] }] : [])]; });
  const nodes = [world, ...things], on = things.filter((t) => 'course' in t || 'seats' in t);
  const live = new V2Bridge({ rulesVersion: 'test/1' }); live.receive({ t: 'snapshot', s: { nodes, removed: [] } } as never);
  for (let n = 0; n < 6; n++) { const p = part(n).p; live.receive({ t: 'part', p: { ...p, courses: coursePlaces(goes, on as never, p.from, p.to) } } as never); }
  const past = new V2Bridge({ rulesVersion: 'test/1' }, undefined, TICKS), end = T0 + 8_000_000;
  const s = { seq: 1, at: T0, start: T0, length: 8_000_000, next: null, nodes, samples: [], timeline: { from: T0, transitions: [] }, courses: coursesOver(goes, on as never, [], T0, end) };
  feedBundle(s as unknown as Seeked, past, undefined, () => {}, true, 6 * TICKS * TICK_US);
  for (let t = T0; t <= T0 + 4_000_000; t += 500_000) past.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: t } });
  for (const [when, b] of [['live', live], ['looking back', past]] as const) {
    const take = b.view.takes.chunks.at(-1)!.take as unknown as { entities0?: object; finalState: { entities: object } }, records = { ...take.entities0, ...take.finalState.entities } as Record<string, unknown>;
    for (const t of things) { const name = 'seats' in t ? `${entityOf(t.id)}#cabin-1` : entityId(t.id), load = t.kind === 'eden:loaf@1';
      assert.ok(records[name], `${t.kind} is in the take, ${when}`); assert.equal(isRecordedCarrier(records[name]), !load, `${t.kind}, ${when}`); }
    assert.equal(recordedCarriers(records).length, on.length, when);
  }
});

test('#4932: whoever sits in a thing that is driven faces as it stands, under way, parked, as they get up and after it, also when they stay seated for long or sit down in it again', async () => {
  const { coursePlaces } = await import('./course-samples.ts'), start = T0 + 2_000_000, end = T0 + 5_000_000;
  // `by`: they sit down and get up by the world's records of it, half a second each; else they sit in it from the first and are out at once
  for (const kind of ['eden:open_car@1', 'eden:bicycle@1']) for (const turn of [90, 180]) for (const [up, by] of [[5, false], [7, false], [7, true], [96, true]] as const) {
    const name = `${kind}, turned by ${turn} degrees, up at ${up} s${by ? ' by its record' : ''}`, turned = (s: number) => Math.min(1, Math.max(0, s - 2) / 3) * turn;
    const goes: CourseAt = (_f, t) => {
      if (Number(t) < start) throw new Error('before-track-start');
      const s = Math.min(5, (Number(t) - T0) / 1e6);
      return [0n, 0n, BigInt(Math.round((s - 2) * 2e6)), 0n, 0n, 2_000_000n, BigInt(Math.round(turned(s) * 1000))];
    };
    const thing = { id: 'w.5', kind, parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null, origin: 'e_thing', slots: [[1, 0, 800, 0, 0, 1]] };
    const driven = { ...thing, course: new Uint8Array([3]), turns: true as const }, half = turn * Math.PI / 360;
    const put = { ...thing, pos: [0, 0, 6_000_000] as [number, number, number], rot: [Math.round(Math.cos(half) * Q), 0, Math.round(Math.sin(half) * Q), 0] as [number, number, number, number], at: end };
    const sits = (s: number) => ({ ...body, parent: 'w.5', slot: 1, at: T0 + s * 1e6 }), stands = (s: number, z: number) => ({ ...body, parent: 'w.0', slot: null, pos: [1_000_000, 0, z] as [number, number, number], at: T0 + s * 1e6 });
    const move = (name: string, to: number) => ({ body: 'b.7', name, target: 'w.5', run: `${name}${to}`, start: T0 + (to - 0.5) * 1e6, ends: [T0 + to * 1e6, T0 + (to + 0.3) * 1e6] });
    const b = new V2Bridge({ rulesVersion: 'test/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
    b.receive({ t: 'snapshot', s: { nodes: [world, thing, by ? stands(0, 0) : sits(0)], removed: [] } });
    // what the world says in the half second up to `s`
    const says: Record<number, { nodes: object[]; moves?: object[] }> = { 2.5: { nodes: [driven] }, 5: { nodes: [put, ...(up === 5 ? [stands(5, 6_000_000)] : [])] } };
    if (up > 5) says[up] = { nodes: [stands(up, 6_000_000)], moves: by ? [move('souls:rise', up)] : [] };
    if (by) for (const s of [1, up + 2]) says[s] = { nodes: [sits(s)], moves: [move('souls:sit', s)] };
    for (let n = 0; n < 2 * up + 12; n++) {
      const p = part(n).p, said = says[(n + 1) / 2] as { nodes: []; moves?: [] } | undefined;
      b.receive({ t: 'part', p: { ...p, ...said, ...(p.to > start && p.from < end ? { courses: coursePlaces(goes, [driven], p.from, p.to) } : {}) } });
      for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
    }
    let last: number | null = null;
    for (let tick = T0 / TICK_US + (by ? 20 : 10); tick < T0 / TICK_US + (up + 4) / DT; tick++) {
      const c = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick)!, s = (tick - T0 / TICK_US) * DT;
      const { yaw } = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E];
      const apart = (a: number) => Math.abs(Math.atan2(Math.sin(yaw - a), Math.cos(yaw - a))) * 180 / Math.PI;
      assert.ok(apart((90 - turned(s)) * Math.PI / 180) < 1, `${name}: at ${s.toFixed(2)} s it is turned by ${turned(s).toFixed(0)}, they face ${(90 - yaw * 180 / Math.PI).toFixed(0)}`);
      if (last !== null) assert.ok(apart(last) <= turn / 3 * DT + 1, `${name}: no turn in one frame at ${s.toFixed(2)} s`);
      last = yaw;
    }
  }
});

test('#4932: with a replica from before the headings, which refuses such a course, the thing and whoever is on it stand where the ride began, and both are where it is put down after that', async () => {
  const { coursePlaces, coursesOver } = await import('./course-samples.ts'), { feedBundle } = await import('./history-feed.ts');
  const start = T0 + 1_000_000, end = T0 + 4_000_000, refuses: CourseAt = () => { throw new Error('schedule-malformed: not a course'); };
  const bicycle = { id: 'w.5', kind: 'eden:bicycle@1', parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null,
    origin: 'e_bicycle', slots: [[1, 0, 800, 0, 0, 1]] };
  const h = Math.round(Math.SQRT1_2 * Q), driven = { ...bicycle, course: new Uint8Array([3]), turns: true as const };
  const put = { ...bicycle, pos: [0, 0, 6_000_000] as [number, number, number], rot: [h, 0, h, 0] as [number, number, number, number], at: end };
  const rider = { ...body, parent: 'w.5', slot: 1 }, nodes = [world, bicycle, rider];
  const live = new V2Bridge({ rulesVersion: 'test/1' });
  live.receive({ t: 'snapshot', s: { nodes, removed: [] } });
  for (let n = 0; n < 16; n++) {
    const p = part(n).p, courses = coursePlaces(refuses, p.to > start && p.from < end ? [driven] : [], p.from, p.to);
    assert.deepEqual(courses, {}, 'it has no places to give');
    live.receive({ t: 'part', p: { ...p, nodes: n === 2 ? [driven] : n === 7 ? [put] : [], removed: [], courses } });
  }
  const past = new V2Bridge({ rulesVersion: 'test/1' }, undefined, TICKS), got = new Map<number, (typeof live.view.takes.chunks)[number]>();
  const change = (at: number, nodes: object[], removed: string[] = []) => ({ at, nodes, removed, samples: [] });
  const transitions = [change(start, [driven]), change(end, [], ['w.5']), change(end, [put])] as unknown as HistoryTransition[];
  const s = { seq: 1, at: T0, start: T0, length: 8_000_000, next: null, nodes, samples: [], timeline: { from: T0, transitions }, courses: coursesOver(refuses, nodes, transitions, T0, T0 + 8_000_000) };
  const take = () => { for (const c of past.view.takes.chunks) got.set(c.fromTick, c); };
  feedBundle(s as unknown as Seeked, past, undefined, take, true, 6 * TICKS * TICK_US);
  for (let t = end; t <= T0 + 8_000_000; t += 500_000) { past.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 0, anchorWorld: 0, anchorWallMs: 0, quietUntil: t } }); take(); }
  for (const [name, chunks] of [['live', live.view.takes.chunks], ['the past', [...got.values()]]] as const) {
    const at = (s: number) => {
      const tick = T0 / TICK_US + Math.round(s / DT), c = chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
      return sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities;
    };
    for (const [s, z, turned] of [[0.5, 0, 0], [2, 0, 0], [3.9, 0, 0], [5, 6, 90]] as const) {
      const who = at(s)[E];
      assert.deepEqual([who.p[0], who.p[2]].map((x) => +x.toFixed(2)), [0, z], `${name}: the rider at ${s} s`);
      assert.equal((who.state as { seatHeight?: number }).seatHeight?.toFixed(2), '0.80', `${name}: seated at ${s} s`);
      const off = Math.atan2(Math.sin(who.yaw - (90 - turned) * Math.PI / 180), Math.cos(who.yaw - (90 - turned) * Math.PI / 180));
      assert.ok(Math.abs(off) < 0.05, `${name}: faces as the thing does at ${s} s: ${who.yaw}`);
    }
  }
});

// #4932: the entries of the content, as the world sends them.
const said = (kind: string, file: string) => ({ id: `w.k.${kind}`, kind: 'souls:kind', parent: null, slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null,
  defines: kind, entry: new Uint8Array(readFileSync(new URL(`../../../../content/kinds/${file}`, import.meta.url))) });

test('#4932: the hands of whoever sits where a thing is driven from are on what its entry says it is steered by, standing and under way; nobody else\'s are', async () => {
  const { coursePlaces } = await import('./course-samples.ts');
  const start = T0 + 1_000_000;
  // from T0 + 1 s on, along +z 2 m a second, turning a quarter to +x in the first second
  const goes: CourseAt = (_f, t) => {
    if (Number(t) < start) throw new Error('before-track-start');
    return [0n, 0n, BigInt(2 * (Number(t) - start)), 0n, 0n, 2_000_000n, BigInt(Math.round(Math.min(1, (Number(t) - start) / 1e6) * 90_000))];
  };
  const drawn = (kind: string, file: string, slot: number) => {
    const thing = { id: 'w.5', kind, parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null, origin: 'e_thing' };
    const driven = { ...thing, course: new Uint8Array([3]), turns: true as const };
    const b = new V2Bridge({ rulesVersion: 'test/1' });
    b.receive({ t: 'snapshot', s: { nodes: [world, said(kind, file), thing, { ...body, parent: 'w.5', slot }], removed: [] } } as never);
    for (let n = 0; n < 12; n++) {
      const p = part(n).p;
      b.receive({ t: 'part', p: { ...p, nodes: n === 2 ? [driven] : [], ...(p.to > start ? { courses: coursePlaces(goes, [driven], p.from, p.to) } : {}) } });
    }
    return (s: number) => {
      const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!;
      const e = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities[E];
      return { ...steeringHands(e.state, tick * TICK_US, e.p, e.yaw)!, feet: pedallingFeet(e.state, tick * TICK_US, e.p, e.yaw, new Map()) };
    };
  };
  const near = (a: readonly number[], b: readonly number[]) => a.forEach((x, k) => assert.ok(Math.abs(x - b[k]) < 0.02, `${a} is not ${b}`));
  const bicycle = drawn('eden:bicycle@1', 'vehicles/bicycle.json', 1);
  // its bar is 0.42 m ahead of its middle and 0.95 m up; whoever faces +z has the right hand toward -x
  const still = bicycle(0.8);
  near(still.hands.left!, [0.2, 0.95, 0.42]); near(still.hands.right, [-0.2, 0.95, 0.42]);
  const goesOn = bicycle(3);
  near(goesOn.hands.left!, [0.42, 0.95, 4 - 0.2]); near(goesOn.hands.right, [0.42, 0.95, 4 + 0.2]);
  assert.equal(goesOn.carryWeight, 1);
  // #10414: its feet are on the pedals its entry has on its cranks, each foot on its own side
  near(still.feet!.left, [0.15, 0.345, -0.23]); near(still.feet!.right, [-0.15, 0.345, 0.11]);
  near(goesOn.feet!.left, [-0.23, 0.345, 4 - 0.15]); near(goesOn.feet!.right, [0.11, 0.345, 4 + 0.15]);
  assert.equal(goesOn.feet!.weight, 1);
  const bench = drawn('eden:piano_bench@1', 'music/piano_bench.json', 1)(0.8);
  assert.deepEqual([bench.hands, bench.feet], [undefined, null], 'a bench is driven by nobody');
});

// #10758: a boat floats where it is moored, on a course that stands; steered off, on one that goes, and neither says a heading.
test('#10758: a rowed boat is drawn where the world has it, once it leaves its mooring, and who is in it sits; a balloon\'s rider stands', async () => {
  const { coursePlaces } = await import('./course-samples.ts');
  const start = T0 + 2_000_000, home = [16_000_000, -550_000, 166_000_000] as [number, number, number];
  const goes: CourseAt = (_f, t) => [BigInt(home[0]), BigInt(home[1]), BigInt(home[2] + Math.max(0, Math.round((Number(t) - start) * 1.5))), 0n, 0n, 0n];
  const boat = { id: 'w.5', kind: 'eden:rowing_boat@1', parent: 'w.0', slot: null, pos: home, rot, at: null, origin: 'e_boat', course: new Uint8Array([4]) };
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, said('eden:rowing_boat@1', 'vehicles/rowing_boat.json'), boat, { ...body, parent: 'w.5', slot: 1 }], removed: [] } } as never);
  const play = (from: number, to: number) => { for (let n = from; n < to; n++) { const p = part(n).p; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(goes, [boat], p.from, p.to) } }); } };
  play(0, 4); assert.equal(drivenThings().has('e_boat'), false, 'moored: the layer draws it as it lies');
  play(4, 12); assert.equal(drivenThings().has('e_boat'), true, 'rowed out: where the takes have it');
  for (const [s, gone] of [[1, 0], [4, 3], [5, 4.5]] as const) {
    const tick = T0 / TICK_US + Math.round(s / DT), c = b.view.takes.chunks.find((x) => x.fromTick <= tick && tick < x.toTick)!, f = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities;
    assert.deepEqual(f.e_boat.p.map((x) => +x.toFixed(2)), [16, -.55, 166 + gone], `the boat at ${s} s`);
    const who = f[E], high = (who.state as { seatHeight?: number }).seatHeight;
    assert.equal(who.activity, 'sit', `seated at ${s} s`); assert.ok(high, 'on a seat');
    assert.deepEqual([who.p[0], who.p[1] + high!, who.p[2]].map((x) => +x.toFixed(2)), [16, -.16, +(166.1 + gone).toFixed(2)], `at the oars at ${s} s`);
  }
});

// #11938: the page fetches the old engine's bicycle only for the old engine's own act. Nobody of the new engine is drawn by it or without it.
test('#11938: a rider on the library\'s bicycle sits in its saddle with the feet on its own pedals, drawn the same whether the old engine\'s bicycle is here or not', async () => {
  const { coursePlaces } = await import('./course-samples.ts'), { TakePeople } = await import('../../../../mars/viewer/app/engine-view/take-replay.ts'), { bikesReady, setHumanGround } = await import('../../../../mars/viewer/app/engine-view/humans.ts'), { template } = await import('./hand-reach-fixture.ts');
  const goes: CourseAt = (_f, t) => [0n, 0n, BigInt(Math.round((Number(t) - T0) * 2)), 0n, 0n, 2_000_000n, 0n];
  const bicycle = { id: 'w.80', kind: 'eden:bicycle@1', parent: 'w.0', slot: null, pos: [0, 0, 0] as [number, number, number], rot, at: null, course: new Uint8Array([3]), turns: true as const };
  const b = new V2Bridge({ rulesVersion: 'test/1' }); b.receive({ t: 'snapshot', s: { nodes: [world, said(bicycle.kind, 'vehicles/bicycle.json'), bicycle, { ...body, parent: 'w.80', slot: 1 }], removed: [] } } as never);
  for (let n = 0; n < 8; n++) { const p = part(n).p; b.receive({ t: 'part', p: { ...p, courses: coursePlaces(goes, [bicycle] as never, p.from, p.to) } } as never); }
  const takes = b.view.takes.chunks.map((c) => c.take as unknown as Take).sort((x, y) => x.startTick - y.startTick), people = new TakePeople(takes[0], { heldPicture: () => null }); people.setTemplates([await template('casual')]);
  const views = (people as unknown as { humans: HumanViews }).humans, set = views.setFrame.bind(views); views.setFrame = (s, ...more) => set(s.map(({ bodyModel: _, ...p }) => p as never), ...more); setHumanGround(() => 0);
  try {
    const drawn = () => takes.flatMap((take) => { people.setTake(take); return Array.from({ length: take.ticks }, (_, i) => {
      people.show(i * DT, (take.startTick + i) * DT); people.group.updateMatrixWorld(true);
      const e = people.frame!.entities[E], h = views.bodyObject(E)!, bones: number[] = []; let old = 0;
      h.traverse((o) => { if ((o as { isBone?: boolean }).isBone) bones.push(...o.matrixWorld.elements); }); people.group.traverse((o) => { if (o.name === 'crank') old++; });
      assert.equal(e.activity, 'sit'); assert.equal(old, 0, 'no bicycle of the old engine');
      const [l, r] = ['FootL', 'FootR'].map((n) => h.getObjectByName(n)!.matrixWorld.elements.slice(12, 15)); return { bones, l, r, z: e.p[2] };
    }); });
    const before = drawn(); assert.ok(before.at(-1)!.z - before[0].z > 1.5, 'it is under way');
    // the ankle is a little over and behind its pedal: left one behind, right one ahead, as the entry has them
    for (const d of before.slice(10)) for (const [at, [x, y, z]] of [[d.l, [0.15, 0.345, -0.23]], [d.r, [-0.15, 0.345, 0.11]]] as const) assert.ok(Math.hypot(at[0] - x, at[1] - y, at[2] - (d.z + 0.2 + z)) < 0.15, `a foot on its pedal: ${at}, ${d.z}`);
    await bikesReady(); assert.deepEqual(drawn(), before);
  } finally { people.dispose(); setHumanGround(null); }
});
