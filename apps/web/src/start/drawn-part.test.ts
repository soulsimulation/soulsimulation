// A small part of how a body is drawn that does not come: asked for again, the page stays, and only its absence for good is said (drawn-part.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/drawn-part.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { ALONE } from './app-cdn.ts';
import { arrivalMark } from './arrival-marks.ts';
import { AGAIN_MS, ASKED_MS, COMING, drawnPart, picturePart, PLAINER, REST_MS, SAID_MS, say, sharedPart, tellsViewer } from './drawn-part.ts';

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

test('a part the picture is wrong without, while the cover is up: asked for three times, and only the last failure is left to the page\'s rule', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const at = location as { search: string }, p = part(Infinity); let over: unknown; at.search = '?shot=1'; picturePart('Looks', p.load).catch((e) => { over = e; });
  for (const ms of AGAIN_MS) { await settle(); t.mock.timers.tick(ms); } await settle(); at.search = '';
  assert.equal(over, p.errors[2]); assert.deepEqual(p.errors.map(noted), [true, true, false]);
});

test('the people are late but there when the cover goes: nobody is told that they are still loading', async () => {
  let here = false; say('late, and here by then', () => !here); await settle(); here = true; arrivalMark('card-done'); await settle(); assert.deepEqual(lines, []);
});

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
  for (const search of ['?shot=1', '?feed=1', '?track=/walk.json', '?stream=1', '?onair=1', '?camera=orbit&onair=1']) assert.equal(tellsViewer({ ...own, search }), false, search);
  assert.equal(tellsViewer({ ...own, webdriver: true }), false, 'a browser driven by a tool: the films'); assert.equal(tellsViewer({ ...own, framed: true }), false);
  const at = location as { search: string }; at.search = '?onair=1'; assert.equal(await drawnPart('Hugs', part(Infinity).load, []), null); await settle(); at.search = ''; assert.equal(lines.length, 0);
});

test('fails for good, as when its old name is gone after a release: the page goes on without it and says so once, and never loads itself anew', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const two = [part(Infinity), part(Infinity)], got = Promise.all([drawnPart('Hugs', two[0].load), picturePart('Looks', two[1].load).catch(() => null)]);   // the second would have loaded the page anew while the cover was up
  for (const ms of AGAIN_MS) { await settle(); assert.equal(lines.length, 0, 'not while it may still come'); t.mock.timers.tick(ms); }
  assert.deepEqual(await got, [null, null]); await settle(); assert.deepEqual(two.map((p) => p.asked()), [3, 3]); assert.ok(two.every((p) => p.errors.every(noted)));
  assert.deepEqual(lines.map((l) => l.textContent), [PLAINER], 'one line for both'); assert.match(PLAINER, /drawn more simply.*Reload the page/); assert.equal(reloads, 0);
  t.mock.timers.tick(SAID_MS); assert.equal(lines.length, 0, 'and it does not stay');
});

test('the line takes no touch and stands below the top bar, not on the chip at the foot of a phone', () => {
  const rule = (of: string, css: string) => readFileSync(new URL(css, import.meta.url), 'utf8').match(new RegExp(`^\\${of} ?\\{([^}]*)`, 'm'))![1], line = rule('.part-missing', './styles.css');
  assert.match(line, /pointer-events: none/); assert.match(line, /top: calc\(var\(--app-hud-bottom/); assert.doesNotMatch(line, /bottom: /);
  const over = (css: string) => Number(css.match(/z-index: ?(\d+)/)![1]); assert.ok(over(line) < over(rule('.dialogue-dock.contextual', '../speech/DialogueDock.css')), 'an open conversation on a phone lies over it'); assert.match(rule('.soul-chip', '../hud/world-chrome.css'), /;bottom:/);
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

test('the clothes of a default person do not come: the person is drawn without them, not as a stand-in', async (t) => {
  const errors: Error[] = [], hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/presets.mjs')) { errors.push(Error('not there')); throw errors.at(-1)!; } return next(at, ctx); } });
  const { collectTemplateAppearance } = await import('../people/human-appearance.ts'); t.mock.timers.enable({ apis: ['setTimeout'] });
  try { let got: unknown = 'waits'; collectTemplateAppearance({} as never, 'casual', 'a').then((v) => { got = v; }, (e) => { got = e; });
    for (let i = 0; i < 400 && got === 'waits'; i++) { await new Promise((ok) => setImmediate(ok)); t.mock.timers.tick(100); } assert.equal(got, undefined); } finally { hook.deregister(); }
  assert.equal(errors.length, 3); assert.ok(errors.every(noted), 'the page stays');
});

test('a building site\'s drawing does not come: the next word of a site asks for it again, and what was said before is drawn too', async (t) => {
  const errors: Error[] = [], hook = registerHooks({ resolve(at, ctx, next) { if (at.endsWith('/WorldBuildSites.ts') && errors.length < 3) { errors.push(Error('not there')); throw errors.at(-1)!; } return next(at, ctx); } });
  const { LateBuildSites } = await import('../things/build-sites-late.ts'); t.mock.timers.enable({ apis: ['setTimeout'] });
  const late = new LateBuildSites({} as never), go = async (until: () => boolean) => { for (let i = 0; i < 400 && !until(); i++) { await new Promise((ok) => setImmediate(ok)); t.mock.timers.tick(100); } };
  try { void late.load(); await go(() => late.ready === null); assert.equal(errors.length, 3); assert.equal(late.loaded, false); void late.load(); await go(() => late.loaded); assert.equal(late.loaded, true); } finally { hook.deregister(); }
});

test('a building site\'s drawing does not come all day: what is kept for it has an end, and the newest word is in it', async () => {
  const { KEPT, LateBuildSites } = await import('../things/build-sites-late.ts'), late = new LateBuildSites({} as never); late.load = async () => {};
  const waiting = (late as unknown as { waiting: [{ rev: number }][] }).waiting; for (let rev = 1; rev <= 5_000; rev++) late.apply({ kind: 'world-build', rev });
  assert.equal(waiting.length, KEPT); assert.equal(waiting.at(-1)![0].rev, 5_000);
});

test('a part that many ask for: one asking for all, none for a minute after it failed, none at all after ten minutes', async (t) => {
  let now = 5_000; t.mock.method(performance, 'now', () => now); const p = part(Infinity), shared = sharedPart('People', p.load, []), all = async () => (await Promise.allSettled(Array.from({ length: 200 }, () => shared()))).filter((r) => r.status === 'rejected').length;
  assert.equal(shared.rests(), false); assert.equal(await all(), 200); assert.equal(p.asked(), 1); assert.equal(shared.rests(), true);
  now += REST_MS - 1; assert.equal(await all(), 200); assert.equal(p.asked(), 1); now += 1; assert.equal(shared.rests(), false); await all(); assert.equal(p.asked(), 2);
  for (let s = 0; s < 3_600; s++) { now += 1_000; await shared().catch(() => {}); } assert.equal(p.asked(), 1 + ASKED_MS / REST_MS); assert.equal(shared.rests(), true, 'an hour later too');
  now = 5_000; const late = part(1), one = sharedPart('People', late.load, []); await one().catch(() => {}); now += REST_MS; assert.equal(await one(), 'here'); now += ASKED_MS; assert.equal(await one(), 'here'); assert.equal(late.asked(), 2); assert.equal(one.rests(), false);
});

test('the code that draws people does not come, or hangs: no first picture waits for it, and a ?shot picture is not taken without it', () => {
  const page = readFileSync(new URL('../world/LiveWorld.tsx', import.meta.url), 'utf8');
  assert.match(page, /if\(!peopleKit\)\{if\(!peopleLater&&!shotMode&&\(loadPeopleKit\.rests\(\)\|\|now>HOLD_MS\)\)\{peopleLater=true;if\(!loadPeopleKit\.rests\(\)\)say\(COMING,\(\)=>!peopleKit\);\}if\(!peopleLater/, 'simple figures, as on a phone before its people come');
  assert.match(page, /peopleLater=loadPeopleKit\.rests\(\)\|\|!anyPersonInView\(/); assert.match(page, /requireTemplate=async\(name:string\)=>\{const kit=await Promise\.race\(\[loadPeopleKit\(\),whenArrivalCardGone\(\{timeoutMs:HOLD_MS,signal:abort\.signal\}\)\.then\(\(\)=>null\)\]\)\.catch\(\(\)=>null\);if\(!kit\)return;/, 'nor for the models it reads');
});

test('the people are only late: one line says that they come, and gives way when the page knows that a part is missing', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); const texts = () => lines.map((l) => l.textContent); say(COMING); say(COMING); await settle(); assert.deepEqual(texts(), [COMING]); assert.match(COMING, /still loading/); assert.doesNotMatch(COMING, /did not load|Reload/);
  say('another'); await settle(); assert.deepEqual(texts(), ['another'], 'never two on top of each other'); t.mock.timers.tick(SAID_MS); assert.deepEqual(texts(), []);
});
