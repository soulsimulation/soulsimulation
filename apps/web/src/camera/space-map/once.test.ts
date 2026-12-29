// #8120: the camera's map on a phone in a very large world (once.ts): drawn once, later and in slices, and then its worker goes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { forMap, startSpaceMap, type SpaceMapClient } from './client.ts';
import { ONCE, mapOnce } from './once.ts';
import { SpaceMap } from './space-map.ts';
import { SpaceWorkerState, type SpaceIn } from './space-map.worker.ts';
import type { MapNode } from './inputs.ts';

const Q = 2 ** 30;
const node = (id: string, kind: string, at: [number, number, number], extra: Partial<MapNode> = {}): MapNode =>
  ({ id, kind, parent: null, slot: null, pos: [at[0] * 1e6, at[1] * 1e6, at[2] * 1e6], rot: [Q, 0, 0, 0], ...extra });
const box = { solids: [[0, 0, 500, 500, 0, 0, 900, 1, 0]] } as Partial<MapNode>;
const body = (id: string, x: number, extra: Partial<MapNode> = {}) => node(id, 'souls:humanoid', [x, 0, 0], { ...box, ...extra });
const part = (nodes: MapNode[], removed: string[] = []) => ({ t: 'part', p: { at: 1, nodes, removed, motion: [1, 2, 3] } });

/** A house with a room, two Souls, a crate one of them takes up, carries off, sets down in the room and leaves there. */
const crate = (at: [number, number, number], extra: Partial<MapNode> = {}) => node('crate', 'eden:crate', at, { ...box, ...extra });
const STREAM = [
  { t: 'snapshot', s: { at: 0, nodes: [node('world', 'souls:world', [0, 0, 0]), body('ann', 1), node('house', 'eden:house', [20, 0, 20]),
    node('room', 'eden:room', [0, 0, 0], { parent: 'house', outline: [[-3000, -3000], [3000, -3000], [3000, 3000], [-3000, 3000]], fields: { 9: 2500 } }), crate([5, 0, 5])], removed: [] } },
  part([body('ann', 4), body('bo', 9)]),
  part([body('ann', 5), crate([0, 1, 0], { parent: 'ann' })]),              // taken up: it stands nowhere
  part([body('ann', 6), node('lid', 'eden:lid', [0, 0.9, 0], { ...box, parent: 'crate' })]), // a thing on the thing in hand
  part([body('ann', 18)]),
  part([body('ann', 18), crate([1, 0, 1], { parent: 'room' })]),            // set down in the room, its lid with it
  part([body('bo', 10)], ['ann']),                                          // Ann goes
  part([node('house', 'eden:house', [24, 0, 20]), node('post', 'eden:post', [90, 0, 9], box)]), // the house moves, and all in it
  part([node('post', 'eden:post', [90, 0, 9], { ...box, soul: 'cy' })]),    // a thing that is made a Soul's leaves the map
  part([], ['crate']),
];

/** A client whose worker is the real one's state: `answer()` lets it take the next message it was sent. */
function client(once: number | null) {
  const made: { posted: SpaceIn[]; ended: boolean; answer: () => boolean }[] = [];
  const make = () => {
    const state = new SpaceWorkerState(); let hear: (e: unknown) => void = () => {}, next = 0;
    const w = { posted: [] as SpaceIn[], ended: false, answer: () => {
      if (w.ended || next >= w.posted.length) return false;
      const u = state.receive(structuredClone(w.posted[next++]!)); if (u) hear({ data: { t: 'tiles', u, ms: 1 } }); return true;
    } };
    made.push(w);
    return { addEventListener: (_: string, f: (e: unknown) => void) => { hear = f; }, postMessage: (m: SpaceIn) => { w.posted.push(m); }, terminate() { w.ended = true; } } as unknown as Worker;
  };
  if (once === null) return { made, space: startSpaceMap(make) };
  const map = new SpaceMap(), stats = { lastMs: 0, updates: 0, changes: 0 }, on = mapOnce(once, make, map, stats);
  const space: SpaceMapClient = { map, stats, stop: () => on.stop(), feed: (e) => { const m = forMap(e); if (m) on.feed(m); } };
  return { made, space };
}
const town = (n: number) => ({ t: 'snapshot', s: { nodes: [body('ann', 1), ...Array.from({ length: n }, (_, i) => node(`crate-${i}`, 'eden:crate', [(i % 60) * 3, 0, Math.floor(i / 60) * 3], { ...box, ...({ name: 'x' } as object), ...(i % 7 === 6 ? { parent: `crate-${n - 1}` } : {}) }))], removed: [] } });

test('#8120: a map drawn once is the map drawn whole, with what came while it was drawn; then its worker goes', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const n = 2 * ONCE.slice + 100, one = client(1000), whole = client(null), both = (m: { t: string }) => { one.space.feed(m); whole.space.feed(m); };
  assert.equal(one.made.length, 0, 'no worker before there is something to draw');
  both(town(n)); t.mock.timers.tick(ONCE.afterMs - 1); assert.equal(one.made.length, 0);
  both(part([node('crate-3', 'eden:crate', [400, 0, 9], box), node('new', 'eden:post', [300, 0, 3], box)], ['crate-4']));
  t.mock.timers.tick(1); const w = one.made[0]!; assert.equal(w.posted.length, 1);
  assert.ok((w.posted[0] as Extract<SpaceIn, { t: 'part' }>).p.nodes.every((n) => !('name' in n)), 'only what the map reads');
  assert.equal((w.posted[0] as Extract<SpaceIn, { t: 'part' }>).p.nodes.length, ONCE.slice);
  both(part([body('ann', 3)]));
  both(part([node('crate-2', 'eden:crate', [420, 0, 9], box), node(`crate-${n - 2}`, 'eden:crate', [440, 0, 9], box)], ['crate-5', `crate-${n - 3}`]));   // had, and not had yet
  while (w.answer()); while (whole.made[0]!.answer());
  assert.ok(one.space.map.tiles.size > 10); assert.deepEqual([...one.space.map.tiles.keys()].sort(), [...whole.space.map.tiles.keys()].sort());
  for (const [k, tile] of whole.space.map.tiles) for (const f of ['ground', 'bottom', 'top', 'flags'] as const) assert.deepEqual(one.space.map.tiles.get(k)![f], tile[f], `${k} ${f}`);
  assert.equal(w.ended, false); t.mock.timers.tick(ONCE.restMs); assert.equal(w.ended, true); assert.equal(whole.made[0]!.ended, false);
  const had = w.posted.length; one.space.feed(part([node('late', 'eden:post', [9, 0, 9], box)])); assert.equal(one.made.length, 1); assert.equal(w.posted.length, had); assert.ok(one.space.map.tiles.size > 10, 'the map stays');
  one.space.feed(town(n)); t.mock.timers.tick(ONCE.afterMs); assert.equal(one.made.length, 2, 'a new snapshot draws it again');
});

test('#8120: a small world keeps its map and its worker', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { made, space } = client(99); for (const m of STREAM) space.feed(m);
  while (made[0]!.answer()); t.mock.timers.tick(ONCE.afterMs * 9);
  assert.equal(made.length, 1); assert.equal(made[0]!.ended, false); assert.equal(made[0]!.posted.length, STREAM.length - 2);
});

test('#8120: a very large world leaves the first worker for the later map, and nothing is lost while its file loads; a smaller one never does', async (t) => {
  const made: { sent: SpaceIn[]; ended: boolean }[] = [], make = () => { const w = { sent: [] as SpaceIn[], ended: false }; made.push(w); return { addEventListener() {}, terminate() { w.ended = true; }, postMessage: (m: SpaceIn) => { w.sent.push(m); } } as unknown as Worker; };
  const small = startSpaceMap(make, 99); for (const m of STREAM) small.feed(m);
  assert.equal(made.length, 1); assert.equal(made[0]!.sent.length, STREAM.length - 2); assert.equal(made[0]!.ended, false); small.stop(); assert.equal(made[0]!.ended, true);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const big = startSpaceMap(make, 50); big.feed(town(100)); big.feed(part([node('new', 'eden:post', [300, 0, 3], box)]));
  assert.equal(made[1]!.ended, true); assert.equal(made[1]!.sent.length, 0);
  await import('./once.ts'); for (let i = 0; i < 9; i++) await new Promise((y) => setImmediate(y));
  t.mock.timers.tick(ONCE.afterMs); assert.equal(made.length, 3);
  assert.ok((made[2]!.sent[0] as Extract<SpaceIn, { t: 'part' }>).p.nodes.some((n) => n.id === 'new')); big.stop(); await new Promise((y) => setImmediate(y)); assert.equal(made[2]!.ended, true);
});
