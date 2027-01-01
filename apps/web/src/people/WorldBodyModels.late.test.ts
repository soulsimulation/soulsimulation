// The code that composes looks does not come: Souls stay simple figures, the page says it in its one line (start/drawn-part.ts) and not in a second one
// under the picture, and a minute later it is asked for again.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/people/WorldBodyModels.late.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import type { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { seededLookOf, seededLooksReady } from '../v2-engine/take-bodies.ts';
import { LOOKS_AGAIN_MS, WorldBodyModels } from './WorldBodyModels.ts';

test('the looks\' code fails three times: no second notice, a simple figure, and it is asked for again a minute later', async (t) => {
  await seededLooksReady(); let asked = 0, now = 1_000; const said: string[] = [], clock = performance.now.bind(performance); t.mock.method(performance, 'now', () => now);
  const hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/compose.ts') && ctx.parentURL?.includes('/WorldBodyModels.ts')) { asked++; throw Error('not there'); } return next(at, ctx); } });
  const m = new WorldBodyModels({} as GLTFLoader, (x) => said.push(x)), records = { a: { kind: 'human', body: seededLookOf('soul-a')! } }, at = { a: { p: [0, 0, 0], state: {} } } as unknown as Parameters<WorldBodyModels['sync']>[1];
  const frames = async (until: () => boolean) => { const end = clock() + 9_000; while (!until() && clock() < end) { m.sync(records, at); await new Promise((ok) => setTimeout(ok, 20)); } };
  try {
    await frames(() => asked === 3); await new Promise((ok) => setTimeout(ok, 20)); const end = clock() + 1_500; await frames(() => clock() > end);
    assert.equal(asked, 3, 'not at every picture'); assert.deepEqual([...m.unresolved], ['a'], 'a simple figure'); assert.deepEqual(said, [], 'the page\'s one line says it');
    now += LOOKS_AGAIN_MS; await frames(() => asked === 4); assert.equal(asked, 4);
  } finally { hook.deregister(); m.dispose(); }
});
