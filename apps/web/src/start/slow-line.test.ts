// On a slow line what the first picture needs comes before the sculptures (slow-line.ts, asset-fetch.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/slow-line.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';

const asked: string[] = []; let worker!: { onmessage: ((ev: { data: unknown }) => void) | null }; const ids: number[] = [];
class FakeWorker { onmessage = null; onerror = null; constructor() { worker = this; } terminate() {} postMessage(m: { id: number; url?: string }) { if (m.url) { asked.push(m.url.slice(-5)); ids.push(m.id); } } }
const set = (k: string, value: unknown) => Object.defineProperty(globalThis, k, { configurable: true, value });
set('Worker', FakeWorker); set('location', new URL('https://world.example/w/slow?slowline=1')); set('window', Object.assign(globalThis, { __simConfig: { v2Stream: '/s/w/slow/' } }));
const { slowBy, SLOW_AT_ONCE } = await import('./slow-line.ts'), { arrivalMark } = await import('./arrival-marks.ts'), { fetchInWorker } = await import('../gen-mesh/asset-fetch.ts');
delete (globalThis as { __simConfig?: unknown }).__simConfig;   // the page takes its config away once it has read it
const turn = () => new Promise<void>((ok) => setTimeout(ok, 5));

test('a line is judged by what has come over it', () => {
  const came = (transferSize: number, ms: number) => [{ transferSize, requestStart: 100, responseEnd: 100 + ms }];
  assert.equal(slowBy(came(1.7e6, 2900)), true, '5 Mbit/s'); assert.equal(slowBy(came(1.7e6, 400)), false, '34 Mbit/s');
  assert.equal(slowBy(came(5e4, 900)), undefined, 'too little to tell'); assert.equal(slowBy([{ transferSize: 0, requestStart: 0, responseEnd: 5 }]), undefined, 'from the cache');
});

test('on a slow line no sculpture is asked for before the stream\'s first state, then a few at a time in the order of the plan', async () => {
  const names = ['a', 'b', 'c', 'd', 'e', 'f', 'g'], stop = new AbortController(), got = names.map((n) => fetchInWorker(`/assets/${n}.glb`, n === 'b' ? stop.signal : undefined)!); got[1].catch(() => {});
  await turn(); assert.deepEqual(asked, [], 'the line belongs to the engine\'s file and the world\'s state');
  stop.abort(); await assert.rejects(got[1]);   // let go of while it waits: it is never asked for, and keeps nobody's place
  arrivalMark('stream-first-take'); await turn(); assert.equal(SLOW_AT_ONCE, 4);
  assert.deepEqual(asked, ['a.glb', 'c.glb', 'd.glb', 'e.glb']);
  worker.onmessage!({ data: { id: ids[1], loaded: 3, buffer: new ArrayBuffer(3), images: [] } }); await got[2]; assert.deepEqual(asked.slice(4), ['f.glb']);
  worker.onmessage!({ data: { id: ids[0], error: 'HTTP 404', status: 404 } }); await assert.rejects(got[0]); assert.deepEqual(asked.slice(5), ['g.glb'], 'one that failed gives its turn back too');
});
