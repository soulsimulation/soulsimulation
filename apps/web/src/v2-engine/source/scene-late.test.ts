// #8120: a page that draws the published snapshot makes the stream's scene only when the layer asks for it, because the snapshot is missing or
// refused. By then the world may have been edited: the scene is still the one of the first moment, and the log plays the edits over it, once.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { NodeRec } from './source.ts';

(globalThis as unknown as { window: object }).window = { __simConfig: { v2Stream: '/v2/stream' } };   // read when the module loads
const { drawsPublished, streamScene } = await import('./scene-offer.ts'), { SceneFromStream, streamSnapshot } = await import('./stream-scene.ts');
delete (globalThis as { window?: object }).window;

const at = (id: string, kind: string, parent: string | null, x: number, extra: Partial<NodeRec> = {}): NodeRec =>
  ({ id, kind, parent, slot: null, pos: [x, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, ...extra });
const bench = (id: string, x: number) => at(id, 'eden:bench@1', 'g', x, { origin: `e_${id}`, def: 'core-bench@1' });
const world = () => [at('w', 'souls:place@1', null, 0), at('g', 'eden:ground@1', 'w', 0, { origin: 'ground', tileSize: 64_000, tiles: [] }), bench('stays', 1_000_000), bench('moves', 2_000_000), bench('goes', 3_000_000)];

test('the snapshot is refused after one thing was placed, one moved and one removed: the scene is that of the first moment', async () => {
  assert.ok(drawsPublished()); const first = streamSnapshot(world(), 'x'), stream = new SceneFromStream('x');
  stream.receive({ t: 'snapshot', s: { nodes: world(), removed: [] } });
  stream.receive({ t: 'part', p: { nodes: [bench('comes', 4_000_000), bench('moves', 9_000_000)], removed: ['goes'] } });
  const late = (await streamScene(new AbortController().signal))!;
  assert.deepEqual(late.entities.map((e) => e.id), first.entities.map((e) => e.id)); assert.equal(late.entities.length, 3);
  assert.deepEqual(late.entities, first.entities); assert.deepEqual(late.defs, first.defs);
});
