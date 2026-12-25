#!/usr/bin/env node
// Leads the camera of a template's world along lines and lists what came or went from one picture to the next (#10212):
//   node tools/look-proof/glide.mjs --world mars-two --out <folder> [--hour 12:00] [--query look=next] [--lines walk,drive] [--wide]
// The page freezes and merges still things as a visitor's does (?shot&merged). All models are loaded before the way begins, so what
// comes late from the net does not show here. No frame times.
import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { waitLive, watchConsole } from '../first-day/page.mjs';
import { serveBuild } from './serve.mjs';
import { LINES, PLACES, PLANTS, SHEETS } from './glide-lines.mjs';

const { values: o } = parseArgs({ options: { world: { type: 'string' }, out: { type: 'string', default: process.env.LOOKS_OUT }, hour: { type: 'string', default: '12:00' }, query: { type: 'string', default: '' }, arms: { type: 'string', default: '' }, lines: { type: 'string' }, wide: { type: 'boolean', default: false }, live: { type: 'boolean', default: false }, mbit: { type: 'string' }, site: { type: 'string' }, things: { type: 'boolean', default: false }, film: { type: 'boolean', default: false }, plants: { type: 'boolean', default: false }, pairs: { type: 'string' }, sheets: { type: 'boolean', default: false }, ride: { type: 'string' }, size: { type: 'string', default: '1920x1080' } } });
const out = resolve(o.out), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x))); mkdirSync(join(out, 'world'), { recursive: true });
let world = null, browser = null, turn = null;
const down = async () => { const b = browser, w = world; browser = world = null; await b?.close().catch(() => {}); turn?.release('done'); turn = null; await w?.stop().catch(() => {}); };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
const save = (f, u) => writeFileSync(join(out, f), Buffer.from(u.split(',')[1], 'base64'));
try {
  world = o.site ? { page: o.site, stop: async () => {} } : await startOldPage({ template: resolve(`worlds/templates/${o.world}.json`), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } }); say('world stands');
  if (process.env.LOOKS_ROOT) { const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs')); turn = await take({ who: process.env.LOOKS_LANE, run: process.env.LOOKS_RUN, say }); }
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'], env: { ...process.env, ...(turn ? { LOOKS_CARD: String(turn.card) } : {}) } });
  const [width, height] = o.size.split('x').map(Number), ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, locale: 'en-US' }); if (o.site) await serveBuild(ctx, { world: o.site, dist: resolve('apps/web/dist') });   // a real world: this build's page files on its address, signed out, only looking
  await ctx.addInitScript({ path: fileURLToPath(new URL('./glide-page.js', import.meta.url)) });
  for (const arm of o.arms.split(';')) {
  const tag = arm.replace(/[^\w]/g, ''), page = await ctx.newPage(), con = watchConsole(page), lines = LINES[o.world].filter((l) => !o.lines || o.lines.split(',').includes(l.name)), first = lines[0]; page.setDefaultTimeout(240_000);
  if (o.mbit) { const net = await ctx.newCDPSession(page); await net.send('Network.enable'); await net.send('Network.emulateNetworkConditions', { offline: false, latency: 40, downloadThroughput: Number(o.mbit) * 125_000, uploadThroughput: 1_250_000 }); await net.send('Network.setCacheDisabled', { cacheDisabled: true }); }
  await page.goto(`${world.page}?${o.live ? '' : `shot=1&merged=1&${o.hour === 'live' ? '' : `hour=${o.hour}&`}`}weather=clear&eye=${(first.open?.eye ?? first.from)}&at=${(first.open?.at ?? first.look)}${o.query ? `&${o.query}` : ''}${arm ? `&${arm}` : ''}`); await waitLive(page, 90); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__glide.renderer, null, { timeout: 60_000 });
  say('page open', arm, await page.evaluate(() => { const gl = window.__glide.renderer.getContext(), x = gl.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; }));
  const settle = async (ms) => { const t = Date.now(); let was = '', since = t; while (Date.now() - t < ms) { const now = await page.evaluate(() => { const s = window.__soulsEntity, i = s.renderer.info; return `${s.layer?.drawn?.size} ${i.memory.geometries} ${i.memory.textures} ${s.layer?.freezeSettled}`; }); if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 4000) return now; await new Promise((r) => setTimeout(r, 250)); } return `not settled: ${was}`; };
  if (o.ride) {   // --ride 0,0.075,0.05: ten seconds of a walk (3 m/s) and of a flight (16 m/s), 30 pictures a second, once for each width of the shadows' soft end
    const rims = o.ride.split(',').map(Number), L = Object.fromEntries(LINES[o.world].map((l) => [l.name, l]));
    for (const [name, speed] of [['walk', 3], ['flight', 16]].filter(([n]) => !o.lines || o.lines.split(',').includes(n))) { const l = L[name], len = Math.hypot(...l.to.map((v, i) => v - l.from[i])), k = Math.min(1, speed * 10 / len), line = { ...l, to: l.from.map((v, i) => v + (l.to[i] - v) * k) };
      await page.evaluate((l) => window.__glide.place(l), line); say('RIDE', name, await settle(40_000)); let light = null; const logs = [], said = [], long = [], profiles = []; let threw = null; const cdp = await ctx.newCDPSession(page); await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 1000 }); for (const r of ['own', 'late']) mkdirSync(join(out, `${name}-${r}`), { recursive: true });
      for (let f = 0; f < 300; f += 20) { await cdp.send('Profiler.start'); const got = await page.evaluate((a) => window.__glide.ride(a.line, a), { line, from: f, n: 20, all: 300, rims }); light = got.light; threw = got.threw; said.push(...got.said); long.push(...got.long); const { profile } = await cdp.send('Profiler.stop'), self = {}, by = new Map(profile.nodes.map((n) => [n.id, n])); profile.samples.forEach((s, k) => { const n = by.get(s).callFrame, key = `${n.functionName || '(anonymous)'} ${n.url.split('/').pop()}:${n.lineNumber + 1}:${n.columnNumber + 1}`; self[key] = (self[key] ?? 0) + (profile.timeDeltas[k] ?? 0) / 1000; });
        profiles.push({ from: f, ms: Math.round((profile.endTime - profile.startTime) / 1000), top: Object.entries(self).sort((a, b) => b[1] - a[1]).slice(0, 14).map(([k, v]) => [k, Math.round(v)]) });
        for (const p of got.out) { const h = (u) => createHash('md5').update(u).digest('hex'), e = { i: p.i, r: p.r, late: h(p.u), own: h(p.v), black: p.u.length < 12_000, ...p.log }, again = logs.length && logs.at(-1).late === e.late; logs.push(e); if (p.r === rims[0]) save(`${name}-own/${String(p.i).padStart(4, '0')}.jpg`, p.v); if (again && p.i % 5 === 0 || p.i % 50 === 0) save(`${name}-late/${String(p.i).padStart(4, '0')}-${p.r}.jpg`, p.u); } }
      writeFileSync(join(out, `still-${name}.json`), JSON.stringify({ logs, said, long, profiles, threw, errors: con.errors }));
      const same = (k) => { const runs = []; let s = 0; for (let n = 1; n <= logs.length; n++) if (n === logs.length || logs[n][k] !== logs[s][k]) { if (n - s > 1) runs.push(`${logs[s].i}-${logs[n - 1].i} (${n - s})`); s = n; } return runs; };
      say('STILL', name, 'copied in the drawing task, the same as the one before:', same('own'), '| copied later, the same:', same('late'), 'black:', logs.filter((l) => l.black).length, 'copied in another frame than drawn:', logs.filter((l) => l.copiedAt !== l.drawnAt).length, '|', 'tick the same:', same('tick').length, 'lost:', logs.filter((l) => l.lost).length, 'nothing drawn to the canvas:', logs.filter((l) => !l.canvas).length, 'errors', con.errors.length, con.errors.slice(0, 3), 'threw', threw, 'said', said.slice(0, 4));
      say('RIDDEN', name, `${(len * k).toFixed(0)} m`, light); }
    await page.close(); continue;
  }
  if (o.pairs) {   // --pairs 17:00,12:00: at each place the page as it was, with the soft ends, and with both mends; same page, same camera
    for (const hour of o.pairs.split(',')) {
      if (hour !== o.hour) { await page.goto(`${world.page}?shot=1&merged=1&hour=${hour}&weather=clear&eye=${first.from}&at=${first.look}&${o.query}`); await waitLive(page, 90); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__glide.renderer, null, { timeout: 60_000 }); }
      await settle(40_000);
      for (const [place, [from, look]] of Object.entries((o.sheets ? SHEETS : o.plants ? PLANTS : PLACES)[o.world])) {
        await page.evaluate((l) => window.__glide.place(l), { from, to: from, look, ahead: Math.min(100, Math.max(12, from[1] * 2)) }); await settle(8_000);
        if (o.plants) { for (const [n, on] of [['0-was', false], ['1-new', true]]) { const said = await page.evaluate((on) => window.__glide.plants(on), on); await new Promise((r) => setTimeout(r, 2500)); save(`plants-${o.world}-${hour.replace(':', '')}-${place}${/look=next/.test(o.query) ? '-look' : ''}-${n}.jpg`, await page.evaluate(() => window.__glide.still())); say('PLANTS', hour, place, n, said); } continue; }
        for (const [n, rim, contact] of o.sheets ? [['0-was', false, 0], ['1-foot', false, 1]] : [['0-was', false, 0], ['1-soft', true, 0], ['2-both', true, 1]]) { const u = await page.evaluate(({ rim, contact }) => { globalThis.__rim = rim; if (globalThis.__contact) globalThis.__contact.value = contact; return window.__glide.still(); }, { rim, contact }); save(`pair-${o.world}-${hour.replace(':', '')}-${place}-${n}.jpg`, u); }
        say('PAIR', hour, place, await page.evaluate(() => ({ contact: !!globalThis.__contact, shadows: window.__glide.lightsNow(), sun: window.__glide.sunNow() })));
      }
    }
    await page.close(); continue;
  }
  const all = {};
  for (const line of lines) {
    if (o.live && !o.things && line !== first) { await page.goto(`${world.page}?weather=clear&eye=${line.from}&at=${line.look}${o.query ? `&${o.query}` : ''}${arm ? `&${arm}` : ''}`); }
    if (o.live) await page.waitForFunction(() => performance.getEntriesByName('sim:card-done').length && window.__soulsEntity?.camera && window.__glide.scene, null, { polling: 100 });
    if (line === first && lines.some((l) => l.figure !== undefined)) { await new Promise((r) => setTimeout(r, 15_000)); for (const l of lines) if (l.figure !== undefined) { l.start = await page.evaluate((k) => window.__glide.toFigure(k), l.figure); say('FIGURE', l.name, l.start); if (l.start.n) Object.assign(l, l.start); } }
    if (o.film) { const { film, ...r } = await page.evaluate((look) => window.__glide.film({ look }), line.look); save(`film-${tag}${o.world}.webm`, film); say('FILM', tag, r); break; }
    if (!o.live) await page.evaluate((l) => window.__glide.place(l), line); else if (o.things) { await page.evaluate((l) => { clearInterval(window.__hold); window.__hold = setInterval(() => { if (!window.__glide.on) { window.__glide.live = true; window.__glide.place(l); } }, 50); }, line); await new Promise((r) => setTimeout(r, line === first ? 15_000 : 6000)); } const state = o.live ? 'from the card on' : await settle(45_000);
    const long = Math.hypot(...line.to.map((v, i) => v - line.from[i])), steps = Math.max(2, Math.round(long / line.step)), began = Date.now();
    if (o.things) await page.evaluate((n) => { window.__glide.things.every = n; }, line.every ?? 4);
    await page.evaluate(({ line, steps, live, long }) => window.__glide.run(line, { steps, live, long, keep: live ? 14 : 10 }), { line, steps, live: o.live, long });
    if (o.things) { const { crops, way, spots, ...r } = await page.evaluate(() => window.__glide.takeThings()), by = new Map(); for (const e of r.events) { const k = `${e.how} | ${e.n}`, b = by.get(k) ?? { k, times: 0, px: [], d: [] }; b.times++; b.px.push(e.px); b.d.push(e.d); by.set(k, b); }
      say('THINGS', line.name, `${long.toFixed(0)} m, ${r.samples} samples, ${r.people} figures in view at most, ${r.seen} things in the last${r.fps ? `, ${line.speed} m/s at ${r.fps} pictures a second` : ''}`); const mid = (a) => a.sort((x, y) => x - y)[a.length >> 1]; for (const b of [...by.values()].sort((x, y) => Math.max(...y.px) - Math.max(...x.px)).slice(0, 30)) say('  ', b.k.slice(0, 120), `${b.times} times, height ${Math.max(...b.px).toFixed(0)} px at most, ${mid(b.px).toFixed(1)} in the middle, at ${Math.min(...b.d).toFixed(0)} to ${Math.max(...b.d).toFixed(0)} m`);
      for (const [n, u] of spots) save(`spot-${tag}${line.name}-${n}.jpg`, u);
      way.forEach((u, i) => save(`way-${tag}${line.name}-${i}.jpg`, u)); for (const c of r.counts) say('  SPOT', c); say('  look', r.look, 'eyes', r.eyes[0], r.eyes.at(-1));
      crops.slice(0, 40).forEach(({ u, ...e }, i) => { save(`${tag}${line.name}-${String(i).padStart(2, '0')}-${Math.round(e.px)}px.jpg`, u); }); writeFileSync(join(out, `things-${tag}${line.name}.json`), JSON.stringify({ ...r, crops: crops.map(({ u, ...e }) => e) })); continue; }
    const r = await page.evaluate(() => ({ events: window.__glide.events, squares: window.__glide.squares }));
    for (const p of await page.evaluate(() => window.__glide.take())) { const n = `${o.live ? 'live-' : ''}${tag}${o.world}-${line.name}-${o.hour.replace(':', '')}-${String(p.f).padStart(4, '0')}`; save(`${n}-a.jpg`, p.a); save(`${n}-b.jpg`, p.b); }
    all[line.name] = { line, steps, state, seconds: (Date.now() - began) / 1000, ...r };
    say('GLIDE', line.name, `${long.toFixed(0)} m, ${steps} pictures, ${((Date.now() - began) / 1000).toFixed(0)} s, ${state}`);
    for (const e of r.events.slice().sort((a, b) => b.score - a.score).slice(0, 6)) say('  ', e.f, 'eye', e.eye, 'changed', e.all, (e.blobs[0] ? `${e.blobs[0].w}x${e.blobs[0].h} at ${e.blobs[0].x},${e.blobs[0].y} ${e.blobs[0].to} ${e.blobs[0].by}` : ''), ...(o.live ? [`${e.t} ms`, e.fresh.slice(0, 4).map((x) => `${x.n.slice(0, 60)} ${x.px}px ${x.d}m`)] : []), 'came', e.came.length, 'went', e.went.length, 'other', e.other.length, 'shadows', e.shadow.map((s) => [s.half, s.on.length, s.off.length]));
    if (o.wide) for (const t of [0.1, 0.5, 0.9]) { const { a, b, ...w } = await page.evaluate(({ line, t }) => window.__glide.wide(line, t), { line, t }); const n = `${tag}${o.world}-${line.name}-${o.hour.replace(':', '')}-wide${t * 100}`; save(`${n}-a.jpg`, a); save(`${n}-b.jpg`, b); (all[line.name].wide ??= []).push(w); say('  WIDE', t, 'half', w.half, 'missing', w.all, w.blobs.slice(0, 3)); }
    writeFileSync(join(out, `glide-${tag}${o.world}-${o.hour.replace(':', '')}.json`), JSON.stringify(all));
  }
  say('page errors', con.errors.length, con.errors.slice(0, 5)); await page.close();
  }
} catch (e) { say('FAILED', String(e?.stack ?? e).slice(0, 1200)); process.exitCode = 1; } finally { await down(); say('all down'); }
process.exit(process.exitCode ?? 0);
