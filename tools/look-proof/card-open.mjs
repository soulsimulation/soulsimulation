#!/usr/bin/env node
// The opening of several worlds side by side on a Linux machine with NVIDIA cards: all worlds up, one browser, their pages
// opened in turns, each with an empty cache, then one opening of each with a CPU profile. Trial script.
//   node tools/look-proof/card-open.mjs --out <dir> --bin <engine bin> --pkg <replica package> [--rounds 6] [--cards 0,3] --world 'name=template.json' ...
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { watchConsole } from '../first-day/page.mjs';
const { values: o } = parseArgs({ options: { out: { type: 'string' }, bin: { type: 'string' }, pkg: { type: 'string' }, rounds: { type: 'string', default: '6' }, cards: { type: 'string', default: '0,3' }, world: { type: 'string', multiple: true } } });
const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const out = resolve(o.out), allowed = o.cards.split(',').map(Number), rows = []; mkdirSync(out, { recursive: true });
const ARGS = ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'];
function ours() { const l = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((x) => x.trim().split(/\s+/).map(Number)), mine = new Set([process.pid]); for (let grew = true; grew;) { grew = false; for (const [p, q] of l) if (!mine.has(p) && mine.has(q)) { mine.add(p); grew = true; } } return mine; }
function guard(where) {
  const xml = execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }), mine = ours();
  const on = xml.split('<gpu id=').slice(1).flatMap((g, i) => [...g.matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>/g)].some((m) => mine.has(+m[1])) ? [i] : []);
  say('ours on cards', where, JSON.stringify(on)); if (on.some((c) => !allowed.includes(c))) throw new Error(`our browser is on card ${on}: closed`);
}
let browser = null, code = 0, turn = null; const worlds = [];
const down = async () => { await browser?.close().catch(() => {}); browser = null; await turn?.release(); turn = null; for (const w of worlds.splice(0)) await w.world.stop().catch((e) => say('stop', String(e))); };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
const read = (p) => p.evaluate(() => { const s = window.__soulsEntity, r = s?.renderer?.info; return { calls: r?.render.calls, tris: r?.render.triangles, geometries: r?.memory.geometries, textures: r?.memory.textures, drawn: s?.layer?.drawn?.size }; });
async function open(name, url, profile) {
  const c = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US' });
  await c.addInitScript(() => { window.__long = []; new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); performance.setResourceTimingBufferSize(5000); });
  const p = await c.newPage(), con = watchConsole(p); let cdp = null;
  if (profile) { cdp = await c.newCDPSession(p); await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 500 }); await cdp.send('Profiler.start'); }
  const load = loadavg()[0], t = Date.now(); await p.goto(url, { waitUntil: 'commit' });
  const cardGoneMs = await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 }).then(() => Date.now() - t, () => null);
  let was = '', since = Date.now(), i = {}; while (Date.now() - t < 90_000) { i = await read(p); const now = `${i.drawn} ${i.geometries}`; if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 3000 && i.geometries) break; await sleep(150); }
  if (profile) writeFileSync(join(out, `${name}.cpuprofile`), JSON.stringify((await cdp.send('Profiler.stop')).profile));
  const more = await p.evaluate(() => { const r = performance.getEntriesByType('resource'), n = performance.getEntriesByType('navigation')[0]; return { requests: r.length + 1, sentMB: +((r.reduce((s, e) => s + (e.transferSize || 0), 0) + (n?.transferSize ?? 0)) / 1e6).toFixed(2), rawMB: +(r.reduce((s, e) => s + (e.decodedBodySize || 0), 0) / 1e6).toFixed(2), marks: Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])), big: r.map((e) => [e.name.replace(location.origin, '').split('?')[0].slice(-50), Math.round((e.encodedBodySize || 0) / 1024), Math.round(e.startTime), Math.round(e.responseEnd)]).sort((a, b) => b[1] - a[1]).slice(0, 10), long: window.__long, all: r.map((e) => [e.name.replace(location.origin, '').split('?')[0], e.initiatorType, e.transferSize, e.encodedBodySize, e.decodedBodySize, Math.round(e.startTime), Math.round(e.responseEnd)]) }; });
  const row = { name, profile, cardGoneMs, allDrawnMs: since - t, load: +load.toFixed(1), ...i, ...more, errors: con.errors.slice(0, 4) }; rows.push(row); writeFileSync(join(out, 'open.json'), JSON.stringify(rows, null, 1));
  say(profile ? 'PROFILED' : 'OPEN', name, 'card gone', cardGoneMs, 'live', more.marks.live, 'all drawn', row.allDrawnMs, 'load', row.load, `${more.sentMB} MB`, JSON.stringify(i)); await c.close();
}
try {
  for (const w of o.world) { const [name, template] = w.split('='), t = Date.now(), world = await startOldPage({ template: resolve(template), dir: join(out, `world-${name}`), pkg: resolve(o.pkg), bin: resolve(o.bin), timeoutMs: 580_000, log: () => {} }); worlds.push({ name, world }); say('world', name, 'ready after', Date.now() - t, 'ms'); }
  const { take } = await import(process.env.LOOKS_ROOT + '/bin/line.mjs'); turn = await take({ who: 'n9', run: process.env.LOOKS_RUN, limitS: 900, say: console.log });
  browsersPath(); browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ARGS, env: { ...process.env, LOOKS_CARD: String(turn.card) } }); await sleep(5000);
  await open('warm-up', worlds[0].world.page, false); guard('after the first page');
  for (let k = 0; k < Number(o.rounds); k++) for (const w of k % 2 ? worlds.toReversed() : worlds) await open(w.name, w.world.page, false);
  for (const w of worlds) await open(w.name, w.world.page, true);
  const mid = (a) => a.toSorted((x, y) => x - y)[a.length >> 1];
  for (const w of worlds) { const r = rows.filter((x) => x.name === w.name && !x.profile); for (const k of ['cardGoneMs', 'allDrawnMs']) { const a = r.map((x) => x[k]); say('RESULT', w.name, k, 'middle', mid(a), 'from', Math.min(...a), 'to', Math.max(...a), 'of', a.length); } }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); code = 1; } finally { await down(); say('everything down'); }
process.exit(code);
