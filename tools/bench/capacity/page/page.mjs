#!/usr/bin/env node
// #8116: what a world's page costs with many Souls on the new engine, in a real browser on a graphics card.
//
// For each size it seeds Eden with that many Souls (V2_SEED_SOULS), serves it on this machine as soul.game does
// (tools/playtest/arena/new-engine/old-page.mjs: worldd, gatewayd, the stream's origin, the built apps/web), signs the
// Souls in with their seeded tokens and walks them among the things within --radius metres of where they stand
// (`world:walk`, each a new one every 6 to 10 s: tools/bench/capacity/viewers/v2.mjs's walkers). No model is called.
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
//   node tools/bench/capacity/page/page.mjs [--souls 12,50,200,500] [--tiers desktop,laptop,phone] [--cameras free,live]
//        [--repeats 2] [--measure-sec 30] [--warm-sec 15] [--radius 30] [--profile-at 12,50,200,500] [--out <dir>]
//        [--ab 'before=;after=x=1'] [--browser-cpus 0-7] [--allow-software]
// Needs what old-page.mjs needs (a built apps/web, `pnpm build:viewer`, caddy, the engine's release programs or V2_BIN).
// --ab: every arm once per variant (its query added to the page's address), in ABBA order over the repeats.
// --browser-cpus (Linux): the browser's own cores; run the whole command under `taskset` for the world's.
// Writes <out>/{results.json, REPORT.md}, a picture per arm and the profiles. Loopback only, never a live world.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism, loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { startOldPage } from '../../../playtest/arena/new-engine/old-page.mjs';
import { REPLICA_PKG } from '../../../playtest/arena/new-engine/seat.mjs';
import { worldArrived } from '../../../playtest/lib/arrival.mjs';
import { browsersPath, launchArgs, resolvePlaywright } from '../../../playtest/lib/platform.mjs';
import { cbor, idText } from '../viewers/v2-stats.mjs';
import { costs, frameStats, quantile, table } from './page-stats.mjs';

const ROOT = resolve(import.meta.dirname, '../../../..');
const { values: o } = parseArgs({ options: { souls: { type: 'string', default: '12,50,200,500' }, tiers: { type: 'string', default: 'desktop,laptop,phone' }, cameras: { type: 'string', default: 'free,live' },
  repeats: { type: 'string', default: '2' }, 'measure-sec': { type: 'string', default: '30' }, 'warm-sec': { type: 'string', default: '15' }, radius: { type: 'string', default: '30' }, 'profile-at': { type: 'string', default: '12,50,200,500' },
  out: { type: 'string' }, ab: { type: 'string' }, 'browser-cpus': { type: 'string' }, 'allow-software': { type: 'boolean', default: false } } });
const list = (s) => s.split(',').filter(Boolean), SIZES = list(o.souls).map(Number), TIERS = list(o.tiers), CAMERAS = list(o.cameras), REPEATS = Number(o.repeats), PROFILE_AT = new Set(list(o['profile-at']).map(Number));
const TIER = { desktop: { slow: 1, context: { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 }, query: '' }, laptop: { slow: 2, context: { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 }, query: '' },
  phone: { slow: 4, context: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true }, query: 'quality=phone' } };
for (const t of TIERS) if (!TIER[t]) throw new Error(`--tiers ${Object.keys(TIER)}`);
const VARIANTS = o.ab ? o.ab.split(';').map((x) => { const k = x.indexOf('='); return k < 0 ? { name: x, query: '' } : { name: x.slice(0, k), query: x.slice(k + 1) }; }) : [{ name: null, query: '' }];
const OUT = resolve(o.out ?? join(ROOT, '.local/bench/page', new Date().toISOString().replace(/[:.]/g, '-')));
mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms))), log = (s) => console.error(`[page ${new Date().toISOString().slice(11, 19)}] ${s}`);
const wire = await import(pathToFileURL(join(REPLICA_PKG, 'replica.js')).href);
wire.initSync({ module: readFileSync(join(REPLICA_PKG, 'replica_bg.wasm')) });

// ------------------------------------------------------------------ the Souls
/** The things that stand on the open ground now, from the world's own stream: [{id, pos: [x, y, z] mm}]. */
async function thingsOf(world) {
  const route = Object.values(JSON.parse(readFileSync(join(world.dir, 'routes.json'), 'utf8')).worlds)[0], base = new URL(route.stream, world.origin);
  const file = async (f) => { const r = await fetch(new URL(f, base)); if (!r.ok) throw new Error(`${f}: ${r.status}`); return new Uint8Array(await r.arrayBuffer()); };
  let p = null;
  for (let i = 0; i < 240 && !(p?.generation && (p.newest ?? -1) >= 0); i++) { p = await file('pointer').then((b) => JSON.parse(wire.readPointer(b)), () => null); if (!(p?.newest >= 0)) await sleep(500); }
  const player = wire.StreamPlayer.fromBaseline(await file(`../../../headers/${p.header}`), await file(`g/${p.generation}/baseline`));
  for (let n = 0; n <= p.newest; n++) player.playDeferred(await file(`g/${p.generation}/${n}`));
  // a thing of the import keeps its old id (its field 1): where it stands is in the facts the world was seeded from
  const where = new Map(JSON.parse(readFileSync(join(world.dir, 'genesis.facts.json'), 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
  const out = cbor(player.snapshot()).flatMap((n) => { const origin = n.get(6)?.get?.(1), at = origin instanceof Uint8Array ? where.get(Buffer.from(origin).toString('utf8')) : undefined; return at ? [{ id: idText(n.get(1)), pos: at }] : []; });
  player.free();
  return out;
}
/** Every seeded Soul signed in and walking among `targets`. */
function walkers(world, targets) {
  const meta = JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')), scope = Buffer.from(meta.souls_scope, 'hex');
  const tokens = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n'), counts = { signedIn: 0, sent: 0, accepted: 0, refused: 0, closed: 0 };
  const stops = tokens.map((token) => {
    const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]), ws = new WebSocket(world.gateway);
    let seq = 0n, timer = null, step = 'hello', on = true;
    ws.binaryType = 'arraybuffer';
    const walk = () => { if (!on) return; ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), targets[Math.floor(Math.random() * targets.length)])); counts.sent++; timer = setTimeout(walk, 6000 + Math.random() * 4000); };
    ws.onopen = () => ws.send(wire.wireHello());
    ws.onmessage = (m) => {
      if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
      const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
      if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; counts.signedIn++; timer = setTimeout(walk, Math.random() * 6000); } else if (f[0] === 'answer') { if (f[3] === '2') counts.refused++; else if (f[3] === '3') counts.accepted++; }
    };
    ws.onclose = () => { if (on) counts.closed++; clearTimeout(timer); };
    return () => { on = false; clearTimeout(timer); ws.close(); };
  });
  return { counts, stop: () => stops.forEach((f) => f()) };
}

// ------------------------------------------------------------------ the page
// Before the app loads: frame timestamps, draws and triangles a frame, long tasks, and when a stream part arrives.
const INIT = `(() => {
  const P = window.__pageBench = { frames: [], perFrame: [], long: [], parts: [], on: false, draws: 0, tris: 0, moved: null };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) P.long.push([e.startTime, e.duration]); }).observe({ type: 'longtask', buffered: true }); } catch {}
  const first = new Map();
  const tick = (t) => { if (P.on) { P.frames.push(t); if (P.draws) P.perFrame.push([P.draws, P.tris]); } P.draws = 0; P.tris = 0;
    if (P.moved === null) for (const r of window.__soulsEntity?.residents?.() ?? []) { const a = first.get(r.id); if (!a) first.set(r.id, r.p); else if (Math.hypot(r.p[0] - a[0], r.p[2] - a[2]) > 0.25) { P.moved = t; break; } }
    requestAnimationFrame(tick); };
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

async function arm(browser, url, tier, { shot, profile }) {
  const ctx = await browser.newContext({ ...TIER[tier].context, locale: 'en-US' });
  try {
    await ctx.addInitScript(INIT);
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page), errors = [];
    let read = 0, measuring = false;
    page.on('pageerror', (e) => errors.push(String(e?.message ?? e).slice(0, 200)));
    ctx.on('requestfinished', async (r) => { if (!measuring) return; const s = await r.sizes().catch(() => null); if (s) read += s.responseBodySize + s.responseHeadersSize; });
    if (TIER[tier].slow > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: TIER[tier].slow });
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 180_000 });
    await page.waitForFunction(worldArrived, null, { timeout: 300_000, polling: 250 });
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
        geometries: s.geometries ?? null, textures: s.textures ?? null, souls: all.length, inView, camera: document.querySelector('canvas[data-camera-mode]')?.dataset.cameraMode ?? null };
    });
    measuring = false;
    const row = { arrivedS: +arrivedS.toFixed(1), firstMoveS: d.moved === null ? null : +(d.moved / 1000).toFixed(1), frame: frameStats(d.frames, d.parts), long: { perMinute: d.long.length * 60 / d.secs, msPerS: d.long.reduce((a, b) => a + b, 0) / d.secs, worst: Math.round(Math.max(0, ...d.long)) },
      draws: { p50: quantile(d.perFrame.map(([n]) => n), 0.5), trisK: (quantile(d.perFrame.map(([, t]) => t), 0.5) ?? 0) / 1000 }, heapMb: d.heapMb, geometries: d.geometries, textures: d.textures, readKbS: read / 1024 / d.secs, soulsInPage: d.souls, inView: d.inView, cameraMode: d.camera, errors: errors.slice(0, 5) };
    if (shot) await page.screenshot({ path: shot }).catch(() => {});
    if (profile) {
      await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 500 }); await cdp.send('Profiler.start'); await sleep(10_000);
      const { profile: p } = await cdp.send('Profiler.stop');
      writeFileSync(profile, JSON.stringify(p));
      row.profile = costs(p, naming ? { name: await naming(p) } : {});
    }
    return row;
  } finally { await ctx.close().catch(() => {}); }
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
for (const s of ['SIGINT', 'SIGTERM']) process.once(s, async () => { await end(); await server.close(); process.exit(143); });
try {
  if (o['browser-cpus']) pin(server.process().pid, o['browser-cpus']);
  const p = await browser.newPage();
  res.renderer = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return g ? String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)) : 'none'; });
  await p.close();
  log(`renderer ${res.renderer}`);
  if (!o['allow-software'] && /none|swiftshader|llvmpipe|software/i.test(res.renderer)) throw new Error('a software renderer: its times are no result (--allow-software to try the bench itself)');
  for (const souls of SIZES) {
    process.env.V2_SEED_SOULS = String(souls);
    page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(OUT, `w${souls}`), log, timeoutMs: 600_000 });
    // the Souls are seeded round the middle of the open ground (run.sh `--at 0,0`)
    const near = (await thingsOf(page.world)).filter((n) => Math.hypot(n.pos[0], n.pos[2]) <= Number(o.radius) * 1000).map((n) => n.id);
    log(`${souls} Souls; ${near.length} things within ${o.radius} m to walk to`);
    if (near.length < 2) throw new Error('nothing near the Souls to walk to');
    walk = walkers(page.world, near);
    await sleep(20_000);
    const free = 'eye=0,16,36&at=0,0,0';
    for (let repeat = 1; repeat <= REPEATS; repeat++) for (const tier of TIERS) for (const camera of CAMERAS) for (const v of repeat % 2 ? VARIANTS : [...VARIANTS].reverse()) {
      const q = [TIER[tier].query, camera === 'free' ? free : '', v.query].filter(Boolean).join('&'), name = [souls, tier, camera, v.name].filter(Boolean).join('-'), load = +loadavg()[0].toFixed(1);
      let row;
      try { row = await arm(browser, `${page.page}${q ? `?${q}` : ''}`, tier, { shot: repeat === 1 ? join(OUT, `${name}.png`) : null, profile: repeat === 1 && PROFILE_AT.has(souls) && tier !== 'desktop' ? join(OUT, `${name}.cpuprofile`) : null }); }
      catch (e) { row = { error: String(e?.message ?? e).split('\n')[0].slice(0, 200) }; }
      res.rows.push({ souls, tier, camera, variant: v.name, repeat, load, ...row });
      log(`${name} r${repeat}: ${row.error ?? `p50 ${row.frame.p50} p95 ${row.frame.p95} worst ${row.frame.worst} ms, ${row.inView} in view of ${row.soulsInPage}, ${row.cameraMode}, load ${load}`}`);
      save();
    }
    res.worlds.push({ souls, walks: { ...walk.counts } });
    save();
    await end();
  }
} finally { await end(); await browser.close().catch(() => {}); await server.close().catch(() => {}); }
log(`done: ${join(OUT, 'REPORT.md')}`);
process.exit(0);
