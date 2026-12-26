// A part loaded alone notes its error for the page's rule (phased-entry.test.ts has the rule itself).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/quietly.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { ALONE } from './app-cdn.ts';
import { loadAlone } from './quietly.ts';

test('a part loaded alone that does not come: its asker is told, and its error is noted before a timer set at the failure runs', async () => {
  const noted = () => (globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE];
  assert.equal(await loadAlone(async () => 'here'), 'here'); assert.equal(noted(), undefined);
  const error = Error('gone'); let seen: boolean | undefined;
  // as the build's import does: the event (where the page's rule sets its timer), then the same error to the asker
  await assert.rejects(loadAlone(async () => { await null; setTimeout(() => { seen = noted()?.has(error); }, 0); throw error; }), /gone/);
  await new Promise((ok) => setTimeout(ok, 5)); assert.equal(seen, true);
  assert.equal(noted()!.has(Error('gone')), false, 'only that one');
});
