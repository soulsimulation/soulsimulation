// node --test tools/world-launcher/heap.test.mjs — lane L1 (server reliability): the heap cap is per world (LOAD-CONTRACT §4).
// Its cap and its read workers as the registry keeps them (op.mjs set-heap, set-read-workers).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { worldHeapMb, DEFAULT_WORLD_HEAP_MB, BIG_WORLD_HEAP_MB, readWorkersOf } from './registry.mjs';
import { requestClass } from './flood.mjs';

test('worldHeapMb: the registry entry wins, the launcher flag is a default, Eden-2026-class worlds get 2048', () => {
  assert.equal(DEFAULT_WORLD_HEAP_MB, 1536); assert.equal(BIG_WORLD_HEAP_MB, 2048);
  assert.equal(worldHeapMb({ slug: 'a' }), 1536);
  assert.equal(worldHeapMb({ slug: 'a' }, 1024), 1024);
  assert.equal(worldHeapMb({ slug: 'a', worldHeapMb: 3072 }, 1024), 3072);
  assert.equal(worldHeapMb({ slug: 'a', template: 'eden-2026' }), 2048);
  assert.equal(worldHeapMb({ slug: 'a', entities: 5030 }, 1024), 2048);
  assert.equal(worldHeapMb({ slug: 'a', entities: 5030 }, 2560), 2560);
  assert.equal(worldHeapMb({ slug: 'a', worldHeapMb: 12 }), 1536);   // nonsense is ignored
});

test('install.sh writes 1536 as the default and never the old 768 cap', () => {
  const sh = readFileSync(new URL('./deploy/install.sh', import.meta.url), 'utf8');
  assert.doesNotMatch(sh, /768/);
  assert.equal((sh.match(/--world-heap-mb 1536/g) ?? []).length, 2);
});

test('registry readWorkers: explicit wins (0 = off, capped at 4), else SIM_READ_WORKER=1 → 1', () => {
  assert.equal(readWorkersOf({}, {}), 0); assert.equal(readWorkersOf({}, { SIM_READ_WORKER: '1' }), 1);
  assert.equal(readWorkersOf({ readWorkers: 0 }, { SIM_READ_WORKER: '1' }), 0); assert.equal(readWorkersOf({ readWorkers: 3 }, {}), 3);
  assert.equal(requestClass('/v1/edge/around'), 'C1', 'around is a write, as in-world admission says'); assert.equal(requestClass('/v1/edge/here'), 'C2');
  assert.equal(readWorkersOf({ readWorkers: 9 }, {}), 4); assert.equal(readWorkersOf({ readWorkers: 'x' }, { SIM_READ_WORKER: '1' }), 1);
});
