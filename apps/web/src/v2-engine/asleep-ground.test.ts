// #11075: a Soul asleep on open ground is drawn lying where the world has it, at an angle of its own, and only where there is room.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { layTurn, lineOf, turnFor, type Around } from './asleep-ground.ts';
import { TICK_US } from './takes.ts';
import { activityScore } from '../WorldDirector.ts';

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

test('a page opened after they fell asleep draws them lying, each at an angle of its own, the same on every page', () => {
  const twelve = Array.from({ length: 12 }, (_, k) => soul(k, 5 * k, 0, slept(T0 - 3600 * S))), a = page(twelve), b = page([...twelve].reverse());
  for (let k = 0; k < 12; k++) { assert.deepEqual(does(a, k).map((x) => x[1]), ['sleep'], `S${k}`); assert.equal([...a.view.souls.values()].find((s) => s.name === `S${k}`)!.state, 'asleep'); }
  const turned = Array.from({ length: 12 }, (_, k) => yaws(a, k)[0]);
  assert.deepEqual(turned, Array.from({ length: 12 }, (_, k) => yaws(b, k)[0]));
  assert.ok(new Set(turned.map((t) => t.toFixed(1))).size >= 8, `not all alike: ${turned}`);
});

test('it lies down in the moment its label says asleep and gets up in the moment it wakes; its turn has no jump', () => {
  const at = T0 + 3 * S, up = T0 + 7 * S, b = page([soul(1, 0, 0)], [...Array(6).fill({}), { happened: [{ node: 'b.1', at, name: 'souls:asleep' }] }, ...Array(7).fill({}), { happened: [{ node: 'b.1', at: up, name: 'souls:awake' }] }]);
  assert.deepEqual(does(b, 1).map(([t, a]) => [Math.round((t - T0) / 1e5) / 10, a]).slice(-2), [[3, 'sleep'], [7, 'idle']]);
  const y = yaws(b, 1), lays = [{ from: at, to: up, turn: 1.2 }];
  assert.ok(Math.abs(y[0] - y.at(-1)!) < .01, 'it stands as it stood');
  let was = 0; for (let t = at - S; t < up + 2 * S; t += TICK_US) { const now = layTurn(lays, t); assert.ok(Math.abs(now - was) < .12); was = now; }
  assert.equal(layTurn(lays, at - 1), 0); assert.equal(layTurn(lays, at + S), 1.2); assert.equal(layTurn(lays, up + S), 0);
});

test('on a road, in water and in a doorway it stays standing; beside them it lies clear of them', () => {
  const road = { ...base, id: 'r.0', kind: 'eden:road@1', parent: 'g.0', line: [[-50000, 0], [50000, 0]], lineWidth: 6000 }, pond = { ...base, id: 'p.0', kind: 'eden:pond@1', parent: 'g.0', waterLevel: -400, outline: [[20000, 20000], [30000, 20000], [30000, 30000], [20000, 30000]] };
  const b = page([road, pond, soul(1, 0, 1, slept(T0 - S)), soul(2, 25, 25, slept(T0 - S)), soul(3, 0, 3.6, slept(T0 - S))]);
  assert.deepEqual([1, 2, 3].map((k) => does(b, k).at(-1)![1]), ['idle', 'idle', 'sleep']);
  const [p, q] = lineOf([0, 3.6], yaws(b, 3)[0]); assert.ok(p[1] > 3.25 && q[1] > 3.25, `${p} ${q}`);
  assert.equal(turnFor('x', [0, 0], 0, { ...free, ways: [{ at: [[.5, 0]], r: 1 }] }), null);
});

test('in a room it lies whole on its floor or stands; a thing and another sleeper are not lain in', () => {
  const house = { ...base, id: 'h.0', kind: 'eden:hut@1', parent: 'g.0' }, floor = (w: number) => ({ ...base, id: 'f.0', kind: 'eden:floor@1', parent: 'h.0', surfaces: [[0, [[-w, -w], [w, -w], [w, w], [-w, w]]]] });
  assert.equal(does(page([house, floor(1500), soul(1, 0, 0, slept(T0 - S))]), 1).at(-1)![1], 'sleep');
  assert.equal(does(page([house, floor(700), soul(1, 0, 0, slept(T0 - S))]), 1).at(-1)![1], 'idle');
  const boat = { ...base, id: 'k.0', kind: 'eden:boat@1', parent: 'g.0', course: { points: [[0, 0, 0], [0, 0, 9000]], times: [0, 60_000_000], at: T0 } };
  assert.equal(does(page([boat, { ...soul(1, 0, 0, slept(T0 - S)), parent: 'k.0' }]), 1).at(-1)![1], 'idle', 'who fell asleep aboard is not laid down');
  const wall = { at: [[-9, .5], [9, .5]] as [number, number][], open: true as const, r: .1 };
  for (const id of ['a', 'b', 'c', 'd', 'e']) { const t = turnFor(id, [0, 0], 0, { ...free, solid: [wall] })!; assert.notEqual(t, null); const [p, q] = lineOf([0, 0], t); assert.ok(Math.max(p[1], q[1]) <= .1 + 1e-6, id); }
  const two = page([soul(1, 0, 0, slept(T0 - 2 * S)), soul(2, .8, 0, slept(T0 - S))]);
  assert.equal(does(two, 1).at(-1)![1], 'sleep');
});

test('a sleeper is worth no more to Broadcast for lying down', () => { assert.ok(activityScore('sleep').score <= activityScore('idle').score); });
