// Follow's planner that did not come is asked for again at the next press, not every frame.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/camera/follow-load.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { followCode } from './follow-load.ts';

test('#11100: the planner does not come: the next press of Follow asks again, once, and it is handed over', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); let asked = 0, got = 0, there = false;
  const on = followCode(() => { got++; }, async () => { asked++; if (!there) throw Error('not there'); return {} as never; });
  const settle = async () => { for (let i = 0; i < 5; i++) { for (let j = 0; j < 20; j++) await Promise.resolve(); t.mock.timers.tick(1_000); } };
  const frames = async (who: string | null) => { for (let i = 0; i < 100; i++) on(who); await settle(); for (let i = 0; i < 100; i++) on(who); await settle(); };
  await settle(); assert.equal(asked, 2, 'when the world opens, and once more'); await frames(null); assert.equal(asked, 2, 'nobody pressed');
  await frames('ada'); assert.equal(asked, 4, 'one press, one asking'); there = true; await frames('ada'); assert.equal(asked, 4);
  await frames(null); await frames('ada'); assert.equal(asked, 5); assert.equal(got, 1);
  await frames('bo'); assert.equal(asked, 5, 'it is here'); assert.equal(got, 1);
});
