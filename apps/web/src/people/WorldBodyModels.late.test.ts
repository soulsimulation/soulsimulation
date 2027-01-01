// The code that composes looks, or the one that reads an uploaded body, does not come: Souls stay simple figures, the page says it in its one line
// (start/drawn-part.ts) and not in a second one under the picture, all of them ask for it together, and a minute later once more.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/people/WorldBodyModels.late.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import type { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { seededLookOf, seededLooksReady } from '../v2-engine/take-bodies.ts';
import { REST_MS } from '../start/drawn-part.ts';
import { WorldBodyModels } from './WorldBodyModels.ts';

/** Turns of the page's loop until `done`: the waits between two tries pass at once (retry-import.ts's timer holds no process open, so nothing may wait for it alone). */
const turns = async (t: { mock: { timers: { tick(ms: number): void } } }, done: () => boolean, each = () => {}) => { while (!done()) { each(); await new Promise((ok) => setImmediate(ok)); t.mock.timers.tick(100); } };

test('the looks\' code fails three times: no second notice, a simple figure, and it is asked for again a minute later', async (t) => {
  await seededLooksReady(); let asked = 0, now = 1_000, n = 0; const said: string[] = []; t.mock.method(performance, 'now', () => now); t.mock.timers.enable({ apis: ['setTimeout'] });
  const hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/compose.ts') && ctx.parentURL?.includes('/WorldBodyModels.ts')) { asked++; throw Error('not there'); } return next(at, ctx); } });
  const m = new WorldBodyModels({} as GLTFLoader, (x) => said.push(x)), ids = Array.from({ length: 20 }, (_, i) => `soul-${i}`),
    records = Object.fromEntries(ids.map((id) => [id, { kind: 'human', body: seededLookOf(id)! }])), at = Object.fromEntries(ids.map((id) => [id, { p: [0, 0, 0], state: {} }])) as unknown as Parameters<WorldBodyModels['sync']>[1];
  const sync = () => { n++; m.sync(records, at); };
  try {
    await turns(t, () => asked >= 3, sync); n = 0; await turns(t, () => n === 200, sync);
    assert.equal(asked, 3, 'not at every picture, nor each figure for itself'); assert.deepEqual([...m.unresolved], ids, 'simple figures'); assert.deepEqual(said, [], 'the page\'s one line says it');
    now += REST_MS; await turns(t, () => asked >= 4, sync); assert.equal(asked, 4);
  } finally { hook.deregister(); m.dispose(); }
});

test('the code that reads uploaded bodies does not come: no second notice, the first picture waits no longer, and a minute later the body is there', async (t) => {
  let asked = 0, now = 1_000, bodies = 0, there = false; const said: string[] = []; t.mock.method(performance, 'now', () => now); t.mock.timers.enable({ apis: ['setTimeout'] });
  const over = async (p: Promise<unknown>) => { let done = false; void p.finally(() => { done = true; }).catch(() => {}); await turns(t, () => done); await p; };
  const hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/people.ts') && ctx.parentURL?.includes('/WorldBodyModels.ts') && !there) { asked++; throw Error('not there'); } return next(at, ctx); } });
  const loader = { loadAsync: async () => { bodies++; return { scene: { traverse: () => {} } }; } } as unknown as GLTFLoader, m = new WorldBodyModels(loader, (x) => said.push(x));
  const url = (c: string) => `/v1/edge/body/assets/body_${c.repeat(64)}.glb`, records = Object.fromEntries(['a', 'b', 'c'].map((c) => [c, { kind: 'human', body: { family: 'humanoid', modelUrl: url(c) } }]));
  const at = { a: { p: [0, 0, 0], state: {} }, b: { p: [1, 0, 0], state: {} }, c: { p: [2, 0, 0], state: {} } } as unknown as Parameters<WorldBodyModels['sync']>[1];
  try {
    await over(m.readyInitial(records, at)); assert.equal(asked, 3, 'three bodies ask together'); assert.equal(bodies, 3); assert.deepEqual(said, [], 'the page\'s one line says it');
    for (let i = 0; i < 50; i++) m.sync(records, at); let n = 0; await turns(t, () => n++ === 100); assert.equal(asked, 3); assert.equal(bodies, 3, 'no body is fetched while nothing can read it'); assert.deepEqual([...m.unresolved], ['a', 'b', 'c']);
    there = true; now += REST_MS; m.sync(records, at); await over(Promise.all((m as unknown as { tasks: Map<string, Promise<void>> }).tasks.values()));
    assert.equal(bodies, 6, 'asked for again'); assert.match(said[0], /uploaded body could not be shown/, 'the code is there and looks at the (empty) body');
  } finally { hook.deregister(); m.dispose(); }
});
