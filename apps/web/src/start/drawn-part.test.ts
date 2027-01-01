// A small part of how a body is drawn that does not come: asked for again, the page stays, and only its absence for good is said (drawn-part.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/drawn-part.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { ALONE } from './app-cdn.ts';
import { arrivalMark } from './arrival-marks.ts';
import { AGAIN_MS, drawnPart, PLAINER, SAID_MS, tellsViewer } from './drawn-part.ts';

const settle = async () => { for (let i = 0; i < 40; i++) await Promise.resolve(); };
const noted = (e: object) => (globalThis as unknown as Record<string, WeakSet<object> | undefined>)[ALONE]?.has(e);
/** A part that fails `times` times, and what the page's own rule (phased-entry.ts) would have done about each failure. */
function part(times: number) {
  const errors: Error[] = []; let asked = 0;
  return { errors, asked: () => asked, load: async () => { asked++; if (errors.length < times) { errors.push(Error('Failed to fetch dynamically imported module')); throw errors.at(-1)!; } return 'here'; } };
}
const lines: { textContent: string; className: string; setAttribute: () => void; remove: () => void }[] = []; let reloads = 0;
const frame = { append: (l: (typeof lines)[0]) => lines.push(l) }, page = Object.assign(new EventTarget(), { top: null as unknown }); page.top = page;
Object.assign(globalThis, { window: Object.assign(page, { self: page }), location: { reload: () => { reloads++; }, search: '', pathname: '/w/eden/' }, document: { querySelector: () => frame,
  createElement: () => { const line = { textContent: '', className: '', setAttribute: () => {}, remove: () => { lines.splice(lines.indexOf(line), 1); } }; return line; } } });
const browser = { onLine: true, webdriver: false }; Object.defineProperty(globalThis, 'navigator', { value: browser, configurable: true });

test('fails once, or twice: it comes, the page stays, and nobody is told', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); arrivalMark('card-done'); assert.deepEqual(AGAIN_MS, [1_000, 5_000]);
  for (const times of [1, 2]) {
    const p = part(times); let got: string | null | undefined; void drawnPart('Hugs', p.load).then((m) => { got = m; }); await settle();
    for (const ms of AGAIN_MS.slice(0, times)) { assert.equal(got, undefined); t.mock.timers.tick(ms - 1); await settle(); const n = p.asked(); t.mock.timers.tick(1); await settle(); assert.equal(p.asked(), n + 1); }
    assert.equal(got, 'here'); assert.equal(p.errors.length, times); assert.ok(p.errors.every(noted), 'the page\'s rule leaves each of them alone');
  }
  assert.equal(lines.length, 0); assert.equal(reloads, 0);
});

test('the line never stands in a picture, a feed, a recording, a live stream or a page inside another', async () => {
  const own = { search: '', webdriver: false, framed: false }; assert.equal(tellsViewer(own), true); assert.equal(tellsViewer({ ...own, search: '?look=2' }), true);
  for (const search of ['?shot=1', '?feed=1', '?track=/walk.json', '?stream=1']) assert.equal(tellsViewer({ ...own, search }), false, search);
  assert.equal(tellsViewer({ ...own, webdriver: true }), false, 'a browser driven by a tool: the films'); assert.equal(tellsViewer({ ...own, framed: true }), false);
  const at = location as { search: string }; at.search = '?stream=1'; assert.equal(await drawnPart('Hugs', part(Infinity).load, []), null); await settle(); at.search = ''; assert.equal(lines.length, 0);
});

test('fails for good, as when its old name is gone after a release: the page goes on without it and says so once, and never loads itself anew', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const two = [part(Infinity), part(Infinity)], got = Promise.all(two.map((p) => drawnPart('Hugs', p.load)));
  for (const ms of AGAIN_MS) { await settle(); assert.equal(lines.length, 0, 'not while it may still come'); t.mock.timers.tick(ms); }
  assert.deepEqual(await got, [null, null]); await settle(); assert.deepEqual(two.map((p) => p.asked()), [3, 3]); assert.ok(two.every((p) => p.errors.every(noted)));
  assert.deepEqual(lines.map((l) => l.textContent), [PLAINER], 'one line for both'); assert.match(PLAINER, /drawn more simply.*Reload the page/); assert.equal(reloads, 0);
  t.mock.timers.tick(SAID_MS); assert.equal(lines.length, 0, 'and it does not stay');
});

test('the line takes no touch and stands below the top bar, not on the chip at the foot of a phone', () => {
  const rule = (of: string, css: string) => readFileSync(new URL(css, import.meta.url), 'utf8').match(new RegExp(`^\\${of} ?\\{([^}]*)`, 'm'))![1], line = rule('.part-missing', './styles.css');
  assert.match(line, /pointer-events: none/); assert.match(line, /top: calc\(var\(--app-hud-bottom/); assert.doesNotMatch(line, /bottom: /); assert.match(rule('.soul-chip', '../hud/world-chrome.css'), /;bottom:/);
});

test('offline for a minute: it is asked for again once the browser is online, and nobody is told', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); browser.onLine = false; const p = part(1); let got: string | null | undefined; void drawnPart('Hugs', p.load).then((m) => { got = m; }); await settle();
  for (let s = 0; s < 60; s++) { t.mock.timers.tick(1_000); await settle(); } assert.equal(p.asked(), 1); assert.equal(got, undefined);
  browser.onLine = true; page.dispatchEvent(new Event('online')); await settle(); assert.equal(got, 'here'); assert.equal(lines.length, 0); assert.ok(p.errors.every(noted));
});

test('how one lies in a place fails twice and comes the third time: the next picture is drawn with it', async (t) => {
  const errors: Error[] = [], hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/lie-within.ts') && errors.length < 2) { errors.push(Error('not there')); throw errors.at(-1)!; } return next(at, ctx); } });
  const lie = await import('../people/lie-in.ts'); t.mock.timers.enable({ apis: ['setTimeout'] });
  try { let over = false; const ready = lie.insideReady().then(() => { over = true; }); for (let i = 0; i < 400 && !over; i++) { await new Promise((ok) => setImmediate(ok)); t.mock.timers.tick(100); } await ready; } finally { hook.deregister(); }
  assert.equal(errors.length, 2); assert.ok(errors.every(noted), 'none of them loads the page anew'); assert.ok(lie.inside);
});
