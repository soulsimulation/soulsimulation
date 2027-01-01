#!/usr/bin/env node
// #5604: a page that cannot start says so, with a way to try again, instead of a loading screen that never ends.
// Forced failures in a real browser against a built copy of the web app (apps/web/dist), served here on 127.0.0.1:
// the entry cannot be fetched (from the host, and from the app CDN where the page's config names it), the entry
// throws as it starts, one chunk it needs, a style sheet or the stream reader's worker cannot be fetched; each on a world page and the homepage, on a desktop
// and on a phone (a world page there loads in two phases, phased-entry.ts). For each: the message is up within
// FAIL_WITHIN_MS, it is a labelled dialog whose Try again button has the focus, the error is in the console, and
// Try again (pressed with the keyboard) opens the page once the fault is gone. A file that only takes long never brings
// that message: one that comes after 9 s brings nothing, after 11, 14 or 60 s the line "Still loading" (SLOW_FROM_MS),
// which goes by itself when the file comes; its Try again asks for no file again that had come. A slow load (both entries and each chunk
// the faults name, held longer than FAIL_WITHIN_MS) and a CDN entry that fails over to the host open with no message
// ever shown, and so does a page where another module script fails, or an unrelated error comes before another module
// script loads, while the main entry is still on its way. A part that fails after the start (the homepage's launcher
// chunk) shows the plainer message and is still reported to the page's own error endpoint.
//
//   node apps/web/test/boot-failure.browser.mjs [--dist apps/web/dist] [--out <dir>] [--only <substring>] [--shots]
//   node apps/web/test/boot-failure.browser.mjs --serve <fault> [--page world|home]   (for a proof clip; see below)
//
// --dist   the built app (index.html, assets/, .vite/manifest.json). Default apps/web/dist (`pnpm --filter @souls/web build`).
// --out    where results.json (and with --shots, a picture of each message) go. Default .local/boot-failure/<UTC time>.
// --serve  serve the dist with one fault on, print `ready <url>`, and clear the fault on POST /__test/clear.
// Exit 0: every case passed. 1: a case failed. 2: a precondition is missing.
// Isolation: nothing leaves this machine. The server listens on 127.0.0.1 only; the browser's requests to any other
// host are refused, and the app CDN's files are answered from --dist by the browser's own request routing.
import { createServer } from 'node:http';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const CDN = 'https://cdn.soul.game/assets/app/';   // app-cdn.ts APP_CDN: the one CDN directory a page's code may come from
const WORLD = '/w/boot-test/';                     // a new world's address: the head script's prefetch and phases apply
const FAIL_WITHIN_MS = 5_000;                      // a start failure shows its message within this
const HOLD_MS = 6_000;                             // a slow load holds every script longer than that
const LATE_MS = 14_000;                            // a file that hangs comes this late after all
const SLOW_FROM_MS = 9_500, SLOW_WITHIN_MS = 12_500;   // "Still loading" comes between these, from the page's first byte
const OPEN_WITHIN_MS = 45_000;                     // a slow load still opens within this (two phases of held files)
const DEVICES = {
  desktop: { viewport: { width: 1280, height: 720 } },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true },
};

function args(argv) {
  const a = { dist: join(ROOT, 'apps/web/dist'), out: null, only: null, shots: false, serve: null, page: 'world' };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i], v = () => argv[++i];
    if (k === '--dist') a.dist = resolve(v());
    else if (k === '--out') a.out = resolve(v());
    else if (k === '--only') a.only = v();
    else if (k === '--shots') a.shots = true;
    else if (k === '--serve') a.serve = v();
    else if (k === '--page') a.page = v();
    else { console.error(`unknown argument ${k}`); process.exit(2); }
  }
  return a;
}

/** The built files a fault names: the main entry, one chunk only it needs (not phase one's), and the homepage's lazy
 *  launcher chunk. */
function files(dist) {
  const m = JSON.parse(readFileSync(join(dist, '.vite/manifest.json'), 'utf8'));
  const main = m['index.html'], early = m['src/start/early-entry.ts'], launcher = m['src/start/LauncherRoot.tsx'];
  if (!main || !early || !launcher) throw Error('manifest: no main, early or launcher entry');
  const seen = new Set(), walk = (k) => { for (const i of m[k]?.imports ?? []) if (!seen.has(i)) { seen.add(i); walk(i); } };
  walk('src/start/early-entry.ts');
  const own = (main.imports ?? []).filter((k) => !seen.has(k)).map((k) => m[k].file);
  const chunk = own.find((f) => /\/app-shared-/.test(f)) ?? own[0];
  if (!chunk) throw Error('manifest: the main entry has no chunk of its own');
  const style = (name) => { const f = readdirSync(join(dist, 'assets')).filter((x) => x.startsWith(`${name}-`) && x.endsWith('.css') && readFileSync(join(dist, 'index.html'), 'utf8').includes(x)); if (f.length !== 1) throw Error(`index.html names ${f.length} ${name} style sheets`); return f[0]; };
  const reader = readdirSync(join(dist, 'assets')).filter((x) => /^worker-[\w-]{8}\.js$/.test(x));
  if (reader.length !== 1) throw Error(`${reader.length} files named worker-*.js, expected the stream reader alone`);
  return { main: basename(main.file), early: basename(early.file), chunk: basename(chunk), launcher: basename(launcher.file), mainCss: style('main'), sharedCss: style('app-shared'), reader: reader[0] };
}

/** A fault: what happens to which file, at the host (`origin`) and at the CDN (`cdn`). */
const FAULTS = {
  'entry-missing': (f) => ({ origin: { [f.main]: 'missing' } }),
  'entry-missing-cdn': (f) => ({ cdn: true, origin: { [f.main]: 'missing' }, cdnFiles: { [f.main]: 'missing' } }),
  'entry-throws': (f) => ({ origin: { [f.main]: 'throw' } }),
  'chunk-missing': (f) => ({ origin: { [f.chunk]: 'missing' } }),
  'launcher-chunk-missing': (f) => ({ late: true, origin: { [f.launcher]: 'missing' } }),
  // the page's other first files: its two style sheets, and the worker that reads the world's stream
  'main-css-missing': (f) => ({ origin: { [f.mainCss]: 'missing' } }),
  'shared-css-missing': (f) => ({ origin: { [f.sharedCss]: 'missing' } }),
  'reader-missing': (f) => ({ stream: true, origin: { [f.reader]: 'missing' } }),
  // refused once: asked for again, and no message
  'main-css-missing-once': (f) => ({ opens: true, origin: { [f.mainCss]: 'missing-once' } }),
  // answered with a page, as a host does that knows no such file (an old release's page after a switch)
  'main-css-html': (f) => ({ origin: { [f.mainCss]: 'html' } }),
  // on its way for long, never failed
  ...Object.fromEntries([['main-late', 'main'], ['chunk-late', 'chunk'], ['main-css-late', 'mainCss'], ['shared-css-late', 'sharedCss'], ['reader-late', 'reader']]
    .map(([name, file]) => [name, (f) => ({ comes: LATE_MS, stream: file === 'reader', origin: { [f[file]]: 'late' } })])),
  'main-css-late-9': (f) => ({ opens: true, comes: 9_000, origin: { [f.mainCss]: 'late' } }),
  'chunk-late-9': (f) => ({ opens: true, comes: 9_000, origin: { [f.chunk]: 'late' } }),
  'main-css-late-11': (f) => ({ comes: 11_500, origin: { [f.mainCss]: 'late' } }),
  'chunk-late-60': (f) => ({ comes: 60_000, origin: { [f.chunk]: 'late' } }),
  'main-css-late-60': (f) => ({ comes: 60_000, origin: { [f.mainCss]: 'late' } }),
  'chunk-late-again': (f) => ({ comes: 60_000, again: true, origin: { [f.chunk]: 'late' } }),
  'chunk-late-hidden': (f) => ({ opens: true, hidden: true, comes: LATE_MS, origin: { [f.chunk]: 'late' } }),
  // the style sheet comes byte by byte: what has come is kept when the line shows
  'main-css-trickles': (f) => ({ comes: LATE_MS, once: f.mainCss, origin: { [f.mainCss]: 'trickle' } }),
  slow: (f) => ({ opens: true, origin: { [f.early]: 'hold', [f.main]: 'hold', [f.chunk]: 'hold', [f.launcher]: 'hold' } }),
  'cdn-falls-back': (f) => ({ opens: true, cdn: true, cdnFiles: { [f.main]: 'missing' } }),
  // not the page's start: another module script fails, or an error and then another module script, while main is held
  'other-module-missing': (f) => ({ opens: true, origin: { [f.main]: 'hold' }, inject: '<script type="module" src="/__test/missing.js"></script>' }),
  'error-then-other-module': (f) => ({ opens: true, origin: { [f.main]: 'hold' }, inject: '<script>throw new Error("unrelated error (boot-failure test)")</script><script type="module" src="/__test/ok.js"></script>' }),
};

const TYPES = { '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.html': 'text/html', '.png': 'image/png', '.wasm': 'application/wasm', '.webmanifest': 'application/manifest+json' };
const type = (f) => TYPES[/\.[a-z]+$/.exec(f)?.[0] ?? ''] ?? 'application/octet-stream';
const THROW = 'throw new Error("forced start failure (boot-failure test)");\n';

/** The local host. `state.fault` is read at each request, so a case can clear it before Try again. */
function serve(dist, state) {
  const index = readFileSync(join(dist, 'index.html'), 'utf8');
  const list = JSON.stringify({ contract: 'local-worlds/1', launcher: 'local', worlds: [], templates: [] });
  return createServer((req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1');
    if (req.method === 'POST' && url.pathname === '/__test/clear') { state.fault = null; res.end('cleared\n'); return; }
    if (req.method === 'POST' && url.pathname === '/__sim/client-errors') { let b = ''; req.on('data', (c) => { b += c; }); req.on('end', () => { try { state.beacons.push(JSON.parse(b)); } catch { /* not a report */ } res.end(); }); return; }
    if (url.pathname === '/__test/ok.js') { res.setHeader('content-type', 'text/javascript'); res.end('export {};\n'); return; }
    if (url.pathname === '/__sim/worlds.json') { res.setHeader('content-type', 'application/json'); res.end(list); return; }
    if (state.fault?.stream && state.fault.comes && url.pathname.endsWith('/v1/config')) { setTimeout(() => { res.statusCode = 404; res.end(); }, state.since + state.fault.comes - Date.now()); return; }   // the app waits as well, and draws no answer of its own
    if (url.pathname.startsWith('/assets/')) {
      const file = basename(url.pathname), path = join(dist, 'assets', file);
      if (!existsSync(path)) { res.statusCode = 404; res.end(); return; }
      const rule = state.fault?.origin?.[file];
      state.asked[file] = (state.asked[file] ?? 0) + 1; res.setHeader('cache-control', 'public, max-age=31536000, immutable');   // as the site serves them
      if (rule === 'html') { res.setHeader('content-type', 'text/html'); res.end('<!doctype html><title>Souls</title>'); return; }
      if (rule === 'missing-once') state.fault.origin[file] = 'here';
      if (rule === 'missing' || rule === 'missing-once') { res.statusCode = 404; res.setHeader('cache-control', 'no-store'); res.end(); return; }
      const send = () => { res.setHeader('content-type', type(file)); res.end(rule === 'throw' ? THROW + readFileSync(path, 'utf8') : readFileSync(path)); };
      if (rule === 'hold') setTimeout(send, HOLD_MS); else if (rule === 'late') setTimeout(send, state.since + state.fault.comes - Date.now());   // whenever it was asked for
      else if (rule === 'trickle') {
        const body = readFileSync(path), end = Date.now() + state.fault.comes; let sent = 0; res.setHeader('content-type', type(file));
        const iv = setInterval(() => { const to = Date.now() >= end ? body.length : Math.floor(body.length * (1 - (end - Date.now()) / state.fault.comes)); res.write(body.subarray(sent, to)); sent = to; if (to === body.length) { clearInterval(iv); res.end(); } }, 250);
        res.on('close', () => clearInterval(iv));
      } else send();
      return;
    }
    if (url.pathname === '/' || /^\/w\/[a-z][a-z0-9-]*\/?$/.test(url.pathname)) {
      state.since = Date.now();
      const config = state.fault?.cdn ? `<script>window.__simConfig={"appCdn":${JSON.stringify(CDN)}}</script>` : state.fault?.stream ? '<script>window.__simConfig={"v2Stream":"/s/boot-test/"}</script>' : '';
      res.setHeader('content-type', 'text/html'); res.setHeader('cache-control', 'no-store');
      res.end(index.replace('<head>', `<head>${config}`).replace('</body>', `${state.fault?.inject ?? ''}</body>`));
      return;
    }
    res.statusCode = 404; res.end();
  });
}

/** Requests from the page: the local host as is; the CDN's app files from --dist (or refused, by the fault); every
 *  other host refused, so nothing leaves the machine. */
async function route(context, dist, state, origin) {
  await context.route('**/*', (r) => {
    const u = r.request().url();
    if (u.startsWith(origin)) return r.continue();
    if (u.startsWith(CDN)) {
      const file = basename(new URL(u).pathname), path = join(dist, 'assets', file);
      if (state.fault?.cdnFiles?.[file] === 'missing' || !existsSync(path)) return r.abort('failed');
      return r.fulfill({ status: 200, contentType: type(file), headers: { 'access-control-allow-origin': '*' }, body: readFileSync(path) });
    }
    return r.abort('blockedbyclient');
  });
}

/** In every document: a record of whether the message was ever shown (it must never flash on a page that opens). */
const WATCH = () => {
  new MutationObserver(() => { if (document.getElementById('boot-slow')) window.__bootSlowSeen = true; if (document.getElementById('boot-failed') && !window.__bootFailedSeen) { window.__bootFailedSeen = true; console.log('boot-failure-test: message shown'); } })
    .observe(document, { childList: true, subtree: true });
};
const opened = () => !document.getElementById('boot-failed') && !document.getElementById('boot-slow') && !!document.getElementById('root')?.firstElementChild;

async function runCase(browser, origin, dist, state, c, out, shots) {
  const context = await browser.newContext({ ...DEVICES[c.device] });
  if (!FAULTS[c.fault](state.files).again) await route(context, dist, state, origin);   // (a routed page has no cache; the browser's own rule keeps this one in)
  await context.addInitScript(WATCH);
  const page = await context.newPage(), consoleErrors = [], shown = [];
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text().slice(0, 300)); if (m.text() === 'boot-failure-test: message shown') shown.push(page.url()); });
  page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${String(e.message).slice(0, 300)}`));
  const r = { name: c.name, page: c.page, device: c.device, fault: c.fault, pass: false, checks: {} };
  state.fault = FAULTS[c.fault](state.files); state.beacons = []; state.asked = {};
  if (state.fault.hidden) await page.addInitScript(() => Object.defineProperty(document, 'visibilityState', { get: () => 'hidden' }));
  const late = !!state.fault.late;
  // `?errors=1`: client-errors.ts reports from a build without a BUILD_ID (a release build reports without it)
  const url = origin + (c.page === 'world' ? WORLD : '/') + (late ? '?errors=1' : '');
  const t0 = Date.now();
  try {
    await page.goto(url, { waitUntil: 'commit' });
    if (state.fault.opens) {
      await page.waitForFunction(opened, null, { timeout: OPEN_WITHIN_MS, polling: 200 });
      r.openedMs = Date.now() - t0;
      await page.waitForTimeout(1500);   // the message would have had its chance
      r.checks.opened = true;
      r.checks.neverShown = shown.length === 0;
      if (c.fault !== 'slow') r.checks.neverSlow = await page.evaluate(() => !window.__bootSlowSeen);   // (a phone's two phases of held files take longer than 10 s)
      r.checks.notFailed = await page.evaluate(opened);
      if (c.fault === 'main-css-missing-once') r.checks.looksIn = await page.evaluate(() => [...document.querySelectorAll('link[rel=stylesheet]')].every((l) => l.sheet));
      if (c.fault === 'cdn-falls-back') r.checks.fellBackToHost = /[?&]appcdn=0/.test(page.url());
    } else if (state.fault.comes) {
      const line = page.locator('#boot-slow'), again = line.getByRole('button', { name: /try again/i });
      await line.waitFor({ state: 'visible', timeout: SLOW_WITHIN_MS });
      r.slowMs = Date.now() - t0;
      r.checks.slowInTime = r.slowMs >= SLOW_FROM_MS && r.slowMs <= SLOW_WITHIN_MS;
      r.checks.saysSlow = (await line.getByRole('status').textContent()) === 'Still loading. Your connection is slow.';
      r.checks.takesNoFocus = await page.evaluate(() => document.activeElement === document.body);
      if (shots) await page.screenshot({ path: join(out, `${c.name}.png`) });
      if (state.fault.again) {   // by keyboard: the files that had come are not asked for again
        const had = { ...state.asked }, held = Object.keys(state.fault.origin)[0]; state.fault = null;
        await again.press('Enter');
        await page.waitForFunction(opened, null, { timeout: OPEN_WITHIN_MS, polling: 200 });
        r.checks.keepsWhatCame = had[held] === 1 && state.asked[held] === 2 && Object.keys(had).every((f) => f === held || state.asked[f] === had[f]);
      } else {   // nobody presses anything: the same page opens
        await page.evaluate(() => { window.__samePage = true; });
        await page.waitForFunction(opened, null, { timeout: 75_000, polling: 200 });
        r.checks.opensByItself = await page.evaluate(() => window.__samePage === true && [...document.querySelectorAll('link[rel=stylesheet]')].every((l) => l.sheet));
        r.checks.notBeforeItCame = Date.now() - t0 >= state.fault.comes;
        if (state.fault.once) r.checks.askedOnce = state.asked[state.fault.once] === 1;
      }
      r.openedMs = Date.now() - t0;
      r.checks.neverFailed = shown.length === 0;
    } else {
      const dialog = page.getByRole('alertdialog');
      await dialog.waitFor({ state: 'visible', timeout: FAIL_WITHIN_MS });
      r.shownMs = Date.now() - t0;
      r.checks.withinTime = r.shownMs <= FAIL_WITHIN_MS;
      r.checks.dialogNamed = (await dialog.getAttribute('aria-labelledby')) !== null && (await page.getByRole('alertdialog', { name: late ? /something went wrong/i : /could not start/i }).count()) === 1;
      r.checks.saysWhatToDo = /try again/i.test(await dialog.innerText());
      r.checks.buttonFocused = await page.evaluate(() => document.activeElement?.tagName === 'BUTTON' && /try again/i.test(document.activeElement.textContent ?? ''));
      r.checks.errorInConsole = consoleErrors.length > 0;
      if (c.device === 'phone' && c.page === 'world') r.checks.twoPhase = await page.evaluate(() => window.__soulsPhased === true);
      if (shots) await page.screenshot({ path: join(out, `${c.name}.png`) });
      state.fault = null;   // the cause is gone: Try again, by keyboard, opens the page
      await page.keyboard.press('Enter');
      await page.waitForFunction(opened, null, { timeout: OPEN_WITHIN_MS, polling: 200 });
      r.checks.retryOpens = true;
      // a caught error after the start still goes home (client-errors.ts): sent at the latest as Try again left the page
      if (late) r.checks.reportedHome = state.beacons.some((b) => (b.e ?? []).some((x) => x.k === 'js'));
    }
  } catch (e) {
    r.error = String(e?.message ?? e).split('\n')[0];
    if (shots) await page.screenshot({ path: join(out, `${c.name}-failed.png`), timeout: 5000 }).catch(() => {});   // (a page that waits for its style sheet has no picture)
  }
  r.consoleErrors = consoleErrors.slice(0, 5);
  r.pass = !r.error && Object.values(r.checks).every((v) => v === true);
  state.fault = null;
  await context.close();
  return r;
}

async function main() {
  const a = args(process.argv.slice(2));
  if (!existsSync(join(a.dist, 'index.html')) || !existsSync(join(a.dist, '.vite/manifest.json'))) { console.error(`no built app in ${a.dist}: pnpm --filter @souls/web build`); process.exit(2); }
  const state = { fault: null, beacons: [], asked: {}, files: files(a.dist) };
  const server = serve(a.dist, state);
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const origin = `http://127.0.0.1:${server.address().port}`;
  if (a.serve) {
    if (!FAULTS[a.serve]) { console.error(`unknown fault ${a.serve}: ${Object.keys(FAULTS).join(', ')}`); process.exit(2); }
    state.fault = FAULTS[a.serve](state.files);
    console.log(`ready ${origin}${a.page === 'world' ? WORLD : '/'}`);
    return;
  }
  const { resolvePlaywright, browsersPath, launchArgs } = await import(pathToFileURL(join(ROOT, 'tools/playtest/lib/platform.mjs')).href);
  browsersPath();
  const pw = resolvePlaywright({ serverRoot: ROOT });
  if (!pw) { console.error('Playwright not found: pnpm install --frozen-lockfile'); process.exit(2); }
  const out = a.out ?? join(ROOT, '.local/boot-failure', new Date().toISOString().replaceAll(':', '-'));
  mkdirSync(out, { recursive: true });
  const cases = [];
  for (const page of ['world', 'home']) for (const device of ['desktop', 'phone']) {
    for (const fault of ['entry-missing', 'entry-missing-cdn', 'entry-throws', 'chunk-missing', 'main-css-missing', 'shared-css-missing', ...(page === 'world' ? ['reader-missing'] : []), ...(page === 'world' && device === 'desktop' ? ['main-css-missing-once', 'main-css-html', 'main-late', 'chunk-late', 'main-css-late', 'shared-css-late', 'reader-late', 'main-css-late-9', 'chunk-late-9', 'main-css-late-11', 'chunk-late-60', 'main-css-late-60', 'chunk-late-again', 'chunk-late-hidden', 'main-css-trickles'] : []), ...(page === 'home' && device === 'desktop' || page === 'world' && device === 'phone' ? ['chunk-late', 'main-css-late'] : []), ...(page === 'home' ? ['launcher-chunk-missing'] : []), 'slow', 'cdn-falls-back', 'other-module-missing', 'error-then-other-module'])
      cases.push({ name: `${page}-${device}-${fault}`, page, device, fault });
  }
  const browser = await pw.chromium.launch({ headless: true, args: [...launchArgs({ gpu: 'swiftshader' }).args, '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1'] });
  const results = [];
  try {
    for (const c of cases) {
      if (a.only && !c.name.includes(a.only)) continue;
      const r = await runCase(browser, origin, a.dist, state, c, out, a.shots);
      results.push(r);
      console.log(`${r.pass ? 'PASS' : 'FAIL'} ${r.name}${r.shownMs != null ? ` message at ${r.shownMs} ms` : ''}${r.slowMs != null ? ` still loading at ${r.slowMs} ms` : ''}${r.openedMs != null ? ` opened at ${r.openedMs} ms` : ''}${r.pass ? '' : ` ${r.error ?? JSON.stringify(r.checks)}`}`);
    }
  } finally {
    await browser.close();
    server.close();
  }
  const failed = results.filter((r) => !r.pass).length;
  writeFileSync(join(out, 'results.json'), JSON.stringify({ browser: 'chromium', failWithinMs: FAIL_WITHIN_MS, holdMs: HOLD_MS, files: state.files, passed: results.length - failed, failed, results }, null, 1) + '\n');
  console.log(`${results.length - failed}/${results.length} passed`);
  process.exit(failed ? 1 : 0);
}

await main();
