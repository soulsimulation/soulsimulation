// #12300: the engine's file fails or is cut while the page opens: the stream's reader loads it again until it holds, and the
// page says that the stream is not there only once that has lasted.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/replica-again.test.ts
import { afterEach, beforeEach, test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { registerHooks } from 'node:module';
import { V2Bridge } from './bridge.ts';
import { STREAM_NOTICE, streamNotice } from './stream-health.ts';

// each test has modules of its own (an address arrives once per instance), replica-again.ts the replica-served.ts of the same test
registerHooks({ resolve: (s, c, next) => { const q = /replica-again\.ts(\?.+)$/.exec(c.parentURL ?? ''); return next(q && s === './replica-served.ts' ? s + q[1] : s, c); } });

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
/** The replica's module in the stream's worker or the history's, its address given; time stands until the test moves it. */
async function worker(t: TestContext, whose: 'stream' | 'history', replica: string) {
  const listeners: ((e: unknown) => void)[] = [];
  put('addEventListener', (type: string, f: (e: unknown) => void) => { if (type === 'message') listeners.push(f); });
  const own = `?t${n++}`, again = whose === 'stream' ? await import(`./replica-again.ts${own}`) as typeof import('./replica-again.ts') : null;
  const m = await import(`./replica-served.ts${own}`) as typeof import('./replica-served.ts');
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const got: { held?: unknown; error?: unknown } = {};
  m.default().then((held) => { got.held = held; }, (error: unknown) => { got.error = error; });
  for (const f of listeners) f({ data: { replica }, stopImmediatePropagation: () => {} });
  await settle();
  return { m, notice: again?.REPLICA_NOTICE_MS ?? 0, got, post: async (data: unknown) => { for (const f of listeners) f({ data, stopImmediatePropagation: () => assert.fail('the reader has this message too') }); await settle(); }, pass: async (ms: number) => { for (let i = 0; i < ms; i += 250) { t.mock.timers.tick(250); await settle(); } } };
}
const at = (file: string) => pathToFileURL(join(dir, file)).href;

test('the WASM is cut once: it is asked for again, the engine starts once, and the visitor is told nothing', async (t) => {
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = 1;
  const { m, notice, got, pass } = await worker(t, 'stream', at('replica.js'));
  assert.deepEqual(got, {}, 'neither started nor given up');
  await pass(250);
  assert.deepEqual(got, { held: { from: 'origin' } });
  assert.equal(m.readPointer(), 'origin');
  await pass(notice * 2);
  assert.deepEqual(engine(), { asked: 2, started: 1, cut: 1 }, 'one engine, and nothing asked for once it runs');
  assert.deepEqual(posted, []);
});

test('the module is cut: it is asked for anew, by an address the browser has kept no failure of', async (t) => {
  const { got, pass } = await worker(t, 'stream', at('replica.js'));
  assert.deepEqual(got, {});
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin'));
  await pass(1_000);
  assert.deepEqual(got, { held: { from: 'origin' } });
  assert.deepEqual(engine(), { asked: 1, started: 1, cut: 0 });
});

test('a file that never comes: the notice after 20 s and not before, tried on with growing waits; it goes when the file comes', async (t) => {
  t.mock.method(Math, 'random', () => 0.999_999);   // the longest waits
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = Infinity;
  const { notice: NOTICE, got, pass } = await worker(t, 'stream', at('replica.js'));
  const bridge = new V2Bridge({ rulesVersion: 'engine-file' }), notice = () => streamNotice({ failed: false, error: bridge.view.error ?? null, errorAtParts: 0, errorAt: 0, parts: 0, startedAt: 0, lastPartAt: null, now: 30_000 });
  assert.ok(NOTICE >= 15_000 && NOTICE <= 25_000, 'about 20 s');
  await pass(NOTICE - 250);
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
  const { m, got, pass } = await worker(t, 'stream', `${at('cdn.js')}#${join(dir, path, 'replica.js')}`);
  assert.deepEqual([engine().asked, got], [2, {}], 'the CDN\'s, then the origin\'s');
  await pass(30_000);
  assert.deepEqual(got, { held: { from: 'cdn' } });
  assert.equal(m.readPointer(), 'cdn');
  assert.deepEqual(engine(), { asked: 3, started: 1, cut: 2 });
});

test('a release between the module and its WASM: both are asked for anew, so the next engine starts whole', async (t) => {
  // a module starts only with the WASM of its own release, which is what the same address gives by then
  const release = (v: string) => { put('served', v); writeFileSync(join(dir, 'replica.js'), `export default async function init() { const e = globalThis.engine; e.asked++; if (e.asked <= e.cut) throw new TypeError('network error'); if (globalThis.served !== '${v}') throw new WebAssembly.LinkError('import'); e.started++; return '${v}'; }
export const readPointer = () => '${v}';\n`); };
  release('old'); engine().cut = 1;
  const { m, got, pass } = await worker(t, 'stream', at('replica.js'));
  assert.equal(engine().asked, 1);
  release('new');
  await pass(1_000);
  assert.deepEqual(got, { held: 'new' });
  assert.equal(m.readPointer(), 'new');
  assert.deepEqual(engine(), { asked: 2, started: 1, cut: 1 });
});

test('a broken WASM: the next load goes past the browser\'s copy, once', async (t) => {
  const asked: unknown[] = [];
  put('fetch', async (url: URL, init: RequestInit) => { asked.push([url.pathname.split('/').at(-1), init.cache]); return 'bytes'; });
  writeFileSync(join(dir, 'replica.js'), `export default async function init(from) { const e = globalThis.engine; e.asked++; await from?.module_or_path; if (e.asked <= e.cut) throw new WebAssembly.CompileError('half'); e.started++; return 'held'; }\n`);
  engine().cut = 4;
  const { got, pass } = await worker(t, 'stream', at('replica.js'));
  assert.deepEqual(asked, [], 'the first load may take the kept copy');
  await pass(30_000);
  assert.deepEqual(got, { held: 'held' });
  assert.equal(engine().asked, 5);
  assert.deepEqual(asked, [['replica_bg.wasm', 'reload']]);
});

test('after some minutes, or in a hidden tab, it is asked for about once a minute; a tab shown again asks at once', async (t) => {
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = Infinity;
  const { got, pass, post } = await worker(t, 'stream', at('replica.js'));
  const in5 = async () => { const before = engine().asked; await pass(5 * 60_000); return engine().asked - before; };
  await post({ hidden: true }); await pass(10_000);   // the wait it was in
  const away = await in5();
  assert.ok(away >= 3 && away <= 7, `hidden: ${away} in 5 minutes`);
  const before = engine().asked;
  await post({ hidden: false });
  assert.equal(engine().asked, before + 1, 'shown: at once');
  const long = await in5();
  assert.ok(long >= 3 && long <= 7, `in front, after minutes: ${long} in 5 minutes`);
  engine().cut = 0;
  await pass(75_000);
  assert.deepEqual(got, { held: { from: 'origin' } });
});

test('another worker, the history\'s, is told of the failure at once, as before', async (t) => {
  writeFileSync(join(dir, 'replica.js'), REPLICA('origin')); engine().cut = 1;
  const { got, pass } = await worker(t, 'history', at('replica.js'));
  assert.match(String(got.error), /network error/);
  await pass(30_000);
  assert.equal(engine().asked, 1);
  assert.deepEqual(posted, []);
});
