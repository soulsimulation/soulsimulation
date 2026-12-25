// A world before and after, to walk around in. One window; a key opens it again as the other one. Everything stays on this machine: no
// server, no port, no sign-in, nothing sent to the world. Before: the live page's own files. After: the build in ./page, on the same world.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { HOURS, PLACE_KEYS, address, buildOf, keyList, next, releaseLine, stand, title, withHour } from './pure.mjs';
import { buildFile, splicePage, typeOf } from './serve.mjs';
import { RELEASES, WORLDS } from './worlds.mjs';

const here = (p) => fileURLToPath(new URL(p, import.meta.url)), HOME = existsSync(fileURLToPath(new URL('./here.mjs', import.meta.url))) ? await import('./here.mjs') : null, CHROMIUM = process.env.PLAYWRIGHT_BROWSERS_PATH ?? HOME?.chromium ?? '', DARK = '#0b0b0c';
const ASSET = /\.(glb|gltf|bin|ktx2|png|jpe?g|webp|avif|svg|wasm|mp3|ogg|wav|woff2?|ttf|hdr|exr)$|[0-9a-f]{32,}/i;
export const LAUNCH = { channel: 'chromium', args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : ['--no-sandbox', '--disable-dev-shm-usage', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl']), '--window-size=1600,1000', '--hide-crash-restore-bubble'] };

/** One browser context for one world, with the state that outlives a page. */
export async function prepare(world, { say, profile = null, viewport = null, launch = {}, start = {} }) {
  const cache = here('./cache'), dist = here('./page'); mkdirSync(cache, { recursive: true }); process.env.PLAYWRIGHT_BROWSERS_PATH = CHROMIUM;
  const need = createRequire(import.meta.url), { chromium } = need(['./node_modules/playwright-core', '../../node_modules/.pnpm/node_modules/playwright-core'].find((p) => existsSync(here(p))) ?? 'playwright-core'), page = new URL(world.world);
  const state = { mode: 'before', bloom: false, minute: 720, fov: null, buttons: false, again: 0, ...start };
  const seen = { build: null, hour: { before: false, after: false }, byAddress: { before: false, after: false }, busy: 0, last: Date.now(), hits: 0, misses: 0, shown: [], told: false };
  const options = { viewport, serviceWorkers: 'block', colorScheme: 'dark', ...(viewport ? { deviceScaleFactor: 1 } : {}) };
  const scripts = new Map(); let browser = null, context;
  if (profile) context = await chromium.launchPersistentContext(profile, { ...launch, ...options }).catch(() => null);
  if (!context) { browser = await chromium.launch(launch); context = await browser.newContext(options); }
  const during = async (work) => { seen.busy++; try { return await work(); } catch { /* the page went away meanwhile */ } finally { seen.busy--; seen.last = Date.now(); } };
  const mine = (r, body, type) => r.fulfill({ status: 200, contentType: type, headers: { 'access-control-allow-origin': '*', 'cache-control': 'no-store' }, body });
  // What the world is made of comes from ./cache once it was seen; its stream and its state never do.
  await context.route(() => true, (r) => {
    const q = r.request(), u = q.url(), path = new URL(u).pathname;
    if (new URL(u).hostname.startsWith('stream.') || /\/v2\/(?!replica\/)|\/v1\//.test(path) || q.method() !== 'GET' || !/^https:/.test(u) || q.headers().range || !ASSET.test(path)) return r.continue().catch(() => {});
    return during(async () => {
      const key = `${cache}/${createHash('sha256').update(u).digest('hex').slice(0, 40)}`;
      if (existsSync(key + '.json')) { seen.hits++; return mine(r, readFileSync(key), JSON.parse(readFileSync(key + '.json', 'utf8')).type); }
      seen.misses++; const got = await r.fetch({ timeout: 60_000 }), body = await got.body(), type = got.headers()['content-type'] ?? typeOf(path);
      if (got.status() !== 200) return r.fulfill({ response: got });
      const t = `${key}.${process.pid}.${Math.random().toString(36).slice(2)}`; writeFileSync(t, body); renameSync(t, key); writeFileSync(t, JSON.stringify({ type, url: u })); renameSync(t, key + '.json'); return mine(r, body, type);
    });
  });
  // The page itself: the live one as it comes, or the build with the live page's facts. In both the light's hour can be asked for.
  await context.route((u) => u.origin === page.origin, (r) => {
    const q = r.request(), url = new URL(q.url()), mode = state.mode; if (q.method() !== 'GET') return r.continue().catch(() => {});
    if (q.resourceType() === 'document' && url.pathname === page.pathname) return during(async () => {
      const live = await r.fetch(), headers = { ...live.headers() }; if (!live.ok()) return r.fulfill({ response: live }); const html = await live.text();
      for (const k of ['content-length', 'content-encoding', 'etag', 'last-modified']) delete headers[k];
      seen.build = buildOf(html); if (!seen.told) { seen.told = true; say(`  Before is ${releaseLine(seen.build, RELEASES)}, the page as soul.game serves it.\n`); }
      return r.fulfill({ status: 200, headers, body: (mode === 'before' ? html : splicePage(readFileSync(`${dist}/index.html`, 'utf8'), html)).replace(/<html/i, `<html style="background:${DARK}"`) });
    });
    const script = /^\/assets\/[^/]+\.js$/.test(url.pathname), file = mode === 'after' ? buildFile(dist, url.pathname) : null;
    const hour = (js) => { const h = withHour(js); if (h.done) seen.hour[mode] = true; return h.js; };
    if (file) return mine(r, script ? hour(readFileSync(file, 'utf8')) : readFileSync(file), typeOf(file)).catch(() => {});
    if (script) return during(async () => { // named by their content: once is enough
      if (!scripts.has(url.pathname)) { const live = await r.fetch(); if (!live.ok()) return r.fulfill({ response: live }); scripts.set(url.pathname, await live.text()); }
      return mine(r, hour(scripts.get(url.pathname)), 'text/javascript; charset=utf-8');
    });
    return r.fallback();
  });
  const bind = (name, f) => context.exposeBinding(name, ({ page: p }, ...a) => f(p, ...a));
  const keep = (s) => { for (const k of ['mode', 'bloom', 'minute', 'buttons', 'again']) if (k in s) state[k] = s[k]; };
  const at = (view) => { const first = world.places[0], v = view ? stand(view.position, view.direction, view.target) : state.view ?? { eye: first.eye, at: first.at }; state.view = v; return address(world.world, state.mode, v.eye, v.at, seen.byAddress[state.mode] ? state.minute : null); };
  await bind('__lookState', () => ({ ...state }));
  await bind('__lookKeep', (_, s) => { keep(s); say(title(state)); });
  await bind('__lookGo', (p, s, view) => { if (view) state.fov ??= view.fov; keep(s); if (s.byAddress) seen.byAddress[state.mode] = true; seen.last = Date.now(); const to = at(view); setTimeout(() => p.goto(to, { waitUntil: 'commit', timeout: 60_000 }).catch((e) => { if (!p.isClosed()) say(`The page did not open again: ${String(e.message).split('\n')[0]}`); }), 20); });
  await bind('__lookQuiet', () => ({ busy: seen.busy, for: Date.now() - seen.last, hour: seen.hour[state.mode] }));
  await bind('__lookSay', (_, t) => say(`  ${t}`));
  await bind('__lookShown', (_, s, seconds) => { seen.shown.push({ mode: s.mode, seconds }); say(`${title(state)} (${seconds.toFixed(0)} s to open)`); });
  const config = { dark: DARK, seconds: { out: 0.4, in: 0.8, most: 75 }, mostLamps: world.mostLamps, bloom: world.bloom, places: world.places, hours: HOURS, placeKeys: PLACE_KEYS };
  await context.addInitScript({ content: `window.__lookConfig=${JSON.stringify(config)};window.__lookConfig.next=${next};\n${readFileSync(here('./keys.js'), 'utf8')}` });
  return { browser, context, state, seen, first: () => at(null), close: () => (browser ?? context).close() };
}

export async function run(name, folder) {
  const world = WORLDS[name], args = process.argv.slice(2), say = (...a) => console.log(...a), profile = fileURLToPath(new URL('./profile', folder));
  if (!existsSync(CHROMIUM) || !existsSync(here('./page/index.html'))) { say(!existsSync(CHROMIUM) ? "The project's own Chromium is not there." : 'The build of "after" is not there yet (worlds/build.mjs).'); process.exitCode = 1; return; }
  if (args.includes('--headless')) { const { selfTest } = await import('./self-test.mjs'); process.exitCode = await selfTest({ name, world, args, say, folder }); return; }
  say(`\n  ${world.name}, before and after\n\n${keyList(world)}\n\n  Known faults\n${world.faults.map((f) => `  - ${f}`).join('\n')}\n`);
  const { browser, context, first, close } = await prepare(world, { say, profile, launch: { ...LAUNCH, headless: false } }); let ending = false;
  const end = async (why) => { if (ending) return; ending = true; say(why); await close().catch(() => {}); };
  const page = context.pages()[0] ?? await context.newPage();
  page.on('close', () => { if (!context.pages().length) void end('The window is closed.'); });
  page.on('crash', () => say('The page crashed (often too little graphics memory). Close the window and start again.'));
  (browser ?? context).on(browser ? 'disconnected' : 'close', () => { ending = true; });
  await page.goto(first(), { waitUntil: 'commit', timeout: 60_000 }).catch((e) => { if (!ending) return end(`The world did not open: ${String(e.message).split('\n')[0]}`); });
}
