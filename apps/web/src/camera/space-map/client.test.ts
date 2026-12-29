// What of the stream reaches the space map's worker (client.ts forMap): the records but the bodies', and the map that
// comes of it is the one the whole stream makes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { forMap, ONCE_REST_MS, startSpaceMap } from './client.ts';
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

test('#8120: where a map is drawn once, its worker goes after the first tiles, a small world keeps it, and a new snapshot starts it again', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const run = (once: number | null) => {
    const made: { posted: SpaceIn[]; ended: boolean; answer: () => void }[] = [];
    const space = startSpaceMap(() => {
      const state = new SpaceWorkerState(); let hear: (e: unknown) => void = () => {};
      const w = { posted: [] as SpaceIn[], ended: false, answer: () => { const u = state.receive(structuredClone(w.posted.at(-1)!)); if (u) hear({ data: { t: 'tiles', u, ms: 1 } }); } };
      made.push(w);
      return { addEventListener: (_: string, f: (e: unknown) => void) => { hear = f; }, postMessage: (m: SpaceIn) => { w.posted.push(m); }, terminate() { w.ended = true; } } as unknown as Worker;
    }, once);
    return { made, space };
  };
  const { made, space } = run(3);
  space.feed(STREAM[0]!); made[0]!.answer(); const tiles = space.map.tiles.size; assert.ok(tiles > 0);
  space.feed(STREAM[2]!); assert.equal(made[0]!.posted.length, 2, 'what comes while it rests is still drawn'); made[0]!.answer();
  assert.equal(made[0]!.ended, false); t.mock.timers.tick(ONCE_REST_MS); assert.equal(made[0]!.ended, true);
  space.feed(STREAM[5]!); assert.equal(made.length, 1); assert.equal(made[0]!.posted.length, 2); assert.ok(space.map.tiles.size > 0, 'the map stays');
  space.feed(STREAM[0]!); assert.equal(made.length, 2); assert.equal(made[1]!.posted.length, 1);
  const twice = run(3); twice.space.feed(STREAM[0]!); twice.space.feed(STREAM[0]!);   // the second comes while the first is drawn
  assert.deepEqual(twice.made.map((w) => w.ended), [true, false]); twice.made[0]!.answer(); t.mock.timers.tick(ONCE_REST_MS); assert.equal(twice.made[1]!.ended, false);
  twice.made[1]!.answer(); assert.ok(twice.space.map.tiles.size > 0); t.mock.timers.tick(ONCE_REST_MS); assert.equal(twice.made[1]!.ended, true);
  for (const once of [null, 99]) { const kept = run(once); kept.space.feed(STREAM[0]!); kept.made[0]!.answer(); t.mock.timers.tick(ONCE_REST_MS * 9); assert.equal(kept.made[0]!.ended, false); }
});
