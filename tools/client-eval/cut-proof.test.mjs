// The upgrade step of the cut's proof (cut-proof.mjs): what its table row claims is what was measured.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { stillThere } from './cut-proof.mjs';

test('after an upgrade the Soul answers in the body it had; another body, or none known, fails the step', () => {
  assert.deepEqual(stillThere('7-a', '7-a', { ok: true }), [true, 'connected, body kept; look ok']);
  assert.deepEqual(stillThere('7-a', '7-b', { ok: true }), [false, 'connected, **another body**; look ok']);
  assert.equal(stillThere(null, '7-b', { ok: true })[0], false);
  assert.deepEqual(stillThere('7-a', '7-a', { code: 'look.failed' }), [false, 'connected, body kept; look look.failed']);
});
