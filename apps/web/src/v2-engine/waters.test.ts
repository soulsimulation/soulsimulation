// The open waters from the stream's records (waters.ts), and on their way to the layer (stream-scene.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { groundTime } from './ground-time.ts';
import type { NodeRec } from './source/source.ts';
import { SceneFromStream, streamSnapshot } from './source/stream-scene.ts';
import { entityId } from './entity-id.ts';
import { Waters } from './waters.ts';

const at = (id: string, kind: string, parent: string | null, extra = {}) => ({ id, kind, parent, slot: null, at: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], ...extra }) as unknown as NodeRec;
const ring = [[0, 0], [8_000, 0], [8_000, 8_000]], world = at('w', 'souls:world', null), ground = at('g', 'eden:ground@1', 'w', { tileSize: 64_000, tiles: [] });
const old = at('p1', 'eden:place@1', 'g', { origin: 'e_pond1', outline: ring, waterLevel: -200 }), dug = at('p2', 'eden:place@1', 'g', { outline: ring, waterLevel: -300 });
const river = at('r', 'x:any@1', 'g', { line: [[0, 0], [0, 9_000]], lineWidth: 3_000, waterLevel: 0 });

test('every water on the open ground is one, whoever made it: a pond, a dug one, a river; a place without a level and a pool in a room are not', () => {
  const s = streamSnapshot([world, ground, old, dug, river, at('lawn', 'eden:place@1', 'g', { outline: ring }), at('room', 'eden:room@1', 'house', { outline: ring, waterLevel: 0 })], 'w');
  assert.deepEqual(s.ground.waters, [{ id: 'e_pond1', area: [[0, 0], [8, 0], [8, 8]], level: -.2 }, { id: entityId('p2'), area: [[0, 0], [8, 0], [8, 8]], level: -.3 }, { id: entityId('r'), path: [[0, 0], [0, 9]], w: 3, level: 0 }]);
});

test('a water that is dug, raised, given another outline, taken away and put back is told each time; anything else is not', () => {
  const scene = new SceneFromStream('w'), part = (nodes: NodeRec[], removed: string[] = []) => { const was = groundTime.waters; scene.receive({ t: 'part', p: { nodes, removed } }); return was === groundTime.waters ? 'same' : groundTime.waters!.map((w) => [w.level, w.area?.length]); };
  scene.receive({ t: 'snapshot', s: { nodes: [world, ground, old], removed: [] } }); assert.deepEqual(groundTime.waters!.length, 1);
  assert.equal(part([ground, { ...old }, at('b', 'x:bench', 'g')]), 'same');
  assert.deepEqual(part([dug]), [[-.2, 3], [-.3, 3]]);
  assert.deepEqual(part([{ ...dug, waterLevel: 500 }]), [[-.2, 3], [.5, 3]]);
  assert.deepEqual(part([{ ...dug, waterLevel: 500, outline: [...ring, [0, 8_000]] }]), [[-.2, 3], [.5, 4]]);
  assert.deepEqual(part([], ['p2']), [[-.2, 3]]); assert.equal(part([], ['p2']), 'same'); assert.deepEqual(part([dug]), [[-.2, 3], [-.3, 3]]);
  scene.receive({ t: 'snapshot', s: { nodes: [world, ground, dug], removed: [] } }); assert.deepEqual(groundTime.waters!.map((w) => w.level), [-.3], 'a whole copy has what there is'); groundTime.waters = null;
});

test('a dug water whose ground comes later in the same part is one', () => { const w = new Waters(); assert.equal(w.take([dug, ground]), true); assert.equal(w.list.length, 1); });
