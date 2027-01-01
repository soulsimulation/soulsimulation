// A small part of how a body is drawn that does not come: asked for again, the page stays, and only its absence for good is said (drawn-part.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/drawn-part.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { ALONE } from './app-cdn.ts';
import { arrivalMark } from './arrival-marks.ts';
import { AGAIN_MS, drawnPart, PLAINER, SAID_MS } from './drawn-part.ts';

const settle = async () => { for (let i = 0; i < 40; i++) await Promise.resolve(); };
const noted = (e: object) => (globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE]?.has(e);
/** A part that fails `times` times, and what the page's own rule (phased-entry.ts) would have done about each failure. */
function part(times: number) {
  const errors: Error[] = []; let asked = 0;
  return { errors, asked: () => asked, load: async () => { asked++; if (errors.length < times) { errors.push(Error('Failed to fetch dynamically imported module')); throw errors.at(-1)!; } return 'here'; } };
}
const lines: { textContent: string; className: string; onclick: () => void; remove: () => void }[] = []; let reloads = 0;
Object.assign(globalThis, { document: { createElement: () => { const line = { textContent: '', className: '', onclick: () => {}, remove: () => { lines.splice(lines.indexOf(line), 1); } }; return line; }, body: { append: (l: (typeof lines)[0]) => lines.push(l) } }, location: { reload: () => { reloads++; }, search: '', pathname: '/w/eden/' } });

test('fails once, or twice: it comes, the page stays, and nobody is told', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); arrivalMark('card-done'); assert.deepEqual(AGAIN_MS, [1_000, 5_000]);
  for (const times of [1, 2]) {
    const p = part(times); let got: string | null | undefined; void drawnPart('Hugs', p.load).then((m) => { got = m; }); await settle();
    for (const ms of AGAIN_MS.slice(0, times)) { assert.equal(got, undefined); t.mock.timers.tick(ms - 1); await settle(); const n = p.asked(); t.mock.timers.tick(1); await settle(); assert.equal(p.asked(), n + 1); }
    assert.equal(got, 'here'); assert.equal(p.errors.length, times); assert.ok(p.errors.every(noted), 'the page\'s rule leaves each of them alone');
  }
  assert.equal(lines.length, 0); assert.equal(reloads, 0);
});

test('fails for good, as when its old name is gone after a release: the page goes on without it and says so once; only a press loads the page anew', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const two = [part(Infinity), part(Infinity)], got = Promise.all(two.map((p) => drawnPart('Hugs', p.load)));
  for (const ms of AGAIN_MS) { await settle(); assert.equal(lines.length, 0, 'not while it may still come'); t.mock.timers.tick(ms); }
  assert.deepEqual(await got, [null, null]); await settle(); assert.deepEqual(two.map((p) => p.asked()), [3, 3]); assert.ok(two.every((p) => p.errors.every(noted)));
  assert.deepEqual(lines.map((l) => l.textContent), [PLAINER], 'one line for both'); assert.match(PLAINER, /drawn more simply.*Reload the page/); assert.equal(reloads, 0);
  const line = lines[0]; line.onclick(); assert.equal(reloads, 1); t.mock.timers.tick(SAID_MS); assert.equal(lines.length, 0, 'and it does not stay');
});

test('how one lies in a place fails twice and comes the third time: the next picture is drawn with it', async (t) => {
  const errors: Error[] = [], hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/lie-within.ts') && errors.length < 2) { errors.push(Error('not there')); throw errors.at(-1)!; } return next(at, ctx); } });
  const lie = await import('../people/lie-in.ts'); t.mock.timers.enable({ apis: ['setTimeout'] });
  try { let over = false; const ready = lie.insideReady().then(() => { over = true; }); for (let i = 0; i < 400 && !over; i++) { await new Promise((ok) => setImmediate(ok)); t.mock.timers.tick(100); } await ready; } finally { hook.deregister(); }
  assert.equal(errors.length, 2); assert.ok(errors.every(noted), 'none of them loads the page anew'); assert.ok(lie.inside);
});
