// index.html's entry can run before the page has #root (mount-root.ts): the app still mounts, exactly once.
import test from 'node:test';
import assert from 'node:assert/strict';
import { mountRoot, READER_WAIT_MS } from './mount-root.ts';

function page(readyState: DocumentReadyState, root: object | null) {
  const on: { type: string; f: () => void; once: boolean }[] = [];
  const doc = { readyState, getElementById: (id: string) => (id === 'root' ? root : null), addEventListener: (type: string, f: () => void, o?: { once?: boolean }) => { on.push({ type, f, once: !!o?.once }); } };
  return { on, parsed(el: object | null) { root = el; doc.readyState = 'interactive'; for (const l of on.splice(0)) { l.f(); if (!l.once) on.push(l); } }, doc: doc as unknown as Document };
}
const ROOT = { id: 'root' };

for (const state of ['loading', 'interactive', 'complete'] as const) test(`#root is there (${state}): mounts at once, and never again`, () => {
  const p = page(state, ROOT), got: unknown[] = [];
  mountRoot((r) => got.push(r), p.doc);
  assert.deepEqual(got, [ROOT]); assert.equal(p.on.length, 0, 'waits for nothing');
  p.parsed(ROOT);
  assert.equal(got.length, 1);
});

test('the entry runs before #root is parsed: mounts once, when the page is parsed', () => {
  const p = page('loading', null), got: unknown[] = [];
  mountRoot((r) => got.push(r), p.doc);
  assert.deepEqual(got, []); assert.deepEqual(p.on.map((l) => [l.type, l.once]), [['DOMContentLoaded', true]]);
  p.parsed(ROOT); p.parsed(ROOT);
  assert.deepEqual(got, [ROOT]);
});

test('a parsed page with no #root says so', () => {
  assert.throws(() => mountRoot(() => assert.fail('mounted'), page('interactive', null).doc), /no #root/);
  const late = page('loading', null);
  mountRoot(() => assert.fail('mounted'), late.doc);
  assert.throws(() => late.parsed(null), /no #root/);
});

test('#11010: a stream reader that is starting is let start first, a bounded time; the app mounts once', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const got: string[] = [], turn = async () => { for (let i = 0; i < 4; i++) await null; };
  let runs = () => {};
  mountRoot(() => got.push('runs'), page('interactive', ROOT).doc, () => new Promise((y) => { runs = y; }));
  await turn(); assert.equal(got.length, 0, 'not before the worker runs');
  runs(); await turn(); assert.deepEqual(got, ['runs'], 'at once when it does');
  t.mock.timers.tick(READER_WAIT_MS); assert.deepEqual(got, ['runs'], 'and never again');
  mountRoot(() => got.push('never'), page('interactive', ROOT).doc, () => new Promise(() => {}));
  t.mock.timers.tick(READER_WAIT_MS - 1); assert.equal(got.length, 1);
  t.mock.timers.tick(1); assert.deepEqual(got, ['runs', 'never'], 'a worker that never starts holds nothing');
  mountRoot(() => got.push('none'), page('interactive', ROOT).doc, () => null);
  assert.equal(got.at(-1), 'none', 'no reader, or one that runs: at once');
});
