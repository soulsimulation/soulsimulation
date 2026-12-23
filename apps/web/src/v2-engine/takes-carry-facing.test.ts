// A carrier is drawn turned the way the world has it, not the way it walks: the world keeps a body holding a carried
// load turned to its hold. Seen on the served page (carry proof, attempt 9): walking, each carrier turned the way it
// walked and a hand left its contact (worst 0.56 and 0.88 m).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { chunkOf, motionAt, TICK_US, type Body } from './takes.ts';
import { setCarryHeading } from './carry-heading.ts';
import { V2Bridge } from './bridge.ts';
import { CarriedParts, bundledEntries } from './take-parts.ts';
import { setCarryPage, setNativeBodyEntities } from './carry-page.ts';

const FROM = 1000, t0 = FROM * TICK_US;
/** Walks +x at 1 m/s for 2 s, then stands. Travel heading 0. */
const walker = (entity: string): Body => ({ entity, soul: 'soul-' + entity, name: entity, heading: 1,
  samples: Array.from({ length: 11 }, (_, i) => ({ at: t0 + i * 200_000, p: [10_000 + i * 200, 0, 5_000] as [number, number, number] })) });
const frame = { rulesVersion: 'test/1', datetime: '2026-06-01T12:00:00.000Z' };
const HOLD = Math.PI / 2; // the world has the carrier turned to its hold, square to the way it walks

test('a body holding a native carry keeps the world\'s turn while it walks and after it stops; another body, and the same body before and after the carry, face their travel', () => {
  const ada = walker('v2_a_1'), bo = walker('v2_a_2');
  // Ada holds a load from 0.5 s to 3 s; Bo never does.
  setCarryHeading((entity, t) => entity === 'v2_a_1' && t >= t0 + 500_000 && t < t0 + 3_000_000 ? HOLD : null);
  try {
    const take = chunkOf([ada, bo], FROM, frame).take as unknown as Take;
    const yaw = (id: string, secs: number) => sampleTake(take, secs).entities[id];
    assert.ok(Math.abs(yaw('v2_a_1', 0.25).yaw) < 0.002, 'before the carry it faces the way it walks');
    for (const secs of [0.5, 0.75, 0.95]) {
      const a = yaw('v2_a_1', secs);
      assert.ok(Math.abs(a.yaw - HOLD) < 0.002, `carrying at ${secs} s: yaw ${a.yaw}`);
      assert.equal(a.activity, 'walk', 'it still walks');
      assert.ok(Math.abs((a.speed ?? 0) - 1) < 0.03, 'at its own speed');
      assert.ok(Math.abs(yaw('v2_a_2', secs).yaw) < 0.002, 'a body that holds nothing faces the way it walks');
    }
    const later = chunkOf([ada, bo], FROM + 50, frame).take as unknown as Take; // 2.5 s on: both stopped, Ada still holds
    assert.ok(Math.abs(sampleTake(later, 0.2).entities.v2_a_1.yaw - HOLD) < 0.002, 'standing with the load it keeps the world\'s turn');
    assert.ok(Math.abs(sampleTake(later, 0.2).entities.v2_a_2.yaw) < 0.002);
    assert.ok(Math.abs(sampleTake(later, 0.8).entities.v2_a_1.yaw) < 0.002, 'the load let go, it is the way it last walked again');
  } finally { setCarryHeading(null); }
  const unset = chunkOf([ada], FROM, frame).take as unknown as Take;
  assert.ok(Math.abs(sampleTake(unset, 0.75).entities.v2_a_1.yaw) < 0.002, 'no carry feed: every body as before');
});

test('motionAt: the carried heading replaces only the heading; a seated body keeps its seat\'s', () => {
  const s = walker('x').samples;
  assert.deepEqual(motionAt(s, t0 + 300_000, 1, [], HOLD), { speed: motionAt(s, t0 + 300_000, 1).speed, heading: HOLD });
  assert.equal(motionAt(s, t0 + 300_000, 1, [], null).heading, 0);
  assert.equal(motionAt(s, t0 + 9_000_000, 1, [], HOLD).heading, HOLD);
  const seated = [{ at: t0, p: [0, 0, 0] as [number, number, number], seat: { height: 450, heading: 2 } as never }];
  assert.equal(motionAt(seated, t0 + 1, 1, [], HOLD).heading, 2);
});

// #9319: the world turns a body to its hold in the very tick it takes hold (seen on the page: 179 degrees in one tick, both
// carriers). It stands at its end, holds for 2 s, lets go and walks away; every chunk is made as the live page makes it, with
// no more of the hold than the world has said by then (parts of half a second, chunks 300 ms behind them).
// `quiet`: a still world writes no part, its pointer says every 100 ms up to when nothing happens, this many ms off the grid of
// the parts: a chunk may then be made knowing 300 ms past its end and no more, and a turn that should have begun in it begins where
// it ends (#9799: `drawnTo`, which the live page keeps).
// `again`: it has let go of another load and stands there still (#9733).
const RATE = 22.6 * Math.PI / 180; // TURN_RATE at the middle of its ease, a tick
const HURRIED = 30 * Math.PI / 180; // half round in the 350 ms that such a chunk leaves it at the least
for (const again of [false, true]) for (const quiet of [undefined, 0, 30, 60, 90]) for (const wide of [40, 90, -90, 135, 179, -120, -179]) for (const phase of [1, 4, 7, 8, 9, 10]) {
  test(`${again ? '#9733: a body that stands where it let go' : '#9319: a body'} turned ${wide} degrees by its hold, ${phase * 50} ms into a part${quiet === undefined ? '' : `, in a world still before it (${quiet} ms off the grid)`}: turned by the hold, at the page's own rate, and from there when it walks off`, () => {
    const hold = t0 + 2_000_000 + phase * TICK_US, free = hold + 2_000_000, to = wide * Math.PI / 180, own = { from: 0, to };
    const at = (x: number): [number, number, number] => [10_000 + x, 0, 5_000];
    const samples = [{ at: t0 - 1_000_000, p: at(-1000) }, { at: t0, p: at(0) }, { at: free, p: at(0) },
      ...Array.from({ length: 10 }, (_, i) => ({ at: free + (i + 1) * 200_000, p: at((i + 1) * 200) }))];
    let known = -Infinity, drawn = -Infinity;
    setCarryHeading((_, t) => known >= hold && t >= hold && t < free ? to : again && t < hold ? { stands: 0 } : again && t <= free + TICK_US ? { stands: to } : null);
    try {
      const yaws: [number, number][] = [], ends: [number, number][] = [];
      for (let from = FROM; from < FROM + 130; from += 10) {
        const need = (from + 10) * TICK_US + 300_000, still = quiet === undefined ? Infinity : t0 + quiet * 1000 + Math.ceil((need - t0 - quiet * 1000) / 100_000) * 100_000;
        known = still < hold ? still : Math.ceil(need / 500_000) * 500_000;
        if (known >= hold && drawn === -Infinity) drawn = from * TICK_US;
        const body: Body = { entity: 'v2_c_1', soul: 's', name: 'C', heading: 0, samples: samples.filter((s) => s.at <= known), turns: known >= hold ? [{ at: hold, ...own }] : [] };
        const take = chunkOf([body], from, { ...frame, drawnTo: () => drawn }, 10).take as unknown as Take;
        for (let k = 0; k < 10; k++) yaws.push([(from + k) * TICK_US, sampleTake(take, k * TICK_US / 1e6).entities.v2_c_1.yaw]);
        ends.push([(from + 10) * TICK_US, sampleTake(take, .5).entities.v2_c_1.yaw]);
      }
      const apart = (a: number, b: number) => Math.abs(((a - b) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI);
      // (half round takes 600 ms at the page's rate, more than such a chunk may leave it)
      const most = quiet === undefined || Math.abs(wide) <= 135 ? RATE : HURRIED;
      for (let i = 1; i < yaws.length; i++) assert.ok(apart(yaws[i][1], yaws[i - 1][1]) <= most, `${Math.round(apart(yaws[i][1], yaws[i - 1][1]) * 180 / Math.PI)} degrees in the tick ${(yaws[i][0] - hold) / 1000} ms from the hold`);
      for (const [t, yaw] of ends.slice(0, -1)) assert.ok(apart(yaw, yaws.find(([at]) => at === t)![1]) < 0.002, `a chunk begins as the one before it ended (${(t - hold) / 1000} ms from the hold)`);
      for (const [t, yaw] of yaws) if (t >= hold && t < free) assert.ok(apart(yaw, to) < 0.002, `held, it faces the world's way (${(t - hold) / 1000} ms)`);
      assert.ok(apart(yaws.at(-1)![1], 0) < 0.002, 'and its travel once it has walked off');
    } finally { setCarryHeading(null); }
  });
}

// The page itself, told by a still world's pointer that nothing happens up to a time and then by a part of a hold after it.
for (const wide of [90, 179, -179]) for (const after of [350, 400, 450, 600]) {
  test(`#9799: the page knows how far it had drawn when it learned of a hold ${after} ms after that: the turn of ${wide} degrees begins there and is over by the hold`, () => {
    const T = 1_000_000_000_000, Q = 2 ** 30, drawn = T + 2_500_000, hold = drawn + after * 1000, to = wide * Math.PI / 180, b = new V2Bridge({ rulesVersion: 'test/1' });
    const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
    const body = { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: T, soul: 'soul-abc-1', name: 'Ada' };
    const says = (quietUntil: number) => b.receive({ t: 'pointer', p: { newest: null, newestTo: null, period: 500_000, anchorWorld: T, anchorWallMs: 0, quietUntil } } as never);
    setCarryHeading((_, t) => ((b.view.newestTo ?? 0) >= hold && t >= hold ? to : null));
    try {
      b.receive({ t: 'snapshot', s: { nodes: [place, body], removed: [] } } as never);
      for (let q = T + 1_300_000; q <= T + 2_800_000; q += 500_000) says(q);
      assert.equal(b.view.takes.serverTick * TICK_US, drawn, 'drawn that far, and nothing known of the hold');
      for (let n = 0; n < 4; n++) b.receive({ t: 'part', p: { number: n, from: drawn + n * 500_000, to: drawn + (n + 1) * 500_000, nodes: [], removed: [], samples: [], said: [] } } as never);
      const yaws: [number, number][] = [];
      for (const c of b.view.takes.chunks) for (let k = 0; k <= 10; k++) yaws.push([(c.fromTick + k) * TICK_US, Object.values(sampleTake(c.take as unknown as Take, k * .05).entities)[0].yaw]);
      const steps = yaws.slice(1).map(([t, yaw], i) => [t === yaws[i][0], apart(yaw, yaws[i][1])] as const);
      assert.ok(steps.filter(([seam]) => seam).every(([, by]) => by < .002), 'a chunk begins as the one before it ended');
      assert.ok(Math.max(...steps.map(([, by]) => by)) <= (Math.abs(wide) > 135 && after < 450 ? HURRIED : RATE), `${(Math.max(...steps.map(([, by]) => by)) * 180 / Math.PI).toFixed(0)} degrees in one tick`);
      for (const [t, yaw] of yaws) assert.ok(t > drawn && t < hold || apart(yaw, t >= hold ? to : 0) < .002, `${(t - hold) / 1000} ms from the hold`);
    } finally { setCarryHeading(null); }
  });
}

// A window of the past at a moment the page saw live: its bridge asks the live page's carry feed, which knows of the hold before the
// window's own time gets there; that goes on by the world's changes, here one each tenth of a second (#9799).
for (const wide of [90, 179, -179]) for (let phase = 1; phase <= 20; phase++) {
  test(`#9799: a window of the past, ${phase * 50} ms into a chunk of which a body is held turned ${wide} degrees: the turn begins once`, () => {
    const T = 1_000_000_000_000, Q = 2 ** 30, hold = T + 5_000_000 + phase * TICK_US, to = wide * Math.PI / 180, b = new V2Bridge({ rulesVersion: 'test/1' }, undefined, 20);
    setCarryHeading((_, t) => (t >= hold ? to : null));
    try {
      b.receive({ t: 'snapshot', s: { nodes: [{ id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null }, { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: T, soul: 'soul-abc-1', name: 'Ada' }], removed: [] } } as never);
      const got = new Map<number, Take>();
      for (let q = T + 100_000; q <= T + 9_000_000; q += 100_000) {
        b.receive({ t: 'part', p: { number: 0, from: q, to: q, nodes: [], removed: [], samples: [] } } as never);
        for (const c of b.view.takes.chunks) if (c.fromTick * TICK_US >= T) got.set(c.fromTick, c.take as unknown as Take);
      }
      const yaws = [...got].sort(([x], [y]) => x - y).flatMap(([from, take]) => Array.from({ length: 21 }, (_, k) => [(from + k) * TICK_US, Object.values(sampleTake(take, k * .05).entities)[0].yaw] as const));
      assert.ok(yaws[0][0] < hold - 1_000_000 && yaws.at(-1)![0] > hold + 1_000_000);
      yaws.forEach(([t, yaw], i) => {
        const by = i ? apart(yaw, yaws[i - 1][1]) : 0, seam = i > 0 && yaws[i - 1][0] === t;
        assert.ok(by <= (seam ? .002 : RATE), `${(by * 180 / Math.PI).toFixed(0)} degrees ${seam ? 'between two chunks' : 'in one tick'}, ${(t - hold) / 1000} ms from the hold`);
        if (t >= hold) assert.ok(apart(yaw, to) < .002, `held, it faces the world's way (${(t - hold) / 1000} ms)`);
      });
    } finally { setCarryHeading(null); }
  });
}

test('#9799: what the page keeps of the holds it was asked about goes with the time it keeps', () => {
  const T = 1_000_000_000_000, Q = 2 ** 30, b = new V2Bridge({ rulesVersion: 'test/1' }), told = (b as unknown as { told: Map<number, number> }).told;
  setCarryHeading((_, t) => (Math.floor(t / 1_000_000) % 2 ? 1 : null)); // a hold every two seconds
  try {
    b.receive({ t: 'snapshot', s: { nodes: [{ id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null }, { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: T, soul: 'soul-abc-1', name: 'Ada' }], removed: [] } } as never);
    let most = 0;
    for (let n = 0; n < 1200; n++) { b.receive({ t: 'part', p: { number: n, from: T + n * 500_000, to: T + (n + 1) * 500_000, nodes: [], removed: [], samples: [], said: [] } } as never); if (n === 600) most = told.size; }
    assert.ok(most > 5 && told.size <= most + 1, `${most} after five minutes, ${told.size} after ten`);
  } finally { setCarryHeading(null); }
});

// The body has just taken a step: the page still turns it into that step's way (0.6 s at most) as the hold comes.
for (const gap of [1, 2, 4, 6, 8, 10, 12]) for (const step of [0, 90, 150, 180, -120]) {
  test(`#9319: a hold ${gap * 50} ms after a short step ${step} degrees round: whatever way it takes hold, the body turns to it from the way it is drawn, at the page's own rate`, () => {
    const hold = t0 + 2_000_000 + 7 * TICK_US, ends = hold - gap * TICK_US, way = step * Math.PI / 180, p = (m: number): [number, number, number] => [10_000 + Math.round(m * Math.cos(way)), 0, 5_000 + Math.round(m * Math.sin(way))];
    const samples = [{ at: t0 - 1_000_000, p: p(0) }, { at: ends - 200_000, p: p(0) }, { at: ends, p: p(300) }, { at: hold + 1_000_000, p: p(300) }];
    for (const wide of [0, 60, 120, 180, -60, -120]) {
      const to = wide * Math.PI / 180, yaws: number[] = [];
      setCarryHeading((_, t) => (t >= hold ? to : null));
      try {
        for (let from = FROM + 20; from < FROM + 60; from += 10) { const take = chunkOf([{ entity: 'v2_c_1', soul: 's', name: 'C', heading: 0, samples, turns: [{ at: t0 - 900_000, from: 0, to: 0 }, { at: hold, from: way, to }] }], from, frame, 10).take as unknown as Take; for (let k = 0; k < 10; k++) yaws.push(sampleTake(take, k * TICK_US / 1e6).entities.v2_c_1.yaw); }
      } finally { setCarryHeading(null); }
      const most = Math.max(...yaws.slice(1).map((y, i) => Math.abs(Math.atan2(Math.sin(y - yaws[i]), Math.cos(y - yaws[i])))));
      assert.ok(most <= RATE, `held ${wide} degrees round: ${(most * 180 / Math.PI).toFixed(0)} degrees in one tick`);
    }
  });
}

test('#9319: only the bodies a hold names are asked for, and the chunk is the same', () => {
  const two = [walker('v2_a_1'), walker('v2_a_2')], asked = new Set<string>(), holds = (entity: string, t: number) => { asked.add(entity); return entity === 'v2_a_1' && t >= t0 + 500_000 ? HOLD : null; };
  try {
    setCarryHeading(holds);
    const all = chunkOf(two, FROM, frame);
    assert.deepEqual([...asked], ['v2_a_1', 'v2_a_2']); asked.clear();
    setCarryHeading(holds, () => new Set(['v2_a_1']));
    assert.deepEqual(chunkOf(two, FROM, frame), all);
    assert.deepEqual([...asked], ['v2_a_1']);
  } finally { setCarryHeading(null); }
});

const Q = 2 ** 30, turned = (deg: number) => { const a = -deg * Math.PI / 360; return [Math.round(Math.cos(a) * Q), 0, Math.round(Math.sin(a) * Q), 0]; };
const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const yawsOf = (body: unknown, from: number, to: number) => { const out: [number, number][] = []; for (let f = from; f < to; f += 10) { const take = chunkOf([body] as never, f, frame, 10).take as unknown as Take; for (let k = 0; k < 10; k++) out.push([(f + k) * TICK_US, Object.values(sampleTake(take, k * .05).entities)[0].yaw]); } return out; };
const most = (yaws: [number, number][]) => Math.max(...yaws.slice(1).map((y, i) => apart(y[1], yaws[i][1])));

// Two carry a load backwards (they face 0 and walk the other way), let go at 4 s and stand there; then the world turns them, to a
// second hold or for a reason of its own. Read from the page's own carry feed.
for (const second of [true, false]) for (const wide of [40, 90, 135, 179]) for (const gap of [300_000, 2_000_000]) {
  test(`#9733: ${gap / 1000} ms after letting go, still standing there, turned ${wide} degrees ${second ? 'by a second hold' : 'by the world'}: it stays as it stood until then, and turns at the page's own rate`, () => {
    const two = ['b0', 'b1'], node = (id: string, parent: string | null, extra = {}) => ({ id, parent, kind: 'fixture:part', slot: null, pos: [0, 0, 0], rot: turned(0), at: null, ...extra });
    const parts = new CarriedParts({ apply: () => {} }, bundledEntries({ load: { kind: 'fixture:part', points: { grip: { role: 'grip', at_mm: [0, 0, 0] } }, geometry: { bounds_mm: [1000, 1000, 3000] } } } as never));
    const grips = (at: number, phase = 'souls:held') => ({ crew: 'crew', load: 'load', phase, sinceUs: at, holds: two.map((body, i) => ({ body, grip: 'point:' + i, gripUm: [0, 0, 0], handsUm: [[0, 0, 0], [1e5, 0, 0]] })) });
    const held = 2_000_000, free = 4_000_000, next = free + gap, end = 8_000_000, x = (t: number) => -Math.max(0, Math.min(free, t) - held) / 2;
    parts.receive({ t: 'snapshot', s: { removed: [], nodes: [node('ground', null), ...two.map((b) => node(b, 'ground', { kind: 'souls:body', soul: 's-' + b })), node('crew', 'ground', { slots: [[1, 0, 0, 0]] }), node('load', 'crew', { slot: 1 })] } } as never);
    parts.receive({ t: 'part', p: { number: 0, from: 0, to: end, nodes: [], removed: [], moves: [], runEnds: [],
      samples: two.flatMap((b) => [[0, 0], [held, 0], [free, 0], [next - 1, 0], [next, wide], [end, wide]].map(([t, deg]) => [b, 'ground', null, t, x(t), 0, 0, turned(deg)])),
      carryChanges: [{ at: held, node: 'crew', members: two.map((body) => ({ body, role: 'souls:side', soul: 's-' + body, link: 'l', intent: 'i' })) }, { at: held, node: 'crew', grips: grips(held) },
        { at: free, node: 'crew', grips: grips(free, 'souls:released') }, ...(second ? [{ at: next, node: 'crew', grips: grips(next) }] : [])] } } as never);
    setNativeBodyEntities(new Map(two.map((b) => [b, 'draw-' + b]))); setCarryPage(parts);
    try {
      const to = wide * Math.PI / 180, samples = [0, held, ...Array.from({ length: 10 }, (_, i) => held + (i + 1) * 200_000), end].map((at) => ({ at, p: [x(at) / 1000, 0, 0] }));
      const yaws = yawsOf({ entity: 'draw-b0', soul: 's', name: 'A', heading: 0, samples, turns: [{ at: next, from: 0, to }] }, 50, 150);
      for (const [t, yaw] of yaws) if (t < free) assert.ok(apart(yaw, 0) < .002, 'it faces the world\'s way while it holds');
        else if (t <= (second ? Math.max(free, next - 600_000) : next)) assert.ok(apart(yaw, 0) < .002, `it stays as it stood when it let go (${(t - free) / 1000} ms after: ${yaw})`);
        else if (t >= next + (second ? 0 : 600_000)) assert.ok(apart(yaw, to) < .002, `and then faces the world's way (${(t - next) / 1000} ms after)`);
      // (a turn that the world leaves less time than it takes at the page's rate is spread over the time there is)
      const bound = second && wide * Math.PI / 180 > Math.PI / .6 * gap / 1e6 ? 1.5 * to * TICK_US / gap : RATE;
      assert.ok(most(yaws) <= bound, `${(most(yaws) * 180 / Math.PI).toFixed(0)} degrees in one tick`);
    } finally { setCarryPage(null); setNativeBodyEntities(new Map()); }
  });
}

test('#9745: the last carrier walks up, the world faces it one way as it arrives and its hold another soon after: it turns to its hold at the page\'s own rate', () => {
  for (const gap of [5, 6, 8, 10, 12]) for (const faces of [30, 90, 150, 180, -120, -60]) for (const holds of [0, 60, 120, 180, -90, -150]) for (const phase of [0, 3, 6]) {
    const ends = (FROM + 50 + phase) * TICK_US, hold = ends + gap * TICK_US, way = faces * Math.PI / 180, to = holds * Math.PI / 180, p = (m: number) => [10_000 + m, 0, 5_000];
    const samples = [{ at: ends - 3_000_000, p: p(0) }, ...Array.from({ length: 11 }, (_, i) => ({ at: ends - (10 - i) * 200_000, p: p(i * 250) })), { at: hold + 2_000_000, p: p(2500) }];
    setCarryHeading((_, t) => (t >= hold ? to : null));
    try {
      const yaws = yawsOf({ entity: 'v2_c_1', soul: 's', name: 'C', heading: 0, samples, turns: [{ at: ends, from: 0, to: way }, { at: hold, from: way, to }] }, FROM + 40, FROM + 90);
      assert.ok(most(yaws) <= RATE, `faced ${faces}, held ${holds} degrees round ${gap * 50} ms later: ${(most(yaws) * 180 / Math.PI).toFixed(0)} degrees in one tick`);
    } finally { setCarryHeading(null); }
  }
});
