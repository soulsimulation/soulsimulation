// #11487: one maker of the varied look a Soul has by itself (look-seeded.mjs), which the Soul client
// carries, held equal to the page's own. Its tables are the def's, and what it draws has not moved: a living Soul with no look of
// its own would be another person otherwise.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import * as L from '../../../apps/web/src/humanoid/look.ts';
import * as LS from '../../../apps/web/src/humanoid/look-seeded.ts';
import * as M from '../look-seeded.mjs';

test('the module and the page draw the same look for the same Soul', () => {
  for (let i = 0; i < 500; i++) {
    const id = `s_abc-${i}`;
    assert.equal(M.seedOf(id), L.seedOf(id));
    assert.deepEqual(L.resolveLook(M.appearanceFromSeed(M.seedOf(id))), LS.appearanceFromSeed(L.seedOf(id)));
  }
});

test('the looks of 2,000 seeds are those of 27 December 2026', () => {
  const h = createHash('sha256');
  for (let i = 0; i < 2000; i++) h.update(JSON.stringify(LS.appearanceFromSeed((i * 2654435761) >>> 0)));
  assert.equal(h.digest('hex'), '5959a5a63636b4c5307a2c6fadae55a089649df23760e82d3734657111c82b19');
});

test('its parts and ranges are the def\'s, in the def\'s order', () => {
  for (const [k, parts] of Object.entries(M.PARTS)) assert.deepEqual(parts, L.values(k), k);
  for (const [k, [min, max]] of Object.entries(M.RANGES)) { const f = L.HUMANOID_PARAMS[k] as {min: number; max: number}; assert.deepEqual([min, max], [f.min, f.max], k); }
  assert.deepEqual([...M.HEADGEAR].sort(), [...L.HEADGEAR_FACES].sort());
  assert.deepEqual(M.PLAIN, L.CLASSIC);
});

test('a frame that was given is kept and the rest is drawn for it', () => {
  for (let i = 0; i < 300; i++) for (const frame of ['masc', 'fem'] as const) {
    const look = L.resolveLook(M.appearanceFromSeed(i, {frame}));
    assert.equal(look.frame, frame);
    if (frame === 'fem') assert.equal(look.facialHair, 'none'); else assert.equal(look.skirt, 'none');
  }
});
