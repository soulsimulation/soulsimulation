// What of the stream reaches the space map's worker (client.ts forMap): the records but the bodies', and the map that
// comes of it is the one the whole stream makes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { forMap, ONCE, startSpaceMap } from './client.ts';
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

test('the map is the same, tile for tile, with the bodies left out of what the worker is sent', () => {
  const whole = new SpaceWorkerState(), short = new SpaceWorkerState();
  const drew: number[] = []; let spared = 0;
  STREAM.forEach((m, i) => {
    const a = whole.receive(structuredClone(m) as unknown as SpaceIn)!, sent = forMap(m), b = sent && short.receive(structuredClone(sent));
    if (a.tiles.length + a.gone.length) drew.push(i);
    if (b) return assert.deepEqual(b, a, `message ${i}`);
    spared++;
    assert.deepEqual(a, { tiles: [], gone: [] }, `message ${i}, not sent, drew nothing`);
  });
  assert.equal(spared, 2, 'the parts in which only bodies move are not sent');
  assert.deepEqual(drew, [0, 2, 5, 7, 8, 9], 'the crate taken up, set down, moved with its house, the post made a Soul, the crate gone');
});

test('no body and nothing the map does not read is copied to the worker', () => {
  const posted: SpaceIn[] = [], worker = { addEventListener() {}, postMessage: (m: SpaceIn) => { posted.push(m); }, terminate() {} } as unknown as Worker;
  const space = startSpaceMap(() => worker);
  for (const m of STREAM) space.feed(m);
  space.feed({ t: 'pointer', p: { courses: {} } });
  const scene = { t: 'scene', scene: { obstacles: [] } };
  space.feed(scene);
  assert.equal(posted.length, STREAM.length - 2 + 1);
  assert.equal(posted.at(-1), scene as unknown as SpaceIn);
  for (const m of posted.slice(0, -1)) {
    const c = m.t === 'snapshot' ? m.s : (m as Extract<SpaceIn, { t: 'part' }>).p;
    assert.deepEqual(Object.keys(c).sort(), ['nodes', 'removed']);
    assert.ok(!c.nodes.some((n) => n.kind === 'souls:humanoid'));
  }
});

test('#8120: a record goes to the worker with the fields the map reads and no others', () => {
  const m = forMap({ t: 'snapshot', s: { nodes: [{ ...node('house', 'eden:house', [1, 0, 1], box), name: 'x', texts: { 30: 'y' }, look: 'z', origin: undefined }], removed: [] } }) as Extract<SpaceIn, { t: 'snapshot' }>;
  assert.deepEqual(m.s.nodes, [node('house', 'eden:house', [1, 0, 1], box)]);
});

/** A client whose worker is the real one's state: `answer()` lets it take the next message it was sent. */
function client(once: number | null) {
  const made: { posted: SpaceIn[]; ended: boolean; answer: () => boolean }[] = [];
  const space = startSpaceMap(() => {
    const state = new SpaceWorkerState(); let hear: (e: unknown) => void = () => {}, next = 0;
    const w = { posted: [] as SpaceIn[], ended: false, answer: () => {
      if (w.ended || next >= w.posted.length) return false;
      const u = state.receive(structuredClone(w.posted[next++]!)); if (u) hear({ data: { t: 'tiles', u, ms: 1 } }); return true;
    } };
    made.push(w);
    return { addEventListener: (_: string, f: (e: unknown) => void) => { hear = f; }, postMessage: (m: SpaceIn) => { w.posted.push(m); }, terminate() { w.ended = true; } } as unknown as Worker;
  }, once);
  return { made, space };
}
const town = (n: number) => ({ t: 'snapshot', s: { nodes: [body('ann', 1), ...Array.from({ length: n }, (_, i) => node(`crate-${i}`, 'eden:crate', [(i % 60) * 3, 0, Math.floor(i / 60) * 3], { ...box, ...(i % 7 === 6 ? { parent: `crate-${n - 1}` } : {}) }))], removed: [] } });

test('#8120: a map drawn once is the map drawn whole, with what came while it was drawn; then its worker goes', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const n = 2 * ONCE.slice + 100, one = client(1000), whole = client(null), both = (m: { t: string }) => { one.space.feed(m); whole.space.feed(m); };
  assert.equal(one.made.length, 0, 'no worker before there is something to draw');
  both(town(n)); t.mock.timers.tick(ONCE.afterMs - 1); assert.equal(one.made.length, 0);
  both(part([node('crate-3', 'eden:crate', [400, 0, 9], box), node('new', 'eden:post', [300, 0, 3], box)], ['crate-4']));
  t.mock.timers.tick(1); const w = one.made[0]!; assert.equal(w.posted.length, 1);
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
