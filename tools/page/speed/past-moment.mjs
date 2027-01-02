#!/usr/bin/env node
// Where the time of a picture goes while a past moment of a world is played (#12300): the same minute of a world's history, played at real
// speed by any built page, so that two builds can be compared on the same people doing the same things. It only reads: a visitor, no sign-in.
//
//   node tools/page/speed/past-moment.mjs <world url> --dist <built page> --at 2027-01-02T01:31:00Z --out <folder>
//        [--query 'onair=1&chat=1'] [--wait 30] [--seconds 20] [--size 960x540] [--dpr 2] [--mode frames|cpu|trace] [--init <js>] [--press <key>] [--hold: no Broadcast] [--point x,y: a mouse resting there] [--first: a click there as it begins] [--clicks: there, and on --button]
//   node tools/page/speed/past-moment.mjs --report <folder>/<name>.cpuprofile [--dist <built page>]
//
// --dist is a build with source maps (vite build --sourcemap). `frames` times the pictures and nothing else; `cpu` takes a profile; `trace` the main
// thread, the graphics process and the compositor. Each writes <mode>.json with the pictures a second, and a picture of the page at the end.
import { mkdirSync, readFileSync, writeFileSync, readdirSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { loadavg } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { launchArgs } from '../../playtest/lib/platform.mjs';
import { chromium, lease, readGl } from '../../world-launcher/deploy/ship/browser.mjs';
import { serveBuild } from '../look-proof/serve.mjs';

const { values: o, positionals } = parseArgs({ allowPositionals: true, options: { dist: { type: 'string' }, at: { type: 'string' }, out: { type: 'string' }, query: { type: 'string', default: 'onair=1&chat=1' },
  wait: { type: 'string', default: '30' }, seconds: { type: 'string', default: '20' }, size: { type: 'string', default: '960x540' }, dpr: { type: 'string', default: '2' }, mode: { type: 'string', default: 'frames' },
  init: { type: 'string' }, press: { type: 'string' }, hold: { type: 'boolean', default: false }, point: { type: 'string' }, clicks: { type: 'boolean', default: false }, button: { type: 'string', default: '.hud-audio button, button[aria-label*="ound"]' }, first: { type: 'boolean', default: false }, report: { type: 'string' } } });
const rest = (ms) => new Promise((go) => setTimeout(go, ms));
const at = (list, f) => { const s = [...list].sort((a, b) => a - b); return s.length ? +s[Math.min(s.length - 1, Math.floor(f * s.length))].toFixed(1) : null; };

/** Self and inclusive time a picture by source file and function, through the build's source maps. */
export function report(file, dist, pictures, within = null) {
  const profile = JSON.parse(readFileSync(file, 'utf8')), require = createRequire(import.meta.url);
  const pnpm = resolve(import.meta.dirname, '../../../node_modules/.pnpm'), { SourceMapConsumer } = require(join(pnpm, readdirSync(pnpm).find((d) => d.startsWith('source-map-js@')), 'node_modules/source-map-js'));
  const maps = new Map(), mapOf = (url) => { if (!maps.has(url)) { const f = dist && /\/assets\/[^?]+\.js/.exec(url)?.[0], m = f && join(dist, f + '.map'); maps.set(url, m && existsSync(m) ? new SourceMapConsumer(JSON.parse(readFileSync(m, 'utf8'))) : null); } return maps.get(url); };
  const self = new Map(); let t = 0; profile.samples.forEach((id, i) => { t += profile.timeDeltas[i] / 1000; if (!within || (t >= within[0] && t <= within[1])) self.set(id, (self.get(id) ?? 0) + (profile.timeDeltas[i + 1] ?? 0)); });
  const byId = new Map(profile.nodes.map((n) => [n.id, n])), name = new Map(), files = new Map(), fns = new Map(), inc = new Map(), add = (m, k, v) => m.set(k, (m.get(k) ?? 0) + v);
  for (const n of profile.nodes) { const f = n.callFrame, c = f.url ? mapOf(f.url) : null, p = c?.originalPositionFor({ line: f.lineNumber + 1, column: f.columnNumber });
    const src = p?.source ? p.source.replace(/^.*?((?:src|packages|node_modules)\/)/, '$1').replace(/^node_modules\/\.pnpm\/[^/]+\//, '') : f.url ? basename(f.url.split('?')[0]) : '(browser)';
    name.set(n.id, [src, `${src} ${(p?.source && p.name) || f.functionName || '(anonymous)'}${p?.source ? ':' + p.line : ''}`]); }
  for (const [id, us] of self) { const [f, k] = name.get(id); add(files, f === '(browser)' ? k : f, us); add(fns, k, us); }
  const walk = (id, on) => { const n = byId.get(id), k = name.get(id)[1], fresh = !on.has(k); if (fresh) on.add(k); let t = self.get(id) ?? 0; for (const c of n.children ?? []) t += walk(c, on); if (fresh) { on.delete(k); add(inc, k, t); } return t; };
  walk(profile.nodes[0].id, new Set());
  const say = (m, n) => [...m].sort((a, b) => b[1] - a[1]).slice(0, n).map(([k, v]) => `${(v / 1000 / pictures).toFixed(2).padStart(7)}  ${k}`).join('\n');
  return `ms a picture, ${pictures} pictures\n-- self, by file\n${say(files, 45)}\n-- self, by function\n${say(fns, 60)}\n-- with what it calls\n${say(inc, 130)}\n`;
}

async function main() {
  if (o.report) { const beside = JSON.parse(readFileSync(o.report.replace(/\.cpuprofile$/, '.json'), 'utf8')); console.log(report(o.report, o.dist, beside.pictures)); return; }
  const world = new URL(positionals[0]), out = resolve(o.out), [width, height] = o.size.split('x').map(Number), seconds = Number(o.seconds); mkdirSync(out, { recursive: true });
  const from = Date.parse(o.at) * 1000, page0 = new URL(world); page0.search = o.query; page0.hash = `t=${from}`;
  const release = await lease('past-moment'), gl = launchArgs({ gpu: 'metal' });
  const browser = await chromium().launch({ ...(process.env.PAST_SHELL ? {} : { channel: 'chromium' }), headless: true, args: [...new Set(['--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required', ...gl.args])] });
  try {
    const renderer = await readGl(browser).catch(() => null), context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: Number(o.dpr) });
    await serveBuild(context, { world: world.href, dist: resolve(o.dist) }); await context.route(/goatcounter/, (r) => r.abort());   // a measurement is no visitor
    if (o.init) await context.addInitScript(o.init);
    const page = await context.newPage(), cdp = await context.newCDPSession(page), errors = []; page.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
    await page.goto(page0.href, { waitUntil: 'domcontentloaded', timeout: 120_000 });
    const t0 = Date.now(); let shown = null;   // the moment stands on the screen and has begun to play
    while (Date.now() - t0 < 180_000) { shown = await page.evaluate(() => { const s = window.__soulsLive, card = document.querySelector('.viewer-arrival,.world-initial-loading'); return { tick: typeof s?.tick === 'number' ? s.tick : s?.drawn ?? null, card: !!card && card.getAttribute('data-done') !== 'true', keys: s ? Object.keys(s).slice(0, 30) : null }; }).catch(() => null); if (shown?.keys && !shown.card) break; await rest(250); }
    if (o.press) for (const k of o.press.split(',')) { await page.keyboard.press(k); await rest(300); }
    await rest(Number(o.wait) * 1000);
    if (o.hold) { await page.mouse.move(width * 0.3, height * 0.5); await page.mouse.down(); await page.mouse.move(width * 0.3 + 6, height * 0.5, { steps: 3 }); await rest(1500); }   // a hand on the picture: Broadcast rests
    if (o.point) { const [x, y] = o.point.split(',').map(Number); await page.mouse.move(x - 3, y); await page.mouse.move(x, y); }   // a mouse that rests there
    await page.screenshot({ path: join(out, `${o.mode}-before.jpg`), type: 'jpeg', quality: 70 }); await rest(1500);
    await page.evaluate(() => { const f = window.__pictures = []; window.__long = []; new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask' }); const next = (t) => { f.push(t); requestAnimationFrame(next); }; requestAnimationFrame(next); });
    let trace = null;
    if (o.mode === 'cpu') { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 500 }); await cdp.send('Profiler.start'); }
    if (o.mode === 'trace') trace = await browser.startTracing(page, { categories: ['devtools.timeline', 'toplevel', 'gpu', 'viz', 'disabled-by-default-devtools.timeline', 'blink.user_timing'] });
    if (o.first) await page.mouse.click(...o.point.split(',').map(Number));
    const begun = await page.evaluate(() => performance.now());
    void trace; await page.evaluate(() => { window.__pictures.length = window.__long.length = 0; }); await rest(seconds * 1000);
    const [times, long] = await page.evaluate(() => [[...window.__pictures], window.__long]);
    const clicks = [];   // on the picture at --point, then on a button, as a person does: how long until the page has answered
    if (o.clicks) { const [x, y] = o.point.split(',').map(Number), button = page.locator(o.button).first(), timed = async (f) => { const t = performance.now(); const e = await f().then(() => null, (x) => String(x?.message ?? x).split('\n')[0]); await page.evaluate(() => 0); return e ?? Math.round(performance.now() - t); };
      for (let i = 0; i < 4; i++) { await page.evaluate(() => { window.__long.length = 0; }); const picture = await timed(() => page.mouse.click(x, y)); await rest(1500); const then = await timed(() => button.click({ timeout: 30_000 })); await rest(1500); const closed = await timed(() => button.click({ timeout: 30_000 })); await rest(1000); await page.mouse.move(x - 2, y); await page.mouse.move(x, y); await rest(1500);
        clicks.push({ picture, button: then, again: closed, longest: await page.evaluate(() => Math.max(0, ...window.__long.map((e) => e[1]))) }); } }
    if (o.mode === 'cpu') writeFileSync(join(out, 'cpu.cpuprofile'), JSON.stringify((await cdp.send('Profiler.stop')).profile));
    if (o.mode === 'trace') writeFileSync(join(out, 'trace.trace.json'), await browser.stopTracing());
    await page.screenshot({ path: join(out, `${o.mode}-after.jpg`), type: 'jpeg', quality: 70 });
    const gaps = times.slice(1).map((t, i) => t - times[i]), state = await page.evaluate(() => ({ quality: window.__soulsQuality, canvas: (() => { const c = document.querySelector('canvas'); return c && [c.width, c.height, c.dataset.cameraShot]; })(), pill: [...document.querySelectorAll('.ok b, .ok')].map((e) => e.textContent).slice(0, 2), live: JSON.parse(JSON.stringify(window.__soulsLive ?? null)) }));
    const result = { mode: o.mode, clicks, dist: basename(resolve(o.dist)), at: o.at, query: o.query, press: o.press ?? null, seconds, pictures: gaps.length, aSecond: +(gaps.length / ((times.at(-1) - times[0]) / 1000)).toFixed(1), gapMs: { p50: at(gaps, 0.5), p90: at(gaps, 0.9), p99: at(gaps, 0.99), max: at(gaps, 1) }, longTasks: { over50ms: long.length, longest: long.map((x) => x[1]).sort((a, b) => b - a).slice(0, 5) }, renderer, load: loadavg()[0].toFixed(1), errors, arrivedMs: Date.now() - t0, state };
    writeFileSync(join(out, `${o.mode}.json`), JSON.stringify(result, null, 1)); console.log(JSON.stringify(result).slice(0, 1500));
    if (o.mode === 'cpu') writeFileSync(join(out, 'cpu.txt'), report(join(out, 'cpu.cpuprofile'), resolve(o.dist), gaps.length) + long.sort((a, b) => b[1] - a[1]).slice(0, 4).map(([t, ms]) => `\n== one task of ${ms} ms, ${((t - begun) / 1000).toFixed(1)} s in (ms)\n` + report(join(out, 'cpu.cpuprofile'), resolve(o.dist), 1, [t - begun, t - begun + ms]).split('-- with what it calls\n')[1].split('\n').slice(0, 45).join('\n')).join('\n'));
  } finally { await browser.close(); release?.(); }
}
await main();
