#!/usr/bin/env node
// Stills of a template's world on a Linux machine with NVIDIA cards, headless: one local world with this checkout's
// built page, one browser on one allowed card, figures of the opening and of a frame, then everything down.
//
//   node tools/look-proof/card-still.mjs --template <file> --out <dir> --bin <engine bin> --pkg <replica package>
//        [--gpu gl-egl|vulkan] [--cards 0,3] [--hour 10:30] [--weather clear] [--opens 2] [--frames 120] --view 'name|x,y,z|x,y,z[|far]' ...
//
// The browser is closed at once when any process of ours is on a card that is not allowed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';

const { values: o } = parseArgs({ options: { template: { type: 'string' }, out: { type: 'string' }, bin: { type: 'string' }, pkg: { type: 'string' }, gpu: { type: 'string', default: 'gl-egl' },
  cards: { type: 'string', default: '0,3' }, hour: { type: 'string', default: '10:30' }, weather: { type: 'string', default: 'clear' }, opens: { type: 'string', default: '2' }, frames: { type: 'string', default: '120' }, view: { type: 'string', multiple: true } } });
const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const out = resolve(o.out), allowed = o.cards.split(',').map(Number), facts = { gpu: o.gpu, views: [], opens: [], frames: [] };
mkdirSync(out, { recursive: true });
const save = () => writeFileSync(join(out, 'figures.json'), JSON.stringify(facts, null, 1));
const VIEWS = o.view.map((v) => { const [n, eye, at, far] = v.split('|'); return { n, eye: eye.split(',').map(Number), at: at.split(',').map(Number), far: far ? Number(far) : null }; });
const ANGLE = { 'gl-egl': ['--use-gl=angle', '--use-angle=gl-egl'], vulkan: ['--use-angle=vulkan', '--enable-features=Vulkan'] }[o.gpu];
const ARGS = ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', ...ANGLE];

/** Every process below this one: pid -> resident kilobytes and name. */
function ours() {
  const rows = execFileSync('ps', ['-eo', 'pid=,ppid=,rss=,comm='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/)), mine = new Map([[process.pid, { kb: 0, name: 'node' }]]);
  for (let grew = true; grew;) { grew = false; for (const [pid, ppid, rss, name] of rows) if (!mine.has(+pid) && mine.has(+ppid)) { mine.set(+pid, { kb: +rss, name }); grew = true; } }
  return mine;
}
/** Our processes on each card, by the driver's own list. */
function cards() {
  const xml = execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }), mine = ours();
  return xml.split('<gpu id=').slice(1).map((g, i) => ({ card: i, usedMB: Number(/<fb_memory_usage>[\s\S]*?<used>(\d+)/.exec(g)?.[1]), busy: /<gpu_util>([^<]*)/.exec(g)?.[1],
    mine: [...g.matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>[\s\S]*?<used_memory>([^<]*)/g)].filter((m) => mine.has(+m[1])).map((m) => ({ name: mine.get(+m[1]).name, MB: m[2] })) }));
}
function guard(where) {
  const all = cards(), wrong = all.filter((c) => c.mine.length && !allowed.includes(c.card));
  say('cards', where, JSON.stringify(all)); facts[`cards ${where}`] = all; save();
  if (wrong.length) throw new Error(`our browser is on card ${wrong.map((c) => c.card)}: closed`);
  return all;
}
const info = (p) => p.evaluate(() => { const s = window.__soulsEntity, r = s?.renderer?.info; return { calls: r?.render.calls, tris: r?.render.triangles, geometries: r?.memory.geometries, textures: r?.memory.textures, drawn: s?.layer?.drawn?.size }; });
const settle = async (p, ms) => { const t = Date.now(); let was = '', since = t, i = {}; while (Date.now() - t < ms) { i = await info(p); const now = `${i.drawn} ${i.geometries}`; if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 3000 && i.geometries) break; await sleep(200); } return { whole: since - t, ...i }; };
const go = (p, v) => p.evaluate((v) => { const s = window.__soulsEntity, c = s.camera; s.controls.maxDistance = 9000; c.far = v.far ?? 4000; c.near = v.far ? 5 : 0.1; s.controls.target.set(...v.at); c.position.set(...v.eye); c.lookAt(...v.at); c.updateProjectionMatrix(); s.controls.update?.(); }, v);

let world = null, browser = null, code = 0;
const down = async () => { await browser?.close().catch(() => {}); browser = null; await world?.stop().catch((e) => say('stop', String(e))); world = null; };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try {
  guard('before');
  world = await startOldPage({ template: resolve(o.template), dir: join(out, 'world'), pkg: resolve(o.pkg), bin: resolve(o.bin), timeoutMs: 580_000, log: (l) => say('world:', String(l).slice(0, 200)) });
  facts.worldReadyS = (Date.now() - t0) / 1000; say('world ready'); save();
  browsersPath(); const pw = resolvePlaywright(), launch = (extra = []) => pw.chromium.launch({ headless: true, channel: 'chromium', args: [...ARGS, ...extra] });
  const size = { viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US' };
  browser = await launch(); say('browser', browser.version());
  { // which card, before the page is opened
    const c = await browser.newContext(size), p = await c.newPage(); await p.goto('about:blank');
    facts.renderer = await p.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'); if (!gl) return null; const x = gl.getExtension('WEBGL_debug_renderer_info'); gl.clear(gl.COLOR_BUFFER_BIT); gl.finish(); return gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER); });
    say('drawn by', facts.renderer); await sleep(500); guard('blank'); if (!/NVIDIA/.test(facts.renderer ?? '')) throw new Error('not on a graphics card'); await c.close();
  }
  for (let i = 0; i < Number(o.opens); i++) {   // openings as a visitor's, each with an empty cache
    const c = await browser.newContext(size), p = await c.newPage(), con = watchConsole(p), t = Date.now(); await p.goto(world.page, { waitUntil: 'commit' });
    const card = await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 }).then(() => Date.now() - t, () => null);
    const s = await settle(p, 90_000), marks = await p.evaluate(() => Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])));
    const row = { cardGoneMs: card, wholeMs: Date.now() - t - 3000, load: loadavg()[0], ...s, marks, errors: con.errors.slice(0, 8) }; facts.opens.push(row); say('OPEN', JSON.stringify(row)); save(); if (!i) { guard('page open'); await shot(p, join(out, '00-as-it-opens.png')); } await c.close();
  }
  { // the views, as the other machine's script takes them
    const c = await browser.newContext(size), p = await c.newPage(), con = watchConsole(p), v0 = VIEWS[0];
    await p.goto(`${world.page}?shot=1&hour=${o.hour}&weather=${o.weather}&eye=${v0.eye}&at=${v0.at}`); say('live after', await waitLive(p, 90)); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 60_000 });
    for (const v of VIEWS) { const t = Date.now(); await go(p, v); await settle(p, 15_000); await go(p, v); await sleep(500); const at = await info(p); await shot(p, join(out, `${v.n}.png`)); facts.views.push({ n: v.n, tookMs: Date.now() - t, ...at }); say('STILL', v.n, JSON.stringify(facts.views.at(-1))); save(); }
    guard('views'); facts.memoryMB = Object.fromEntries([...ours().values()].reduce((m, x) => m.set(x.name, Math.round((m.get(x.name) ?? 0) + x.kb / 1024)), new Map())); say('memory', JSON.stringify(facts.memoryMB)); say('errors', con.errors.length, JSON.stringify(con.errors.slice(0, 6))); facts.errors = con.errors.slice(0, 20); save(); await c.close();
  }
  await browser.close(); browser = null;
  if (Number(o.frames)) {   // a frame's cost, the browser's frame limit off, each frame waited for
    browser = await launch(['--disable-frame-rate-limit', '--disable-gpu-vsync']);
    const c = await browser.newContext(size); await c.addInitScript({ path: fileURLToPath(new URL('./inpage.js', import.meta.url)) }); const p = await c.newPage(), v0 = VIEWS[0], mid = (a) => +(a.slice().sort((x, y) => x - y)[a.length >> 1] ?? NaN).toFixed(2), top = (a) => +(a.slice().sort((x, y) => x - y)[Math.floor(a.length * 0.95)] ?? NaN).toFixed(2);
    await p.goto(`${world.page}?shot=1&hour=${o.hour}&weather=${o.weather}&eye=${v0.eye}&at=${v0.at}`); await waitLive(p, 90); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 60_000 }); await settle(p, 30_000); guard('timing');
    for (const v of VIEWS) { await p.evaluate((v) => { const P = window.__lookProof; P.scene(); P.aim({ eye: v.eye, at: v.at, fov: window.__soulsEntity.camera.fov }); }, v); await settle(p, 12_000); const r = await p.evaluate((n) => window.__lookProof.time(n), Number(o.frames)); facts.frames.push({ n: v.n, frameMs: mid(r.interval), frame95: top(r.interval), scriptMs: mid(r.cpu), cardMs: mid(r.gpu), n_card: r.gpu.length }); say('FRAME', JSON.stringify(facts.frames.at(-1))); save(); }
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); save(); code = 1; } finally { await down(); say('everything down'); guard('after'); }
process.exit(code);
