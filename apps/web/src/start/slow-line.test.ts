// On a slow line what the first picture needs comes before the sculptures (slow-line.ts, asset-fetch.ts, lazy-assets.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/slow-line.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';

const asked: string[] = [], sent = new Map<string, number>(); let worker!: { onmessage: ((ev: { data: unknown }) => void) | null };
class FakeWorker { onmessage = null; onerror = null; constructor() { worker = this; } terminate() {} postMessage(m: { id: number; url?: string }) { if (m.url) { const n = /(\w)\.glb$/.exec(m.url)![1]; asked.push(n); sent.set(n, m.id); } } }
const set = (k: string, value: unknown) => Object.defineProperty(globalThis, k, { configurable: true, value });
set('Worker', FakeWorker); set('location', new URL('https://world.example/w/slow?slowline=1')); set('window', Object.assign(globalThis, { __simConfig: { v2Stream: '/s/w/slow/' } }));
const { slowBy, SLOW_AT_ONCE, HOLD_MS, Turns } = await import('./slow-line.ts'), { arrivalMark } = await import('./arrival-marks.ts'), { fetchInWorker } = await import('../gen-mesh/asset-fetch.ts');
const { arrivalGate, lookedFrom, planEager, waitsFor } = await import('../gen-mesh/lazy-assets.ts');
delete (globalThis as { __simConfig?: unknown }).__simConfig;   // the page takes its config away once it has read it
const turn = () => new Promise<void>((ok) => setTimeout(ok, 5)), sha = (n: string) => n.repeat(64);
const came = (...rows: [bytes: number, from: number, to: number][]) => rows.map(([transferSize, responseStart, responseEnd]) => ({ transferSize, responseStart, responseEnd }));
/** The page's own code as it comes at 50 Mbit/s: 1.9 MB in 0.3 s, several files at once. */
const code = came([1.2e6, 200, 480], [5e5, 210, 500], [2e5, 300, 510]);

test('a line is judged by the time in which bytes came, and only when enough of them did', () => {
  assert.equal(slowBy(code), false, '50 Mbit/s'); assert.equal(slowBy(came([1.7e6, 250, 2900], [2e5, 260, 3200])), true, '5 Mbit/s');
  assert.equal(slowBy([...code, ...came([2.5e5, 3300, 3340])]), false, 'the same line, and a world starting up that answers 2.8 s later');
  assert.equal(slowBy(Array.from({ length: 40 }, (_, i) => came([1.2e4, i * 5000, i * 5000 + 2])[0])), false, 'a second visit: forty small answers over minutes');
  assert.equal(slowBy(came([5e4, 100, 900])), undefined, 'too little to tell'); assert.equal(slowBy([]), undefined);
  assert.equal(slowBy(came([0, 100, 9000], [1e6, 0, 9000])), undefined, 'from the cache, or a server that does not say when');
});

test('nothing to say about the line: as any other, for good; a slow one may turn out good, a good one never slow', async () => {
  const had = location, entries = performance.getEntriesByType; let rows = came([5e4, 100, 900]); performance.getEntriesByType = (() => rows) as never;
  const fresh = async (n: number) => (await import(`./slow-line.ts?line=${n}`) as typeof import('./slow-line.ts')).slowLine;
  try {
    set('location', new URL('https://world.example/w/slow')); const slow = came([1.9e6, 200, 3200]);
    const unknown = await fresh(1); assert.equal(unknown(), false); rows = slow; assert.equal(unknown(), false, 'what came since shared the line with the sculptures');
    const thin = await fresh(2); assert.equal(thin(), true); rows = code; assert.equal(thin(), false); rows = slow; assert.equal(thin(), false);
  } finally { performance.getEntriesByType = entries; set('location', had); }
});

test('a line that turns out good lets all go, whatever they waited for', () => {
  let most = 1; const went: string[] = []; const turns = new Turns(new Promise(() => {}), () => most); for (const f of ['a', 'b']) turns.take(f, () => went.push(f));
  assert.equal(went.length, 0); most = Infinity; turns.take('c', () => went.push('c')); assert.deepEqual(went, ['a', 'b', 'c']);
});

test('a stream that never comes keeps the sculptures 45 seconds', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const { sculptureTurn } = await import(`./slow-line.ts?hold=${1}`) as typeof import('./slow-line.ts'), settle = async () => { for (let i = 0; i < 10; i++) await Promise.resolve(); };
  let went = 0; sculptureTurn('a', () => { went++; }); assert.equal(HOLD_MS, 45_000);
  t.mock.timers.tick(44_999); await settle(); assert.equal(went, 0); t.mock.timers.tick(1); await settle(); assert.equal(went, 1);
});

test('the cover waits for the sculptures of the plan 8 seconds from when all else is ready, not 30', (t) => {
  const def = { name: 'thing', size: { box: [1, 1, 1] }, make: { kind: 'mesh', asset: sha('a') } }; let now = 1000; t.mock.method(performance, 'now', () => now);
  planEager({ entities: [{ id: 'e', def: 'thing', at: [0, 0] } as never], assetBytes: { [sha('a')]: 1000 } }, () => def as never, () => [0, 0], [0, 0], [0, 10]);
  now = 20_000; assert.equal(arrivalGate.pending(), true); arrivalGate.ready(); now = 27_900; assert.equal(arrivalGate.pending(), true);
  now = 28_001; assert.equal(arrivalGate.pending(), false);
});

test('no sculpture is asked for before the stream\'s first state, then a few at a time: as planned behind the cover, after it what looks largest from where the camera is now', async () => {
  const stop = new AbortController(), got = new Map([...'abcdef123'].map((n) => [n, fetchInWorker(`/assets/${sha(n)}.glb`, n === 'b' ? stop.signal : undefined)!])); got.get('b')!.catch(() => {});
  const comes = async (n: string) => { worker.onmessage!({ data: { id: sent.get(n), loaded: 3, buffer: new ArrayBuffer(3), images: [] } }); await got.get(n); };
  await turn(); assert.deepEqual(asked, [], 'the line belongs to the engine\'s file and the world\'s state');
  stop.abort(); await assert.rejects(got.get('b')!);   // let go of while it waits: it is never asked for, and keeps nobody's place
  arrivalMark('stream-first-take'); await turn(); assert.equal(SLOW_AT_ONCE, 4); assert.deepEqual(asked, ['a', 'c', 'd', 'e']);
  await comes('c'); assert.deepEqual(asked.slice(4), ['f']);
  worker.onmessage!({ data: { id: sent.get('a'), error: 'HTTP 404', status: 404 } }); await assert.rejects(got.get('a')!); assert.deepEqual(asked.slice(5), ['1'], 'one that failed gives its turn back too');
  const world = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, 1.6, 0.1, 1000), stands = (n: string, x: number) => { const thing = new THREE.Group(); thing.position.set(x, 0, 0); world.add(thing); waitsFor(sha(n), thing, 4); return thing; };
  const look = (x: number) => { camera.position.set(x, 2, 20); camera.lookAt(x, 0, 0); camera.updateMatrixWorld(); lookedFrom(camera); };
  stands('2', 0); stands('3', 500); look(0); arrivalMark('card-done'); await turn(); look(500);   // the viewer has moved on
  await comes('d'); assert.deepEqual(asked.slice(6), ['3'], 'what stands before the camera now, though asked for later');
});
