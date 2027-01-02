// #12300: the engine's file fails or is cut while the page opens: the stream's reader loads it again until it holds, and the
// page says that the stream is not there only once that has lasted.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/replica-again.test.ts
import { afterEach, beforeEach, test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { NEEDED } from '../start/app-cdn.ts';
import { V2Bridge } from './bridge.ts';
import { STREAM_NOTICE, streamNotice } from './stream-health.ts';

const g = globalThis as Record<string, unknown>, before = new Map<string, PropertyDescriptor | undefined>();
const put = (key: string, value: unknown) => { if (!before.has(key)) before.set(key, Object.getOwnPropertyDescriptor(g, key)); Object.defineProperty(g, key, { value, configurable: true, writable: true }); };
let dir = '', posted: { t: string; message: string }[] = [];
beforeEach(() => {
  const local = new URL('../../../../.local/', import.meta.url).pathname;
  mkdirSync(local, { recursive: true });
  dir = mkdtempSync(join(local, 'replica-again-')); posted = [];
  put('engine', { asked: 0, started: 0, cut: 0 }); put('postMessage', (m: { t: string; message: string }) => { posted.push(m); });
});
afterEach(() => {
  rmSync(dir, { recursive: true, force: true });
  for (const [key, was] of before) if (was) Object.defineProperty(g, key, was); else delete g[key];
  before.clear();
});
const engine = () => g.engine as { asked: number; started: number; cut: number };
// as wasm-bindgen's: a start whose WASM is cut may be made again, and one that held is not made twice
const REPLICA = (from: string) => `let wasm;
export default async function init() { const e = globalThis.engine; if (wasm) return wasm; e.asked++; if (e.asked <= e.cut) throw new TypeError('network error'); e.started++; return wasm = { from: ${JSON.stringify(from)} }; }
export class StreamPlayer {} export const readPointer = () => ${JSON.stringify(from)};\n`;
const settle = async () => { for (let i = 0; i < 30; i++) await new Promise((r) => setImmediate(r)); };
let n = 0;
/** The replica's module in a worker of this name, its address given; time stands until the test moves it. */
async function worker(t: TestContext, name: string, replica: string) {
  put('name', name);
  const listeners: ((e: unknown) => void)[] = [];
  put('addEventListener', (type: string, f: (e: unknown) => void) => { if (type === 'message') listeners.push(f); });
  const m = await import(`./replica-served.ts?again-${n++}`) as typeof import('./replica-served.ts');
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const got: { held?: unknown; error?: unknown } = {};
  m.default().then((held) => { got.held = held; }, (error: unknown) => { got.error = error; });
  for (const f of listeners) f({ data: { replica }, stopImmediatePropagation: () => {} });
  await settle();
  return { m, got, pass: async (ms: number) => { for (let i = 0; i < ms; i += 250) { t.mock.timers.tick(250); await settle(); } } };
}
const at = (file: string) => pathToFileURL(join(dir, file)).href;

test('the WASM is cut once: it is fetched again, the engine starts once, and the visitor is told nothing', async (t) => {
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = 1;
  const { m, got, pass } = await worker(t, NEEDED, at('replica.js'));
  assert.deepEqual(got, {}, 'neither started nor given up');
  await pass(250);
  assert.deepEqual(got, { held: { from: 'origin' } });
  assert.equal(m.readPointer(), 'origin');
  await pass(m.REPLICA_NOTICE_MS * 2);
  assert.deepEqual(engine(), { asked: 2, started: 1, cut: 1 }, 'one engine, and nothing asked for once it runs');
  assert.deepEqual(posted, []);
});

test('the module is cut: it is asked for anew, by an address the browser has kept no failure of', async (t) => {
  const { got, pass } = await worker(t, NEEDED, at('replica.js'));
  assert.deepEqual(got, {});
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin'));
  await pass(1_000);
  assert.deepEqual(got, { held: { from: 'origin' } });
  assert.deepEqual(engine(), { asked: 1, started: 1, cut: 0 });
});

test('a file that never comes: the notice after 20 s and not before, tried on with growing waits; it goes when the file comes', async (t) => {
  t.mock.method(Math, 'random', () => 0.999_999);   // the longest waits
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = Infinity;
  const { m, got, pass } = await worker(t, NEEDED, at('replica.js'));
  const bridge = new V2Bridge({ rulesVersion: 'engine-file' }), notice = () => streamNotice({ failed: false, error: bridge.view.error ?? null, errorAtParts: 0, errorAt: 0, parts: 0, startedAt: 0, lastPartAt: null, now: 30_000 });
  assert.ok(m.REPLICA_NOTICE_MS >= 15_000 && m.REPLICA_NOTICE_MS <= 25_000, 'about 20 s');
  await pass(m.REPLICA_NOTICE_MS - 250);
  assert.deepEqual(posted, [], 'the ordinary loading picture until then');
  await pass(250);
  assert.equal(posted.length, 1);
  bridge.receive(posted[0] as Parameters<typeof bridge.receive>[0]);
  assert.equal(notice(), STREAM_NOTICE);
  const asked = engine().asked;
  assert.ok(asked >= 6 && asked <= 9, `waits that double from 250 ms, not a read each 250 ms: ${asked} in 20 s`);
  await pass(60_000);
  assert.ok(engine().asked >= asked + 5 && engine().asked <= asked + 7, `tried on every 10 s: ${engine().asked - asked} in a minute`);
  assert.equal(posted.length, 1, 'said once');
  assert.deepEqual(got, {});
  engine().cut = 0;
  await pass(10_000);
  assert.deepEqual(got, { held: { from: 'origin' } });
  assert.equal(engine().started, 1);
  assert.equal(posted.length, 2);
  bridge.receive(posted[1] as Parameters<typeof bridge.receive>[0]);
  assert.equal(notice(), null, 'the notice goes with the file, before the world is there');
});

test('a CDN copy that is cut with the origin\'s: both are tried again, and only one engine starts', async (t) => {
  const path = 'w/eden/v2/replica/3e17c6aab67e0b66';
  mkdirSync(join(dir, path), { recursive: true });
  writeFileSync(join(dir, 'cdn.js'), REPLICA('cdn')); writeFileSync(join(dir, path, 'replica.js'), REPLICA('origin'));
  put('location', { origin: pathToFileURL(dir).href }); engine().cut = 2;
  const { m, got, pass } = await worker(t, NEEDED, `${at('cdn.js')}#${join(dir, path, 'replica.js')}`);
  assert.deepEqual([engine().asked, got], [2, {}], 'the CDN\'s, then the origin\'s');
  await pass(30_000);
  assert.deepEqual(got, { held: { from: 'cdn' } });
  assert.equal(m.readPointer(), 'cdn');
  assert.deepEqual(engine(), { asked: 3, started: 1, cut: 2 });
});

test('another worker, the history\'s, is told of the failure at once, as before', async (t) => {
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = 1;
  const { got, pass } = await worker(t, '', at('replica.js'));
  assert.match(String(got.error), /network error/);
  await pass(30_000);
  assert.equal(engine().asked, 1);
  assert.deepEqual(posted, []);
});
