// The last minute of the past that was read is kept (history-worker.ts `minutes`): a second step into it reads nothing,
// neither its files nor its state. Run on the worker itself, with a stand-in for the engine library that counts its reads.
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { deflateRawSync } from 'node:zlib';
import { encode } from './source/profile.ts';
import type { HistoryMsg } from './history-worker.ts';

const MIN = 60_000_000, DAY = 86_400_000_000, bytes = (s: string) => new TextEncoder().encode(s);
const page = globalThis as unknown as Record<string, unknown>;
let reads = 0, broken = false;
page.readTimeline = (_header: Uint8Array, _bundle: Uint8Array, _sha: Uint8Array, from: bigint, to: bigint) => {
  reads++;
  if (broken) throw new Error('a damaged part');
  return encode(new Map<number, unknown>([[1, Number(from)], [2, []], [3, []], [4, Number(from)], [5, Number(to - from)], [7, [0, 0, 0]]]));
};
registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: 'data:text/javascript,export default async()=>{};export const historyTimeline=(...a)=>globalThis.readTimeline(...a);', shortCircuit: true } : next(s, c)) });

const files = new Map<string, Uint8Array>([['header', bytes('header')]]);
const minutes = [0, 1, 2].map((n) => ({ start: n * MIN, key: `minute-${n}`, sha: new Uint8Array(32).fill(n) }));
for (const m of minutes) files.set(m.key, new Uint8Array(deflateRawSync(encode(new Map<number, unknown>([[3, m.start], [4, MIN], [5, new Map()], [6, new Map([[8, []]])]])))));
files.set('bundles/00000000/index', encode(new Map<number, unknown>([[3, minutes.map((m) => [m.start, bytes(m.key), m.sha])]])));
let asked = 0;
page.fetch = async (u: URL) => { asked++; const f = files.get(u.pathname.slice(1)); return new Response(f as BodyInit | undefined, { status: f ? 200 : 404 }); };

let said: (m: HistoryMsg) => void = () => {};
const worker = { onmessage: null as unknown as (e: { data: unknown }) => void, postMessage: (m: HistoryMsg) => said(m) };
page.self = worker;
mock.timers.enable({ apis: ['setTimeout'] });
await import('./history-worker.ts');
let seq = 0;
const step = (at: number) => new Promise<HistoryMsg>((ok) => { said = ok; worker.onmessage({ data: { base: 'https://world.example/', seq: ++seq, at, now: 2 * DAY } }); });
/** A step into the past, and what it read: files asked for, minutes read. */
async function read(at: number) {
  const was = [asked, reads], m = await step(at);
  assert.equal(m.t, 'seeked', JSON.stringify(m));
  const { at: moment, start, seq: of } = (m as Extract<HistoryMsg, { t: 'seeked' }>).s;
  assert.deepEqual([moment, of], [at, seq], 'the answer is this step\'s');
  return { start, files: asked - was[0], minutes: reads - was[1] };
}

test('a second step into a minute already read reads nothing', async () => {
  assert.deepEqual(await read(1e6), { start: 0, files: 3, minutes: 1 }, 'the first: header, index, minute');
  assert.deepEqual(await read(30e6), { start: 0, files: 0, minutes: 0 });
  assert.deepEqual(await read(2e6), { start: 0, files: 0, minutes: 0 }, 'back in it too');
});

test('one minute is kept: another one takes its place', async () => {
  assert.deepEqual(await read(MIN + 1e6), { start: MIN, files: 1, minutes: 1 });
  assert.deepEqual(await read(MIN + 5e6), { start: MIN, files: 0, minutes: 0 });
  assert.deepEqual(await read(1e6), { start: 0, files: 0, minutes: 1 }, 'read again, from the file still here');
});

test('two steps at once, into the kept minute and into another: each gets its own', async () => {
  const got: HistoryMsg[] = [];
  await new Promise<void>((ok) => {
    said = (m) => { if (got.push(m) === 2) ok(); };
    for (const at of [3e6, 2 * MIN + 1e6]) worker.onmessage({ data: { base: 'https://world.example/', seq: ++seq, at, now: 2 * DAY } });
  });
  assert.deepEqual(got.map((m) => (m.t === 'seeked' ? [m.s.at, m.s.start] : m.message)).sort(), [[2 * MIN + 1e6, 2 * MIN], [3e6, 0]].sort());
});

test('the kept minute is let go a minute after the last step into the past', async () => {
  await read(1e6);
  mock.timers.tick(59_000);
  assert.equal((await read(2e6)).minutes, 0, 'still here, and kept a minute more');
  mock.timers.tick(59_000);
  assert.equal((await read(3e6)).minutes, 0);
  mock.timers.tick(60_000);
  assert.deepEqual(await read(4e6), { start: 0, files: 0, minutes: 1 });
});

test('a minute that could not be read is not kept: the next step reads it again', async () => {
  broken = true;
  assert.deepEqual(await step(MIN + 1e6), { t: 'error', seq, message: 'a damaged part' });
  assert.deepEqual(await step(MIN + 1e6), { t: 'error', seq, message: 'a damaged part' });
  broken = false;
  assert.deepEqual(await read(MIN + 1e6), { start: MIN, files: 2, minutes: 1 }, 'its index and its file: neither is trusted any more');
});
