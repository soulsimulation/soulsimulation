// Offline: node --test apps/web/src/start/either-signal.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { eitherSignal } from './either-signal.ts';

test('either signal stops the joined one, with its reason, also where the browser cannot join them itself', () => {
  const any = AbortSignal.any;
  try {
    for (const has of [any, undefined]) {
      (AbortSignal as { any?: unknown }).any = has;
      for (const first of [true, false]) {
        const a = new AbortController(), b = new AbortController(), s = eitherSignal(a.signal, b.signal);
        assert.equal(s.aborted, false);
        (first ? a : b).abort('why'); (first ? b : a).abort('later');
        assert.deepEqual([s.aborted, s.reason], [true, 'why']);
      }
      assert.deepEqual([eitherSignal(AbortSignal.abort('gone'), new AbortController().signal).reason, eitherSignal(new AbortController().signal, AbortSignal.abort('gone')).reason], ['gone', 'gone'], 'one that had stopped before');
    }
  } finally { AbortSignal.any = any; }
});
