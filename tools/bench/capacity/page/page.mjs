#!/usr/bin/env node
// #8116: what a world's page costs with many Souls on the new engine, in a real browser on a graphics card.
//
// For each size it seeds Eden with that many Souls (V2_SEED_SOULS), serves it on this machine as soul.game does
// (tools/playtest/arena/new-engine/old-page.mjs: worldd, gatewayd, the stream's origin, the built apps/web), signs the
// Souls in with their seeded tokens and walks them among the things within --radius metres of where they stand
// (`world:walk`, one after another, with at most 4 s between). No model is called.
// Then each arm opens the page in a fresh context, waits for arrival and --warm-sec, and measures --measure-sec:
//   desktop   the desktop page, processor as it is
//   laptop    the desktop page, processor slowed 2 times (how the owner's mid-laptop bar is read until one is named)
//   phone     ?quality=phone on a phone's screen, processor slowed 4 times
// each with the free view on the crowd (?eye=&at=) and the live director (the page as a visitor gets it).
// Per arm: frame times (requestAnimationFrame), long tasks, the frames a stream part arrives in against the others, when
// the first Soul was seen to move, draw calls and triangles a drawn frame, JS heap, geometries and textures, bytes read.
// At --profile-at Souls the first repeat also takes a processor profile of 10 s, by source file and function.
// The renderer is recorded; a software renderer ends the run, since its times say nothing.
//
//   node tools/bench/capacity/page/page.mjs [--souls 12,50,200,500] [--tiers desktop,laptop,phone] [--cameras free,live,follow]
//        [--repeats 2] [--measure-sec 30] [--warm-sec 15] [--radius 30] [--profile-at 12,50,200,500] [--out <dir>]
//        [--ab 'before=;after=x=1'] [--browser-cpus 0-7] [--hour 12:00] [--gather-sec 900] [--allow-software]
// Needs what old-page.mjs needs (a built apps/web, `pnpm build:viewer`, caddy, the engine's release programs or V2_BIN).
// --ab: every arm once per variant (its query added to the page's address), in ABBA order over the repeats.
// follow: the page opened on one Soul's own link, the last of the list; it needs another camera before it in --cameras.
// --hour: the picture's time of day (lamps cost at night). --browser-cpus (Linux): the browser's own cores; run the whole command under `taskset` for the world's.
// Writes <out>/{results.json, REPORT.md}, a picture per arm and the profiles. Loopback only, never a live world.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism, loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { startOldPage } from '../../../playtest/arena/new-engine/old-page.mjs';
import { worldArrived } from '../../../playtest/lib/arrival.mjs';
import { browsersPath, launchArgs, resolvePlaywright } from '../../../playtest/lib/platform.mjs';
import { cbor, idText } from '../viewers/v2-stats.mjs';
import { costs, frameStats, quantile, table } from './page-stats.mjs';

const ROOT = resolve(import.meta.dirname, '../../../..');
const { values: o } = parseArgs({ options: { souls: { type: 'string', default: '12,50,200,500' }, tiers: { type: 'string', default: 'desktop,laptop,phone' }, cameras: { type: 'string', default: 'free,live' },
  repeats: { type: 'string', default: '2' }, 'measure-sec': { type: 'string', default: '30' }, 'warm-sec': { type: 'string', default: '15' }, radius: { type: 'string', default: '30' }, 'profile-at': { type: 'string', default: '12,50,200,500' },
  out: { type: 'string' }, ab: { type: 'string' }, 'browser-cpus': { type: 'string' }, hour: { type: 'string', default: '12:00' }, 'gather-sec': { type: 'string', default: '900' }, 'allow-software': { type: 'boolean', default: false }, opening: { type: 'boolean', default: false } } });
const list = (s) => s.split(',').filter(Boolean), SIZES = list(o.souls).map(Number), TIERS = list(o.tiers), CAMERAS = list(o.cameras), REPEATS = Number(o.repeats), PROFILE_AT = new Set(list(o['profile-at']).map(Number));
const TIER = { desktop: { slow: 1, context: { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 }, query: '' }, laptop: { slow: 2, context: { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 }, query: '' },
  small: { slow: 1, context: { viewport: { width: 320, height: 180 }, deviceScaleFactor: 1 }, query: '' },
  phone: { slow: 4, context: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, query: 'quality=phone' } };
for (const t of TIERS) if (!TIER[t]) throw new Error(`--tiers ${Object.keys(TIER)}`);
const VARIANTS = o.ab ? o.ab.split(';').map((x) => { const k = x.indexOf('='); return k < 0 ? { name: x, query: '' } : { name: x.slice(0, k), query: x.slice(k + 1) }; }) : [{ name: null, query: '' }];
const OUT = resolve(o.out ?? join(ROOT, '.local/bench/page', new Date().toISOString().replace(/[:.]/g, '-')));
mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms))), log = (s) => console.error(`[page ${new Date().toISOString().slice(11, 19)}] ${s}`);
// the engine's programs and the stream's reader: V2_BIN and V2_REPLICA_PKG, else this machine's shared build of this engine
if (!process.env.V2_BIN || !process.env.V2_REPLICA_PKG) { const b = JSON.parse(execFileSync(process.execPath, [join(ROOT, 'v2/tools/dev/engine-build.mjs'), '--checkout', ROOT], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] })); process.env.V2_BIN ??= b.bin; process.env.V2_REPLICA_PKG ??= b.pkg; }
const REPLICA_PKG = resolve(process.env.V2_REPLICA_PKG);
const wire = await import(pathToFileURL(join(REPLICA_PKG, 'replica.js')).href);
wire.initSync({ module: readFileSync(join(REPLICA_PKG, 'replica_bg.wasm')) });

// ------------------------------------------------------------------ the Souls
/** The things that stand on the open ground now, from the world's own stream: [{id, pos: [x, y, z] mm}]. */
async function thingsOf({ world, page }) {
  const route = Object.values(JSON.parse(readFileSync(join(world.dir, 'routes.json'), 'utf8')).worlds)[0], base = new URL(route.stream, page);
  const file = async (f) => { const r = await fetch(new URL(f, base)); if (!r.ok) throw new Error(`${f}: ${r.status}`); return new Uint8Array(await r.arrayBuffer()); };
  let p = null;
  for (let i = 0; i < 240 && !(p?.generation && (p.newest ?? -1) >= 0); i++) { p = await file('pointer').then((b) => JSON.parse(wire.readPointer(b)), () => null); if (!(p?.newest >= 0)) await sleep(500); }
  if (!(p?.newest >= 0)) throw new Error(`the stream at ${base} has no first part`);
  const player = wire.StreamPlayer.fromBaseline(await file(`../../../headers/${p.header}`), await file(`g/${p.generation}/baseline`));
  for (let n = 0; n <= p.newest; n++) player.playDeferred(await file(`g/${p.generation}/${n}`));
  // a thing of the import keeps its old id (its field 1): where it stands is in the facts the world was seeded from
  const where = new Map(JSON.parse(readFileSync(join(world.dir, 'genesis.facts.json'), 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
  const out = cbor(player.snapshot()).flatMap((n) => { const origin = n.get(6)?.get?.(1), at = origin instanceof Uint8Array ? where.get(Buffer.from(origin).toString('utf8')) : undefined; return at ? [{ id: idText(n.get(1)), pos: at }] : []; });
  player.free();
  return out;
}
/** The seeded Souls' grants, given back to the gateway: the directory of a local world writes the file with its own only. */
function admit(world) {
  const file = join(world.dir, 'world/tokens'), own = readFileSync(file, 'utf8').trim(), seeded = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n');
  writeFileSync(file, [own, ...seeded.map((t) => `${t.slice(0, t.lastIndexOf('.'))} ${createHash('sha256').update(t).digest('hex')}`)].filter(Boolean).join('\n') + '\n');
}
/** Every seeded Soul signed in and walking among `targets`: a new walk 0 to 4 s after the last one ended, or after 90 s. */
function walkers(world, targets) {
  const meta = JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')), scope = Buffer.from(meta.souls_scope, 'hex');
  const tokens = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n'), counts = { signedIn: 0, sent: 0, refused: 0, ended: 0, as: {}, arrived: 0, closed: 0 };
  const stops = tokens.map((token) => {
    const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]);
    let ws = null, seq = 0n, timer = null, step = 'hello', on = true, arrived = false, signed = false;
    const again = (ms) => { clearTimeout(timer); timer = setTimeout(walk, ms); };
    const walk = () => { if (!on) return; ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), targets[Math.floor(Math.random() * targets.length)])); counts.sent++; again(90_000); };
    const open = () => {
      ws = new WebSocket(world.gateway); ws.binaryType = 'arraybuffer'; step = 'hello';
      ws.onopen = () => ws.send(wire.wireHello());
      ws.onmessage = (m) => {
        if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
        if (typeof m.data === 'string' || !m.data.byteLength) return; // a keep-alive
        const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
        if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; if (!signed) { signed = true; counts.signedIn++; } again(Math.random() * 4000); return; }
        if (f[0] !== 'answer' || f[1] !== String(seq)) return;
        const k = f[3] === '2' ? `refused ${f[4]}` : `${f[3]} ${f[4]}`; counts.as[k] = (counts.as[k] ?? 0) + 1;
        // 3: under way; 1: its receipt, the walk done; 4: ended otherwise
        if (f[3] === '2') counts.refused++; else if (f[3] === '1') { counts.ended++; if (!arrived) { arrived = true; counts.arrived++; } } else if (f[3] !== '4') return;
        again(Math.random() * 4000);
      };
      // a client whose connection ends comes back (the gateway turns part of a burst of new connections away)
      ws.onclose = () => { clearTimeout(timer); if (on) { counts.closed++; timer = setTimeout(open, 1000 + Math.random() * 3000); } };
    };
    open();
    return () => { on = false; clearTimeout(timer); ws.close(); };
  });
  return { counts, stop: () => stops.forEach((f) => f()) };
}

// ------------------------------------------------------------------ the page
// Before the app loads: frame timestamps, draws and triangles a frame, long tasks, and when a stream part arrives.
const INIT = `(() => {
  performance.setResourceTimingBufferSize(20000);
  const P = window.__pageBench = { frames: [], perFrame: [], long: [], parts: [], on: false, draws: 0, tris: 0, moved: null, plain: [], followed: null, near: null, group: null, looked: 0 };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) P.long.push([e.startTime, e.duration]); }).observe({ type: 'longtask', buffered: true }); } catch {}
  const first = new Map();
  const tick = (t) => { if (P.on) { P.frames.push(t); if (P.draws) P.perFrame.push([P.draws, P.tris]); } P.draws = 0; P.tris = 0;
    if (P.moved === null) for (const r of window.__soulsEntity?.residents?.() ?? []) { const a = first.get(r.id); if (!a) first.set(r.id, r.p); else if (Math.hypot(r.p[0] - a[0], r.p[2] - a[2]) > 0.25) { P.moved = t; break; } }
    if (t - P.looked > 200) { P.looked = t; stands(performance.now()); }
    requestAnimationFrame(tick); };
  // a body not built yet stands as a plain capsule named after it: how many there are, and when the followed Soul has none
  const stands = (now) => {
    const w = window.__soulsEntity, plain = (g) => g.isGroup && g.children.length > 0 && g.children[0].geometry?.type === 'CapsuleGeometry' && !!g.children[0].name;
    P.group ??= w?.scene?.children.find(plain) ?? null;
    const n = P.group?.children.length ?? 0, last = P.plain.at(-1);
    if (last ? last[1] !== n : n > 0) P.plain.push([now, n]);
    const eye = w?.camera?.position;   // the last moment one stood within 15 m of the camera
    if (eye && P.group?.children.some((c) => Math.hypot(c.position.x - eye.x, c.position.y - eye.y, c.position.z - eye.z) < 15)) P.near = now;
    const id = location.hash.startsWith('#soul/') ? decodeURIComponent(location.hash.slice(6)) : null;
    if (id && P.followed === null && performance.getEntriesByName('sim:card-done').length) { const r = w?.residents?.().find((x) => x.id === id); if (r && !P.group?.children.some((c) => c.name === r.body)) P.followed = now; }
  };
  requestAnimationFrame(tick);
  const W = window.Worker; window.Worker = class extends W { constructor(...a) { super(...a); this.addEventListener('message', (e) => { if (P.on && e.data?.t === 'part') P.parts.push(performance.now()); }); } };
  const p = WebGL2RenderingContext.prototype, wrap = (o, name, f) => { const orig = o[name]; if (orig) o[name] = function (...a) { f(a); return orig.apply(this, a); }; };
  const draw = (mode, count, n) => { P.draws++; if (mode === 4) P.tris += (count / 3) * n; };
  wrap(p, 'drawElements', (a) => draw(a[0], a[1], 1)); wrap(p, 'drawArrays', (a) => draw(a[0], a[2], 1)); wrap(p, 'drawRangeElements', (a) => draw(a[0], a[3], 1));
  wrap(p, 'drawElementsInstanced', (a) => draw(a[0], a[1], a[4])); wrap(p, 'drawArraysInstanced', (a) => draw(a[0], a[2], a[3]));
  const ext = p.getExtension; p.getExtension = function (n) { const e = ext.call(this, n); if (e && n === 'WEBGL_multi_draw' && !e.__bench) { e.__bench = true; wrap(e, 'multiDrawElementsWEBGL', (a) => { for (let i = 0; i < a[6]; i++) draw(a[0], a[1][a[2] + i], 1); }); } return e; };
})();`;

/** The built page's functions by their source names, where the build has source maps (`vite build --sourcemap`). */
function sourceNames() {
  let maps; try { maps = new Map(readdirSync(join(ROOT, 'apps/web/dist/assets')).filter((f) => f.endsWith('.js.map')).map((f) => [f.slice(0, -4), f])); } catch { return undefined; }
  if (!maps.size) return undefined;
  const read = new Map();
  return async (profile) => {
    const { SourceMap } = await import('node:module'), names = new Map();
    for (const n of profile.nodes) {
      const f = n.callFrame, file = (f.url || '').split('/').pop().replace(/[?#].*$/, ''), key = `${file}:${f.lineNumber}:${f.columnNumber}:${f.functionName}`;
      if (names.has(key) || !maps.has(file)) continue;
      if (!read.has(file)) read.set(file, new SourceMap(JSON.parse(readFileSync(join(ROOT, 'apps/web/dist/assets', maps.get(file)), 'utf8'))));
      const e = read.get(file).findEntry(f.lineNumber, f.columnNumber);
      if (e?.originalSource) names.set(key, { fn: `${e.name ?? f.functionName ?? ''}:${e.originalLine + 1}`, file: e.originalSource.split('/').slice(-2).join('/') });
    }
    return (f) => names.get(`${(f.url || '').split('/').pop().replace(/[?#].*$/, '')}:${f.lineNumber}:${f.columnNumber}:${f.functionName}`) ?? { fn: f.functionName || '(anonymous)', file: (f.url || '').split('/').pop().replace(/[?#].*$/, '') };
  };
}
const naming = sourceNames();

/** Trial only: a trace of the whole browser from before the page is asked for until a second after the card has gone. */
async function opening(browser, page, url, shot) {
  const { gzipSync } = await import('node:zlib'), CARD = () => performance.getEntriesByName('sim:card-done').length > 0;
  await browser.startTracing(page, { categories: ['-*', 'devtools.timeline', 'blink.user_timing', 'loading', 'v8.execute', 'gpu', 'disabled-by-default-devtools.timeline', 'disabled-by-default-v8.cpu_profiler'] });
  let went = false, buf = null;
  try { await page.goto(url, { waitUntil: 'commit', timeout: 180_000 }); went = await page.waitForFunction(CARD, null, { timeout: 420_000, polling: 250 }).then(() => true, () => false); if (went) await sleep(1000); } finally { buf = await browser.stopTracing(); }
  const row = await page.evaluate(() => { const n = performance.getEntriesByType('navigation')[0], P = window.__pageBench, w = window.__soulsEntity; return { origin: performance.timeOrigin, firstByteMs: n?.responseStart ?? null, marks: performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)]),
    long: P.long.map(([a, d]) => [Math.round(a), Math.round(d)]), plain: P.plain.slice(0, 400), souls: w?.residents?.().length ?? null, res: performance.getEntriesByType('resource').map((e) => [e.name.replace(/^https?:\/\/[^/]+/, '').slice(0, 160), e.initiatorType, Math.round(e.startTime), Math.round(e.responseStart), Math.round(e.responseEnd), e.transferSize, e.decodedBodySize]) }; });
  let n = 1; while (existsSync(join(OUT, `opening-${n}.json.gz`))) n++;
  writeFileSync(join(OUT, `opening-${n}.json.gz`), gzipSync(buf)); writeFileSync(join(OUT, `opening-${n}.row.json`), JSON.stringify({ url: url.replace(/^https?:\/\/[^/]+/, ''), size: page.viewportSize(), load: loadavg(), went, ...row }));
  await page.screenshot({ path: join(OUT, `opening-${n}.png`), timeout: 120_000 }).catch(() => {});
  return { error: `opening ${n}: card ${row.marks.find(([m]) => m === 'card-done')?.[1] ?? 'did not go'} ms, first byte ${Math.round(row.firstByteMs ?? -1)} ms, ${row.souls} Souls, trace ${(buf.length / 1e6).toFixed(0)} MB; ${JSON.stringify(row.marks)}` };
}

async function arm(browser, url, tier, { shot, profile }) {
  const ctx = await browser.newContext({ ...TIER[tier].context, locale: 'en-US' });
  try {
    await ctx.addInitScript(INIT);
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page), errors = [];
    let read = 0, measuring = false;
    page.on('pageerror', (e) => errors.push(String(e?.message ?? e).slice(0, 200)));
    ctx.on('requestfinished', async (r) => { if (!measuring) return; const s = await r.sizes().catch(() => null); if (s) read += s.responseBodySize + s.responseHeadersSize; });
    if (TIER[tier].slow > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: TIER[tier].slow });
    if (o.opening) return await opening(browser, page, url, shot);
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 180_000 });
    const marks = () => page.evaluate(() => performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), +(m.startTime / 1000).toFixed(1)])).catch(() => null);
    const profiled = async (ms) => { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 500 }); await cdp.send('Profiler.start'); await sleep(ms); return (await cdp.send('Profiler.stop')).profile; };
    const wait = (ms) => page.waitForFunction(worldArrived, null, { timeout: ms, polling: 250 }).then(() => true, () => false);
    if (!(await wait(60_000))) {
      // a page still loading after a minute: what it is doing, then the rest of its five minutes
      const p = await profiled(10_000), file = shot?.replace(/\.png$/, '-loading.cpuprofile');
      if (file) writeFileSync(file, JSON.stringify(p));
      log(`still loading after 60 s; ${JSON.stringify(await marks())}; ${costs(p, naming ? { name: await naming(p), top: 8 } : { top: 8 }).inclusive.map((x) => `${x.what} ${Math.round(100 * x.share)} %`).join('; ')}`);
      if (!(await wait(230_000))) {
        if (shot) await page.screenshot({ path: shot.replace(/\.png$/, '-not-arrived.png'), timeout: 60_000 }).catch(() => {});
        throw new Error(`the world did not arrive in 300 s: ${JSON.stringify({ souls: await page.evaluate(() => window.__soulsEntity?.residents?.().length ?? null).catch(() => null), errors: errors.slice(0, 3), marks: await marks() })}`);
      }
    }
    const arrivedS = await page.evaluate(() => performance.now() / 1000);
    await page.waitForFunction(() => window.__pageBench.moved !== null, null, { timeout: 60_000, polling: 250 }).catch(() => {});
    await sleep(Number(o['warm-sec']) * 1000);
    measuring = true;
    await page.evaluate(() => { const P = window.__pageBench; P.frames = []; P.perFrame = []; P.parts = []; P.from = performance.now(); P.on = true; });
    await sleep(Number(o['measure-sec']) * 1000);
    const d = await page.evaluate(() => {
      const P = window.__pageBench, to = performance.now(), w = window.__soulsEntity, s = w?.stats?.() ?? {}, all = w?.residents?.() ?? []; P.on = false;
      const cam = w?.camera, V = cam?.position?.constructor, inView = V ? all.filter((r) => { const v = new V(r.p[0], r.p[1] + 1, r.p[2]).project(cam); return Math.abs(v.x) <= 1 && Math.abs(v.y) <= 1 && v.z < 1; }).length : null;
      return { frames: P.frames, perFrame: P.perFrame, parts: P.parts, secs: (to - P.from) / 1000, long: P.long.filter(([a]) => a >= P.from && a < to).map(([, x]) => x), moved: P.moved, heapMb: performance.memory ? performance.memory.usedJSHeapSize / 1048576 : null,
        geometries: s.geometries ?? null, textures: s.textures ?? null, souls: all.length, lastSoul: all.at(-1)?.id ?? null, inView, camera: document.querySelector('canvas[data-camera-mode]')?.dataset.cameraMode ?? null };
    });
    measuring = false;
    const row = { marks: await marks(), arrivedS: +arrivedS.toFixed(1), firstMoveS: d.moved === null ? null : +(d.moved / 1000).toFixed(1), frame: frameStats(d.frames, d.parts), long: { perMinute: d.long.length * 60 / d.secs, msPerS: d.long.reduce((a, b) => a + b, 0) / d.secs, worst: Math.round(Math.max(0, ...d.long)) },
      draws: { p50: quantile(d.perFrame.map(([n]) => n), 0.5), trisK: (quantile(d.perFrame.map(([, t]) => t), 0.5) ?? 0) / 1000 }, heapMb: d.heapMb, geometries: d.geometries, textures: d.textures, readKbS: read / 1024 / d.secs, soulsInPage: d.souls, lastSoul: d.lastSoul, inView: d.inView, cameraMode: d.camera, errors: errors.slice(0, 5) };
    if (shot) await page.screenshot({ path: shot }).catch(() => {});
    // the plain figures: until the last one is a body, at most two minutes more
    await page.waitForFunction(() => !window.__pageBench.plain.length || window.__pageBench.plain.at(-1)[1] === 0, null, { timeout: 120_000, polling: 250 }).catch(() => {});
    const st = await page.evaluate(() => { const P = window.__pageBench; return { plain: P.plain, followed: P.followed, near: P.near }; }), card = row.marks?.find(([n]) => n === 'card-done')?.[1] ?? null, after = (ms) => ms === null || card === null ? null : +Math.max(0, ms / 1000 - card).toFixed(1);
    Object.assign(row, { cardS: card, plainMost: Math.max(0, ...st.plain.map(([, n]) => n)), plainLeft: st.plain.at(-1)?.[1] ?? 0, plainGoneAfterCardS: !st.plain.length ? 0 : st.plain.at(-1)[1] ? null : after(st.plain.at(-1)[0]), followedAfterCardS: after(st.followed), nearAfterCardS: st.near === null ? 0 : after(st.near) });
    if (profile) {
      const p = await profiled(10_000);
      writeFileSync(profile, JSON.stringify(p));
      row.profile = costs(p, naming ? { name: await naming(p) } : {});
    }
    return row;
  } finally { await ctx.close().catch(() => {}); }
}

/** What else uses the graphics card just before an arm, percent; null where nothing says. */
function cardUse() {
  try { return Number(execFileSync('nvidia-smi', ['--query-gpu=utilization.gpu', '--format=csv,noheader,nounits', '-i', (process.env.CUDA_VISIBLE_DEVICES || '0').split(',')[0]], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()); } catch { return null; }
}
/** The browser's processes kept to their own cores (children it starts later inherit them). */
function pin(browserPid, cpus) {
  const kids = (pid) => { let out = ''; try { out = execFileSync('ps', ['-o', 'pid=', '--ppid', String(pid)], { encoding: 'utf8' }); } catch { /* none */ } return out.trim().split(/\s+/).filter(Boolean).flatMap((k) => [k, ...kids(k)]); };
  for (const pid of [String(browserPid), ...kids(browserPid)]) execFileSync('taskset', ['-a', '-c', '-p', cpus, pid], { stdio: 'ignore' });
}

// ------------------------------------------------------------------ the run
const res = { schema: 'page-bench/1', args: o, cores: availableParallelism(), renderer: null, rows: [], worlds: [] };
const save = () => {
  writeFileSync(join(OUT, 'results.json'), JSON.stringify(res, null, 1));
  const L = [`Renderer: ${res.renderer}. ${res.cores} logical processors. ${o['warm-sec']} s of warm-up, ${o['measure-sec']} s measured, ${REPEATS} repeats.`, '', table(res.rows)];
  for (const r of res.rows.filter((x) => x.profile)) L.push('', `**${r.souls} Souls, ${r.tier}, ${r.camera}${r.variant ? `, ${r.variant}` : ''}**: main thread busy ${Math.round(100 * r.profile.busy)} % of 10 s; shares of the busy time.`, '', `By file: ${r.profile.files.slice(0, 8).map((x) => `${x.what} ${Math.round(100 * x.share)} %`).join('; ')}`, '', `By function, with what it calls: ${r.profile.inclusive.slice(0, 15).map((x) => `${x.what} ${Math.round(100 * x.share)} %`).join('; ')}`);
  writeFileSync(join(OUT, 'REPORT.md'), L.join('\n') + '\n');
};
const { chromium } = resolvePlaywright({ serverRoot: ROOT }) ?? {};
if (!chromium) throw new Error('no Playwright: pnpm install');
browsersPath();
const gl = launchArgs({}), server = await chromium.launchServer({ headless: true, args: [...gl.args, '--enable-precise-memory-info'] }), browser = await chromium.connect(server.wsEndpoint());
let page = null, walk = null;
const end = async () => { walk?.stop(); await page?.stop().catch(() => {}); page = walk = null; };
process.on('uncaughtException', async (e) => { console.error(e); await end(); await server.close().catch(() => {}); process.exit(1); }); // never a world left running
for (const s of ['SIGINT', 'SIGTERM']) process.once(s, async () => { await end(); await server.close(); process.exit(143); });
try {
  if (o['browser-cpus']) pin(server.process().pid, o['browser-cpus']);
  const p = await browser.newPage();
  res.renderer = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return g ? String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)) : 'none'; });
  await p.close();
  log(`renderer ${res.renderer}`);
  if (!o['allow-software'] && /none|swiftshader|llvmpipe|software/i.test(res.renderer)) throw new Error('a software renderer: its times are no result (--allow-software to try the bench itself)');
  for (const souls of SIZES) {
    if (existsSync(join(OUT, `w${souls}`))) throw new Error(`${OUT} already holds a world of ${souls} Souls: a fresh --out`);
    process.env.V2_SEED_SOULS = String(souls);
    page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(OUT, `w${souls}`), pkg: REPLICA_PKG, bin: resolve(process.env.V2_BIN), log, timeoutMs: 600_000 });
    // the Souls are seeded round the middle of the open ground (run.sh `--at 0,0`)
    const near = (await thingsOf(page)).filter((n) => Math.hypot(n.pos[0], n.pos[2]) <= Number(o.radius) * 1000).map((n) => n.id);
    log(`${souls} Souls; ${near.length} things within ${o.radius} m to walk to; the page: ${page.page}`);
    if (near.length < 2) throw new Error('nothing near the Souls to walk to');
    admit(page.world);
    await sleep(5000); // the gateway looks at the file every 2 s
    walk = walkers(page.world, near);
    // they are seeded in a row along x, 2 m apart: up to --gather-sec until nearly all have walked in
    for (const from = Date.now(); walk.counts.arrived < 0.95 * souls && Date.now() - from < Number(o['gather-sec']) * 1000;) await sleep(2000);
    await sleep(10_000);
    log(`walks: ${JSON.stringify(walk.counts)}`);
    if (walk.counts.signedIn < souls) throw new Error(`${walk.counts.signedIn} of ${souls} Souls signed in`);
    const free = 'eye=0,16,36&at=0,0,0', never = new Map(); let someone = null; // per variant, the least slowed page that did not arrive: a page slowed as much or more is not waited for again
    for (let repeat = 1; repeat <= REPEATS; repeat++) for (const tier of TIERS) for (const camera of CAMERAS) for (const v of repeat % 2 ? VARIANTS : [...VARIANTS].reverse()) {
      const q = [`hour=${o.hour}`, TIER[tier].query, camera === 'free' ? free : '', v.query].filter(Boolean).join('&'), link = camera === 'follow' ? `#soul/${encodeURIComponent(someone ?? '')}` : '', name = [souls, tier, camera, v.name].filter(Boolean).join('-'), load = +loadavg()[0].toFixed(1), card = cardUse();
      let row;
      if (camera === 'follow' && !someone) row = { error: 'no Soul to follow: no arm before this one saw any' };
      else if (never.get(v.name) <= TIER[tier].slow) row = { error: `not waited for again: at this size a page slowed ${never.get(v.name)} times did not arrive in 300 s` };
      else try { row = await arm(browser, `${page.page}${q ? `?${q}` : ''}${link}`, tier, { shot: repeat === 1 ? join(OUT, `${name}.png`) : null, profile: repeat === 1 && PROFILE_AT.has(souls) && tier !== 'desktop' ? join(OUT, `${name}.cpuprofile`) : null }); }
      catch (e) { row = { error: String(e?.message ?? e).split('\n')[0].slice(0, 600) }; if (/did not arrive/.test(row.error)) never.set(v.name, Math.min(never.get(v.name) ?? Infinity, TIER[tier].slow)); }
      someone = row.lastSoul ?? someone;
      res.rows.push({ souls, tier, camera, variant: v.name, repeat, load, card, ...row });
      log(`${name} r${repeat}: ${row.error ?? `p50 ${row.frame.p50} p95 ${row.frame.p95} worst ${row.frame.worst} ms, ${row.inView} in view of ${row.soulsInPage}, ${row.cameraMode}, load ${load}, card ${card ?? '-'} %`}`);
      save();
    }
    res.worlds.push({ souls, walks: { ...walk.counts } });
    save();
    await end();
  }
} finally { await end(); await browser.close().catch(() => {}); await server.close().catch(() => {}); }
log(`done: ${join(OUT, 'REPORT.md')}`);
process.exit(0);
