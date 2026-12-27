import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildWords } from './build-words.ts';

test('by finger Build speaks of no mouse and no keys; elsewhere its words are as they were', () => {
  for (const said of Object.values(buildWords(true))) assert.doesNotMatch(said, /click|key|\[/i, said);
  assert.equal(buildWords().place, 'click the ground', 'a page that cannot say what its pointer is');
  const had = Object.getOwnPropertyDescriptor(globalThis, 'matchMedia');
  try {
    Object.defineProperty(globalThis, 'matchMedia', { configurable: true, value: (q: string) => ({ matches: q === '(pointer: coarse)' }) });
    assert.equal(buildWords().chosen, 'drag it, or turn it with the buttons');
  } finally { if (had) Object.defineProperty(globalThis, 'matchMedia', had); else delete (globalThis as { matchMedia?: unknown }).matchMedia; }
});
