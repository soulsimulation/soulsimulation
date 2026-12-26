#!/usr/bin/env node
// #11010: the worker that reads a world starts with the page's first script, exactly once, whichever of the page's two
// entries runs first. Checked on a built copy of the web app (apps/web/dist) in a real browser, because the fault it
// guards against was one of order: the main entry took the page's settings before the early entry had read them, so the
// early start did nothing and no function's own test saw it.
//
//   node apps/web/test/reader-first.browser.mjs [--dist apps/web/dist]
//
// Exit 0: every case passed. 1: a case failed. 2: a precondition is missing.
// Isolation: the server listens on 127.0.0.1 only; the browser's requests to any other host are refused. There is no
// world behind the page: its stream answers 404, which is enough to see who asks for it, when and how often.
import { createServer } from 'node:http';
import { existsSync, readFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const at = process.argv.indexOf('--dist'), DIST = at < 0 ? join(ROOT, 'apps/web/dist') : resolve(process.argv[at + 1]);
const HOLD_MS = 3_000, WITHIN_MS = 45_000, AFTER_MS = 2_500;
const KEY = 'reader-test', STREAM = `/s/w/${KEY}-0/views/live/v/`;
const SETTINGS = { worldId: 'w_reader_test', worldKey: KEY, worldPath: `/w/${KEY}`, worldName: 'Reader test', publicUrl: '', privyAppId: '', authProvider: 'none',
  authReady: true, devAuth: false, accountAuthRequired: false, worldEngine: true, v2Stream: STREAM, v2Replica: `/w/${KEY}/v2/replica/1/replica.js`, v2Views: false };
const DESKTOP = { viewport: { width: 1280, height: 720 } }, PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true };
const WORLD = `/w/${KEY}/`;
const CASES = [
  { name: 'desktop', device: DESKTOP, path: WORLD, readers: 1 },
  { name: 'desktop, the main entry first', device: DESKTOP, path: WORLD, readers: 1, hold: 'early' },
  { name: 'desktop, the early entry first', device: DESKTOP, path: WORLD, readers: 1, hold: 'main' },
  { name: 'phone, the main entry first', device: PHONE, path: WORLD, readers: 1, hold: 'early' },
  { name: 'phone, a world with its old views (two phases)', device: PHONE, path: WORLD, readers: 1, settings: { ...SETTINGS, v2Views: true } },
  { name: 'desktop, a past moment', device: DESKTOP, path: `${WORLD}#t=1766700000000000`, readers: 1 },
  { name: 'no world at this address', device: DESKTOP, path: '/w/not-there/', readers: 0, settings: null },
  { name: 'the start page', device: DESKTOP, path: '/', readers: 0, settings: null },
  { name: 'the settings gone before the first script', device: DESKTOP, path: WORLD, readers: 0, settings: null, says: true },
];

const TYPES = { js: 'text/javascript', css: 'text/css', json: 'application/json', html: 'text/html', png: 'image/png', wasm: 'application/wasm', webmanifest: 'application/manifest+json' };
if (!existsSync(join(DIST, 'index.html')) || !existsSync(join(DIST, '.vite/manifest.json'))) { console.error(`no built app in ${DIST}: pnpm --filter @souls/web build`); process.exit(2); }
const manifest = JSON.parse(readFileSync(join(DIST, '.vite/manifest.json'), 'utf8')), index = readFileSync(join(DIST, 'index.html'), 'utf8');
const ENTRY = { main: basename(manifest['index.html'].file), early: basename(manifest['src/early-entry.ts'].file) };
let now = CASES[0];

const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://127.0.0.1'), answer = (type, body, status = 200) => { res.writeHead(status, { 'content-type': type, 'cache-control': 'no-store' }); res.end(body); };
  if (url.pathname.startsWith('/assets/')) {
    const file = basename(url.pathname), path = join(DIST, 'assets', file);
    if (!existsSync(path)) return answer('text/plain', '', 404);
    return void setTimeout(() => answer(TYPES[file.split('.').pop()] ?? 'application/octet-stream', readFileSync(path)), now.hold && file === ENTRY[now.hold] ? HOLD_MS : 0);
  }
  if (url.pathname === '/__sim/worlds.json') return answer(TYPES.json, JSON.stringify({ contract: 'local-worlds/1', launcher: 'local', worlds: [], templates: [] }));
  if (url.pathname === '/' || /^\/w\/[a-z][a-z0-9-]*\/?$/.test(url.pathname)) {
    const settings = now.settings === undefined ? SETTINGS : now.settings;
    return answer(TYPES.html, settings ? index.replace('<head>', `<head><script>window.__simConfig=${JSON.stringify(settings)}</script>`) : index);
  }
  answer('text/plain', '', 404);
});

/** In every document: each worker that is told a stream to read, when, and whether the page still had its settings. */
const WATCH = () => {
  const readers = window.__readers = [], post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (m, ...rest) {
    if (m && typeof m.stream === 'string') readers.push({ stream: new URL(m.stream, location.href).pathname, ms: Math.round(performance.now()), settings: !!window.__simConfig });
    return post.call(this, m, ...rest);
  };
};

async function run(browser, origin, c) {
  now = c;
  const context = await browser.newContext(c.device), said = [];
  try {
    await context.route('**/*', (r) => (r.request().url().startsWith(origin) ? r.continue() : r.abort('blockedbyclient')));
    await context.addInitScript(WATCH);
    const page = await context.newPage();
    page.on('console', (m) => { if (/reader did not start with the page/.test(m.text())) said.push(m.text()); });
    await page.goto(origin + c.path, { waitUntil: 'commit' });
    // with a reader: until the page's own stream hook has taken it; without: until the page has drawn itself
    await page.waitForFunction((n) => (n ? performance.getEntriesByName('sim:stream-claimed').length > 0 : !!document.getElementById('root')?.firstElementChild), c.readers, { timeout: WITHIN_MS, polling: 100 })
      .catch(() => {});
    await page.waitForTimeout(AFTER_MS + (c.hold ? HOLD_MS : 0));   // the other entry, and a second reader, would be here by now
    const got = await page.evaluate(() => ({ readers: window.__readers, claimed: Math.round(performance.getEntriesByName('sim:stream-claimed')[0]?.startTime ?? -1) }));
    const wrong = [];
    if (got.readers.length !== c.readers) wrong.push(`${got.readers.length} readers, not ${c.readers}`);
    if (got.readers.some((r) => !r.settings)) wrong.push('a reader started after the settings were taken');
    if (got.readers.some((r) => r.stream !== STREAM)) wrong.push('another stream');
    if (c.readers && got.claimed < 0) wrong.push('the page never took the early reader');
    // a release build (BUILD_ID) says nothing to a visitor
    if (c.says && !process.env.BUILD_ID && said.length !== 1) wrong.push(`the missing settings were said ${said.length} times, not once`);
    if (!c.says && c.readers && said.length) wrong.push('said that the settings were missing');
    console.log(`${wrong.length ? 'FAIL' : 'PASS'} ${c.name}: ${JSON.stringify(got)}${wrong.length ? ` ${wrong.join('; ')}` : ''}`);
    return !wrong.length;
  } finally { await context.close(); }
}

const { resolvePlaywright, browsersPath, launchArgs } = await import(pathToFileURL(join(ROOT, 'tools/playtest/lib/platform.mjs')).href);
browsersPath();
const pw = resolvePlaywright({ serverRoot: ROOT });
if (!pw) { console.error('Playwright not found: pnpm install --frozen-lockfile'); process.exit(2); }
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const browser = await pw.chromium.launch({ headless: true, args: launchArgs({ gpu: 'swiftshader' }).args });
let failed = 0;
try { for (const c of CASES) if (!(await run(browser, `http://127.0.0.1:${server.address().port}`, c))) failed++; } finally { await browser.close(); server.close(); }
console.log(`${CASES.length - failed}/${CASES.length} passed`);
process.exit(failed ? 1 : 0);
