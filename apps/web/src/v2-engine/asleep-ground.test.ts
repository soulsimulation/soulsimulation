// #11075: a Soul asleep on open ground is drawn sitting where the world has it, and only where there is room.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { bodyShape, facesFor, roomFor, type Around } from './asleep-ground.ts';
import { roomOf } from './sleeper-room.ts';
import { BODIES } from '../humanoid/look.ts';
import { TICK_US } from './takes.ts';
import { activityScore } from '../camera/WorldDirector.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1e6, free: Around = { within: null, ways: [], solid: [] };
const base = { slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null };
const world = { ...base, id: 'w.0', kind: 'souls:place@1', parent: null }, ground = { ...base, id: 'g.0', kind: 'eden:ground@1', parent: 'w.0' };
const soul = (k: number, x: number, z: number, more: object = {}) => ({ ...base, id: `b.${k}`, kind: 'souls:body@1', parent: 'g.0', pos: [x * S, 0, z * S], at: T0, soul: `soul-${k}`, name: `S${k}`, ...more });
const slept = (at: number) => ({ windDown: { at, word: 'asleep' as const } });
function page(nodes: object[], parts: { happened?: object[]; nodes?: object[] }[] = []) {
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  b.receive({ t: 'snapshot', s: { nodes: [world, ground, ...nodes], removed: [] } as never });
  for (let n = 0; n < 24; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [], ...parts[n] } as never });
  return b;
}
const chunks = (b: V2Bridge) => b.view.takes.chunks as unknown as { fromTick: number; take: { changes: [number, string, string, string][]; tracks: Record<string, number[][]> } }[];
/** What body `k` does over the time the page has: [world µs, activity], each change once. */
function does(b: V2Bridge, k: number): [number, string][] {
  const out: [number, string][] = [];
  for (const c of chunks(b)) for (const [t, who, field, v] of c.take.changes) if (field === 'activity' && who === entity(b, k) && out.at(-1)?.[1] !== v) out.push([(c.fromTick + t) * TICK_US, v]);
  return out;
}
const entity = (b: V2Bridge, k: number) => [...b.view.souls.values()].find((s) => s.name === `S${k}`)!.entityId;
const yaws = (b: V2Bridge, k: number) => chunks(b).flatMap((c) => c.take.tracks[entity(b, k)].map((r) => r[4] / 1000));

const last = (b: V2Bridge, k: number) => does(b, k).at(-1)![1];

test('a page opened after they fell asleep draws them asleep on the ground, facing as they stood', () => {
  const b = page(Array.from({ length: 12 }, (_, k) => soul(k, 5 * k, 0, slept(T0 - 3600 * S)))), awake = page(Array.from({ length: 12 }, (_, k) => soul(k, 5 * k, 0)));
  for (let k = 0; k < 12; k++) { assert.deepEqual(does(b, k).map((x) => x[1]), ['sleep'], `S${k}`); assert.equal([...b.view.souls.values()].find((s) => s.name === `S${k}`)!.state, 'asleep'); assert.deepEqual(yaws(b, k), yaws(awake, k)); }
});

test('it sits down in the moment its label says asleep and gets up in the moment it wakes; who hardly slept does not get up', () => {
  const night = (up: number) => page([soul(1, 0, 0)], [...Array(6).fill({}), { happened: [{ node: 'b.1', at: T0 + 3 * S, name: 'souls:asleep' }] }, ...Array(Math.ceil(up * 2) - 7).fill({}), { happened: [{ node: 'b.1', at: T0 + up * S, name: 'souls:awake' }] }]);
  const seen = (up: number) => does(night(up), 1).map(([t, a]) => [Math.round((t - T0) / 1e5) / 10, a]).slice(1);
  assert.deepEqual(seen(7), [[3, 'sleep'], [7, 'get-up'], [8.7, 'idle']]);
  assert.deepEqual(seen(3.6), [[3, 'sleep'], [3.6, 'idle']]);
});

test('on a road, in water and in a doorway it stays standing, and so close beside them that it would sit in them; clear of them it sits', () => {
  const road = { ...base, id: 'r.0', kind: 'eden:road@1', parent: 'g.0', line: [[-50000, 0], [50000, 0]], lineWidth: 6000 }, pond = { ...base, id: 'p.0', kind: 'eden:pond@1', parent: 'g.0', waterLevel: -400, outline: [[20000, 20000], [30000, 20000], [30000, 30000], [20000, 30000]] };
  const b = page([road, pond, soul(1, 0, 1, slept(T0 - S)), soul(2, 25, 25, slept(T0 - S)), soul(3, 0, 3.2, slept(T0 - S)), soul(4, 5, 3.6, slept(T0 - S))]);
  assert.deepEqual([1, 2, 3, 4].map((k) => last(b, k)), ['idle', 'idle', 'idle', 'sleep']);
  assert.equal(roomFor([0, 0], 0, { ...free, ways: [{ at: [[.5, 0]], r: 1 }] }), false);
});

test('in a room and on an upper floor it sits whole on the floor it stands on, or it stands', () => {
  const house = { ...base, id: 'h.0', kind: 'eden:hut@1', parent: 'g.0' }, floor = (w: number, high = 0) => ({ ...base, id: 'f.0', kind: 'eden:floor@1', parent: 'h.0', surfaces: [[high, [[-w, -w], [w, -w], [w, w], [-w, w]]]] });
  const at = (x: number, w: number, high = 0) => last(page([house, floor(w, high), soul(1, x, 0, { ...slept(T0 - S), pos: [x * S, high * 1000, 0] })]), 1);
  assert.equal(at(0, 1500), 'sleep'); assert.equal(at(0, 400), 'idle');
  assert.equal(at(0, 1500, 3000), 'sleep', 'upstairs'); assert.equal(at(1.2, 1500, 3000), 'idle', 'at the edge of the upper floor');
  const boat = { ...base, id: 'k.0', kind: 'eden:boat@1', parent: 'g.0', course: { points: [[0, 0, 0], [0, 0, 9000]], times: [0, 60_000_000], at: T0 } };
  assert.equal(last(page([boat, { ...soul(1, 0, 0, slept(T0 - S)), parent: 'k.0' }]), 1), 'idle', 'who fell asleep aboard rides on');
});

test('nobody sits through planks, stairs, a table or a wall, nor in the lap of another sleeper; a rug is no hindrance', () => {
  const by = (kind: string, bounds: number[], x: number, y = 0) => { const b = new V2Bridge({ rulesVersion: 'test/1' }), thing = { ...base, id: 't.0', kind, parent: 'g.0', pos: [x * S, y * S, 0] };
    b.receive({ t: 'snapshot', s: { nodes: [world, { ...base, id: 'd.0', kind: 'souls:kind@1', parent: 'w.0', defines: kind, entry: new TextEncoder().encode(JSON.stringify({ geometry: { bounds_mm: bounds } })) }, ground, thing, soul(1, 0, 0, slept(T0 - S))], removed: [] } as never });
    for (let n = 0; n < 4; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes: [], removed: [], samples: [] } as never });
    return last(b, 1); };
  assert.equal(by('eden:planks@1', [2000, 90, 400], 1.2), 'idle', 'the end of the planks'); assert.equal(by('eden:planks@1', [2000, 90, 400], 2), 'sleep', 'clear of them');
  assert.equal(by('eden:table@1', [1600, 750, 800], 1.2), 'idle', 'the edge of a table'); assert.equal(by('eden:stairs@1', [2000, 1500, 1000], 1.2), 'idle', 'the foot of the stairs');
  assert.equal(by('eden:rug@1', [2000, 10, 2000], 0), 'sleep', 'on a rug'); assert.equal(by('eden:lamp@1', [600, 300, 600], 0, 2.2), 'sleep', 'under a hanging lamp');
  assert.equal(roomFor([0, 0], 0, { ...free, solid: [{ at: [[-9, .45], [9, .45]], open: true, r: .1 }] }), false, 'a wall');
  const two = page([soul(1, 0, 0, slept(T0 - 2 * S)), soul(2, .7, 0, slept(T0 - S)), soul(3, 3, 0, slept(T0 - S))]);
  assert.deepEqual([1, 2, 3].map((k) => last(two, k)), ['sleep', 'idle', 'sleep']);
});

test('nine who stopped to talk an arm\'s reach apart all sit, each facing as it stood or turned to where there is room, and turned back as it stands up', () => {
  const ring = (n: number, r: number, by = 0): [number, number, number][] => Array.from({ length: n }, (_, k) => { const a = by + k * 2 * Math.PI / n; return [r * Math.cos(a), r * Math.sin(a), a + Math.PI]; });
  const nine = [...ring(6, 1), ...ring(3, 2)], rot = (yaw: number) => [Math.round(Q * Math.cos(yaw / 2)), 0, Math.round(-Q * Math.sin(yaw / 2)), 0];
  const b = page(nine.map(([x, z, yaw], k) => ({ ...soul(k, x, z, slept(T0 - S - k)), rot: rot(yaw) })));
  assert.deepEqual(nine.map((_, k) => last(b, k)), nine.map(() => 'sleep'));
  // a wall before its feet: it turns as it sits down, and stands up as it stood
  const wall = { ...base, id: 'l.0', kind: 'eden:wall@1', parent: 'g.0', line: [[600, -5000], [600, 5000]] };
  const night = (turned: object = {}) => page([wall, soul(1, 0, 0)], [...Array(6).fill({}), { happened: [{ node: 'b.1', at: T0 + 3 * S, name: 'souls:asleep' }] }, ...Array(7).fill({}), { happened: [{ node: 'b.1', at: T0 + 7 * S, name: 'souls:awake' }], ...turned }]), by = night();
  const drawn = yaws(by, 1), at = (sec: number) => drawn[Math.min(drawn.length - 1, Math.round(sec * drawn.length / 12))];
  assert.equal(last(by, 1), 'idle'); assert.ok(Math.abs(at(1) - at(11)) < .01, 'as it stood'); assert.ok(Math.abs(at(5) - at(1)) > 1.5, `turned by ${at(5) - at(1)}`);
  assert.ok(Math.max(...drawn.slice(1).map((y, k) => Math.abs(y - drawn[k]))) < .5, 'it turns, it does not jump');
  // the world has turned it as it woke: that way it faces, and not as it once stood
  assert.ok(Math.abs(yaws(night({ nodes: [{ ...soul(1, 0, 0), rot: rot(Math.PI / 2), at: T0 + 7 * S }] }), 1).at(-1)! - Math.PI / 2) < .01, 'as the world has it since');
});

test('a thing with floors of its own is where they are, and not where its record lies: all five round the bench of the camp sit', () => {
  // Mars Camp as filmed: the lookout's record lies in the middle of the camp, its floor 13 m away; its kind is 8 m wide as a rule
  const kind = (name: string, bounds: number[]) => ({ ...base, id: `d.${name}`, kind: 'souls:kind@1', parent: 'w.0', defines: name, entry: new TextEncoder().encode(JSON.stringify({ geometry: { bounds_mm: bounds } })) });
  const rot = (yaw: number) => [Math.round(Q * Math.cos(yaw / 2)), 0, Math.round(-Q * Math.sin(yaw / 2)), 0], thing = (id: string, name: string, z: number, more: object = {}) => ({ ...base, id, kind: `${name}@1`, parent: 'g.0', pos: [0, 0, z * S], ...more });
  const deck = (high: number, ring: number[][], solids?: number[][], outline?: number[][]) => [kind('eden:deck', [8000, 1600, 8000]), thing('t.0', 'eden:deck', 0, { solids, outline }), { ...base, id: 'f.0', kind: 'eden:floor@1', parent: 't.0', surfaces: [[high, ring]] }];
  const square = (x0: number, z0: number, x1: number, z1: number) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]], lookout = square(-13300, 6500, -10550, 8300);
  const five: [number, number, number][] = [[1, 0, -3.142], [-1, 0, 0], [-.5, -.866, 1.047], [.5, -.866, 2.094], [2, 0, -3.142]], bodies = five.map(([x, z, yaw], k) => soul(k, x, z, { ...slept(T0 - S + k), rot: rot(yaw) }));
  const camp = page([...deck(2000, lookout, undefined, lookout), kind('eden:bench_seat', [1370, 450, 310]), thing('b.s', 'eden:bench_seat', .6), kind('eden:campfire', [4200, 600, 4200]), thing('b.f', 'eden:campfire', 4), ...bodies]);
  assert.deepEqual(five.map((_, k) => last(camp, k)), five.map(() => 'sleep'));
  // beside it: the edge of a floor at one's height, and a wall or a post of it, are in the way; under it nothing is
  const beside = (x: number, ...of: Parameters<typeof deck>) => last(page([...deck(...of), soul(1, x, 0, slept(T0 - S))]), 1), four = square(-2000, -2000, 2000, 2000);
  assert.equal(beside(2.3, 400, four), 'idle', 'at its edge'); assert.equal(beside(2.7, 400, four), 'sleep', 'clear of it'); assert.equal(beside(2.3, 15, four), 'sleep', 'at the edge of a lawn'); assert.equal(beside(1.7, 2000, four), 'sleep', 'under it');
  assert.equal(beside(2.5, 15, four, [[2100, 0, 100, 2000, 0, 0, 2800, 1, 0]]), 'idle', 'at its wall'); assert.equal(beside(1.7, 2000, four, [[1900, 0, 60, 60, 0, 0, 2000, 1, 0]]), 'idle', 'at its post'); assert.equal(beside(1.7, 2000, four, [[1900, 0, 60, 60, 0, 1500, 2000, 1, 0]]), 'sleep', 'a beam over its head');
  assert.equal(beside(0, 15, four, [[400, 0, 60, 60, 0, 0, 2800, 1, 0]]), 'idle', 'in a house, at its stairs or a post');
  // plants laid on an outline are where it is, too, on a hill as well, and an orchard is where its trunks are
  const plants = (x: number, up = 0, solids?: number[][]) => last(page([kind('eden:reedbed', [4000, 2000, 3000]), thing('t.0', 'eden:reedbed', 0, { outline: square(10000, -2000, 14000, 2000), solids }), soul(1, x, 0, { ...slept(T0 - S), pos: [x * S, up * S, 0] })]), 1);
  assert.deepEqual([plants(1), plants(9.7), plants(9.7, 5), plants(12)], ['sleep', 'idle', 'idle', 'sleep']);
  assert.deepEqual([12.3, 13].map((x) => plants(x, 5, [[12000, 0, 150, 150, 0, 0, 3000, 1, 0]])), ['idle', 'sleep'], 'by a trunk, and between them');
});

test('who came since keeps nobody standing on a page opened later', () => {
  assert.equal(last(page([soul(1, 0, 0, slept(T0 - 3600 * S)), soul(2, .5, 0)]), 1), 'sleep');
  assert.equal(last(page([soul(1, 0, 0, slept(T0 - 3600 * S)), { ...soul(2, .3, 0), at: T0 - 7200 * S }]), 1), 'idle');
});

test('a sleeper is worth no more to Broadcast for sitting there', () => { assert.ok(activityScore('sleep').score <= activityScore('idle').score); });

test('its room is its own: long legs and a pack keep clear of a wall, and turn it round where there is room the other way', () => {
  const wall = (x: number) => ({ ...base, id: 'l.0', kind: 'eden:wall@1', parent: 'g.0', line: [[x, -5000], [x, 5000]] }), looks = (o: object) => ({ look: JSON.stringify(o) });
  const turned = (x: number, look: object) => Math.abs(Math.atan2(Math.sin(yaws(page([wall(x), soul(1, 0, 0, { ...slept(T0 - S), ...look })]), 1).at(-1)!), Math.cos(yaws(page([wall(x), soul(1, 0, 0, { ...slept(T0 - S), ...look })]), 1).at(-1)!)));
  // the wall is 15 cm to each side of its line; walls on both sides leave only the room asleep
  const both = (front: number, behind: number, look: object) => page([wall(front), { ...wall(-behind), id: 'l.1' }, soul(1, 0, 0, { ...slept(T0 - S), ...look })]);
  assert.equal(turned(1300, looks({ height: 1.75 })), 0); assert.ok(turned(850, looks({ height: 1.75 })) > .5);
  const facing = (b: V2Bridge) => Math.round(Math.abs(Math.atan2(Math.sin(yaws(b, 1).at(-1)!), Math.cos(yaws(b, 1).at(-1)!))) * 100) / 100;
  assert.equal(facing(both(700, 700, looks({ height: 1.75 }))), 0, 'middle build: it fits as it stands');
  assert.ok(facing(both(700, 700, looks({ frame: 'fem' }))) > .5, 'a woman turns: her feet would stand in the wall');
  assert.ok(facing(both(700, 700, looks({ bag: 'backpack' }))) > .5, 'a pack would hang in the wall behind');
});
test('two broad figures with satchels keep clear of each other: the second turns to where there is room for its bag', () => {
  const room = roomOf({ family: 'humanoid', params: { ...BODIES.heavy, height: 2, bag: 'satchel' } }, 'x'), beside = (r: typeof room) => ({ within: null, ways: [], solid: [], bodies: [bodyShape([0, 0], 0, r.asleep)] });
  assert.equal(Math.round(Math.abs(facesFor([.8, 1.1], 0, beside(room), room)!) * 180 / Math.PI), 45);
  const bare = roomOf({ family: 'humanoid', params: { ...BODIES.heavy, height: 2 } }, 'x'); assert.equal(facesFor([.8, 1.1], 0, beside(bare), bare), 0, 'without the bags there is room as they stand');
});
