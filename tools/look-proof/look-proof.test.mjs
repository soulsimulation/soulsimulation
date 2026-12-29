import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import vm from 'node:vm';
import { median, p95, pagesOf, parseArgs, parseValues, SETS, shotUrl, summary, timed, usual, VIEWS } from './plan.mjs';
import { buildFile, servedHead, serveBuild, splicePage, typeOf } from './serve.mjs';
import { STALE_MS, tryLock } from './lock.mjs';
import { difference } from './compare.mjs';
import { answerFrom, clockAt, fillFrom, isAsset, isPointer, keyOf, Kept } from './kept.mjs';

const temp = (t) => { const d = mkdtempSync(join(tmpdir(), 'look-proof-')); t.after(() => rmSync(d, { recursive: true, force: true })); return d; };

test('every set names views that exist', () => { for (const [views, hours] of Object.values(SETS)) { assert.ok(hours.length); for (const v of views) assert.ok(VIEWS[v], v); } });

test('a run opens one page per world and hour, each view once', () => {
  const o = parseArgs(['--set', 'day,guard', '--view=wide', '--tier', 'phone']), pages = pagesOf(o);
  assert.deepEqual(pages.map((p) => [p.world, p.hour, p.views.map((v) => v.name)]), [['dome', '12:00', ['wide', 'rib', 'inside', 'floor']], ['eden', '12:00', ['eden-out', 'eden-room']]]);
  assert.equal(pagesOf(parseArgs(['--set', 'day', '--hour', '12:00,22:30'])).length, 2);
  assert.ok(timed(o, pages[0], 'wide')); assert.ok(!timed(o, pages[0], 'rib'));
  assert.deepEqual(pagesOf(parseArgs(['--eye', '1,2,3', '--at', '0,0,0', '--world', 'eden']))[0].views[0].eye, [1, 2, 3]);
});

test('the address is a shot page at the hour, with the switch said out loud', () => {
  const o = parseArgs(['--view', 'dusk', '--hour', '16:40', '--query', 'post=0']), u = new URL(shotUrl(pagesOf(o)[0], o, 'next'));
  assert.equal(u.hash, '#watch');
  assert.deepEqual(Object.fromEntries(u.searchParams), { shot: '1', hour: '16:40', weather: 'clear', quality: 'full', dpr: '1', appcdn: '0', eye: '-150,28,120', at: '0,14,0', look: 'next', post: '0' });
});

test('a wrong word is refused by name', () => {
  for (const [args, say] of [[['--view', 'moon'], /moon/], [['--set', 'x'], /x/], [['--hour', '25:00'], /25:00/], [['--tier', 'tv'], /tier/], [['--oops', '1'], /oops/], [['--eye', '1,2,3'], /--at/], [['--dist-before', 'a'], /--dist/], [['--values', '{'], /JSON/], [['--view'], /value/], [['--world', 'http://127.0.0.1/w/a'], /world/]]) assert.throws(() => parseArgs(args), say, args.join(' '));
  assert.throws(() => parseArgs(['--values', 'A={"a":1}', '--values', 'A={"a":2}']), /one label/);
});

test('values carry a label or get a letter', () => {
  assert.deepEqual(parseValues('soft={"glass":{"rim":0.4}}'), { label: 'soft', patch: { glass: { rim: 0.4 } } });
  assert.deepEqual(parseValues('{"a":"x=y"}', 1), { label: 'B', patch: { a: 'x=y' } });
});

test('times: the median of the repeats, and of the pairs', () => {
  assert.equal(median([3, 1, 2]), 2); assert.equal(median([1, 2, 3, 4]), 2.5); assert.equal(median([]), null); assert.equal(p95(Array.from({ length: 100 }, (_, i) => i + 1)), 95);
  assert.equal(usual(Array.from({ length: 13 }, (_, i) => (i % 2 ? 12 : 10))), 11); assert.equal(usual([]), null);
  const r = (v) => ({ interval: [v, v, v], cpu: [v], gpu: [] }), s = summary([r(8), r(10), r(20)], [r(9), r(12), r(20.5)]);
  assert.deepEqual(s.interval, { before: 10, beforeP95: 10, after: 12, afterP95: 12, delta: 1, spread: [0.5, 2] });
  assert.equal(s.gpu, null);                       // no GPU clock: said, not made up
  assert.equal(summary([r(8)], []).interval.after, null);
});

test('the build gets the served page its world facts and title, and nothing else', () => {
  const live = '<!doctype html><html><head><script>window.__simWorldClock="x";</script><script>window.__simConfig={"a":"$&"}</script>\n<meta charset="utf-8"><script>other()</script><title>Dome · Souls</title></head>';
  assert.equal(servedHead(live), '<script>window.__simWorldClock="x";</script><script>window.__simConfig={"a":"$&"}</script>');
  assert.equal(splicePage('<html><head><meta><title>Souls</title></head><body>new</body>', live), `<html><head>${servedHead(live)}<meta><title>Dome · Souls</title></head><body>new</body>`);
  assert.throws(() => splicePage('<head></head>', '<head><title>Home</title></head>'), /world config/);
});

test('only files inside the build are served from it', (t) => {
  const d = temp(t); mkdirSync(join(d, 'dist/assets'), { recursive: true }); writeFileSync(join(d, 'dist/assets/a.js'), ''); writeFileSync(join(d, 'secret'), '');
  assert.equal(buildFile(join(d, 'dist'), '/assets/a.js'), join(d, 'dist/assets/a.js'));
  for (const p of ['/assets', '/assets/b.js', '/../secret', '/%2e%2e/secret', '/%zz', '/a%00']) assert.equal(buildFile(join(d, 'dist'), p), null, p);
  assert.match(typeOf('a.js'), /javascript/); assert.equal(typeOf('a.unknown'), 'application/octet-stream');
});

test('the lock lets one run in, comes back on release and goes stale', (t) => {
  const lock = join(temp(t), 'browser.lock'), release = tryLock(lock);
  assert.ok(release); assert.equal(tryLock(lock), null);
  release(); release(); assert.ok(!existsSync(lock));
  mkdirSync(lock); const old = new Date(Date.now() - STALE_MS - 1000); utimesSync(lock, old, old);
  const next = tryLock(lock); assert.ok(next, 'a stale lock is taken over'); assert.equal(tryLock(lock), null); next();
});

test('two frames: how many pixels differ, and whether the picture moved', () => {
  const w = 40, h = 40, img = (f) => { const data = new Uint8Array(w * h * 4); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) data.fill(f(x, y), (y * w + x) * 4, (y * w + x) * 4 + 4); return { width: w, height: h, data }; };
  const f = (x, y) => (x * x * 7 + y * y * 13) % 251, a = img(f);
  assert.deepEqual(difference(a, img(f)), { size: true, any: 0, clear: 0, max: 0, share: 0, shift: [0, 0] });
  assert.deepEqual(difference(a, img((x, y) => f(x - 1, y))).shift, [1, 0]);
  assert.equal(difference(a, { width: 1, height: 1, data: [] }).size, false);
});

test('an aimed camera has the proof\'s lens for the whole frame, also while the page chooses its levels of detail', () => {
  const camera = { fov: 33, zoom: 2, view: { enabled: true }, position: { fromArray() {} }, up: { set() {} }, lookAt() {}, updateProjectionMatrix() { this.drawnWith = this.fov; }, updateMatrixWorld() {} };
  const window = { requestAnimationFrame() {}, __soulsEntity: { camera } }, page = vm.createContext({ window, performance: { now: () => 0 }, Date: { now: () => 0 }, EventTarget, setTimeout });
  vm.runInContext(readFileSync(new URL('./inpage.js', import.meta.url), 'utf8'), page);
  const P = window.__lookProof, scene = { isScene: true, traverse() {} }, renderer = { shadowMap: {}, domElement: { isConnected: true }, render() {} };
  for (const detail of [scene, renderer]) window.__THREE_DEVTOOLS__.dispatchEvent(Object.assign(new Event('observe'), { detail }));
  P.scene(); P.aim({ eye: [0, 0, 0], at: [0, 0, 1], fov: 45 });
  camera.fov = 33;   // the page sets its own lens at the start of each frame, then reads it to choose
  assert.equal(camera.fov, 45);
  renderer.render(scene, camera); assert.equal(camera.drawnWith, 45); assert.equal(camera.zoom, 1); assert.equal(camera.view.enabled, false);
  P.aim({ eye: [0, 0, 0], at: [0, 0, 1], fov: 60 }); assert.equal(camera.fov, 60);
});

test('a kept world: the first answer to each address, one time for every clock, and whole or refused', (t) => {
  const d = join(temp(t), 'kept'), k = Kept.make(d, 'https://a.b/w/x/'), url = 'https://s.b/s/w/1/views/2/everyone/pointer', body = (s) => ({ status: 200, headers: { 'content-type': 'x', 'set-cookie': 'no' }, body: Buffer.from(s) });
  assert.ok(isPointer(url)); assert.ok(!isPointer('https://a.b/pointer')); assert.ok(isAsset('https://c.d/x.GLB?a=1')); assert.ok(!isAsset(url));
  assert.equal(keyOf('https://a.b/w/x/?eye=1#watch', { document: true }), 'https://a.b/w/x/'); assert.equal(keyOf('https://a.b/f?q=1', { range: 'bytes=0-9' }), 'https://a.b/f?q=1 bytes=0-9');
  k.put(keyOf(url), body('first')); k.put(keyOf(url), body('second')); k.save(); assert.throws(() => Kept.open(d), /not whole/);
  k.stands(5000); k.stands(9000); k.save(); const again = Kept.open(d), a = again.get(keyOf(url));
  assert.equal(String(a.body), 'first'); assert.deepEqual(a.headers, { 'content-type': 'x' }); assert.equal(again.index.at, 4000); assert.equal(again.get('other'), null); assert.throws(() => Kept.open(join(d, 'none')), /no kept world/);
  const w = vm.createContext({}); vm.runInContext(clockAt(4000).repeat(2), w); assert.deepEqual(vm.runInContext('[Date.now(), +new Date, +new Date(7), new Date instanceof Date, Date.UTC(1970, 0, 1), typeof Date()]', w).join(), '4000,4000,7,true,0,string');
  assert.throws(() => parseArgs(['--keep', 'a', '--kept', 'b']), /not both/);
});

test('a page is loaded once from the site into a folder, then again from it, with a build of our own in front', async (t) => {
  const d = temp(t), world = 'https://a.b/w/x/', site = { [`${world}?eye=1`]: ['document', '<head><script>window.__simConfig={}</script><title>X</title></head>'], 'https://a.b/assets/scene-worker-1.js': ['script', 'old()'], 'https://s.b/s/w/1/views/2/everyone/pointer': ['fetch', '7'], 'https://a.b/w/x/feed': ['fetch', 'news'] };
  /** A browser context as far as these two ask one: the newest matching route answers, `fallback` goes on to the one before. */
  const context = () => { const routes = [], scripts = []; let asked = 0; return { scripts, get asked() { return asked; }, async route(match, handle) { routes.unshift([match, handle]); }, async addInitScript(s) { scripts.push(s.content); }, async routeWebSocket() {},
    async load(url, { method = 'GET', type = site[url]?.[0] ?? 'fetch' } = {}) {
      const request = { url: () => url, method: () => method, resourceType: () => type, headers: () => ({}) }, fits = routes.filter(([m]) => m(new URL(url)));
      const from = async (i) => { let end = { status: 'site' }; if (!fits[i]) return end; await fits[i][1]({ request: () => request, fulfill: async (a) => { end = { ...a, body: String(a.body ?? '') }; }, continue: async () => {}, abort: async () => { end = { status: 'aborted' }; }, fallback: async () => { end = await from(i + 1); },
        fetch: async () => { asked++; const a = site[url]; return { ok: () => !!a, status: () => (a ? 200 : 404), headers: () => ({ 'content-type': 'x', 'content-length': '9' }), body: async () => Buffer.from(a?.[1] ?? '') }; } }); return end; };
      return from(0); } }; };
  const first = context(), filled = Kept.make(join(d, 'kept'), world); await fillFrom(first, filled);
  for (const url of Object.keys(site)) { const a = await first.load(url); assert.equal(a.body, site[url][1]); assert.ok(!('content-length' in (a.headers ?? {}))); }
  assert.equal((await first.load('https://a.b/w/x/feed', { method: 'POST' })).status, 'site', 'what is sent goes on as usual'); filled.save();

  mkdirSync(join(d, 'dist/assets'), { recursive: true }); writeFileSync(join(d, 'dist/index.html'), '<html><head><title>Souls</title></head><body>new</body></html>'); writeFileSync(join(d, 'dist/assets/mine-worker-2.js'), 'mine()');
  const again = context(), kept = Kept.open(join(d, 'kept')), { answer, clock } = await answerFrom(again, kept), stats = await serveBuild(again, { world, dist: join(d, 'dist'), ask: answer, clock });
  assert.deepEqual(again.scripts, [clock]); const page = await again.load(`${world}?eye=2`, { type: 'document' }); assert.match(page.body, /__simConfig/); assert.match(page.body, /new/);
  assert.equal((await again.load('https://a.b/assets/mine-worker-2.js')).body, `${clock}mine()`); assert.equal((await again.load('https://a.b/assets/scene-worker-1.js')).body, `${clock}old()`);
  assert.equal((await again.load('https://a.b/w/x/feed')).body, 'news'); assert.equal((await again.load('https://a.b/w/x/feed', { method: 'POST' })).status, 204, 'nothing is sent');
  assert.equal((await again.load('https://a.b/never-seen')).status, 404); assert.deepEqual([...kept.missing], ['https://a.b/never-seen']); assert.equal((await again.load('https://c.d/new.glb')).status, 'site', 'a file by its name is fetched when the folder lacks it');
  assert.deepEqual([again.asked, kept.from.folder, kept.from.site, stats.fromBuild, stats.fromSite], [0, 3, 1, 2, ['/assets/scene-worker-1.js']]);
});
