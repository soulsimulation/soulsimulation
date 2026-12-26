// #11010: the order most pages have: the main entry first, the app takes the settings, then the early entry.
import { test } from 'node:test';
import assert from 'node:assert/strict';

class FakeWorker extends EventTarget {
  static made: FakeWorker[] = [];
  posted: unknown[] = [];
  constructor() { super(); FakeWorker.made.push(this); }
  postMessage(m: unknown) { this.posted.push(m); }
  terminate() {}
}

test('the main entry starts the reader before the app takes the settings; the early entry starts no second one', async () => {
  const g = globalThis as Record<string, unknown>;
  Object.defineProperty(g, 'location', { value: new URL('https://example.invalid/w/eden/'), configurable: true, writable: true });
  g.window = globalThis; g.Worker = FakeWorker;
  g.__simConfig = { v2Stream: '/s/w/x-0/views/a/b/', v2Views: false };
  await import('./early-start.ts');   // main.tsx's own import
  const { claimEarlyReader, startEarlyReader } = await import('./v2-engine/early-stream.ts');
  const { takeInlineConfig } = await import('./inline-config.ts');
  const streams = () => FakeWorker.made.flatMap((w) => w.posted).filter((m) => (m as { stream?: string }).stream);
  assert.equal(streams().length, 1);
  assert.ok(takeInlineConfig(), 'the app takes the settings');
  const reader = startEarlyReader();   // early-entry.ts
  assert.ok(claimEarlyReader('/s/w/x-0/views/a/b/', reader!.replica), 'and the bridge finds it');
  assert.equal(startEarlyReader(), null);
  assert.equal(streams().length, 1);
});
