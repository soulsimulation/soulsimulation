// #9792: a body whose first step comes when the picture is past it (late-step.ts).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { setCarryHeading } from './carry-heading.ts';
import { CATCH_UP, caughtUp, lateStep } from './late-step.ts';
import { toItsLanding, toItsSeat } from './seat-ways.ts';
import { motionAt, positionAt, TICK_US, type Body, type WorldSample } from './takes.ts';

const S = 1_000_000, V = 1400;
/** Stands at x = 0 until 10 s, then walks along x; a sample every 0.2 s, mm. */
const walk = (to = 12): WorldSample[] => [{ at: 5 * S, p: [0, 0, 0] }, ...Array.from({ length: Math.round((to - 10) / 0.2) + 1 }, (_, i): WorldSample => ({ at: 10 * S + i * 200_000, p: [i * 0.2 * V, 0, 0] }))];
const body = (extra: Partial<Body> = {}): Body => ({ entity: 'v2_b', node: 'b.1', soul: 's', name: 'Ada', samples: walk(), heading: 0, ...extra });
const KNOWN = 9.9 * S, HEAD = 10.3 * S;

test('#9792 from where it stood it takes its own steps, faster by CATCH_UP, and is level then', () => {
  const l = lateStep(body(), KNOWN, HEAD)!, b = caughtUp(body(), l), x = (t: number) => positionAt(b.samples, t)![0];
  assert.deepEqual(l, { from: 10 * S, at: HEAD, until: HEAD + 0.3 * S / (CATCH_UP - 1) });
  assert.equal(x(HEAD), 0, 'at the moment it is drawn it has not moved');
  for (let t = HEAD; t < 11.9 * S; t += TICK_US / 3) {
    const at = x(t), next = x(t + TICK_US / 3);
    assert.ok(next >= at && next - at <= CATCH_UP * V * TICK_US / 3 / S + 1e-6, `at ${t / S} s`);
    assert.ok(at <= (t / S - 10) * V + 1e-6, 'never ahead of the world');
    if (t >= l.until + 0.2 * S) assert.ok(Math.abs(at - (t / S - 10) * V) < 1e-6, `level at ${t / S} s`);
  }
  // it is drawn walking as fast as it goes
  assert.ok(Math.abs(motionAt(b.samples, HEAD + 0.1 * S, 0).speed - CATCH_UP * V / 1000) < 1e-6);
});

test('#9792 nothing is late: a step the picture has not come to, one the page had, and a body that stands', () => {
  assert.equal(lateStep(body(), KNOWN, 9.95 * S), undefined);
  assert.equal(lateStep(body(), 10.25 * S, 10.15 * S), undefined, 'the page had this step when it drew it');
  assert.equal(lateStep(body({ samples: [{ at: 5 * S, p: [0, 0, 0] }, { at: 10 * S, p: [0, 0, 0] }] }), KNOWN, HEAD), undefined);
  assert.equal(lateStep(body({ samples: [{ at: 5 * S, p: [0, 0, 0] }, { at: 10 * S, p: [900, 0, 0] }] }), KNOWN, HEAD), undefined, 'one that is put elsewhere is there at once');
});

test('#9792 more of the walk comes: the body goes on as late as it was, and no later', () => {
  const first = body({ samples: walk(10.4) }), l = lateStep(first, KNOWN, HEAD)!;
  assert.equal(lateStep(body(), 10.5 * S, HEAD + 0.05 * S, l), l, 'the same');
  // the picture came to the last step the page had and held the body there: it goes on from there
  const held = lateStep(body(), 10.5 * S, 10.9 * S, l)!, was = caughtUp(first, l), now = caughtUp(body(), held);
  assert.ok(Math.abs(positionAt(was.samples, 10.9 * S)![0] - positionAt(now.samples, 10.9 * S)![0]) < 1, 'no jump');
});

test('#9792 a turn that comes late is turned from there too', () => {
  const turns = [{ at: 9.95 * S, from: 0, to: 1 }], l = lateStep(body({ turns }), KNOWN, HEAD)!;
  assert.equal(l.from, 9.95 * S);
  assert.equal(caughtUp(body({ turns }), l).turns![0]!.at, HEAD);
});

test('#9792 where the world says that the body touches something it is drawn there: it is level by then, or not late at all', () => {
  const sit = (at: number) => ({ kind: 'sit' as const, start: at, contact: at + S, end: at + 2 * S });
  const take = (at: number) => ({ start: at, end: at + S, activity: 'reach', touch: [0, 0, 0] as [number, number, number] });
  const seat = (at: number): WorldSample => ({ at, p: [500, 0, 0], atSlot: true });
  const climb = (at: number) => ({ start: at, line: [[0, 0, 0], [0, 300, 0]], contacts: [{ at, limb: 'hand-left', hold: 0 }, { at: at + S, limb: 'hand-left', hold: 1 }] });
  const soon = 10.4 * S, begun = 10.2 * S;
  for (const [what, at] of [
    ['a sit', (t: number) => body({ seatMoves: [sit(t)] })],
    ['a hand that reaches', (t: number) => body({ gestures: [take(t)] as unknown as Body['gestures'] })],
    ['a climb', (t: number) => body({ holdClimbs: [climb(t)] as unknown as Body['holdClimbs'] })],
    ['a thing it is given', (t: number) => body({ heldEntries: [{ observedAt: t, entries: [] }] })],
    ['a place it stands in', (t: number) => body({ samples: [...walk(10.2).filter((x) => x.at < t), seat(t)] })],
    ['its end', (t: number) => body({ until: t })],
  ] as const) {
    assert.equal(lateStep(at(soon), KNOWN, HEAD)?.until, soon, `${what} 0.1 s on`);
    assert.equal(lateStep(at(begun), KNOWN, HEAD), undefined, `${what} already begun`);
  }
  assert.equal(lateStep(body({ holdClimbs: [climb(8 * S)] as unknown as Body['holdClimbs'] }), KNOWN, HEAD), undefined, 'it stands at the top of a climb and holds on');
  // told only later, it is level by then all the same, from where it is drawn
  const l = lateStep(body(), KNOWN, HEAD)!, sooner = lateStep(body({ seatMoves: [sit(10.6 * S)] }), 10.4 * S, 10.4 * S, l)!;
  assert.equal(sooner.until, 10.6 * S);
  assert.ok(Math.abs(positionAt(caughtUp(body(), sooner).samples, 10.4 * S)![0] - positionAt(caughtUp(body(), l).samples, 10.4 * S)![0]) < 1);
});

test('#9792 a rider that is turned late stays on its ride, and one in a place stays in it', () => {
  // in a cable car that goes 1 m/s along z, or in a standing place: nothing new but the turn
  const on = (t: number): [number, number, number] => [0, 0, (t / S - 5) * 1000], turns = [{ at: 9.95 * S, from: 0, to: 1 }];
  const rider = body({ samples: [{ at: 5 * S, p: [0, 0, 0], on }], turns }), l = lateStep(rider, KNOWN, HEAD)!, b = caughtUp(rider, l);
  assert.ok(l.until > l.at, 'its turn is late');
  for (let t = 9 * S; t < 20 * S; t += TICK_US) assert.deepEqual(positionAt(b.samples, t), on(t), `at ${t / S} s`);
  const placed = body({ samples: [{ at: 5 * S, p: [0, 0, 0], atSlot: true }], turns });
  assert.ok(caughtUp(placed, lateStep(placed, KNOWN, HEAD)!).samples.every((x) => x.atSlot));
});

test('#9792 a move of the hands that the walk breaks off holds nobody back, whichever of the two the world dates first', () => {
  const plain = lateStep(body(), KNOWN, HEAD), wave = (start: number, end: number) => body({ gestures: [{ start, end, activity: 'wave' }] as unknown as Body['gestures'] });
  for (const ticks of [-1, 0, 1, 5]) assert.deepEqual(lateStep(wave(6 * S, 10 * S + ticks * TICK_US), KNOWN, HEAD), plain, `its end ${ticks} ticks after the first step`);
  assert.equal(lateStep(wave(6 * S, HEAD + TICK_US), KNOWN, HEAD), undefined, 'one that is still seen does');
  // up from a seat and off: once the step off has landed
  const rise = (land: number) => body({ seatMoves: [{ kind: 'rise', start: 8 * S, contact: 9 * S, end: 9.3 * S, land }] });
  assert.deepEqual(lateStep(rise(10 * S), KNOWN, HEAD), plain);
  assert.equal(lateStep(rise(10 * S + TICK_US), KNOWN, HEAD), undefined);
});

test('#9792 a body that carries a load with others is not late: the load is where the world has it', () => {
  setCarryHeading((e) => (e === 'v2_b' ? 0 : null));
  try { assert.equal(lateStep(body(), KNOWN, HEAD), undefined); } finally { setCarryHeading(null); }
  assert.ok(lateStep(body(), KNOWN, HEAD));
});

test('#11303 who gets up goes on to where the world said they land when the parts that take them there come late', () => {
  const eased = (u: number) => u * u * (3 - 2 * u), rise = { kind: 'rise' as const, start: 8 * S, contact: 9 * S, end: 9.3 * S, land: 10.4 * S, lands: [1330, 0, -50] as [number, number, number] };
  // the world's own steps: 1.33 m in 1.4 s, eased
  const steps = (to: number): WorldSample[] => [{ at: 5 * S, p: [0, 0, 0], seat: { height: 500, lie: true } as never }, ...Array.from({ length: Math.round((to - 9) / .05) }, (_, i): WorldSample => { const k = eased((i + 1) * .05 / 1.4); return { at: Math.round((9 + (i + 1) * .05) * S), p: [1330 * k, 0, -50 * k] }; })];
  const all = steps(10.4);
  for (const known of [9.05, 9.2, 9.5, 10, 10.35]) { const had = steps(known), drawn = toItsLanding(had, [rise]);
    assert.equal(had.length, steps(known).length); // (what the page keeps stays what the world told)
    for (let t = 9 * S + TICK_US; t < 12 * S; t += 20_000) { const [a, b] = [positionAt(drawn, t)!, positionAt(all, t)!]; assert.ok(Math.hypot(a[0] - b[0], a[2] - b[2]) < 1, `known to ${known} s, at ${t / S}: ${a[0]} mm, the world ${b[0]}`); } }
  // nothing is made up: no landing said, given up, still in the place, or down already
  for (const [s, m] of [[steps(9.5), { ...rise, lands: undefined }], [steps(9.5), { ...rise, cut: 9.4 * S }], [steps(9), rise], [all, rise]] as const) assert.equal(toItsLanding(s as WorldSample[], [m]), s);
});

test('#11713 the way onto a seat is the world\'s own, from its last word of it to the contact; and none is made up', () => {
  const eased = (u: number) => u * u * (3 - 2 * u), seat = { at: 9.6 * S, p: [0, 0, 0] as [number, number, number], seat: { height: 500 } as never }, sit = { kind: 'sit' as const, start: 9 * S, contact: 9.6 * S, end: 10.2 * S, goes: seat };
  const way = (t: number): number => 500 * (1 - eased(Math.min(1, Math.max(0, (t / S - 9) / .6)))), told = (...at: number[]): WorldSample[] => at.map((t) => ({ at: t * S, p: [0, 0, way(t * S)] }));
  for (const had of [told(8, 9.1), told(8, 9.2, 9.4), [...told(8, 9.3), seat]]) for (const thinned of [true, false]) { const drawn = toItsSeat(had, [sit], undefined, thinned);
    for (let t = had.filter((x) => !x.seat).at(-1)!.at; t < 9.6 * S - TICK_US; t += 10_000) assert.ok(Math.abs(positionAt(drawn, t)![2] - way(t)) < 4, `at ${t / S}: ${positionAt(drawn, t)![2]} mm, the world ${way(t)}`); }
  // the history left out the end of the walk: on to where so long a glide begins, then onto the seat
  const far: WorldSample[] = [{ at: 8.5 * S, p: [0, 0, 1260] }, seat]; assert.ok(Math.abs(positionAt(toItsSeat(far, [sit], undefined, true), 9 * S)![2] - 560) < 1);
  // told nothing since it began, live (the world does not glide it); given up; a seat under way; up a line of holds; long since still
  const stood = told(8.9), moving = { ...seat, on: () => [0, 0, 0] as [number, number, number] };
  for (const [s, m, climbs, thinned] of [[stood, sit, undefined, false], [told(9.1), { ...sit, cut: 9.3 * S }, undefined, true], [told(9.1), { ...sit, goes: moving }, undefined, true], [told(9.1), sit, [{ start: 9 * S }], true], [told(5), sit, undefined, true]] as const)
    assert.equal(toItsSeat(s as WorldSample[], [m], climbs as never, thinned), s);
});

for (const [what, deck] of [
  ['a boat, a bus or a wheel under way', (t: number) => [5000 * (t / S - 8), 0, 300 * (t / S - 8)]],
  ['a litter others hold up, and lift', (t: number) => [900 * (t / S - 8), 400 + 250 * Math.sin(t / S), 0]],
] as const) test(`#11713 onto a seat on ${what}: the way is the deck's, with no jump, also from the history`, () => {
  const eased = (u: number) => u * u * (3 - 2 * u), on = (z: number) => (t: number): [number, number, number] => { const d = deck(t); return [d[0], d[1], d[2] + z]; };
  const seat = { at: 9.6 * S, p: on(0)(9.6 * S), seat: { height: 500 } as never, on: on(0) }, sit = { kind: 'sit' as const, start: 9 * S, contact: 9.6 * S, end: 10.2 * S, goes: seat };
  const way = (t: number) => 500 * (1 - eased(Math.min(1, Math.max(0, (t / S - 9) / .6)))), told = (...at: number[]): WorldSample[] => at.map((t) => ({ at: t * S, p: on(way(t * S))(t * S), on: on(way(t * S)) }));
  const jump = (s: WorldSample[], from: number) => { let most = 0; for (let t = from; t < 10 * S; t += 33_333) { const [a, b, d, e] = [positionAt(s, t)!, positionAt(s, t + 33_333)!, deck(t), deck(t + 33_333)]; most = Math.max(most, Math.hypot(...[0, 1, 2].map((i) => b[i]! - a[i]! - (e[i]! - d[i]!)))); } return most; };
  for (const [had, thinned] of [[told(8, 9.1), false], [told(8.8, 9.1), true], [told(8.9), true]] as const) {
    const s = [...had, seat], drawn = toItsSeat(s, [sit], undefined, thinned); assert.ok(jump(s, 9 * S) > 300, 'the world\'s words alone do jump');
    const most = jump(drawn, had.at(-1)!.at); assert.ok(most < 60, `${most} mm in a picture`);
    for (let t = had.at(-1)!.at + TICK_US; t < 9.6 * S; t += TICK_US) { const p = positionAt(drawn, t)!, q = on(way(t))(t); assert.ok(Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) < 4, `at ${t / S}`); }
  }
  // a longer way, of which the history left out the walk: no jump on it either
  const far: WorldSample[] = [{ at: 8.4 * S, p: on(1260)(8.4 * S), on: on(1260) }, seat], walked = toItsSeat(far, [sit], undefined, true); assert.ok(jump(walked, 8.4 * S) < 60, `${jump(walked, 8.4 * S)} mm`);
  // stepping in from ground that stands: the world has no glide there
  // (nor from what others hold up onto a seat that stands)
  const still = { ...seat, p: [0, 0, 0] as [number, number, number], on: () => null }, held: WorldSample[] = [...told(9.1), still]; assert.equal(toItsSeat(held, [{ ...sit, goes: still }], undefined, true), held);
  const ashore: WorldSample[] = [{ at: 9.1 * S, p: [0, 0, 500] }, seat]; assert.equal(toItsSeat(ashore, [sit], undefined, true), ashore);
});
